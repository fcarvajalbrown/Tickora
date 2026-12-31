use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use super::collision::{CollisionKind, CollisionPiece};
use super::mtl::{self, Look};
use super::polygon::Cutter;
use super::words::{Lines, number, numbers};
use super::{Fetch, Imported, Motion, Reading, UNNAMED, Up, checker, cross, note, unit};
use crate::image::Image;
use crate::mesh::{
    Mesh, NormalMap, Primitive, UNPAINTED, gltf_direction_to_unreal, gltf_to_unreal,
    vertex_tangents,
};
use crate::surface::{self, Material as Surface};
use crate::texture::Content;

pub const MOST_BYTES: usize = 256 * 1024 * 1024;
const MOST_CORNERS: usize = 6_000_000;
const MOST_NAMES: usize = 4_096;
const MOST_LIBRARIES: usize = 64;
const NONE: u32 = u32::MAX;
const LARGEST_USUAL_CM: f32 = 10_000.0;
const SMALLEST_USUAL_CM: f32 = 1.0;
const BLENDER_GLOSS: f32 = 1_000.0;
const HALF_CLEAR: f32 = 0.5;
const GRAY_SAMPLES: usize = 4_096;
const UNITS_CM: [(&str, f64); 14] = [
    ("millimeters", 0.1),
    ("millimetres", 0.1),
    ("mm", 0.1),
    ("centimeters", 1.0),
    ("centimetres", 1.0),
    ("cm", 1.0),
    ("meters", 100.0),
    ("metres", 100.0),
    ("m", 100.0),
    ("inches", 2.54),
    ("inch", 2.54),
    ("feet", 30.48),
    ("foot", 30.48),
    ("ft", 30.48),
];

#[derive(Clone, Copy)]
struct Corner {
    place: u32,
    lay: u32,
    normal: u32,
}

struct Triangle {
    corners: [Corner; 3],
    smooth: u32,
}

#[derive(Default)]
struct Part {
    triangles: Vec<Triangle>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Of {
    Look(usize),
    Solid(usize),
}

struct File {
    places: Vec<[f32; 3]>,
    colors: Vec<Option<[f32; 3]>>,
    lays: Vec<[f32; 2]>,
    normals: Vec<[f32; 3]>,
    labels: Vec<String>,
    solids: Vec<(String, CollisionKind)>,
    parts: BTreeMap<Of, Part>,
    libraries: Vec<String>,
    unit_cm: Option<f64>,
    dropped: Vec<String>,
}

struct Reader {
    file: File,
    cutter: Cutter,
    label: Option<usize>,
    solid: Option<usize>,
    known_labels: HashMap<String, usize>,
    known_solids: HashMap<String, usize>,
    smooth: u32,
    corners: usize,
}

fn unit_in(comment: &str) -> Option<f64> {
    let comment = comment.to_ascii_lowercase();
    let (_, after) = comment.split_once("unit")?;
    let mut words = after.split(|letter: char| !letter.is_ascii_alphabetic());
    words.find_map(|word| {
        let mut units = UNITS_CM.iter();
        units.find(|(name, _)| *name == word).map(|(_, size)| *size)
    })
}

fn place_of(word: &str, count: usize) -> Option<Option<usize>> {
    if word.is_empty() {
        return Some(None);
    }
    let named: i64 = word.parse().ok()?;
    let at = match named {
        0 => return None,
        1.. => usize::try_from(named - 1).ok()?,
        _ => count.checked_sub(usize::try_from(named.unsigned_abs()).ok()?)?,
    };
    (at < NONE as usize).then_some(Some(at))
}

fn within(count: usize, most: usize, what: &str) -> Result<(), String> {
    if count < most {
        Ok(())
    } else {
        Err(format!(
            "is where it passes {most} {what}, the most a model may have"
        ))
    }
}

impl Reader {
    fn new() -> Reader {
        Reader {
            file: File {
                places: Vec::new(),
                colors: Vec::new(),
                lays: Vec::new(),
                normals: Vec::new(),
                labels: Vec::new(),
                solids: Vec::new(),
                parts: BTreeMap::new(),
                libraries: Vec::new(),
                unit_cm: None,
                dropped: Vec::new(),
            },
            cutter: Cutter::new(),
            label: None,
            solid: None,
            known_labels: HashMap::new(),
            known_solids: HashMap::new(),
            smooth: 0,
            corners: 0,
        }
    }

