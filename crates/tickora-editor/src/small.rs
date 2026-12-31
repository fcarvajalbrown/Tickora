use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use tickora_assets::{AssetSet, AssetSource, Folder, material_name};
use tickora_core::hash::StateHasher;
use tickora_core::path::AssetPath;
use tickora_level::AssetFile;
use tickora_project::folder::ASSET_FOLDER;
use tickora_render::surface::{
    LAYERS, bumps_picture_name, glow_picture_name, layer_name, surface_picture_name,
};
use tickora_render::{
    Display, Drawn, GraphicsDevice, Image, Material, Mesh, MeshInstance, PerspectiveCamera,
    Renderer, Rotator, ViewMode,
};

use crate::content::{Content, ContentFile, Sort};
use crate::samples::{Sample, lit_scene};

pub const SIDE: u32 = 128;
pub const KEPT_IN: &str = "work/editor/pictures";
const DRAWN_AS: u32 = 3;
const DRAWN_SIDE: u32 = 256;
const LARGEST_TEXTURE: u32 = 512;
const MOST_IN_MEMORY: usize = 1000;
const REST_AFTER: Duration = Duration::from_secs(3);
const IGNORE_FILE: &str = ".gitignore";
const IGNORE_ALL: &str = "*\n";
const FIELD_OF_VIEW: f64 = 30.0;
const RADIUS: f64 = 100.0;
const FROM_A_CORNER: Rotator = Rotator {
    pitch: -22.0,
    yaw: 215.0,
    roll: 0.0,
};

#[derive(Clone)]
enum Picture {
    Ready { texture: TextureHandle, seen: u64 },
    Failed(String),
}

