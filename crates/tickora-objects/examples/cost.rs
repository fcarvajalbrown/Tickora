#[path = "../tests/support/mod.rs"]
mod support;

use std::time::{Duration, Instant};

use support::{Game, at, level_with, solids};
use tickora_core::debugging::{Mark, Watched};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::{Location, Noise};
use tickora_core::path::AssetPath;
use tickora_objects::waiting::MOST_WAITING;
use tickora_objects::{Functions, MOST_WORKING_OBJECTS, Prey, Room, Scripts, Seen, Thing};
use tickora_physics::{Channel, QueryParams};
use tickora_project::{Kinds, MOST_CREATURES, MOST_LINES_IN_LEVEL, Project};

const LEVEL: &str = "levels/full.level.json";
const SCRIPT: &str = "levels/full.rhai";
const HALL_CM: i32 = 5_000;
const DOORS: usize = 50;
const LAMPS: usize = 200;
const SOUNDS: usize = 42;
const KEYS: usize = 100;
const NOTES: usize = 50;
const LOOSE_THINGS: usize = 50;
const SMALL_FUNCTIONS: usize = 100;
const LOOPS_IN_A_FULL_TICK: usize = 5;
const SETTLING_TICKS: u64 = 400;
const PROWLING_TICKS: u64 = 700;
const CHASING_TICKS: u64 = 300;
const TICKS_BETWEEN_NOISES: u64 = 10;
const BOOTH: [i32; 2] = [625, 625];
const PARTS: [&str; 6] = [
    "Functions",
    "Doors, lamps, sounds",
    "Physics",
    "Creatures",
    "Triggers",
    "Hash",
];

#[derive(Clone, Copy)]
struct Load {
    name: &'static str,
    steps_to: [i32; 2],
    fills_the_tick: bool,
}

const LOADS: [Load; 4] = [
    Load {
        name: "no function runs",
        steps_to: [0, 0],
        fills_the_tick: false,
    },
    Load {
        name: "endless loops that count",
        steps_to: [100, 0],
        fills_the_tick: true,
    },
    Load {
        name: "endless loops that join long texts",
        steps_to: [-100, 0],
        fills_the_tick: true,
    },
    Load {
        name: "small functions, more than fit",
        steps_to: [0, 100],
        fills_the_tick: true,
    },
];

struct Counted {
    scripts: Scripts,
    ran: usize,
}

impl Functions for Counted {
    fn begin_tick(&mut self) {
        self.ran = 0;
        self.scripts.begin_tick();
    }

    fn has_room_in_tick(&self) -> bool {
        self.scripts.has_room_in_tick()
    }

    fn knows(&self, name: &str, for_a_kind: bool) -> bool {
        self.scripts.knows(name, for_a_kind)
    }

    fn run(
        &mut self,
        name: &str,
        room: &mut Room,
        me: &Thing,
        who: Option<&Thing>,
    ) -> Result<(), String> {
        self.ran += 1;
        self.scripts.run(name, room, me, who)
    }
}

fn spread(count: usize, index: usize) -> [i32; 2] {
    let across = (1..).find(|across| across * across >= count).unwrap();
    let step = HALL_CM / across as i32;
    let place = |index: usize| index as i32 * step + step / 2 - HALL_CM / 2;
    [place(index / across), place(index % across)]
}

fn many(kind: &str, count: usize, height: i32, more: &str) -> Vec<String> {
    let one = |index: usize| {
        let [x, y] = spread(count, index);
        let more = more.replace('#', &index.to_string());
        format!(
            r#"{{"id": "{kind}-{index:03}", "kind": "{kind}", "at": [{x}, {y}, {height}], {more}}}"#
        )
    };
    (0..count).map(one).collect()
}