    fn read(mut self, bytes: &[u8]) -> Result<File, String> {
        if bytes.contains(&0) {
            return Err("is not a text file, so it is no OBJ model".to_string());
        }
        for (at, line) in Lines::of(bytes) {
            self.line(line.trim())
                .map_err(|reason| format!("line {at} {reason}"))?;
        }
        Ok(self.file)
    }

    fn line(&mut self, line: &str) -> Result<(), String> {
        let end = line.find(char::is_whitespace).unwrap_or(line.len());
        let (word, rest) = line.split_at(end);
        let rest = rest.trim();
        match word {
            "v" => self.place(rest),
            "vt" => {
                let found = numbers(rest);
                let Some(u) = found.first() else {
                    return Err("has a place on a picture without numbers".to_string());
                };
                let v = found.get(1).copied().unwrap_or(0.0);
                within(self.file.lays.len(), MOST_CORNERS, "places on pictures")?;
                self.file.lays.push([*u, 1.0 - v]);
                Ok(())
            }
            "vn" => match numbers(rest)[..] {
                [x, y, z, ..] => {
                    within(self.file.normals.len(), MOST_CORNERS, "directions")?;
                    self.file.normals.push([x, y, z]);
                    Ok(())
                }
                _ => Err("has a direction without three numbers".to_string()),
            },
            "f" => self.face(rest),
            "usemtl" => {
                self.label = Some(self.label(rest)?);
                Ok(())
            }
            "mtllib" => {
                let name = rest.trim_matches('"').to_string();
                if !name.is_empty() && !self.file.libraries.contains(&name) {
                    within(
                        self.file.libraries.len(),
                        MOST_LIBRARIES,
                        "files of materials",
                    )?;
                    self.file.libraries.push(name);
                }
                Ok(())
            }
            "o" | "g" => {
                self.solid = self.solid(rest)?;
                Ok(())
            }
            "s" => {
                self.smooth = rest.parse().unwrap_or(u32::from(rest == "on"));
                Ok(())
            }
            "l" | "p" => {
                self.drop_part("has points or lines, which are not drawn; only surfaces are");
                Ok(())
            }
            "curv" | "curv2" | "surf" => {
                self.drop_part(
                    "has curves described by numbers, which are not drawn; save it with them as triangles",
                );
                Ok(())
            }
            _ => {
                if self.file.unit_cm.is_none() && word.starts_with('#') {
                    self.file.unit_cm = unit_in(line);
                }
                Ok(())
            }
        }
    }

    fn drop_part(&mut self, what: &str) {
        note(&mut self.file.dropped, what);
    }

    fn label(&mut self, name: &str) -> Result<usize, String> {
        if let Some(known) = self.known_labels.get(name) {
            return Ok(*known);
        }
        let at = self.file.labels.len();
        within(at, MOST_NAMES, "materials")?;
        let shown = if name.is_empty() { UNNAMED } else { name };
        self.file.labels.push(shown.to_string());
        self.known_labels.insert(name.to_string(), at);
        Ok(at)
    }

    fn solid(&mut self, name: &str) -> Result<Option<usize>, String> {
        let Some(kind) = CollisionKind::of(name) else {
            return Ok(None);
        };
        if let Some(known) = self.known_solids.get(name) {
            return Ok(Some(*known));
        }
        let at = self.file.solids.len();
        within(at, MOST_NAMES, "collision shapes")?;
        self.file.solids.push((name.to_string(), kind));
        self.known_solids.insert(name.to_string(), at);
        Ok(Some(at))
    }

