use std::collections::BTreeSet;

use tickora_mine::component::Generator;
use tickora_mine::{Dream, Mine, Start, Tile, creature, look};
use tickora_render::atmosphere::HAZE_STEPS;
use tickora_render::{
    AdapterChoice, Display, Effect, FrameCost, OffscreenSurface, Renderer, Scene3, ViewMode,
};

const SMALL: (u32, u32) = (160, 90);
const YAWS: [i32; 4] = [0, 90, 180, 270];
const PITCH: f64 = -4.0;
const ONE_TILE_OF: usize = 4;
const HEAVIEST: [Tile; 8] = [
    Tile { row: 3, column: 12 },
    Tile { row: 8, column: 7 },
    Tile { row: 8, column: 8 },
    Tile { row: 11, column: 7 },
    Tile { row: 14, column: 2 },
    Tile { row: 22, column: 3 },
    Tile { row: 1, column: 15 },
    Tile { row: 13, column: 7 },
];
const HUNTER_AWAY_CM: f64 = 250.0;
const RUNNING: Generator = Generator {
    running: true,
    fuel: 1_000,
};

const COUNTED: [(&str, &str); 12] = [
    ("surfaces and contact shadows", "draws"),
    ("surfaces and contact shadows", "triangles"),
    ("surfaces", "lamps"),
    ("surfaces", "pieces with stains"),
    ("shadows", "triangles in the shadow maps"),
    ("shadows", "pixels of the shadow maps"),
    ("mirrors", "steps along a ray"),
    ("fog", "steps through the haze of lamps"),
    ("fog", "areas of fog"),
    ("everything", "KB sent for a second picture"),
    ("everything", "programs of the card built after loading"),
    ("everything", "pictures sent after loading"),
];
type Counts = [u32; COUNTED.len()];

const MOST_IN_THE_MINE: Counts = [
    270, 85_000, 10, 0, 210_000, 2_200_000, 32, 80, 3, 2_800, 0, 0,
];
const MOST_WITH_THE_KIT: Counts = [
    900, 250_000, 10, 330, 240_000, 2_200_000, 32, 80, 3, 2_800, 0, 0,
];
const MOST_IN_THE_DREAM: Counts = [240, 36_000, 3, 0, 40_000, 1_700_000, 32, 24, 3, 240, 0, 0];

fn counted(scene: &Scene3, first: &FrameCost, second: &FrameCost) -> Counts {
    let casting = scene.spots.iter().filter(|spot| spot.cast_shadows);
    let hazy = scene.spots.iter().filter(|spot| spot.haze > 0.0);
    let stained = scene.instances.iter().filter(|one| one.marks.is_some());
    [
        first.draws,
        first.triangles,
        scene.spots.len() as u32,
        stained.count() as u32,
        first.shadow_triangles,
        casting
            .map(|spot| spot.shadow_resolution.side().pow(2))
            .sum(),
        scene.post.mirrors.steps,
        hazy.count() as u32 * HAZE_STEPS,
        scene.fog_areas.len() as u32,
        second.uploaded_kb,
        first.pipelines_created + second.pipelines_created,
        first.textures_uploaded + second.textures_uploaded,
    ]
}

fn limits_of_the_mine() -> Counts {
    match std::env::var_os(look::KIT_SWITCH) {
        Some(_) => MOST_WITH_THE_KIT,
        None => MOST_IN_THE_MINE,
    }
}

fn renderer() -> Renderer {
    Renderer::new(AdapterChoice::from_env().unwrap()).unwrap()
}

fn as_the_game_starts(mut scene: Scene3) -> Scene3 {
    look::real_surfaces(&mut scene.materials);
    scene.post.smooth_edges = true;
    scene
}

fn hunted(mine: &Mine, at: (f64, f64), yaw: f64, tick: u64) -> Scene3 {
    let eye = look::eye_at(mine.grid(), at, yaw, PITCH);
    let mut scene = look::staged(mine, tick, eye, RUNNING, true);
    creature::vanish(&mut scene);
    let (aside, along) = yaw.to_radians().sin_cos();
    let [x, y, _] = eye.location;
    let mut body = creature::Body::of(mine, tick, eye.location);
    body.at = [x + along * HUNTER_AWAY_CM, y + aside * HUNTER_AWAY_CM];
    (body.heading, body.hunt) = (yaw + 180.0, 1.0);
    body.stride(tick as f64 * creature::CYCLE_CM / 48.0);
    creature::appear(&mut scene, &body);
    as_the_game_starts(scene)
}