pub enum State<'a> {
    Ready(&'a TextureHandle),
    Failed(&'a str),
    Waiting,
}

enum Subject {
    Texture(AssetPath),
    Mesh {
        mesh: Arc<Mesh>,
        textures: BTreeMap<String, Arc<Image>>,
        materials: BTreeMap<String, Material>,
    },
}

struct Job {
    path: AssetPath,
    kept_as: KeptAs,
    subject: Subject,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct KeptAs {
    path: String,
    state: String,
}

struct Done {
    path: AssetPath,
    picture: Result<Image, String>,
    was_kept: bool,
}

#[derive(Default)]
struct Work {
    wanted: Vec<Job>,
    drawing: Option<AssetPath>,
    done: Vec<Done>,
    closed: bool,
}

#[derive(Default)]
struct Shared {
    work: Mutex<Work>,
    changed: Condvar,
}

struct Worker {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

struct Bench {
    root: PathBuf,
    graphics: Option<GraphicsDevice>,
    renderer: Option<Renderer>,
    kept: BTreeMap<String, BTreeSet<String>>,
}

#[derive(Default)]
pub struct SmallPictures {
    graphics: Option<GraphicsDevice>,
    worker: Option<Worker>,
    pictures: BTreeMap<AssetPath, Picture>,
    frame: u64,
    drawn: u64,
    read: u64,
}

impl Shared {
    fn work(&self) -> MutexGuard<'_, Work> {
        self.work.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let mut work = self.shared.work();
        work.closed = true;
        work.wanted.clear();
        drop(work);
        self.shared.changed.notify_all();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl SmallPictures {
    pub fn with_graphics(graphics: GraphicsDevice) -> SmallPictures {
        SmallPictures {
            graphics: Some(graphics),
            ..SmallPictures::default()
        }
    }

    pub fn drawn(&self) -> u64 {
        self.drawn
    }

    pub fn read(&self) -> u64 {
        self.read
    }

    pub fn wait(&self) {
        let Some(worker) = &self.worker else {
            return;
        };
        let shared = &worker.shared;
        let is_busy =
            |work: &mut Work| !work.closed && (!work.wanted.is_empty() || work.drawing.is_some());
        drop(shared.changed.wait_while(shared.work(), is_busy));
    }

    pub(crate) fn forget(&mut self) {
        self.worker = None;
        self.pictures.clear();
    }

    pub(crate) fn receive(&mut self, context: &Context) {
        self.frame += 1;
        let Some(worker) = &self.worker else {
            return;
        };
        let done = std::mem::take(&mut worker.shared.work().done);
        for Done {
            path,
            picture,
            was_kept,
        } in done
        {
            let picture = match picture {
                Ok(image) => {
                    if was_kept {
                        self.read += 1;
                    } else {
                        self.drawn += 1;
                    }
                    let size = [image.width as usize, image.height as usize];
                    let image = ColorImage::from_rgba_unmultiplied(size, &image.pixels);
                    let texture =
                        context.load_texture(path.as_str(), image, TextureOptions::LINEAR);
                    Picture::Ready {
                        texture,
                        seen: self.frame,
                    }
                }
                Err(reason) => Picture::Failed(reason),
            };
            self.pictures.insert(path, picture);
        }
        if self.pictures.len() > MOST_IN_MEMORY {
            self.drop_the_oldest();
        }
    }

    fn drop_the_oldest(&mut self) {
        let mut seen: Vec<u64> = self
            .pictures
            .values()
            .map(|picture| match picture {
                Picture::Ready { seen, .. } => *seen,
                Picture::Failed(_) => self.frame,
            })
            .collect();
        seen.sort_unstable();
        let oldest = seen[seen.len() - MOST_IN_MEMORY / 2].min(self.frame.saturating_sub(1));
        self.pictures.retain(|_, picture| match picture {
            Picture::Ready { seen, .. } => *seen >= oldest,
            Picture::Failed(_) => true,
        });
    }

    pub(crate) fn state(&mut self, path: &AssetPath) -> State<'_> {
        match self.pictures.get_mut(path) {
            Some(Picture::Ready { texture, seen }) => {
                *seen = self.frame;
                State::Ready(texture)
            }
            Some(Picture::Failed(reason)) => State::Failed(reason),
            None => State::Waiting,
        }
    }

    pub(crate) fn want(
        &mut self,
        context: &Context,
        root: &Path,
        assets: &AssetSet,
        content: &Content,
        files: &[&ContentFile],
    ) {
        if files.is_empty() && self.worker.is_none() {
            return;
        }
        let mut jobs = Vec::new();
        for file in files {
            match self.job(file, assets, content) {
                Ok(job) => jobs.push(job),
                Err(reason) => {
                    let failed = Picture::Failed(reason);
                    self.pictures.insert(file.path.clone(), failed);
                }
            }
        }
        if jobs.is_empty() && self.worker.is_none() {
            return;
        }
        let graphics = &self.graphics;
        let worker = self
            .worker
            .get_or_insert_with(|| Worker::new(context, root, graphics.clone(), content));
        let mut work = worker.shared.work();
        jobs.retain(|job| {
            work.drawing.as_ref() != Some(&job.path)
                && !work.done.iter().any(|done| done.path == job.path)
        });
        let is_new = !jobs.is_empty();
        work.wanted = jobs;
        drop(work);
        if is_new {
            worker.shared.changed.notify_all();
        }
    }

    fn job(&self, file: &ContentFile, assets: &AssetSet, content: &Content) -> Result<Job, String> {
        let on_disk = file.on_disk.as_ref();
        let inside = file.in_assets().ok_or("it is not in the assets folder")?;
        let mut state = StateHasher::new();
        state.write_u32(DRAWN_AS);
        state.write_u32(SIDE);
        match on_disk {
            Some(on_disk) => write_file(&mut state, on_disk),
            None if file.sort == Sort::Material => {}
            None => return Err("it is not a file yet".to_string()),
        }
        let has_a_card = || match &self.graphics {
            Some(_) => Ok(()),
            None => Err("there is no graphics card".to_string()),
        };
        let subject = match file.sort {
            Sort::Texture => Subject::Texture(inside),
            Sort::Mesh => {
                has_a_card()?;
                let mesh = assets.mesh_in(&inside).map_err(|error| error.to_string())?;
                if let Some(reading) = assets.readings.get(inside.as_str()) {
                    state.write_len_prefixed(format!("{reading:?}").as_bytes());
                }
                dressed(mesh.clone(), assets, content, &mut state)
            }
            Sort::Material => {
                has_a_card()?;
                let name = material_name(&inside).ok_or("it is not a material")?;
                if !assets.materials.contains_key(name) {
                    return Err("its file has a mistake".to_string());
                }
                let ball = Sample::Ball.wearing(assets, name);
                for part in &ball.primitives {
                    let bumps = part.normal_map.as_ref();
                    state.write_u64(bumps.map_or(0, |map| map.image.pixel_hash()));
                }
                let own = assets.textures.get(name);
                state.write_u64(own.map_or(0, |texture| texture.image.pixel_hash()));
                dressed(ball, assets, content, &mut state)
            }
            Sort::Level | Sort::Blender | Sort::Sound | Sort::Table | Sort::Item | Sort::Meter => {
                return Err("it has no picture".to_string());
            }
        };
        Ok(Job {
            kept_as: KeptAs {
                path: path_name(&file.path),
                state: format!("{:016x}", state.finish()),
            },
            path: file.path.clone(),
            subject,
        })
    }
}

fn dressed(
    mesh: Arc<Mesh>,
    assets: &AssetSet,
    content: &Content,
    state: &mut StateHasher,
) -> Subject {
    let mut textures = BTreeMap::new();
    let mut materials = BTreeMap::new();
    let names = mesh.primitives.iter().flat_map(|part| {
        let name = &part.material;
        let made_of = assets
            .materials
            .get(name)
            .filter(|material| material.drawn == Drawn::Layers)
            .map(|_| layer_pictures(name));
        let own = [
            name.clone(),
            surface_picture_name(name),
            glow_picture_name(name),
        ];
        own.into_iter().chain(made_of.into_iter().flatten())
    });
    for name in &names.collect::<Vec<String>>() {
        state.write_len_prefixed(name.as_bytes());
        if let Some(texture) = assets.textures.get(name) {
            if name.contains(['/', '#']) {
                state.write_u64(texture.image.pixel_hash());
            }
            textures.insert(name.clone(), texture.image.clone());
        }
        if let Some(material) = assets.materials.get(name) {
            state.write_len_prefixed(format!("{material:?}").as_bytes());
            materials.insert(name.clone(), *material);
        }
        for folder in ["textures", "normals"] {
            let picture = format!("{ASSET_FOLDER}/{folder}/{name}.png");
            if let Some(found) = content.on_disk(&picture) {
                write_file(state, found);
            }
        }
    }
    Subject::Mesh {
        mesh,
        textures,
        materials,
    }
}

fn write_file(state: &mut StateHasher, file: &AssetFile) {
    state.write_u64(file.bytes);
    let since = file
        .changed
        .and_then(|changed| changed.duration_since(std::time::UNIX_EPOCH).ok());
    let since = since.unwrap_or_default();
    state.write_u64(since.as_secs());
    state.write_u32(since.subsec_nanos());
}

fn path_name(path: &AssetPath) -> String {
    let mut name = StateHasher::new();
    name.write_bytes(path.as_str().as_bytes());
    format!("{:016x}", name.finish())
}

impl Worker {
    fn new(
        context: &Context,
        root: &Path,
        graphics: Option<GraphicsDevice>,
        content: &Content,
    ) -> Worker {
        let shared = Arc::new(Shared::default());
        let bench = Bench {
            root: root.to_path_buf(),
            graphics,
            renderer: None,
            kept: BTreeMap::new(),
        };
        let known = content
            .files()
            .iter()
            .map(|file| path_name(&file.path))
            .collect();
        let (context, inside) = (context.clone(), shared.clone());
        let thread = std::thread::Builder::new()
            .name("small pictures".to_string())
            .spawn(move || bench.work(&known, &inside, &context));
        shared.work().closed = thread.is_err();
        Worker {
            shared,
            thread: thread.ok(),
        }
    }
}

impl Bench {
    fn work(mut self, known: &BTreeSet<String>, shared: &Shared, context: &Context) {
        self.look_at_what_is_kept(known);
        loop {
            let mut work = shared.work();
            let job = loop {
                if work.closed {
                    return;
                }
                if !work.wanted.is_empty() {
                    break work.wanted.remove(0);
                }
                let (woken, waited) = shared
                    .changed
                    .wait_timeout(work, REST_AFTER)
                    .unwrap_or_else(PoisonError::into_inner);
                work = woken;
                if waited.timed_out() {
                    self.renderer = None;
                }
            };
            work.drawing = Some(job.path.clone());
            drop(work);
            let made = catch_unwind(AssertUnwindSafe(|| self.make(&job)));
            let (picture, was_kept) =
                made.unwrap_or_else(|_| (Err("drawing it stopped".to_string()), false));
            let mut work = shared.work();
            work.drawing = None;
            work.done.push(Done {
                path: job.path,
                picture,
                was_kept,
            });
            drop(work);
            shared.changed.notify_all();
            context.request_repaint();
        }
    }

    fn folder(&self) -> PathBuf {
        self.root.join(KEPT_IN)
    }

    fn look_at_what_is_kept(&mut self, known: &BTreeSet<String>) {
        let entries = std::fs::read_dir(self.folder());
        for entry in entries.into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let parts = name
                .strip_suffix(".png")
                .and_then(|name| name.split_once('-'));
            let Some((path, state)) = parts else {
                continue;
            };
            if known.contains(path) {
                let states = self.kept.entry(path.to_string()).or_default();
                states.insert(state.to_string());
            } else {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }

    fn file(&self, path: &str, state: &str) -> PathBuf {
        self.folder().join(format!("{path}-{state}.png"))
    }

    fn make(&mut self, job: &Job) -> (Result<Image, String>, bool) {
        if let Some(image) = self.kept(&job.kept_as) {
            return (Ok(image), true);
        }
        let picture = match &job.subject {
            Subject::Texture(file) => self.texture(file),
            Subject::Mesh {
                mesh,
                textures,
                materials,
            } => self.mesh(mesh, textures, materials),
        };
        if let Ok(image) = &picture {
            let _ = self.keep(&job.kept_as, image);
        }
        (picture, false)
    }

    fn kept(&self, kept_as: &KeptAs) -> Option<Image> {
        let states = self.kept.get(&kept_as.path)?;
        states.contains(&kept_as.state).then_some(())?;
        let bytes = std::fs::read(self.file(&kept_as.path, &kept_as.state)).ok()?;
        let image = Image::from_png(&bytes).ok()?;
        (image.width.max(image.height) <= SIDE).then_some(image)
    }

    fn keep(&mut self, kept_as: &KeptAs, image: &Image) -> Result<(), String> {
        let failed = |error: std::io::Error| error.to_string();
        let bytes = image.to_png()?;
        let folder = self.folder();
        std::fs::create_dir_all(&folder).map_err(failed)?;
        let ignore = folder.join(IGNORE_FILE);
        if !ignore.exists() {
            std::fs::write(&ignore, IGNORE_ALL).map_err(failed)?;
        }
        let file = self.file(&kept_as.path, &kept_as.state);
        let half = file.with_extension(format!("{}.half", std::process::id()));
        std::fs::write(&half, bytes).map_err(failed)?;
        std::fs::rename(&half, &file).map_err(|error| {
            let _ = std::fs::remove_file(&half);
            failed(error)
        })?;
        let new = BTreeSet::from([kept_as.state.clone()]);
        let old = self.kept.insert(kept_as.path.clone(), new);
        for state in old.into_iter().flatten() {
            if state != kept_as.state {
                let _ = std::fs::remove_file(self.file(&kept_as.path, &state));
            }
        }
        Ok(())
    }

    fn texture(&self, file: &AssetPath) -> Result<Image, String> {
        let assets =
            Folder::open(self.root.join(ASSET_FOLDER)).map_err(|error| error.to_string())?;
        let bytes = assets.read(file).map_err(|error| error.to_string())?;
        shrunk(&Image::read(&bytes)?, SIDE)
    }

    fn mesh(
        &mut self,
        mesh: &Arc<Mesh>,
        textures: &BTreeMap<String, Arc<Image>>,
        materials: &BTreeMap<String, Material>,
    ) -> Result<Image, String> {
        let graphics = self.graphics.as_ref().ok_or("there is no graphics card")?;
        let (low, high) = mesh
            .bounds()
            .filter(|_| mesh.triangle_count() > 0)
            .ok_or("it has no triangles")?;
        let middle = [0, 1, 2].map(|axis| f64::from(low[axis] + high[axis]) / 2.0);
        let half = [0, 1, 2].map(|axis| f64::from(high[axis] - low[axis]) / 2.0);
        let radius = half.iter().map(|side| side * side).sum::<f64>().sqrt();
        if !radius.is_finite() || radius <= 0.0 {
            return Err("it has no size".to_string());
        }
        let scale = RADIUS / radius;
        let mut instance = MeshInstance::new(mesh.clone(), middle.map(|part| -part * scale));
        instance.scale = scale;
        let [forward, _, _] = FROM_A_CORNER.axes();
        let away = RADIUS / (FIELD_OF_VIEW.to_radians() / 2.0).sin();
        let eye = forward.map(|part| -part * away);
        let camera = PerspectiveCamera::new(eye, FROM_A_CORNER, FIELD_OF_VIEW)?;
        let mut scene = lit_scene(camera, FROM_A_CORNER, RADIUS);
        scene.instances = vec![instance];
        scene.materials = materials.clone();
        for (name, image) in textures {
            let image = if image.width.max(image.height) > LARGEST_TEXTURE {
                Arc::new(shrunk(image, LARGEST_TEXTURE)?)
            } else {
                image.clone()
            };
            scene.textures.insert(name.clone(), image);
        }
        let renderer = self
            .renderer
            .get_or_insert_with(|| Renderer::on_device(graphics));
        let (image, _) = renderer.render3(
            &scene,
            &camera,
            ViewMode::Lit,
            &Display::default(),
            DRAWN_SIDE,
            DRAWN_SIDE,
        )?;
        shrunk(&image, SIDE)
    }
}

fn shrunk(image: &Image, side: u32) -> Result<Image, String> {
    let longest = image.width.max(image.height);
    if longest <= side {
        return Ok(image.clone());
    }
    let new = |old: u32| {
        let new = u64::from(old) * u64::from(side) / u64::from(longest);
        (new as u32).max(1)
    };
    let (width, height) = (new(image.width), new(image.height));
    let mut pixels = Vec::with_capacity(width as usize * height as usize * 4);
    let part = |at: u32, new: u32, old: u32| {
        let edge = |at: u32| (u64::from(at) * u64::from(old) / u64::from(new)) as u32;
        edge(at)..edge(at + 1).max(edge(at) + 1)
    };
    for y in 0..height {
        for x in 0..width {
            let (mut sums, mut covered, mut count) = ([0_u64; 3], 0_u64, 0_u64);
            for from_y in part(y, height, image.height) {
                for from_x in part(x, width, image.width) {
                    let [r, g, b, a] = image.pixel(from_x, from_y).map(u64::from);
                    for (sum, part) in sums.iter_mut().zip([r, g, b]) {
                        *sum += part * a;
                    }
                    covered += a;
                    count += 1;
                }
            }
            let color = sums.map(|sum| (sum + covered / 2).checked_div(covered).unwrap_or(0) as u8);
            pixels.extend_from_slice(&color);
            pixels.push(((covered + count / 2) / count) as u8);
        }
    }
    Image::new(width, height, pixels)
}

fn layer_pictures(material: &str) -> impl Iterator<Item = String> + use<> {
    let names: Vec<String> = (0..LAYERS).map(|at| layer_name(material, at)).collect();
    names
        .into_iter()
        .flat_map(|name| [surface_picture_name(&name), bumps_picture_name(&name), name])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_smaller_picture_is_the_middle_of_what_it_covers_and_keeps_its_shape() {
        let pixels = [
            [200, 0, 0, 255],
            [0, 100, 0, 255],
            [9, 9, 9, 0],
            [9, 9, 9, 0],
        ];
        let wide = Image::new(4, 1, pixels.concat()).unwrap();
        let small = shrunk(&wide, 2).unwrap();
        assert_eq!((small.width, small.height), (2, 1));
        assert_eq!(small.pixel(0, 0), [100, 50, 0, 255]);
        assert_eq!(small.pixel(1, 0)[3], 0);
        assert_eq!(shrunk(&wide, 4).unwrap(), wide);
        let odd = Image::new(7, 5, vec![80; 7 * 5 * 4]).unwrap();
        let small = shrunk(&odd, 3).unwrap();
        assert_eq!((small.width, small.height), (3, 2));
        assert!(small.pixels.iter().all(|part| *part == 80));
    }
}