    fn place(&mut self, rest: &str) -> Result<(), String> {
        let mut found = [0.0; 8];
        let mut count = 0;
        for (at, word) in rest.split_whitespace().take(found.len()).enumerate() {
            found[at] =
                number(word).ok_or_else(|| format!("has {word:?} where a number should be"))?;
            count = at + 1;
        }
        if count < 3 {
            return Err(format!("has a corner with {count} numbers, not three"));
        }
        within(self.file.places.len(), MOST_CORNERS, "corners")?;
        self.file.places.push([found[0], found[1], found[2]]);
        let color = (count >= 6).then(|| [found[3], found[4], found[5]]);
        self.file.colors.push(color);
        Ok(())
    }

    fn corner(&mut self, word: &str) -> Result<Corner, String> {
        let bad = || format!("has {word:?} where the number of a corner should be");
        let mut parts = word.split('/');
        let mut next = |count: usize| {
            let part = parts.next().unwrap_or_default();
            place_of(part, count).ok_or_else(bad)
        };
        let place = next(self.file.places.len())?.ok_or_else(bad)?;
        let lay = next(self.file.lays.len())?;
        let normal = next(self.file.normals.len())?;
        let known = |at: Option<usize>, count: usize| {
            at.filter(|at| *at < count).map_or(NONE, |at| at as u32)
        };
        Ok(Corner {
            place: place as u32,
            lay: known(lay, self.file.lays.len()),
            normal: known(normal, self.file.normals.len()),
        })
    }

    fn face(&mut self, rest: &str) -> Result<(), String> {
        let mut corners = Vec::new();
        for word in rest.split_whitespace() {
            let corner = self.corner(word)?;
            corners.push(corner);
        }
        if corners.len() < 3 {
            self.drop_part("has surfaces with fewer than three corners, which are not drawn");
            return Ok(());
        }
        self.corners += corners.len();
        within(self.corners, MOST_CORNERS, "corners of surfaces")?;
        let places = &self.file.places;
        let points: Option<Vec<[f32; 3]>> = corners
            .iter()
            .map(|corner| places.get(corner.place as usize).copied())
            .collect();
        let Some(points) = points else {
            let farthest = corners.iter().map(|corner| corner.place).max();
            let farthest = farthest.map_or(0, |at| at as usize + 1);
            return Err(format!(
                "names corner {farthest}, and there are {} above it",
                places.len()
            ));
        };
        let of = match (self.solid, self.label) {
            (Some(solid), _) => Of::Solid(solid),
            (None, Some(label)) => Of::Look(label),
            (None, None) => Of::Look(self.label("")?),
        };
        let part = self.file.parts.entry(of).or_default();
        for triangle in self.cutter.cut(&points) {
            let corners = triangle.map(|at| corners[at]);
            let [a, b, c] = corners.map(|corner| corner.place);
            if a != b && b != c && c != a {
                part.triangles.push(Triangle {
                    corners,
                    smooth: self.smooth,
                });
            }
        }
        Ok(())
    }
}

struct Builder<'a> {
    file: &'a File,
    motion: Motion,
    smooth: HashMap<(u32, u32), [f32; 3]>,
}

fn is_nothing(direction: [f32; 3]) -> bool {
    direction.iter().all(|part| *part == 0.0)
}