fn trigger(name: &str, [x, y]: [i32; 2], functions: &[String]) -> String {
    let (x, y) = (BOOTH[0] + x, BOOTH[1] + y);
    let lines = functions.iter().enumerate().map(|(index, function)| {
        let when = ["entered", "left"][index % 2];
        format!(r#"{{"when": "{when}", "run": "{function}"}}"#)
    });
    let lines: Vec<String> = lines.collect();
    format!(
        r#"{{"id": "trigger-{name}", "kind": "trigger", "at": [{x}, {y}, 0], "set": {{"size": [60, 60, 200], "who": "player"}}, "on": [{}]}}"#,
        lines.join(",")
    )
}

fn objects() -> Vec<String> {
    let mut objects = many(
        "door",
        DOORS,
        0,
        r##""name": "Door #", "set": {"model": "door.glb"}"##,
    );
    objects.extend(many("point_light", LAMPS, 250, r#""name": "Lamp #""#));
    let sound = r#""set": {"sound": "90_ticks.wav", "loop": true, "starts_playing": true}"#;
    objects.extend(many("sound", SOUNDS, 100, sound));
    objects.extend(many("key", KEYS, 0, r#""set": {"model": "key.glb"}"#));
    let note = r#""set": {"model": "page.glb", "text": ["Shut the door."]}"#;
    objects.extend(many("note", NOTES, 0, note));
    let thing = r#""set": {"model": "crate.glb", "weight": 6}"#;
    objects.extend(many("loose_thing", LOOSE_THINGS, 5, thing));
    objects.extend((0..MOST_CREATURES).map(|index| {
        let [x, y] = spread(MOST_CREATURES, index).map(|part| part + 70);
        format!(r#"{{"id": "creature-{index}", "kind": "creature", "at": [{x}, {y}, 0]}}"#)
    }));
    for (load, function) in [(LOADS[1], "count"), (LOADS[2], "join")] {
        let lines = 0..LOOPS_IN_A_FULL_TICK * 2;
        let functions: Vec<String> = lines
            .map(|line| format!("{function}_{}", line / 2))
            .collect();
        objects.push(trigger(function, load.steps_to, &functions));
    }
    let triggers = MOST_WORKING_OBJECTS - objects.len();
    let lines = MOST_LINES_IN_LEVEL - LOOPS_IN_A_FULL_TICK * 4 - 1;
    objects.extend((0..triggers).map(|index| {
        let own = lines / triggers + usize::from(index < lines % triggers);
        let functions = (0..own).map(|line| format!("small_{}", (index + line) % SMALL_FUNCTIONS));
        let functions: Vec<String> = functions.collect();
        trigger(&format!("{index:03}"), LOADS[3].steps_to, &functions)
    }));
    objects
}

fn script() -> String {
    let long = "a".repeat(3_990);
    let mut text = format!(
        r#"fn begin(me, who) {{ let i = 0; while i < {MOST_WAITING} {{ after(900, "later"); i += 1; }} }}
fn later(me, who) {{}}
"#
    );
    for index in 0..LOOPS_IN_A_FULL_TICK {
        text += &format!(
            r#"fn count_{index}(me, who) {{ let i = 0; while true {{ i += 1; }} }}
fn join_{index}(me, who) {{ let t = "{long}"; let u = ""; loop {{ u = t + "b"; }} }}
"#
        );
    }
    for index in 0..SMALL_FUNCTIONS {
        let lamp = index * LAMPS / SMALL_FUNCTIONS;
        let (door, next) = (index % DOORS, (index + 1) % DOORS);
        text += &format!(
            r#"fn small_{index}(me, who) {{
    object("Lamp {lamp}").toggle();
    object("Lamp {}").toggle();
    object("Door {door}").shut();
    if !object("Door {next}").is_open {{ object("Door {next}").shut(); }}
    set("runs", get("runs", 0) + 1);
}}
"#,
            lamp + 1
        );
    }
    text
}

fn full_level() -> Game<Counted> {
    let objects = objects();
    let objects: Vec<&str> = objects.iter().map(String::as_str).collect();
    let on = r#", "on": [{"when": "started", "run": "begin"}]"#;
    let level = level_with(on, &objects);
    let path = |text: &str| AssetPath::new(text).unwrap();
    let project = Project::new(Kinds::engine(), [(path(LEVEL), level.clone())])
        .and_then(|project| project.with_scripts([(path(SCRIPT), script())]))
        .unwrap();
    let lines = level.objects().map(|it| it.on().len()).sum::<usize>() + level.on().len();
    assert_eq!(level.objects().len(), MOST_WORKING_OBJECTS);
    assert_eq!(lines, MOST_LINES_IN_LEVEL);
    let half = HALL_CM / 2;
    let mut blocks = vec![(at(0, 0, -10), at(half, half, 10))];
    for side in [-160, 160] {
        let [x, y] = BOOTH;
        blocks.push((at(x + side, y, 150), at(10, 170, 150)));
        blocks.push((at(x, y + side, 150), at(170, 10, 150)));
    }
    let scripts = Scripts::read(&project, &path(LEVEL));
    Game::new(level, Counted { scripts, ran: 0 }).among(solids(&blocks))
}

fn play(game: &mut Game<Counted>, tick: u64, feet: Location) -> [Duration; PARTS.len()] {
    let mut parts = [Duration::ZERO; PARTS.len()];
    let mut since = Instant::now();
    let mut part = 0;
    let mut done = || {
        parts[part] = since.elapsed();
        part += 1;
        since = Instant::now();
    };
    let (world, physics, objects) = (&mut game.world, &mut game.physics, &mut game.objects);
    objects.begin_tick(tick);
    objects.run_functions(world, &mut game.rng, &mut game.functions);
    done();
    let standing = [support::stands(feet)];
    objects.move_things(world, physics, &standing).unwrap();
    done();
    physics.step();
    done();
    let creatures: Vec<(String, Location)> = objects
        .creatures(world)
        .map(|it| (it.id.to_string(), it.at))
        .collect();
    let sight = QueryParams::on(Channel::Sight);
    let is_clear = |from, to| physics.line_trace(from, to, &sight).is_none();
    let mut seen = Seen {
        feet,
        eye: Location::new(feet.x, feet.y, feet.z + Fx::from_int(170)),
        gaze: at(1, 0, 0),
        creatures: &creatures,
        is_clear: &is_clear,
    };
    let prey = Prey {
        feet,
        eyes_cm: 170,
        is_lit: objects.lights_the_player(world, &seen),
        noises: &game.noises,
    };
    objects.move_creatures(world, physics, &prey);
    done();
    let creatures: Vec<(String, Location)> = objects
        .creatures(world)
        .map(|it| (it.id.to_string(), it.at))
        .collect();
    seen.creatures = &creatures;
    objects.look_around(world, &seen);
    done();
    let mut hasher = StateHasher::new();
    world.hash_into(&mut hasher);
    physics.hash_into(&mut hasher);
    objects.hash_into(&mut hasher);
    std::hint::black_box(hasher.finish());
    done();
    game.noises.clear();
    parts
}

fn ms_at(mut times: Vec<Duration>, percent: usize) -> f64 {
    times.sort_unstable();
    times[(times.len() * percent).div_ceil(100) - 1].as_secs_f64() * 1_000.0
}

fn main() {
    let words: Vec<String> = std::env::args().collect();
    let said = |wanted: &str| words.iter().any(|word| word == wanted);
    let watched = (said("watched") || said("marked")).then(Watched::default);
    if let (Some(watched), true) = (&watched, said("marked")) {
        watched.borrow_mut().set_marks([Mark::line(SCRIPT, 1)]);
    }
    let mut whole = Vec::new();
    let mut apart = Vec::new();
    for load in LOADS {
        let mut game = full_level();
        game.objects.be_watched(watched.as_ref());
        game.functions.scripts.be_watched(watched.as_ref());
        let home = at(BOOTH[0], BOOTH[1], 0);
        let away = at(BOOTH[0] + load.steps_to[0], BOOTH[1] + load.steps_to[1], 0);
        let mut ticks = Vec::new();
        let mut put_off = 0;
        let mut ran = 0;
        for tick in 0..SETTLING_TICKS + PROWLING_TICKS + CHASING_TICKS {
            let chasing = tick.checked_sub(SETTLING_TICKS + PROWLING_TICKS);
            if let Some(chasing) = chasing.filter(|it| it % TICKS_BETWEEN_NOISES == 0) {
                let along = (chasing / TICKS_BETWEEN_NOISES) as i32;
                let place = at(along * 40 - 600, 300, 0);
                game.noises.push(Noise::new(place, Fx::from_int(4)));
            }
            let feet = if tick % 2 == 0 { home } else { away };
            let parts = play(&mut game, tick, feet);
            if tick >= SETTLING_TICKS {
                assert_eq!(game.functions.has_room_in_tick(), !load.fills_the_tick);
                assert_eq!(game.objects.waiting().len(), MOST_WAITING);
                put_off = put_off.max(game.objects.put_off().len());
                ran += game.functions.ran;
                ticks.push(parts);
            }
        }
        assert!(!game.objects.has_ended());
        let sums: Vec<Duration> = ticks.iter().map(|parts| parts.iter().sum()).collect();
        whole.push(format!(
            "| {} | {:.2} | {:.2} | {:.2} | {} | {put_off} | {:016x} |",
            load.name,
            ms_at(sums.clone(), 50),
            ms_at(sums.clone(), 99),
            ms_at(sums, 100),
            ran / ticks.len(),
            game.hash()
        ));
        let shares = (0..PARTS.len()).map(|part| {
            let times: Vec<Duration> = ticks.iter().map(|parts| parts[part]).collect();
            format!("{:.2} / {:.2}", ms_at(times.clone(), 50), ms_at(times, 99))
        });
        let shares: Vec<String> = shares.collect();
        apart.push(format!("| {} | {} |", load.name, shares.join(" | ")));
    }
    println!("| Load | Median ms | p99 ms | Worst ms | Functions a tick | Put off | Hash |");
    println!("| --- | --- | --- | --- | --- | --- | --- |");
    println!("{}\n", whole.join("\n"));
    println!("Median and p99 of each part, in ms:\n");
    println!("| Load | {} |", PARTS.join(" | "));
    println!("| --- |{}", " --- |".repeat(PARTS.len()));
    println!("{}", apart.join("\n"));
}
