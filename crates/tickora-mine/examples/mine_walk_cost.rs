use std::collections::{BTreeMap, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use tickora_core::fx::Fx;
use tickora_mine::component::Generator;
use tickora_mine::dream::place::ROCK_CELL;
use tickora_mine::lantern::Light;
use tickora_mine::{Dream, Eye, Mine, Start, TILE_CM, Tile, creature, look};
use tickora_play::grid::Grid;
use tickora_render::lamp_box::DEFAULT_FADE_CM;
use tickora_render::{
    AdapterChoice, Display, Effect, FrameCost, Image, LampBox, OffscreenSurface, Renderer,
    Sampling, Scene3, ViewMode,
};

const USAGE: &str = "mine_walk_cost walk | looks | look ROW COLUMN YAW | parts ROW COLUMN YAW  [--frames N] \
[--size WIDTH HEIGHT] [--resolution-scale PERCENT] [--without A,B] [--tile ROW COLUMN] [--rows FILE] [--picture FILE] [--lantern out|beam|glow] \
[--ground mine|yard|dream] [--hunter] [--lamp-boxes] [--dead-generator]\n\
Draws the mine under ground without a window, with the generator running and the lantern lit, \
loaded as the game loads it, with every setting the game starts with.\n\
--ground walks above ground or in the dream instead. --hunter puts the one that hunts there 250 cm \
ahead, on the open tile nearest to the look, in a new pose in every picture.\n\
walk: walks through every tile and back at walking speed, thirty pictures for each second of the \
game, looking left and right on the way. This is what a player feels.\n\
looks: stands on every tile and looks four ways, N pictures each (12), and counts the last half: \
the first ones after a jump send meshes and find the card asleep, and no player jumps.\n\
look: one place, N pictures (100), and says what the 1st, 2nd, 3rd, 10th and last cost.\n\
parts: one place with everything, then without each thing that --without knows, N pictures (60) \
each, the last half counted.\n\
--without leaves things out: stains, bulb-shadows, lantern-shadow, fills, bulbs, contact-shadows, \
fog, bounced-light, real-surfaces, bloom, smooth-edges, slanted-filter, lamp-shades, places, pools, mirrors, relief, grade.\n\
--lamp-boxes keeps every light but the lantern in a box just wider than its reach, to time what boxes cost.\n\
--tile keeps looks to one tile and says what each of its four looks costs.\n\
--rows writes every picture's numbers as it is drawn. --picture saves the last one.\n\
The clock of the card is asked of nvidia-smi ten times a second. The sum for a GTX 1080 is card x \
1.43 and processor x 1.25. TICKORA_MINE_KIT names the folder of the kit.";
const CARD_OF_A_GTX_1080: f64 = 1.43;
const PROCESSOR_OF_ITS_COMPUTER: f64 = 1.25;
const WANTED_MS: f64 = 1000.0 / 30.0;
const YAWS: [f64; 4] = [0.0, 90.0, 180.0, 270.0];
const PITCH: f64 = -4.0;
const SLOWEST_LISTED: usize = 8;
const HUNTER_AWAY_CM: f64 = 250.0;
const HUNTER_CYCLE_PICTURES: f64 = 24.0;
const PLACES_LISTED: usize = 12;
const FEWEST_PICTURES_OF_A_PLACE: usize = 10;
const TICKS_A_PICTURE: u64 = 2;
const WALK_CM_A_PICTURE: f64 = 8.0;
const TURN_DEGREES_A_PICTURE: f64 = 6.0;
const LOOK_ASIDE_DEGREES: f64 = 55.0;
const LOOK_ASIDE_SECONDS: f64 = 5.0;
const PICTURES_A_SECOND: f64 = 30.0;
const PARTS: [&str; 18] = [
    "stains",
    "bulb-shadows",
    "lantern-shadow",
    "fills",
    "bulbs",
    "contact-shadows",
    "fog",
    "bounced-light",
    "real-surfaces",
    "bloom",
    "smooth-edges",
    "slanted-filter",
    "lamp-shades",
    "places",
    "pools",
    "mirrors",
    "relief",
    "grade",
];
const TOLD: [usize; 5] = [1, 2, 3, 10, 30];

#[derive(Clone, Copy)]
struct Taken {
    at: (f64, f64),
    yaw: f64,
    number: usize,
    frame: f64,
    staged: f64,
    clock: f64,
    cost: FrameCost,
}

impl Taken {
    fn passes(&self) -> [f64; Effect::ALL.len()] {
        Effect::ALL.map(|one| {
            self.cost
                .effects
                .map_or(f64::NAN, |effects| effects.milliseconds(one))
        })
    }

    fn card(&self) -> f64 {
        self.passes().iter().sum()
    }

    fn processor(&self) -> f64 {
        self.staged
            + self.cost.geometry_ms
            + self.cost.shadows_ms
            + self.cost.textures_ms
            + self.cost.pipelines_ms
            + self.cost.record_ms
            + self.cost.submit_ms
    }

    fn on_a_gtx_1080(&self) -> f64 {
        self.card() * CARD_OF_A_GTX_1080 + self.processor() * PROCESSOR_OF_ITS_COMPUTER
    }

    fn line(&self) -> String {
        let passes: Vec<String> = self.passes().iter().map(|ms| format!("{ms:.3}")).collect();
        let lamps = self.cost.shadow_triangles_of.map(|one| one.to_string());
        format!(
            "{:.2},{:.2},{:.0},{},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{},{},{},{},{},{:.0},{},{}",
            self.at.0,
            self.at.1,
            self.yaw,
            self.number,
            self.frame,
            self.card(),
            self.processor(),
            self.staged,
            self.cost.geometry_ms,
            self.cost.shadows_ms,
            self.cost.textures_ms,
            self.cost.pipelines_ms,
            self.cost.record_ms,
            self.cost.submit_ms,
            self.cost.triangles,
            self.cost.shadow_triangles,
            self.cost.uploaded_kb,
            self.cost.chunks_baked,
            self.cost.textures_uploaded,
            self.clock,
            passes.join(","),
            lamps.join("/")
        )
    }
}

const COLUMNS: &str = "row,column,yaw,number,frame,card,processor,staged,geometry,shadow_lists,\
textures,pipelines,record,submit,triangles,shadow_triangles,uploaded_kb,meshes_packed,\
pictures_sent,clock,shadows,contact_shadows,surfaces,mirrors,fog,bloom,grade,smooth_edges,stretch,text,lamps";

struct Clock {
    asked: Option<Child>,
    megahertz: Arc<Mutex<f64>>,
}

impl Clock {
    fn start() -> Clock {
        let megahertz = Arc::new(Mutex::new(f64::NAN));
        let mut asked = Command::new("nvidia-smi")
            .args([
                "--query-gpu=clocks.gr",
                "--format=csv,noheader,nounits",
                "-lms",
                "100",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok();
        if let Some(lines) = asked.as_mut().and_then(|child| child.stdout.take()) {
            let heard = megahertz.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(lines).lines().map_while(Result::ok) {
                    if let Ok(now) = line.trim().parse() {
                        *heard.lock().unwrap_or_else(PoisonError::into_inner) = now;
                    }
                }
            });
        }
        Clock { asked, megahertz }
    }

    fn now(&self) -> f64 {
        *self
            .megahertz
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Clock {
    fn drop(&mut self) {
        if let Some(child) = &mut self.asked {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

enum Asked {
    Walk,
    Looks,
    Look((f64, f64), f64),
    Parts((f64, f64), f64),
}

#[derive(Clone, Copy, PartialEq)]
enum Ground {
    Mine,
    Yard,
    Dream,
}

struct Options {
    asked: Asked,
    lantern: Option<Light>,
    ground: Ground,
    hunter: bool,
    generator_runs: bool,
    frames: Option<usize>,
    size: (u32, u32),
    display: Display,
    without: HashSet<String>,
    tile: Option<Tile>,
    rows: Option<String>,
    picture: Option<String>,
    lamp_boxes: bool,
}

fn options() -> Result<Options, String> {
    let mut args = std::env::args().skip(1);
    let wrong = || USAGE.to_string();
    let number = |text: Option<String>| -> Result<f64, String> {
        text.and_then(|text| text.parse().ok()).ok_or_else(wrong)
    };
    let asked = match args.next().as_deref() {
        Some("walk") => Asked::Walk,
        Some("looks") => Asked::Looks,
        Some("look") => Asked::Look(
            (number(args.next())?, number(args.next())?),
            number(args.next())?,
        ),
        Some("parts") => Asked::Parts(
            (number(args.next())?, number(args.next())?),
            number(args.next())?,
        ),
        _ => return Err(wrong()),
    };
    let mut options = Options {
        asked,
        lantern: Some(Light::Beam),
        ground: Ground::Mine,
        hunter: false,
        generator_runs: true,
        frames: None,
        size: (1920, 1080),
        display: Display::default(),
        without: HashSet::new(),
        tile: None,
        rows: None,
        picture: None,
        lamp_boxes: false,
    };
    while let Some(name) = args.next() {
        match name.as_str() {
            "--frames" => options.frames = Some(number(args.next())?.max(1.0) as usize),
            "--size" => {
                options.size = (number(args.next())? as u32, number(args.next())? as u32);
            }
            "--resolution-scale" => {
                options.display.resolution_scale = number(args.next())? as u32;
            }
            "--without" => {
                let named = args.next().ok_or_else(wrong)?;
                options.without = named.split(',').map(str::to_string).collect();
            }
            "--tile" => {
                let (row, column) = (number(args.next())?, number(args.next())?);
                options.tile = Some(Tile::new(row as i32, column as i32));
            }
            "--lantern" => {
                options.lantern = match args.next().as_deref() {
                    Some("out") => None,
                    Some("beam") => Some(Light::Beam),
                    Some("glow") => Some(Light::Glow),
                    _ => return Err(wrong()),
                };
            }
            "--ground" => {
                options.ground = match args.next().as_deref() {
                    Some("mine") => Ground::Mine,
                    Some("yard") => Ground::Yard,
                    Some("dream") => Ground::Dream,
                    _ => return Err(wrong()),
                };
            }
            "--hunter" => options.hunter = true,
            "--lamp-boxes" => options.lamp_boxes = true,
            "--dead-generator" => options.generator_runs = false,
            "--rows" => options.rows = Some(args.next().ok_or_else(wrong)?),
            "--picture" => options.picture = Some(args.next().ok_or_else(wrong)?),
            _ => return Err(wrong()),
        }
    }
    Ok(options)
}

fn put_in_boxes(scene: &mut Scene3) {
    let round =
        |at: [f64; 3], reach: f64| Some(LampBox::new(at, [2.0 * (reach + DEFAULT_FADE_CM); 3]));
    for spot in scene.spots.iter_mut().skip(1) {
        spot.kept_in = round(spot.location, spot.attenuation_radius);
    }
    for light in &mut scene.lights {
        light.kept_in = round(light.location, light.attenuation_radius);
    }
}

fn leave_out(scene: &mut Scene3, name: &str) -> Result<(), String> {
    match name {
        "stains" => scene.instances.iter_mut().for_each(|one| one.marks = None),
        "bulb-shadows" => {
            let bulbs = scene.spots.iter_mut().skip(1);
            bulbs.for_each(|spot| spot.cast_shadows = false);
        }
        "lantern-shadow" => {
            let lantern = scene.spots.iter_mut().take(1);
            lantern.for_each(|spot| spot.cast_shadows = false);
        }
        "fills" => scene
            .lights
            .retain(|light| light.attenuation_radius != look::FILL_RADIUS_CM),
        "bulbs" => scene.spots.truncate(1),
        "contact-shadows" => scene.ssao = Default::default(),
        "fog" => {
            scene.fog = Default::default();
            scene.fog_areas.clear();
            scene.spots.iter_mut().for_each(|spot| spot.haze = 0.0);
        }
        "bounced-light" => scene.indirect = Default::default(),
        "real-surfaces" => {}
        "bloom" => scene.post.bloom = Default::default(),
        "smooth-edges" => scene.post.smooth_edges = false,
        "slanted-filter" => scene.sampling = Sampling::Trilinear { anisotropy: 1 },
        "lamp-shades" => scene.spots.iter_mut().for_each(|spot| spot.shade = 0.0),
        "places" => look::mine_wide_again(scene),
        "pools" => scene
            .materials
            .values_mut()
            .for_each(|material| material.pools = 0.0),
        "mirrors" => scene.post.mirrors = tickora_render::Mirrors::OFF,
        "grade" => scene.effects.grade = None,
        "relief" => scene
            .textures
            .retain(|name, _| !name.ends_with(tickora_render::surface::HEIGHT_MARK)),
        _ => return Err(format!("nothing is called {name}\n{USAGE}")),
    }
    Ok(())
}

fn rank(values: &mut [f64], percent: usize) -> f64 {
    values.sort_by(f64::total_cmp);
    match values.len() {
        0 => f64::NAN,
        count => values[(count * percent).div_ceil(100).max(1) - 1],
    }
}

fn row(name: &str, taken: &[Taken], of: impl Fn(&Taken) -> f64) -> (f64, f64) {
    let mut values: Vec<f64> = taken.iter().map(of).collect();
    let (middle, slow) = (rank(&mut values, 50), rank(&mut values, 99));
    let slowest = values.last().copied().unwrap_or(f64::NAN);
    println!("{name:<22} middle {middle:9.3}  slowest 1% {slow:9.3}  slowest {slowest:9.3}");
    (middle, slow)
}

fn memory_of_this_program() -> Option<String> {
    let only = format!("PID eq {}", std::process::id());
    let asked = Command::new("tasklist")
        .args(["/FI", &only, "/FO", "CSV", "/NH"])
        .output()
        .ok()?;
    let line = String::from_utf8_lossy(&asked.stdout).trim().to_string();
    let last = line.rsplit("\",\"").next()?;
    Some(last.trim_matches('"').to_string())
}

fn say_memory(when: &str) {
    if let Some(memory) = memory_of_this_program() {
        println!("memory of this program {when}: {memory}");
    }
}

fn pictures_of(scene: &Scene3) -> String {
    let named = scene.textures.values();
    let bumps = (scene.instances.iter())
        .flat_map(|instance| &instance.mesh.primitives)
        .filter_map(|primitive| primitive.normal_map.as_ref())
        .map(|map| &map.image);
    let mut copies: Vec<&Arc<Image>> = Vec::new();
    for image in named.chain(bumps) {
        if !copies.iter().any(|known| Arc::ptr_eq(known, image)) {
            copies.push(image);
        }
    }
    let megabytes = |images: &[&Arc<Image>]| -> usize {
        images.iter().map(|image| image.pixels.len()).sum::<usize>() >> 20
    };
    let mut hashes = HashSet::new();
    let different: Vec<&Arc<Image>> = (copies.iter().copied())
        .filter(|image| hashes.insert(image.pixel_hash()))
        .collect();
    format!(
        "pictures held by the program: {} of {} MB, {} different of {} MB",
        copies.len(),
        megabytes(&copies),
        different.len(),
        megabytes(&different)
    )
}

fn there_and_back(open: &HashSet<Tile>, from: Tile) -> Vec<Tile> {
    let mut known = HashSet::from([from]);
    let mut way = vec![from];
    let mut path = vec![from];
    while let Some(&here) = path.last() {
        let next = here
            .neighbours()
            .into_iter()
            .find(|tile| open.contains(tile) && !known.contains(tile));
        match next {
            Some(tile) => {
                known.insert(tile);
                path.push(tile);
                way.push(tile);
            }
            None => {
                path.pop();
                way.extend(path.last());
            }
        }
    }
    way
}

fn turned_towards(yaw: f64, wanted: f64) -> f64 {
    let left = (wanted - yaw + 540.0).rem_euclid(360.0) - 180.0;
    yaw + left.clamp(-TURN_DEGREES_A_PICTURE, TURN_DEGREES_A_PICTURE)
}

fn walked(tiles: &[Tile]) -> Vec<((f64, f64), f64)> {
    let open: HashSet<Tile> = tiles.iter().copied().collect();
    let mut standing = Vec::new();
    let mut known: HashSet<Tile> = HashSet::new();
    for &start in tiles {
        if known.contains(&start) {
            continue;
        }
        let way = there_and_back(&open, start);
        known.extend(&way);
        let mut ahead = 0.0;
        for step in way.windows(2) {
            let (from, to) = (step[0], step[1]);
            let towards = (
                f64::from(to.row - from.row),
                f64::from(to.column - from.column),
            );
            let along = towards.1.atan2(-towards.0).to_degrees();
            let pictures = (f64::from(TILE_CM) / WALK_CM_A_PICTURE).round() as usize;
            for picture in 0..pictures {
                let part = picture as f64 / pictures as f64;
                ahead = turned_towards(ahead, along);
                let seconds = standing.len() as f64 / PICTURES_A_SECOND;
                let aside = (seconds / LOOK_ASIDE_SECONDS * std::f64::consts::TAU).sin();
                let at = (
                    f64::from(from.row) + towards.0 * part,
                    f64::from(from.column) + towards.1 * part,
                );
                standing.push((at, (ahead + aside * LOOK_ASIDE_DEGREES).rem_euclid(360.0)));
            }
        }
    }
    standing
}

fn grid_of(mine: &Mine) -> &Grid {
    match mine.dream() {
        Some(dream) => dream.grid(),
        None => mine.grid(),
    }
}

fn can_stand(grid: &Grid, tile: Tile) -> bool {
    grid.cell(tile) != ROCK_CELL && !grid.has_mark(tile, "void")
}

fn yaw_towards(from: Tile, to: Tile) -> f64 {
    let (up, right) = (from.row - to.row, to.column - from.column);
    f64::from(right).atan2(f64::from(up)).to_degrees()
}

fn eye_at(grid: &Grid, at: (f64, f64), yaw: f64) -> Eye {
    let tile = grid.centre(Tile::new(0, 0));
    let x = tile.x.to_f64() - at.0 * f64::from(TILE_CM);
    let y = tile.y.to_f64() + at.1 * f64::from(TILE_CM);
    let floor = grid.floor_height(Fx::from_int(x as i32), Fx::from_int(y as i32));
    Eye {
        location: [x, y, floor.to_f64() + look::EYE_HEIGHT_CM],
        yaw,
        pitch: PITCH,
    }
}

fn mine_of(options: &Options) -> Mine {
    let shut = options.lantern != Some(Light::Glow);
    if options.ground != Ground::Dream {
        return Mine::starting(1, Start::Underground).with_the_shutter(shut);
    }
    Mine::starting(1, Start::Dream)
        .dreaming(Dream::already_in_the_stable)
        .dreaming(|dream| dream.with_the_shutter(shut))
        .dreaming(|dream| match options.lantern {
            Some(_) => dream,
            None => dream.with_the_lamp_out(),
        })
}

struct Measure<'a> {
    display: Display,
    renderer: &'a Renderer,
    target: OffscreenSurface,
    mine: &'a Mine,
    lamp_on: bool,
    generator: Generator,
    hunter: bool,
    lamp_boxes: bool,
    without: HashSet<String>,
    clock: Clock,
    rows: Option<std::fs::File>,
    tick: u64,
}

impl Measure<'_> {
    fn staged(&self, at: (f64, f64), yaw: f64) -> Result<Scene3, String> {
        let eye = eye_at(grid_of(self.mine), at, yaw);
        let mut scene = match self.mine.dream() {
            Some(_) => look::scene3(self.mine, self.tick, eye),
            None => look::staged(self.mine, self.tick, eye, self.generator, self.lamp_on),
        };
        if self.hunter {
            self.bring_the_hunter(&mut scene, at, yaw)?;
        }
        if !self.without.contains("real-surfaces") {
            look::real_surfaces(&mut scene.materials);
        }
        scene.post.smooth_edges = true;
        for name in &self.without {
            leave_out(&mut scene, name)?;
        }
        if self.lamp_boxes {
            put_in_boxes(&mut scene);
        }
        Ok(scene)
    }

    fn bring_the_hunter(&self, scene: &mut Scene3, at: (f64, f64), yaw: f64) -> Result<(), String> {
        let grid = grid_of(self.mine);
        let here = Tile::new(at.0.round() as i32, at.1.round() as i32);
        let off_the_look = |tile: &Tile| (yaw_towards(here, *tile) - yaw).to_radians().cos();
        let ahead = (here.neighbours().into_iter())
            .filter(|tile| can_stand(grid, *tile))
            .max_by(|one, other| off_the_look(one).total_cmp(&off_the_look(other)))
            .ok_or("nothing can stand beside that tile")?;
        let towards = yaw_towards(here, ahead);
        let (aside, along) = towards.to_radians().sin_cos();
        let [x, y, z] = scene.camera.location;
        let [x, y] = [x + along * HUNTER_AWAY_CM, y + aside * HUNTER_AWAY_CM];
        let gait = self.tick as f64 / TICKS_A_PICTURE as f64 / HUNTER_CYCLE_PICTURES;
        if self.mine.dream().is_some() {
            creature::mare::vanish(scene);
            let stands = [x, y, z - look::EYE_HEIGHT_CM];
            let body = creature::mare::Body::walking_by(stands, towards + 180.0, gait, self.tick);
            creature::mare::appear(scene, &body.posed_as("hunt", gait));
        } else {
            creature::vanish(scene);
            let mut body = creature::Body::of(self.mine, self.tick, scene.camera.location);
            (body.at, body.heading, body.hunt) = ([x, y], towards + 180.0, 1.0);
            body.stride(gait * creature::CYCLE_CM);
            creature::appear(scene, &body);
        }
        Ok(())
    }

    fn drawn(&mut self, at: (f64, f64), yaw: f64, number: usize) -> Result<Taken, String> {
        self.tick += TICKS_A_PICTURE;
        let start = Instant::now();
        let scene = self.staged(at, yaw)?;
        let staged = start.elapsed().as_secs_f64() * 1000.0;
        self.renderer.draw3(
            &mut self.target,
            &scene,
            &scene.camera,
            ViewMode::Lit,
            &self.display,
            &[],
        )?;
        let taken = Taken {
            at,
            yaw,
            number,
            frame: start.elapsed().as_secs_f64() * 1000.0,
            staged,
            clock: self.clock.now(),
            cost: self.target.cost(),
        };
        if let Some(rows) = &mut self.rows {
            writeln!(rows, "{}", taken.line()).map_err(|e| format!("cannot write a row: {e}"))?;
        }
        Ok(taken)
    }
}

fn told(taken: &[Taken]) {
    row("frame ms", taken, |one| one.frame);
    row("card ms", taken, Taken::card);
    row("processor ms", taken, Taken::processor);
    row("  staging ms", taken, |one| one.staged);
    row("  lists of meshes ms", taken, |one| one.cost.geometry_ms);
    row("  recording ms", taken, |one| {
        one.cost.record_ms + one.cost.submit_ms
    });
    for (at, effect) in Effect::ALL.into_iter().enumerate() {
        let name = format!("  {}", effect.name());
        row(&name, taken, |one| one.passes()[at]);
    }
    row("draws", taken, |one| f64::from(one.cost.draws));
    row("triangles", taken, |one| f64::from(one.cost.triangles));
    row("triangles in shadows", taken, |one| {
        f64::from(one.cost.shadow_triangles)
    });
    row("sent to the card KB", taken, |one| {
        f64::from(one.cost.uploaded_kb)
    });
    row("clock of the card MHz", taken, |one| one.clock);
    let (_, slow) = row("GTX 1080 by sum ms", taken, Taken::on_a_gtx_1080);
    println!(
        "slowest 1% for a GTX 1080 {slow:.2} ms, of {WANTED_MS:.1} ms: {}; {} of {} pictures are over",
        if slow <= WANTED_MS { "holds" } else { "over" },
        taken
            .iter()
            .filter(|one| one.on_a_gtx_1080() > WANTED_MS)
            .count(),
        taken.len()
    );
    let mut slowest = taken.to_vec();
    slowest.sort_by(|a, b| b.on_a_gtx_1080().total_cmp(&a.on_a_gtx_1080()));
    for one in slowest.iter().take(SLOWEST_LISTED) {
        println!("slow: {}", said(one));
    }
}

fn told_by_place(taken: &[Taken]) {
    let mut places: BTreeMap<(i32, i32, i32), Vec<Taken>> = BTreeMap::new();
    for one in taken {
        let quarter = (one.yaw / 90.0).round() as i32 % 4 * 90;
        let place = (one.at.0.round() as i32, one.at.1.round() as i32, quarter);
        places.entry(place).or_default().push(*one);
    }
    let mut ranked: Vec<_> = (places.into_iter())
        .filter(|(_, taken)| taken.len() >= FEWEST_PICTURES_OF_A_PLACE)
        .map(|(place, taken)| {
            let mut sums: Vec<f64> = taken.iter().map(Taken::on_a_gtx_1080).collect();
            (rank(&mut sums, 50), place, taken)
        })
        .collect();
    ranked.sort_by(|one, other| other.0.total_cmp(&one.0));
    for (middle, (row, column, yaw), taken) in ranked.iter().take(PLACES_LISTED) {
        let of = |value: &dyn Fn(&Taken) -> f64| {
            let mut values: Vec<f64> = taken.iter().map(value).collect();
            rank(&mut values, 50)
        };
        println!(
            "place: row {row} column {column} yaw {yaw}: {middle:.2} ms, card {:.2}, processor {:.2}, {:.0} triangles, {} pictures",
            of(&Taken::card),
            of(&Taken::processor),
            of(&|one| f64::from(one.cost.triangles)),
            taken.len()
        );
    }
}

fn said(one: &Taken) -> String {
    let passes: Vec<String> = Effect::ALL
        .iter()
        .zip(one.passes())
        .map(|(effect, ms)| format!("{} {ms:.2}", effect.name()))
        .collect();
    format!(
        "row {:.1} column {:.1} yaw {:3.0} picture {}: frame {:.2} ms, card {:.2} at {:.0} MHz \
         ({}), processor {:.2}, {} triangles, {} in shadows, {} KB sent",
        one.at.0,
        one.at.1,
        one.yaw,
        one.number,
        one.frame,
        one.card(),
        one.clock,
        passes.join(", "),
        one.processor(),
        one.cost.triangles,
        one.cost.shadow_triangles,
        one.cost.uploaded_kb
    )
}

fn main() -> Result<(), String> {
    let options = options()?;
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    let mut target = renderer.offscreen(options.size.0, options.size.1)?;
    let mine = mine_of(&options);
    let grid = grid_of(&mine);
    let tiles: Vec<Tile> = grid
        .tiles()
        .filter(|tile| can_stand(grid, *tile))
        .filter(|tile| match options.ground {
            Ground::Mine => !mine.grid().on_surface(*tile),
            Ground::Yard => mine.grid().on_surface(*tile),
            Ground::Dream => true,
        })
        .filter(|tile| options.tile.is_none_or(|only| only == *tile))
        .collect();
    if tiles.is_empty() {
        return Err(format!("nobody can stand there\n{USAGE}"));
    }
    let rows = match &options.rows {
        Some(path) => {
            let mut file =
                std::fs::File::create(path).map_err(|e| format!("cannot write {path}: {e}"))?;
            writeln!(file, "{COLUMNS}").map_err(|e| format!("cannot write {path}: {e}"))?;
            Some(file)
        }
        None => None,
    };
    say_memory("before loading");
    let loading = Instant::now();
    let first = eye_at(
        grid,
        (f64::from(tiles[0].row), f64::from(tiles[0].column)),
        0.0,
    );
    let generator = Generator {
        running: options.generator_runs,
        fuel: 1_000,
    };
    let lamp_on = options.lantern.is_some();
    let mut everything = match mine.dream() {
        Some(_) => look::scene3(&mine, 0, first),
        None => look::staged(&mine, 0, first, generator, lamp_on),
    };
    look::stock(&mut everything);
    if !options.without.contains("real-surfaces") {
        look::real_surfaces(&mut everything.materials);
    }
    everything.post.smooth_edges = true;
    let read_ms = loading.elapsed().as_secs_f64() * 1000.0;
    say_memory("with every file read");
    renderer.preload_offscreen(&mut target, &everything, &options.display)?;
    let loading_ms = loading.elapsed().as_secs_f64() * 1000.0;
    let sent = target.cost();
    let held = pictures_of(&everything);
    drop(everything);
    let timed = renderer.time_effects(&mut target)?;
    let kit = std::env::var(look::KIT_SWITCH).unwrap_or_default();
    println!(
        "{}, {}x{} at {}%, {} tiles, kit {}, without {:?}",
        renderer.info().name,
        options.size.0,
        options.size.1,
        options.display.resolution_scale,
        tiles.len(),
        if kit.is_empty() { "off" } else { &kit },
        options.without
    );
    println!(
        "loading {loading_ms:.0} ms, of which {read_ms:.0} ms reading files and laying stains"
    );
    println!(
        "  sending pictures {:.0} ms, building pipelines {:.0} ms ({}), packing meshes {:.0} ms",
        sent.textures_ms, sent.pipelines_ms, sent.pipelines_created, sent.geometry_ms
    );
    println!("{held}");
    println!(
        "pictures on the card {} MB",
        target.cached_texture_bytes() >> 20
    );
    say_memory("after loading");
    if !timed {
        return Err("this card gives no times of its own, so nothing is measured".to_string());
    }
    let mut measure = Measure {
        renderer: &renderer,
        target,
        mine: &mine,
        lamp_on,
        generator,
        display: options.display,
        hunter: options.hunter,
        lamp_boxes: options.lamp_boxes,
        without: options.without.clone(),
        clock: Clock::start(),
        rows,
        tick: 0,
    };
    let mut taken = Vec::new();
    match options.asked {
        Asked::Walk => {
            for (number, (at, yaw)) in walked(&tiles).into_iter().enumerate() {
                taken.push(measure.drawn(at, yaw, number)?);
            }
            told(&taken);
            told_by_place(&taken);
        }
        Asked::Looks => {
            let frames = options.frames.unwrap_or(12);
            for tile in &tiles {
                let at = (f64::from(tile.row), f64::from(tile.column));
                for yaw in YAWS {
                    for number in 1..=frames {
                        taken.push(measure.drawn(at, yaw, number)?);
                    }
                }
            }
            println!("first picture after a jump:");
            let firsts: Vec<Taken> = taken
                .iter()
                .copied()
                .filter(|one| one.number == 1)
                .collect();
            told(&firsts);
            println!("the last half of each look:");
            taken.retain(|one| one.number > frames / 2);
            told(&taken);
            if options.tile.is_some() {
                for yaw in YAWS {
                    let of: Vec<Taken> =
                        taken.iter().copied().filter(|one| one.yaw == yaw).collect();
                    println!("yaw {yaw:.0}:");
                    row("  card ms", &of, Taken::card);
                    row("  processor ms", &of, Taken::processor);
                    row("  GTX 1080 by sum ms", &of, Taken::on_a_gtx_1080);
                }
            }
        }
        Asked::Look(at, yaw) => {
            let frames = options.frames.unwrap_or(100);
            for number in 1..=frames {
                let one = measure.drawn(at, yaw, number)?;
                if TOLD.contains(&number) || number == frames {
                    println!("{}", said(&one));
                }
                taken.push(one);
            }
            taken.retain(|one| one.number > frames / 2);
            println!("the last half:");
            told(&taken);
        }
        Asked::Parts(..) => {}
    }
    if let Asked::Parts(at, yaw) = options.asked {
        let frames = options.frames.unwrap_or(60);
        for part in std::iter::once("nothing").chain(PARTS) {
            measure.without = options.without.clone();
            if part != "nothing" {
                measure.without.insert(part.to_string());
            }
            let mut taken = Vec::new();
            for number in 1..=frames {
                taken.push(measure.drawn(at, yaw, number)?);
            }
            taken.drain(..frames / 2);
            let middle = |of: &dyn Fn(&Taken) -> f64| {
                let mut values: Vec<f64> = taken.iter().map(of).collect();
                rank(&mut values, 50)
            };
            let passes: Vec<String> = (Effect::ALL.iter().enumerate())
                .map(|(at, effect)| {
                    format!("{} {:.2}", effect.name(), middle(&|one| one.passes()[at]))
                })
                .collect();
            println!(
                "without {part:<16} card {:6.2} ms ({}), processor {:5.2} ms, at {:.0} MHz, {:.0} triangles, {:.0} in shadows",
                middle(&Taken::card),
                passes.join(", "),
                middle(&Taken::processor),
                middle(&|one| one.clock),
                middle(&|one| f64::from(one.cost.triangles)),
                middle(&|one| f64::from(one.cost.shadow_triangles))
            );
        }
    }
    if let Some(path) = &options.picture {
        let picture = renderer.read_offscreen(&measure.target)?;
        std::fs::write(path, picture.to_png()?).map_err(|e| format!("cannot write {path}: {e}"))?;
    }
    say_memory("at the end");
    Ok(())
}