impl Builder<'_> {
    fn new(file: &File, motion: Motion) -> Builder<'_> {
        let mut builder = Builder {
            file,
            motion,
            smooth: HashMap::new(),
        };
        for part in file.parts.values() {
            for triangle in &part.triangles {
                if triangle.smooth == 0 || triangle.corners.iter().all(|it| it.normal != NONE) {
                    continue;
                }
                let across = builder.across(triangle);
                for corner in triangle.corners {
                    let key = (corner.place, triangle.smooth);
                    let sum = builder.smooth.entry(key).or_default();
                    *sum = [0, 1, 2].map(|i| sum[i] + across[i]);
                }
            }
        }
        builder
    }

    fn point(&self, place: u32) -> [f32; 3] {
        self.motion.point(self.file.places[place as usize])
    }

    fn across(&self, triangle: &Triangle) -> [f32; 3] {
        let [a, b, c] = triangle.corners.map(|corner| self.point(corner.place));
        let edge = |to: [f32; 3]| [0, 1, 2].map(|i| to[i] - a[i]);
        cross(edge(b), edge(c))
    }

    fn normal(&self, triangle: &Triangle, corner: Corner) -> [f32; 3] {
        let given = self.file.normals.get(corner.normal as usize);
        let given = given.map(|normal| self.motion.normal(*normal));
        if let Some(given) = given.filter(|given| !is_nothing(*given)) {
            return given;
        }
        let smooth = self.smooth.get(&(corner.place, triangle.smooth));
        let smooth = smooth.map(|sum| unit(*sum));
        if let Some(smooth) = smooth.filter(|smooth| !is_nothing(*smooth)) {
            return smooth;
        }
        let flat = unit(self.across(triangle));
        if is_nothing(flat) {
            [0.0, 1.0, 0.0]
        } else {
            flat
        }
    }

    fn color(&self, place: u32) -> [u8; 4] {
        let Some(color) = self.file.colors[place as usize] else {
            return UNPAINTED;
        };
        let [red, green, blue] = color.map(|part| (part.clamp(0.0, 1.0) * 255.0).round() as u8);
        [red, green, blue, 255]
    }

    fn primitive(&self, material: String, part: &Part) -> Primitive {
        let mut known: HashMap<(u32, u32, [u32; 3]), u32> = HashMap::new();
        let mut made = Primitive {
            material,
            base_color: [1.0; 4],
            positions: Vec::new(),
            normals: Vec::new(),
            uvs: Vec::new(),
            colors: Vec::new(),
            indices: Vec::with_capacity(part.triangles.len() * 3),
            normal_map: None,
        };
        let mut corners = part.triangles.iter().flat_map(|it| it.corners);
        let is_painted = corners.any(|it| self.file.colors[it.place as usize].is_some());
        for triangle in &part.triangles {
            let [a, b, c] = triangle.corners;
            for corner in [a, c, b] {
                let normal = self.normal(triangle, corner);
                let key = (corner.place, corner.lay, normal.map(f32::to_bits));
                let index = *known.entry(key).or_insert_with(|| {
                    let lay = self.file.lays.get(corner.lay as usize);
                    made.positions
                        .push(gltf_to_unreal(self.point(corner.place)));
                    made.normals.push(gltf_direction_to_unreal(normal));
                    made.uvs.push(lay.copied().unwrap_or_default());
                    if is_painted {
                        made.colors.push(self.color(corner.place));
                    }
                    made.positions.len() as u32 - 1
                });
                made.indices.push(index);
            }
        }
        made
    }

    fn solid(&self, name: &str, kind: CollisionKind, part: &Part) -> Option<CollisionPiece> {
        let corners = part.triangles.iter().flat_map(|it| it.corners);
        let mut places: Vec<u32> = corners.map(|corner| corner.place).collect();
        places.sort_unstable();
        places.dedup();
        let places = places.into_iter();
        let points: Vec<[f32; 3]> = places.map(|at| self.file.places[at as usize]).collect();
        CollisionPiece::new(name, kind, &points, &self.motion)
    }
}

#[derive(Default)]
struct Dress {
    pictures: BTreeMap<String, Arc<Image>>,
    materials: BTreeMap<String, Surface>,
    faults: Vec<String>,
    dropped: Vec<String>,
    read: HashMap<(String, u8), Result<Arc<Image>, String>>,
}

fn is_gray(image: &Image) -> bool {
    let pixels = image.pixels.chunks_exact(4);
    let step = (pixels.len() / GRAY_SAMPLES).max(1);
    let mut sampled = pixels.step_by(step);
    sampled.all(|pixel| pixel[0].abs_diff(pixel[1]) < 4 && pixel[1].abs_diff(pixel[2]) < 4)
}