fn preloaded(renderer: &Renderer, size: (u32, u32), first: &Scene3) -> OffscreenSurface {
    let mut target = renderer.offscreen(size.0, size.1).unwrap();
    let mut everything = first.clone();
    look::stock(&mut everything);
    renderer
        .preload_offscreen(&mut target, &everything, &Display::default())
        .unwrap();
    target
}

fn draw(renderer: &Renderer, target: &mut OffscreenSurface, scene: &Scene3) -> FrameCost {
    let shown = Display::default();
    renderer
        .draw3(target, scene, &scene.camera, ViewMode::Lit, &shown, &[])
        .unwrap();
    target.cost()
}

struct Counting {
    renderer: Renderer,
    target: OffscreenSurface,
    most: [(u32, String); COUNTED.len()],
    sent_late: BTreeSet<String>,
}

impl Counting {
    fn from(first: &Scene3) -> Counting {
        let renderer = renderer();
        let target = preloaded(&renderer, SMALL, first);
        Counting {
            renderer,
            target,
            most: std::array::from_fn(|_| (0, String::new())),
            sent_late: BTreeSet::new(),
        }
    }

    fn look(&mut self, place: &str, tick_after: impl Fn(u64) -> Scene3) {
        let scene = tick_after(0);
        let not_there: Vec<_> = (scene.textures.iter())
            .filter(|(_, picture)| !self.target.holds(picture))
            .collect();
        let first = draw(&self.renderer, &mut self.target, &scene);
        let second = draw(&self.renderer, &mut self.target, &tick_after(2));
        let sent = (not_there.into_iter()).filter(|(_, picture)| self.target.holds(picture));
        self.sent_late.extend(sent.map(|(name, _)| name.clone()));
        let counts = counted(&scene, &first, &second);
        for (most, count) in self.most.iter_mut().zip(counts) {
            if count > most.0 {
                *most = (count, place.to_string());
            }
        }
    }

    fn holds(&self, limits: Counts) {
        let mut over = Vec::new();
        let named = COUNTED.iter().zip(limits).zip(&self.most);
        for (((effect, what), limit), (count, place)) in named {
            println!("{effect}: {count} {what}, of {limit}, at {place}");
            if *count > limit {
                over.push(format!(
                    "{effect}: {count} {what} at {place}, the most is {limit}"
                ));
            }
        }
        let late = &self.sent_late;
        assert!(over.is_empty(), "{}\nsent late: {late:?}", over.join("\n"));
    }
}

#[test]
fn no_look_of_the_mine_asks_more_of_an_effect_than_its_limit() {
    let lanterns =
        [true, false].map(|shut| Mine::starting(1, Start::Underground).with_the_shutter(shut));
    let grid = lanterns[0].grid();
    let mut counting = Counting::from(&hunted(&lanterns[0], (20.0, 3.0), 0.0, 0));
    let open = grid.tiles().filter(|tile| !grid.is_rock(*tile));
    for tile in HEAVIEST.into_iter().chain(open.step_by(ONE_TILE_OF)) {
        for (turn, yaw) in YAWS.into_iter().enumerate() {
            let mine = &lanterns[turn % 2];
            let at = (f64::from(tile.row), f64::from(tile.column));
            let place = format!("row {} column {} yaw {yaw}", tile.row, tile.column);
            counting.look(&place, |tick| hunted(mine, at, f64::from(yaw), tick));
        }
    }
    counting.holds(limits_of_the_mine());
}

#[test]
fn no_look_of_the_dream_asks_more_of_an_effect_than_its_limit() {
    let asleep = |tile: Tile, yaw: i32| {
        Mine::starting(1, Start::Dream)
            .dreaming(Dream::already_in_the_stable)
            .dreaming(|dream| dream.standing_at(tile, yaw * 100, 0))
    };
    let shown = |mine: &Mine, tick| as_the_game_starts(look::scene3(mine, tick, look::eye(mine)));
    let awake = Mine::starting(1, Start::Underground);
    let mut counting = Counting::from(&hunted(&awake, (20.0, 3.0), 0.0, 0));
    let first = asleep(Tile::new(60, 12), 0);
    let grid = first.dream().unwrap().grid();
    for tile in grid
        .tiles()
        .filter(|tile| !grid.blocks_walking(*tile))
        .step_by(5 * ONE_TILE_OF)
    {
        for yaw in YAWS {
            let mine = asleep(tile, yaw);
            let place = format!("row {} column {} yaw {yaw}", tile.row, tile.column);
            counting.look(&place, |tick| shown(&mine, tick));
        }
    }
    counting.holds(MOST_IN_THE_DREAM);
}

