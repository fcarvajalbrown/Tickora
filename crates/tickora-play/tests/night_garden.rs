use std::collections::BTreeSet;

use tickora_audio::Occluder;
use tickora_audio::mixer::UNITY;
use tickora_core::ecs::{Entity, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::input::{InputCodec, InputEvent, InputLog};
use tickora_core::noise::{self, Hearing, Location, Noise};
use tickora_core::rng::Rng;
use tickora_core::save::{Parts, SaveError};
use tickora_core::sim::{Runner, Sim};
use tickora_play::{
    Cell, Charge, Grid, GridOccluder, Heard, Legend, Mode, Mover, MoverTuning, OcclusionTuning,
    Prompt, Quarry, Senses, Spot, Stalker, StalkerTuning, Temper, Tile, interact, light,
};

const CELLS: [Cell; 10] = [
    Cell::wall(b'H'),
    Cell::open(b'_'),
    Cell::solid(b'%'),
    Cell::curtain(b'~'),
    Cell::wall(b'|').marked(&["gate"]).exactly_one(),
    Cell::open(b'/').marked(&["gate"]),
    Cell::open(b'*').marked(&["lantern"]),
    Cell::open(b'@').marked(&["start"]).exactly_one(),
    Cell::open(b'K').marked(&["key"]).exactly_one(),
    Cell::open(b'X').marked(&["exit"]).exactly_one(),
];
const GARDEN: &str = "\
HHHHHHHHHHHH
H@_K_|__X*_H
H_HHHHHHHH_H
H_HHHHHHHH_H
H__~__%____H
HHHHHHHHHHHH
";
const TILE_CM: i32 = 200;
const GATE: Tile = Tile::new(1, 5);
const WARDEN_START: Tile = Tile::new(4, 9);
const CANDLE: u32 = 900;
const LANTERN_REACH_CM: i32 = 250;
const HEARING_CM: i32 = 3_000;

const WALKER: MoverTuning = MoverTuning {
    walk_cm_per_tick: Fx::from_int(5),
    run_cm_per_tick: Fx::from_int(10),
    half_width_cm: 20,
    max_pitch: 6_000,
    walk_stride_cm: 100,
    run_stride_cm: 160,
};
const WARDEN: StalkerTuning = StalkerTuning {
    shy: Temper {
        patrol_cm_per_tick: Fx::from_int(2),
        wait_ticks: 40,
        search_ticks: 60,
    },
    bold: Temper {
        patrol_cm_per_tick: Fx::from_int(7),
        wait_ticks: 10,
        search_ticks: 20,
    },
    investigate_cm_per_tick: Fx::from_int(8),
    hunt_cm_per_tick: Fx::from_int(9),
    stride_cm: 90,
    catch_cm: 60,
    sight_lit_cm: 1_600,
    sight_dark_cm: 120,
    sight_cosine_squared: (1, 2),
    loud: Fx::from_int(2),
    turn_ticks: 10,
    prowl_picks: 1,
    drone_picks: 0,
};
const HEDGES: OcclusionTuning = OcclusionTuning {
    blocked_at_least: UNITY / 4,
    detour_for_full_cm: 2_000,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Press {
    Walk(bool),
    Run(bool),
    Turn(i32),
    Use,
}

impl InputCodec for Press {
    fn encode(&self, out: &mut Vec<u8>) {
        match *self {
            Press::Walk(on) => out.extend([0, u8::from(on)]),
            Press::Run(on) => out.extend([1, u8::from(on)]),
            Press::Turn(yaw) => {
                out.push(2);
                out.extend(yaw.to_le_bytes());
            }
            Press::Use => out.push(3),
        }
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        Some(match *bytes {
            [0, on @ (0 | 1)] => Press::Walk(on == 1),
            [1, on @ (0 | 1)] => Press::Run(on == 1),
            [2, a, b, c, d] => Press::Turn(i32::from_le_bytes([a, b, c, d])),
            [3] => Press::Use,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Near {
    Key,
    Gate,
    Exit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum Ending {
    None,
    Left,
    Caught,
}

struct Garden {
    grid: Grid,
    world: World,
    walker: Entity,
    warden: Entity,
    lanterns: Option<BTreeSet<Tile>>,
    has_key: bool,
    ending: Ending,
}

fn garden_grid() -> Grid {
    Grid::parse(Legend::new(&CELLS, b'H', TILE_CM).unwrap(), GARDEN).unwrap()
}

impl Garden {
    fn new(lanterns_burn: bool) -> Garden {
        let grid = garden_grid();
        let mut world = World::new();
        noise::register(&mut world);
        world.register::<Mover>();
        world.register::<Stalker>();
        world.register::<Charge>();
        let walker = world.spawn();
        let start = grid.centre(grid.marked("start")[0]);
        world.insert(walker, start).unwrap();
        world.insert(walker, Mover::default()).unwrap();
        world.insert(walker, Charge::full(CANDLE)).unwrap();
        let warden = world.spawn();
        world.insert(warden, grid.centre(WARDEN_START)).unwrap();
        world.insert(warden, Stalker::at(WARDEN_START)).unwrap();
        let range = Fx::from_int(HEARING_CM);
        world.insert(warden, Hearing { range }).unwrap();
        Garden {
            lanterns: lanterns_burn.then(|| light::lit_tiles(&grid, "lantern", LANTERN_REACH_CM)),
            grid,
            world,
            walker,
            warden,
            has_key: false,
            ending: Ending::None,
        }
    }

    fn at(&self, entity: Entity) -> Location {
        *self.world.get(entity).unwrap()
    }

    fn tile(&self, entity: Entity) -> Tile {
        let at = self.at(entity);
        self.grid.tile_at(at.x, at.y)
    }

    fn mover(&self) -> Mover {
        *self.world.get(self.walker).unwrap()
    }

    fn stalker(&self) -> Stalker {
        *self.world.get(self.warden).unwrap()
    }

    fn candle(&self) -> Charge {
        *self.world.get(self.walker).unwrap()
    }

    fn gate_is_shut(&self) -> bool {
        self.grid.blocks_walking(GATE)
    }

    fn near(&self) -> Option<Near> {
        let spot = |what, mark: &str, reach| {
            Spot::tile(what, &self.grid, self.grid.marked(mark)[0], reach)
        };
        let key = Spot {
            half_width_cm: 0,
            ..spot(Near::Key, "key", 90)
        };
        let spots = [
            (!self.has_key).then_some(key),
            self.gate_is_shut()
                .then(|| spot(Near::Gate, "gate", 120).ranked(1)),
            Some(spot(Near::Exit, "exit", 30).ranked(2)),
        ];
        interact::choose(self.at(self.walker), spots.into_iter().flatten())
    }

    fn prompt(&self) -> Option<Prompt> {
        self.near().map(|near| match near {
            Near::Key => Prompt::offer("take the key"),
            Near::Gate if self.has_key => Prompt::offer("unlock the gate"),
            Near::Gate => Prompt::notice("locked"),
            Near::Exit => Prompt::offer("leave"),
        })
    }

    fn press(&mut self, press: Press) {
        let usable = self.prompt().is_some_and(|prompt| prompt.usable);
        let near = self.near();
        let mover = self.world.get_mut::<Mover>(self.walker).unwrap();
        match press {
            Press::Walk(on) => mover.forward = i8::from(on),
            Press::Run(on) => mover.running = on,
            Press::Turn(yaw) => mover.turn(&WALKER, yaw, 0),
            Press::Use if usable => match near {
                Some(Near::Key) => self.has_key = true,
                Some(Near::Gate) => self.grid.set_cell(GATE, b'/').unwrap(),
                Some(Near::Exit) => self.ending = Ending::Left,
                None => {}
            },
            Press::Use => {}
        }
    }
}

impl Sim for Garden {
    type Input = Press;

    fn step(&mut self, tick: u64, inputs: &[InputEvent<Press>], rng: &mut Rng) {
        noise::clear(&mut self.world);
        if self.ending != Ending::None {
            return;
        }
        for event in inputs {
            self.press(event.input);
        }
        let from = self.at(self.walker);
        let mover = self.world.get_mut::<Mover>(self.walker).unwrap();
        let stride = mover.step(&WALKER, &self.grid, from);
        let loudness = Fx::from_int(if mover.running { 3 } else { 1 });
        *self.world.get_mut(self.walker).unwrap() = stride.to;
        if stride.footfall {
            let mut step = Noise::new(stride.to, loudness);
            step.instigator = Some(self.walker);
            noise::emit(&mut self.world, step);
        }
        let candle = self.world.get_mut::<Charge>(self.walker).unwrap();
        let lit = !candle.drain(1);
        noise::hear(&mut self.world, tick);
        let senses = Senses {
            quarry: Quarry { at: stride.to, lit },
            heard: Heard::this_tick(&self.world, self.warden, tick, self.walker),
            shunned_light: self.lanterns.as_ref(),
            drone: None,
        };
        let from = self.at(self.warden);
        let warden = self.world.get_mut::<Stalker>(self.warden).unwrap();
        let report = warden.step(&WARDEN, &self.grid, from, senses, rng);
        *self.world.get_mut(self.warden).unwrap() = report.to;
        if report.caught {
            self.ending = Ending::Caught;
        }
    }

    fn hash_state(&self, hasher: &mut StateHasher) {
        self.world.hash_into(hasher);
        self.grid.hash_changes(hasher);
        hasher.write_bool(self.has_key);
        hasher.write_u8(self.ending as u8);
    }

    fn save_state(&self, parts: &mut Parts) -> Result<(), SaveError> {
        self.world.save(parts)?;
        self.grid.save(parts)?;
        parts.put("garden", &(self.has_key, self.ending))
    }

    fn load_state(&mut self, parts: &mut Parts) -> Result<(), SaveError> {
        self.world.load(parts)?;
        self.grid.load(parts)?;
        (self.has_key, self.ending) = parts.take("garden")?;
        Ok(())
    }
}

const EAST: Press = Press::Turn(9_000);

fn to_the_gate() -> Vec<(u64, Press)> {
    vec![
        (0, EAST),
        (0, Press::Walk(true)),
        (80, Press::Use),
        (120, Press::Use),
        (121, Press::Walk(false)),
    ]
}

fn play(lanterns_burn: bool, presses: &[(u64, Press)], ticks: u64) -> Runner<Garden> {
    let mut runner = Runner::new(Garden::new(lanterns_burn), 4);
    runner.run(&log(presses), ticks);
    runner
}

fn log(presses: &[(u64, Press)]) -> InputLog<Press> {
    let mut log = InputLog::new();
    for (tick, press) in presses {
        log.push(*tick, *press);
    }
    log
}

#[test]
fn the_key_opens_the_gate_and_the_exit_ends_the_game() {
    let mut presses = to_the_gate();
    let runner = play(true, &presses, 60);
    assert_eq!(runner.sim().prompt(), None);
    let runner = play(true, &presses, 80);
    assert_eq!(runner.sim().prompt(), Some(Prompt::offer("take the key")));
    let runner = play(true, &presses, 119);
    assert_eq!(
        runner.sim().prompt(),
        Some(Prompt::offer("unlock the gate"))
    );
    assert!(runner.sim().gate_is_shut());
    let runner = play(true, &presses, 121);
    assert!(!runner.sim().gate_is_shut());
    presses.pop();
    presses.push((280, Press::Use));
    let runner = play(true, &presses, 300);
    assert_eq!(runner.sim().ending, Ending::Left);
}

#[test]
fn the_gate_stays_locked_without_the_key_and_stops_the_walker_at_its_own_width() {
    let runner = play(
        true,
        &[(0, EAST), (0, Press::Walk(true)), (150, Press::Use)],
        400,
    );
    let garden = runner.sim();
    assert_eq!(garden.prompt(), Some(Prompt::notice("locked")));
    assert!(garden.gate_is_shut());
    assert_eq!(garden.at(garden.walker).y, Fx::from_int(5 * TILE_CM - 20));
    assert_eq!(garden.mover().yaw, 9_000);
}

#[test]
fn the_warden_reaches_a_still_walker_only_once_the_gate_is_open() {
    let mut shut = to_the_gate();
    shut.remove(3);
    let runner = play(false, &shut, 6_000);
    assert_eq!(runner.sim().ending, Ending::None);
    assert!(runner.sim().tile(runner.sim().warden).column > GATE.column);
    let runner = play(false, &to_the_gate(), 6_000);
    assert_eq!(runner.sim().ending, Ending::Caught);
}

#[test]
fn a_patrolling_warden_keeps_out_of_the_lantern_light_until_a_loud_noise() {
    let mut runner = Runner::new(Garden::new(true), 11);
    let still = log(&[]);
    let lit = light::lit_tiles(&garden_grid(), "lantern", LANTERN_REACH_CM);
    assert!(lit.contains(&Tile::new(1, 10)) && !lit.contains(&Tile::new(3, 10)));
    let mut visited = BTreeSet::new();
    for _ in 0..3_000 {
        runner.step(&still);
        let garden = runner.sim();
        assert_eq!(garden.stalker().mode, Mode::Patrol);
        visited.insert(garden.tile(garden.warden));
    }
    assert!(visited.len() > 1);
    assert!(visited.is_disjoint(&lit));

    let mode_after = |run: bool| {
        let mut presses = to_the_gate();
        presses.pop();
        presses.extend([(125, Press::Run(run)), (150, Press::Walk(false))]);
        let mut runner = Runner::new(Garden::new(true), 4);
        let log = log(&presses);
        let mut modes = Vec::new();
        for _ in 0..160 {
            runner.step(&log);
            modes.push(runner.sim().stalker().mode);
        }
        modes.contains(&Mode::Investigate)
    };
    assert!(!mode_after(false));
    assert!(mode_after(true));
}

#[test]
fn a_warden_cut_off_from_its_target_gives_up_and_walks_on() {
    let start = Tile::new(4, 10);
    let shut = Tile::new(2, 10);
    let target = Tile::new(1, 10);
    let unlit = BTreeSet::new();
    for shunned_light in [None, Some(&unlit)] {
        for mode in [Mode::Hunt, Mode::Investigate, Mode::Patrol] {
            let mut grid = garden_grid();
            let mut rng = Rng::from_seed(4);
            let mut at = grid.centre(start);
            let mut warden = Stalker {
                mode,
                target,
                facing: Tile::new(3, 10),
                drawn: true,
                ..Stalker::at(start)
            };
            let senses = Senses {
                quarry: Quarry {
                    at: grid.centre(target),
                    lit: mode == Mode::Hunt,
                },
                heard: None,
                shunned_light,
                drone: None,
            };
            for _ in 0..10 {
                at = warden.step(&WARDEN, &grid, at, senses, &mut rng).to;
            }
            assert_eq!((warden.mode, warden.target), (mode, target));
            assert_ne!(at, grid.centre(start));

            grid.set_cell(shut, b'H').unwrap();
            at = warden.step(&WARDEN, &grid, at, senses, &mut rng).to;
            if mode == Mode::Patrol {
                assert_eq!(warden.mode, Mode::Patrol);
                assert!(grid.path(start, warden.target).is_some());
            } else {
                assert_eq!(warden.mode, Mode::Search);
            }
            let mut visited = BTreeSet::new();
            for _ in 0..2_000 {
                at = warden.step(&WARDEN, &grid, at, senses, &mut rng).to;
                visited.insert(grid.tile_at(at.x, at.y));
            }
            assert_eq!(warden.mode, Mode::Patrol);
            assert!(visited.len() > 2, "{mode:?} stayed at {visited:?}");
            assert!(visited.iter().all(|tile| tile.row > shut.row));
        }
    }
}

#[test]
fn the_candle_burns_down_and_an_unlit_walker_is_seen_only_up_close() {
    let garden = garden_grid();
    let warden = garden.centre(Tile::new(4, 8));
    let sees = |column: i32, lit: bool| {
        let at = garden.centre(Tile::new(4, column));
        tickora_play::stalker::sees(
            &garden,
            &WARDEN,
            Tile::new(4, 7),
            warden,
            Quarry { at, lit },
        )
    };
    assert!(sees(5, true), "glass does not block sight");
    assert!(!sees(2, true), "the curtain does");
    assert!(!sees(5, false));
    assert!(!sees(9, true), "nothing is seen behind");
    let runner = play(true, &[], u64::from(CANDLE) - 1);
    assert_eq!(runner.sim().candle().fraction(), (1, CANDLE));
    let runner = play(true, &[], u64::from(CANDLE) + 50);
    assert!(runner.sim().candle().is_empty());
}

#[test]
fn hedges_muffle_by_the_way_round_and_an_open_gate_clears_the_sound() {
    let mut grid = garden_grid();
    let left = grid.centre(Tile::new(1, 4));
    let right = grid.centre(Tile::new(1, 6));
    assert_eq!(
        GridOccluder::new(&grid, HEDGES).occlusion(left, right),
        UNITY
    );
    grid.set_cell(GATE, b'/').unwrap();
    let open = GridOccluder::new(&grid, HEDGES);
    assert_eq!(open.occlusion(left, right), 0);
    let below = grid.centre(Tile::new(4, 4));
    let round_the_corner = open.occlusion(left, below);
    assert!(round_the_corner > HEDGES.blocked_at_least && round_the_corner < UNITY);
}

#[test]
fn a_replay_matches_tick_by_tick_and_an_opened_gate_changes_the_hash() {
    let hashes = |lanterns: bool, presses: &[(u64, Press)]| {
        let saved = InputLog::from_bytes(&log(presses).to_bytes()).unwrap();
        let mut runner = Runner::new(Garden::new(lanterns), 4);
        let mut seen = Vec::new();
        let replay = runner.run_with(&saved, 1_500, |_, hash| seen.push(hash));
        (replay, seen)
    };
    let presses = to_the_gate();
    assert_eq!(hashes(false, &presses), hashes(false, &presses));
    assert_ne!(hashes(false, &presses).0, hashes(true, &presses).0);

    let mut hasher = StateHasher::new();
    let mut garden = Garden::new(true);
    garden.hash_state(&mut hasher);
    let shut = hasher.finish();
    garden.grid.set_cell(GATE, b'/').unwrap();
    let mut hasher = StateHasher::new();
    garden.hash_state(&mut hasher);
    assert_ne!(hasher.finish(), shut);
}

const COMB: &str = "\
HHHHHHHHHHH
H_________H
H_H_H_H_H_H
H_H_H_H_H_H
HHHHHHHHHHH
";

#[test]
fn a_steady_drone_keeps_the_warden_nearer_to_it_and_none_changes_nothing() {
    let far_from = |corner: Tile, picks: u32, hears_it: bool, unlit: Option<&BTreeSet<Tile>>| {
        let legend = Legend::new(&[Cell::wall(b'H'), Cell::open(b'_')], b'H', TILE_CM).unwrap();
        let grid = Grid::parse(legend, COMB).unwrap();
        let tuning = StalkerTuning {
            drone_picks: picks,
            ..WARDEN
        };
        let source = grid.centre(corner);
        let mut rng = Rng::from_seed(8);
        let start = Tile::new(3, 9);
        let mut at = grid.centre(start);
        let mut warden = Stalker::at(start);
        let senses = Senses {
            quarry: Quarry {
                at: grid.centre(Tile::new(0, 0)),
                lit: false,
            },
            heard: None,
            shunned_light: unlit,
            drone: hears_it.then_some(source),
        };
        let mut far = Fx::ZERO;
        for _ in 0..20_000 {
            at = warden.step(&tuning, &grid, at, senses, &mut rng).to;
            far += tickora_play::mover::distance(at, source) * Fx::from_ratio(1, 20_000);
        }
        far
    };
    let corner = Tile::new(3, 9);
    let unlit = BTreeSet::new();
    for shunned in [None, Some(&unlit)] {
        let deaf = far_from(corner, 4, false, shunned);
        assert!(far_from(corner, 4, true, shunned) < deaf);
        assert_eq!(far_from(corner, 0, true, shunned), deaf);
    }
}

#[test]
fn a_drone_is_heard_as_far_as_its_loudness_carries() {
    let mut world = World::new();
    noise::register(&mut world);
    let warden = world.spawn();
    world.insert(warden, Location::default()).unwrap();
    let range = Fx::from_int(1_000);
    world.insert(warden, Hearing { range }).unwrap();
    let hum = |x: i32| {
        let at = Location::new(Fx::from_int(x), Fx::ZERO, Fx::ZERO);
        Noise::new(at, Fx::from_ratio(1, 2))
    };
    let heard = |x: i32| tickora_play::stalker::hears_drone(&world, warden, hum(x));
    assert_eq!(heard(500), Some(hum(500).location));
    assert_eq!(heard(501), None);
}