impl Dress {
    fn picture(
        &mut self,
        file: &str,
        content: Content,
        fetch: Fetch,
    ) -> Result<Arc<Image>, String> {
        let key = (file.to_string(), content as u8);
        if let Some(known) = self.read.get(&key) {
            return known.clone();
        }
        let link = file.replace('\\', "/");
        let link = link.strip_prefix("./").unwrap_or(&link);
        let read = fetch(link).and_then(|bytes| {
            let image = Image::read(&bytes)?;
            let before = [image.width, image.height];
            let fitted = image.fitted(content);
            if [fitted.width, fitted.height] != before {
                note(
                    &mut self.dropped,
                    format!(
                        "has a picture of {}x{} pixels, which is made smaller, {}x{}",
                        before[0], before[1], fitted.width, fitted.height
                    ),
                );
            }
            Ok(Arc::new(fitted))
        });
        self.read.insert(key, read.clone());
        read
    }

    fn put_on(&mut self, primitive: &mut Primitive, look: &Look, fetch: Fetch) {
        let label = primitive.material.clone();
        if let Some(file) = &look.color_picture {
            let picture = self.picture(file, Content::Colour, fetch);
            let picture = picture.unwrap_or_else(|reason| {
                note(
                    &mut self.faults,
                    format!("material {label:?}: its colour picture {reason}"),
                );
                Arc::new(checker())
            });
            self.pictures.insert(label.clone(), picture);
        } else if let Some([red, green, blue]) = look.color {
            primitive.base_color = [red, green, blue, 1.0].map(|part| part.clamp(0.0, 1.0));
        }
        if let Some(file) = &look.bumps_picture {
            match self.picture(file, Content::Normal, fetch) {
                Ok(image) if is_gray(&image) => note(
                    &mut self.dropped,
                    format!("material {label:?} is drawn without its picture of height"),
                ),
                Ok(image) => {
                    primitive.normal_map = Some(NormalMap {
                        image,
                        scale: look.bumps_strength.unwrap_or(1.0),
                        tangents: vertex_tangents(
                            &primitive.positions,
                            &primitive.normals,
                            &primitive.uvs,
                            &primitive.indices,
                        ),
                    });
                }
                Err(reason) => note(
                    &mut self.faults,
                    format!("material {label:?}: its normal map {reason}"),
                ),
            }
        }
        self.surface(&label, look, fetch);
    }

    fn surface(&mut self, label: &str, look: &Look, fetch: Fetch) {
        let gloss = look
            .gloss
            .map(|gloss| 1.0 - (gloss.max(0.0) / BLENDER_GLOSS).sqrt().min(1.0));
        let rough = look.rough.or(gloss);
        let mut says = rough.is_some() || look.metal.is_some();
        let mut found = match says {
            true => Surface::surface(
                look.metal.unwrap_or(0.0).clamp(0.0, 1.0),
                rough.unwrap_or(1.0).clamp(0.0, 1.0),
            ),
            false => Surface::MATTE,
        };
        let mut glow = look.glow.unwrap_or([0.0; 3]).map(|part| part.max(0.0));
        if let Some(file) = &look.glow_picture {
            if glow == [0.0; 3] {
                glow = [1.0; 3];
            }
            match self.picture(file, Content::Colour, fetch) {
                Ok(image) => {
                    let name = surface::glow_picture_name(label);
                    self.pictures.insert(name, image);
                }
                Err(reason) => {
                    glow = [0.0; 3];
                    note(
                        &mut self.faults,
                        format!("material {label:?}: its picture of glow {reason}"),
                    );
                }
            }
        }
        if glow != [0.0; 3] {
            says = true;
            found.glow = glow;
        }
        let mut unused = look.unused.clone();
        if look.holes_picture.is_some() {
            if look.holes_picture == look.color_picture {
                says = true;
                found = found.cut_out(HALF_CLEAR);
            } else {
                unused.push("its own picture of holes");
            }
        } else if look.clear.is_some_and(|clear| clear < 1.0) {
            unused.push("its glass (it is drawn solid)");
        }
        if !unused.is_empty() {
            note(
                &mut self.dropped,
                format!("material {label:?} is drawn without {}", unused.join(", ")),
            );
        }
        if says {
            self.materials.insert(label.to_string(), found);
        }
    }