#[test]
fn no_event_of_the_mine_asks_more_of_an_effect_than_its_limit() {
    let mine = || Mine::starting(1, Start::Underground);
    let (roof, arch) = (Tile::new(6, 10), Tile::new(23, 3));
    let mut counting = Counting::from(&hunted(&mine(), (20.0, 3.0), 0.0, 0));
    let events = [
        (
            "the roof in dust",
            mine().with_fallen_roof(roof, 60),
            (7.7, 10.0),
            0.0,
        ),
        (
            "the roof settled",
            mine().with_fallen_roof(roof, 600),
            (7.7, 10.0),
            0.0,
        ),
        (
            "the way in in dust",
            mine().with_fallen_roof(arch, 60),
            (20.6, 3.0),
            180.0,
        ),
        (
            "the way in closed",
            mine().with_fallen_roof(arch, 600),
            (20.6, 3.0),
            180.0,
        ),
        (
            "the lift landed",
            mine().with_cage_after(720),
            (3.2, 23.0),
            0.0,
        ),
        (
            "the hide hanging",
            mine().with_the_hide_at(Tile::new(9, 7)),
            (11.0, 7.0),
            0.0,
        ),
    ];
    for (place, mine, at, yaw) in &events {
        counting.look(place, |tick| hunted(mine, *at, *yaw, tick));
    }
    counting.holds(limits_of_the_mine());
}

const NAMED_CARD: &str = "RTX 3060";
const FULL: (u32, u32) = (1920, 1080);
const WAKING_PICTURES: u64 = 300;
const ROUNDS: usize = 5;
const PICTURES_A_ROUND: usize = 60;
const SETTLING_PICTURES: usize = 10;
const MOST_MS: [(Effect, f64); 8] = [
    (Effect::Shadows, 0.15),
    (Effect::ContactShadows, 0.92),
    (Effect::Surfaces, 11.5),
    (Effect::Mirrors, 0.36),
    (Effect::Fog, 0.32),
    (Effect::Bloom, 0.12),
    (Effect::Grade, 0.16),
    (Effect::SmoothEdges, 0.28),
];
const SLOWEST: [((f64, f64), f64); 7] = [
    ((7.6, 7.0), 305.0),
    ((8.0, 7.0), 0.0),
    ((7.0, 7.0), 270.0),
    ((8.0, 7.0), 270.0),
    ((13.0, 7.0), 0.0),
    ((1.0, 15.0), 270.0),
    ((22.0, 3.0), 0.0),
];

fn middle(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

#[test]
#[ignore = "measures time, so it needs the named card and nothing else drawing on it"]
fn no_effect_takes_longer_than_its_limit_on_the_named_card() {
    let renderer = renderer();
    let card = &renderer.info().name;
    assert!(
        card.contains(NAMED_CARD),
        "the limits are for {NAMED_CARD}, not for {card}"
    );
    let mine = Mine::starting(1, Start::Underground).with_the_shutter(false);
    let look = |place: usize, tick| hunted(&mine, SLOWEST[place].0, SLOWEST[place].1, tick);
    let mut target = preloaded(&renderer, FULL, &look(0, 0));
    assert!(renderer.time_effects(&mut target).unwrap());
    for tick in 0..WAKING_PICTURES {
        draw(&renderer, &mut target, &look(0, tick));
    }
    let mut quietest = [[f64::INFINITY; SLOWEST.len()]; MOST_MS.len()];
    for _ in 0..ROUNDS {
        for place in 0..SLOWEST.len() {
            let taken: Vec<_> = (0..PICTURES_A_ROUND as u64)
                .map(|tick| draw(&renderer, &mut target, &look(place, tick * 2)))
                .skip(SETTLING_PICTURES)
                .filter_map(|cost| cost.effects)
                .collect();
            for ((effect, _), quietest) in MOST_MS.iter().zip(&mut quietest) {
                let times = taken.iter().map(|one| one.milliseconds(*effect)).collect();
                quietest[place] = quietest[place].min(middle(times));
            }
        }
    }
    let mut over = Vec::new();
    for ((effect, limit), quietest) in MOST_MS.iter().zip(quietest) {
        let (place, most) = (quietest.iter().enumerate())
            .max_by(|one, other| one.1.total_cmp(other.1))
            .unwrap();
        let said = format!(
            "{}: {most:.3} ms at {:?}, of {limit:.3} ms",
            effect.name(),
            SLOWEST[place]
        );
        println!("{said}");
        if most > limit {
            over.push(said);
        }
    }
    assert!(over.is_empty(), "{}", over.join("\n"));
}