    fn looks(&mut self, libraries: &[String], fetch: Fetch) -> BTreeMap<String, Look> {
        let mut looks = BTreeMap::new();
        for library in libraries {
            let link = library.replace('\\', "/");
            let link = link.strip_prefix("./").unwrap_or(&link).to_string();
            let whole = fetch(&link).map(|bytes| vec![bytes]);
            let read = whole.or_else(|reason| {
                let parts: Vec<&str> = link.split_whitespace().collect();
                if parts.len() < 2 {
                    return Err(reason);
                }
                parts.into_iter().map(fetch).collect()
            });
            match read {
                Ok(files) => {
                    for (name, look) in files.iter().flat_map(|bytes| mtl::read(bytes)) {
                        looks.entry(name).or_insert(look);
                    }
                }
                Err(reason) => note(
                    &mut self.faults,
                    format!("is drawn without its materials: {reason}"),
                ),
            }
        }
        looks
    }
}

fn about_its_size(mesh: &Mesh) -> Option<String> {
    let (low, high) = mesh.bounds()?;
    let largest = (0..3).map(|i| high[i] - low[i]).fold(0.0, f32::max);
    if (SMALLEST_USUAL_CM..=LARGEST_USUAL_CM).contains(&largest) || largest == 0.0 {
        return None;
    }
    let metres = largest / 100.0;
    Some(format!(
        "is {metres:.2} m across, read as if one step in it were a metre; choose its unit in the Content Browser if that is wrong"
    ))
}

pub(super) fn import(
    name: &str,
    bytes: &[u8],
    fetch: Fetch,
    reading: Reading,
) -> Result<Imported, String> {
    if bytes.len() > MOST_BYTES {
        return Err(format!(
            "has {} MB; an OBJ model may have {}",
            bytes.len() / 1024 / 1024,
            MOST_BYTES / 1024 / 1024
        ));
    }
    let file = Reader::new().read(bytes)?;
    let is_a_guess = reading.unit_cm.is_none() && file.unit_cm.is_none();
    let reading = Reading {
        up: Some(reading.up.unwrap_or(Up::Y)),
        unit_cm: reading.unit_cm.or(file.unit_cm),
    };
    let builder = Builder::new(&file, Motion::new(reading.matrix()));
    let mut dress = Dress {
        dropped: file.dropped.clone(),
        ..Dress::default()
    };
    let looks = dress.looks(&file.libraries, fetch);
    let mut primitives = Vec::new();
    let mut collision = Vec::new();
    for (of, part) in &file.parts {
        match *of {
            Of::Look(at) => {
                let label = &file.labels[at];
                let mut primitive = builder.primitive(label.clone(), part);
                if primitive.indices.is_empty() {
                    continue;
                }
                if let Some(look) = looks.get(label) {
                    dress.put_on(&mut primitive, look, fetch);
                }
                primitives.push(primitive);
            }
            Of::Solid(at) => {
                let (name, kind) = &file.solids[at];
                let piece = builder.solid(name, *kind, part);
                collision.push(
                    piece.ok_or_else(|| format!("the collision shape {name:?} has no corners"))?,
                );
            }
        }
    }
    if primitives.is_empty() && collision.is_empty() {
        return Err("has no surfaces, so there is nothing to draw".to_string());
    }
    primitives.sort_by(|a, b| a.material.cmp(&b.material));
    collision.sort_by(|a, b| a.name.cmp(&b.name));
    let points = primitives.iter().flat_map(|it| &it.positions);
    let is_finite = points.flatten().all(|value| value.is_finite());
    if !is_finite || !collision.iter().all(CollisionPiece::is_finite) {
        return Err("holds a coordinate that is too large".to_string());
    }
    let mesh = Mesh {
        name: name.to_string(),
        primitives,
    };
    if let Some(told) = about_its_size(&mesh).filter(|_| is_a_guess) {
        note(&mut dress.dropped, told);
    }
    Ok(Imported {
        mesh,
        pictures: dress.pictures,
        materials: dress.materials,
        faults: dress.faults,
        dropped: dress.dropped,
        collision,
        both_sides: false,
        moving: None,
    })
}
