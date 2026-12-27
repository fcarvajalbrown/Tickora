use std::collections::BTreeSet;

use tickora_core::ecs::Component;
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_core::rng::Rng;
use tickora_play::hunter::WORDS_OF_A_TREE;
use tickora_play::{
    Act, Area, Branch, Brief, Burden, Cell, Director, DirectorTuning, Fact, Grid, HUNTER_TREE,
    HUNTER_TREE_TEXT, Heard, Hunter, HunterTuning, Legend, Lesson, Mind, Mode, Order, Pace, Quarry,
    Scene, Senses, StalkerTuning, Temper, Tile, Tree, Trick, Tricks, read_tree,
};

const CELLS: [Cell; 2] = [Cell::wall(b'#'), Cell::open(b'.')];
const HALLS: &str = "\
#################
#...............#
#.###.#####.###.#
#.###.#####.###.#
#...............#
#.###.#####.###.#
#.#...#.........#
#.#.###.###.#####
#...............#
#################
";
const LOFT: Tile = Tile::new(6, 3);
const FAR: Tile = Tile::new(1, 15);
const LIFT: Tile = Tile::new(8, 15);

const TEMPER: Temper = Temper {
    patrol_cm_per_tick: Fx::from_int(4),
    wait_ticks: 30,
    search_ticks: 60,
};
const TUNING: HunterTuning = HunterTuning {
    body: StalkerTuning {
        shy: TEMPER,
        bold: TEMPER,
        investigate_cm_per_tick: Fx::from_int(5),
        hunt_cm_per_tick: Fx::from_int(6),
        stride_cm: 100,
        catch_cm: 60,
        sight_lit_cm: 1_500,
        sight_dark_cm: 150,
        sight_cosine_squared: (1, 4),
        loud: Fx::from_int(2),
        turn_ticks: 20,
        prowl_picks: 1,
        drone_picks: 0,
    },
    notice_full: 20,
    notice_near_cm: 200,
    notice_fades: 2,
    ear_hunts_cm: 0,
    search_spots: 2,
    comb_tiles: 5,
    listen_ticks: 40,
    sweep_spots: 2,
    lurk_ticks: 200,
    stay_tiles: 2,
    stay_ticks: 600,
    leave_tiles: 6,
    clear_tiles: 2,
    burden: Burden {
        pinned_ticks: 120,
        reach_cm: 40,
        backs_cm_per_tick: Fx::from_int(4),
    },
};
const PACE: Pace = Pace {
    quiet_ticks: 300,
    again_ticks: 100,
};
const PLAN: DirectorTuning = DirectorTuning {
    menace_most: 400,
    hunted_per_tick: 4,
    felt_per_tick: 1,
    eased_per_tick: 1,
    felt_tiles: 3,
    relax_ticks: 500,
    away_tiles: 8,
    shy: PACE,
    bold: PACE,
    ring_tiles: (3, 7),
    area_tiles: 2,
    clear_tiles: 2,
    shakes_to_comb: 1,
    shakes_to_turn_back: 2,
    turn_back_ticks: 100,
};

struct Halls {
    tuning: HunterTuning,
    grid: Grid,
    hunter: Hunter,
    director: Director,
    at: Location,
    quarry: Location,
    lit: bool,
    noise: Option<Heard>,
    lamplight: Option<BTreeSet<Tile>>,
    milestone: bool,
    tree: Option<Branch<Fact, Act>>,
    rng: Rng,
}

impl Halls {
    fn new(hunter: Tile, quarry: Tile) -> Halls {
        let legend = Legend::new(&CELLS, b'#', 200).unwrap();
        let grid = Grid::parse(legend, HALLS).unwrap();
        Halls {
            tuning: TUNING,
            hunter: Hunter::at(hunter),
            director: Director::default(),
            at: grid.centre(hunter),
            quarry: grid.centre(quarry),
            grid,
            lit: false,
            noise: None,
            lamplight: None,
            milestone: false,
            tree: None,
            rng: Rng::from_seed(5),
        }
    }

    fn tile(&self) -> Tile {
        self.grid.tile_at(self.at.x, self.at.y)
    }

    fn quarry_tile(&self) -> Tile {
        self.grid.tile_at(self.quarry.x, self.quarry.y)
    }

    fn step(&mut self) -> bool {
        let order = self.director.direct(
            &PLAN,
            &self.grid,
            Scene {
                hunter: self.tile(),
                quarry: self.quarry_tile(),
                hunting: self.hunter.mode() == Mode::Hunt,
                in_view: false,
                shy: self.lamplight.is_some(),
                milestone: self.milestone,
                clear: &[LIFT],
            },
            &mut self.rng,
        );
        self.follow(order, self.director.tricks)
    }

    fn follow(&mut self, order: Option<Order>, tricks: Tricks) -> bool {
        let senses = Senses {
            quarry: Quarry {
                at: self.quarry,
                lit: self.lit,
            },
            heard: self.noise.take(),
            shunned_light: self.lamplight.as_ref(),
            drone: None,
        };
        let brief = Brief {
            order,
            tricks,
            clear: &[LIFT],
        };
        let tree = self.tree.as_ref().map_or(Tree::ReadyMade, Tree::Read);
        let mind = Mind {
            tuning: &self.tuning,
            tree,
        };
        let (grid, at, rng) = (&self.grid, self.at, &mut self.rng);
        let (report, lesson) = self.hunter.step_as(mind, grid, at, senses, brief, rng);
        self.director.learn(&PLAN, lesson);
        self.at = report.to;
        report.caught
    }

    fn hash(&self) -> u64 {
        let mut hasher = StateHasher::new();
        self.hunter.hash_into(&mut hasher);
        self.director.hash_into(&mut hasher);
        hasher.finish()
    }
}

fn noise_at(grid: &Grid, tile: Tile, loudness: i32) -> Option<Heard> {
    Some(Heard {
        at: grid.centre(tile),
        loudness: Fx::from_int(loudness),
    })
}

#[test]
fn the_same_seed_gives_the_same_hunt() {
    let play = || {
        let mut halls = Halls::new(FAR, LOFT);
        (0..4_000)
            .map(|tick| {
                halls.lit = tick % 900 > 500;
                halls.step();
                halls.hash()
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(play(), play());
}

#[test]
fn a_pinned_hunter_takes_only_who_touches_it_then_backs_out_away_from_him() {
    let under = Tile::new(1, 8);
    let mut halls = Halls::new(under, Tile::new(1, 9));
    halls.lit = true;
    halls.hunter.act = Act::Chase;
    let lesson = halls.hunter.pin(&TUNING, under);
    assert_eq!(lesson.shaken_at, Some(under));
    assert_eq!(halls.hunter.pin(&TUNING, under), Lesson::default());
    for tick in 0..TUNING.burden.pinned_ticks {
        assert_eq!(halls.hunter.act, Act::Pinned, "{tick}");
        halls.noise = noise_at(&halls.grid, FAR, 9);
        assert!(!halls.step());
        assert_eq!(halls.tile(), under);
    }
    let mut touched = halls.hunter;
    let near = Location::new(
        halls.at.x + Fx::from_int(TUNING.burden.reach_cm - 1),
        halls.at.y,
        halls.at.z,
    );
    let far = std::mem::replace(&mut halls.quarry, near);
    assert!(halls.step());
    std::mem::swap(&mut halls.hunter, &mut touched);
    halls.at = halls.grid.centre(under);
    halls.quarry = far;
    while halls.hunter.act == Act::BackOut {
        assert!(!halls.step());
    }
    assert_eq!(halls.tile(), Tile::new(1, 7));
    assert_eq!(halls.hunter.act, Act::Comb);
}

#[test]
fn a_calm_hunter_learns_nothing_from_a_roof_and_one_without_the_rule_is_never_pinned() {
    let mut calm = Hunter::at(LOFT);
    assert_eq!(calm.pin(&TUNING, LOFT), Lesson::default());
    assert!(calm.is_burdened());
    let without = HunterTuning {
        burden: Burden::NONE,
        ..TUNING
    };
    let mut free = Hunter::at(LOFT);
    free.pin(&without, LOFT);
    assert_eq!(free, Hunter::at(LOFT));
}

#[test]
fn an_ear_that_hunts_chases_a_near_noise_and_only_answers_a_far_one() {
    let act = |ear_hunts_cm: i32, noise: Tile| {
        let mut halls = Halls::new(Tile::new(1, 1), FAR);
        halls.tuning.ear_hunts_cm = ear_hunts_cm;
        halls.noise = noise_at(&halls.grid, noise, 1);
        halls.follow(None, Tricks::NONE);
        assert!(!halls.hunter.sees_quarry);
        (halls.hunter.mode(), halls.hunter.target)
    };
    let (near, far) = (Tile::new(1, 4), Tile::new(1, 12));
    assert_eq!(act(900, near), (Mode::Hunt, near));
    assert_ne!(act(900, far).0, Mode::Hunt);
    assert_ne!(act(0, near).0, Mode::Hunt);
}

#[test]
fn a_glimpse_is_not_a_hunt_and_a_long_look_is() {
    let mut halls = Halls::new(Tile::new(1, 1), Tile::new(1, 7));
    halls.hunter.facing = Tile::new(1, 2);
    halls.lit = true;
    for _ in 0..TUNING.notice_full - 1 {
        halls.follow(None, Tricks::NONE);
        halls.hunter.facing = Tile::new(1, 2);
        assert_ne!(halls.hunter.mode(), Mode::Hunt);
    }
    halls.follow(None, Tricks::NONE);
    assert_eq!(halls.hunter.act, Act::Chase);
}

#[test]
fn it_goes_where_it_was_sent_and_never_learns_where_the_quarry_is() {
    let order = Some(Order::Sweep(Area {
        centre: Tile::new(8, 5),
        tiles: 2,
    }));
    let track = |quarry: Tile| {
        let mut halls = Halls::new(FAR, quarry);
        let mut way = Vec::new();
        while way.len() < 2_000 {
            halls.follow(order, Tricks::NONE);
            if halls.hunter.notice > 0 {
                break;
            }
            way.push(halls.at);
        }
        way
    };
    let ways = [LOFT, Tile::new(1, 1), Tile::new(3, 1)].map(track);
    for way in &ways {
        let shared = way.len().min(ways[0].len());
        assert!(shared > 500, "it met the quarry after {shared} ticks");
        assert!(way[..shared] == ways[0][..shared]);
    }
    let grid = Halls::new(FAR, LOFT).grid;
    let nearest = ways[0]
        .iter()
        .map(|at| grid.tile_at(at.x, at.y))
        .map(|tile| tile.row.abs_diff(8) + tile.column.abs_diff(5))
        .min();
    assert!(nearest.unwrap() <= 2);
}

#[test]
fn an_area_leaves_out_what_is_near_the_quarry_and_what_is_near_the_lift() {
    for seed in 0..60 {
        let mut halls = Halls::new(FAR, Tile::new(8, 9));
        halls.rng = Rng::from_seed(seed);
        let quarry = halls.quarry_tile();
        let scene = Scene {
            hunter: FAR,
            quarry,
            hunting: false,
            in_view: false,
            shy: false,
            milestone: false,
            clear: &[LIFT],
        };
        let order = (0..=PACE.quiet_ticks)
            .find_map(|_| {
                halls
                    .director
                    .direct(&PLAN, &halls.grid, scene, &mut halls.rng)
            })
            .expect("quiet for long enough");
        let Order::Sweep(area) = order else {
            panic!("{order:?}");
        };
        let tiles = halls
            .grid
            .distance_in(&halls.grid.walking_distances(quarry), area.centre);
        assert!(tiles.is_some_and(|tiles| (3..=7).contains(&tiles)));
        assert!(area.centre.row.abs_diff(8) + area.centre.column.abs_diff(15) > 2);
    }
}

#[test]
fn enough_menace_calls_it_off_but_never_during_a_hunt() {
    let mut halls = Halls::new(Tile::new(1, 1), Tile::new(1, 2));
    let scene = |hunting| Scene {
        hunter: Tile::new(1, 1),
        quarry: Tile::new(1, 2),
        hunting,
        in_view: true,
        shy: false,
        milestone: false,
        clear: &[],
    };
    for _ in 0..1_000 {
        let order = halls
            .director
            .direct(&PLAN, &halls.grid, scene(true), &mut halls.rng);
        assert_eq!(order, None);
    }
    let order = halls
        .director
        .direct(&PLAN, &halls.grid, scene(false), &mut halls.rng);
    let Some(Order::Withdraw(tile)) = order else {
        panic!("{order:?}");
    };
    let from = halls.grid.walking_distances(Tile::new(1, 2));
    assert!(halls.grid.distance_in(&from, tile).unwrap() >= PLAN.away_tiles);
}

#[test]
fn tricks_come_from_being_shaken_off_and_from_milestones() {
    let mut director = Director::default();
    let shaken = Lesson {
        shaken_at: Some(LOFT),
        order_done: false,
    };
    director.learn(&PLAN, Lesson::default());
    assert_eq!(director.tricks, Tricks::NONE);
    director.learn(&PLAN, shaken);
    assert_eq!(director.tricks, Tricks::NONE.with(Trick::Comb));
    assert_eq!(director.back_to, None);
    director.learn(&PLAN, shaken);
    assert!(director.tricks.has(Trick::TurnBack) && !director.tricks.has(Trick::Lurk));
    assert_eq!(director.back_to, Some(LOFT));
    let mut halls = Halls::new(FAR, LOFT);
    halls.milestone = true;
    halls.step();
    assert!(halls.director.tricks.has(Trick::Lurk));
}

#[test]
fn it_combs_only_once_it_has_learned_to() {
    let spots = |tricks: Tricks| {
        let mut halls = Halls::new(Tile::new(1, 1), Tile::new(1, 7));
        halls.hunter.facing = Tile::new(1, 2);
        halls.lit = true;
        while halls.hunter.mode() != Mode::Hunt {
            halls.follow(None, tricks);
            halls.hunter.facing = Tile::new(1, 2);
        }
        halls.quarry = halls.grid.centre(LIFT);
        halls.lit = false;
        let mut ticks = 0;
        for _ in 0..4_000 {
            halls.follow(None, tricks);
            ticks += u32::from(halls.hunter.act == Act::Comb);
        }
        ticks
    };
    let (simple, learned) = (spots(Tricks::NONE), spots(Tricks::NONE.with(Trick::Comb)));
    assert!(simple >= 59 && learned > simple * 2, "{simple} {learned}");
}

#[test]
fn the_ready_made_tree_reads_the_same_as_text_and_in_rust() {
    let in_rust = Branch::of(&HUNTER_TREE);
    assert_eq!(read_tree(HUNTER_TREE_TEXT), Ok(in_rust.clone()));
    assert_eq!(in_rust.write(&WORDS_OF_A_TREE), HUNTER_TREE_TEXT);
    let play = |tree: Option<Branch<Fact, Act>>| {
        let mut halls = Halls::new(FAR, LOFT);
        halls.tree = tree;
        let mut hasher = StateHasher::new();
        for tick in 0..4_000 {
            halls.lit = tick % 900 > 500;
            halls.step();
            hasher.write_u64(halls.hash());
        }
        hasher.finish()
    };
    assert_eq!(play(read_tree(HUNTER_TREE_TEXT).ok()), play(None));
}

#[test]
fn a_tree_that_a_maker_changed_changes_what_the_hunter_does() {
    let never_combs = HUNTER_TREE_TEXT.replace("  ask has_lost_it\n    do comb\n", "");
    let never_combs = read_tree(&never_combs).unwrap();
    let combed = |tree: Option<Branch<Fact, Act>>| {
        let tricks = Tricks::NONE.with(Trick::Comb);
        let mut halls = Halls::new(Tile::new(1, 1), Tile::new(1, 7));
        halls.tree = tree;
        halls.hunter.facing = Tile::new(1, 2);
        halls.lit = true;
        while halls.hunter.mode() != Mode::Hunt {
            halls.follow(None, tricks);
            halls.hunter.facing = Tile::new(1, 2);
        }
        halls.quarry = halls.grid.centre(LIFT);
        halls.lit = false;
        let mut ticks = 0;
        for _ in 0..4_000 {
            halls.follow(None, tricks);
            ticks += u32::from(halls.hunter.act == Act::Comb);
        }
        ticks
    };
    assert!(combed(None) > 100);
    assert_eq!(combed(Some(never_combs)), 0);
}

#[test]
fn a_mistake_in_a_hunters_tree_names_the_line_and_the_words_it_knows() {
    let text = HUNTER_TREE_TEXT.replace("do comb", "do search");
    let found = read_tree(&text).unwrap_err().to_string();
    assert!(found.starts_with("line 17: no act is called \"search\"; the acts are prowl, "));
    assert!(found.ends_with(", comb, track, chase"), "{found}");
}

#[test]
fn it_leaves_every_place_in_time_unless_it_senses_the_quarry() {
    let all = Trick::ALL.into_iter().fold(Tricks::NONE, Tricks::with);
    for seed in 0..40 {
        let mut halls = Halls::new(FAR, LOFT);
        halls.rng = Rng::from_seed(seed);
        halls.director.tricks = all;
        let (mut post, mut stayed) = (halls.tile(), 0);
        for tick in 0..12_000 {
            if tick % 700 == 0 {
                halls.noise = noise_at(&halls.grid, Tile::new(8, 8), 3);
            }
            halls.step();
            let here = halls.tile();
            if here.row.abs_diff(post.row) + here.column.abs_diff(post.column) > TUNING.stay_tiles
                || halls.hunter.mode() == Mode::Hunt
            {
                (post, stayed) = (here, 0);
            }
            stayed += 1;
            let most = TUNING.stay_ticks + TUNING.lurk_ticks + 400;
            assert!(stayed <= most, "seed {seed} tick {tick} at {here:?}");
        }
    }
}

#[test]
fn it_moves_only_by_walking() {
    let mut halls = Halls::new(FAR, LOFT);
    let most = TUNING.body.hunt_cm_per_tick.to_f64() + 1e-6;
    for tick in 0..20_000 {
        halls.lit = tick % 1_500 > 900;
        let before = halls.at;
        halls.step();
        let moved = (halls.at.x - before.x)
            .to_f64()
            .hypot((halls.at.y - before.y).to_f64());
        assert!(moved <= most, "{moved} at {tick}");
        assert!(!halls.grid.blocks_walking(halls.tile()));
    }
}

#[test]
fn in_lamplight_quiet_noise_is_ignored_and_prowling_keeps_to_the_dark() {
    let mut halls = Halls::new(Tile::new(8, 1), Tile::new(1, 8));
    let light: BTreeSet<Tile> = (3..=9).map(|column| Tile::new(4, column)).collect();
    halls.lamplight = Some(light.clone());
    for _ in 0..3_000 {
        halls.noise = noise_at(&halls.grid, Tile::new(1, 8), 1);
        halls.follow(None, Tricks::NONE);
        assert_eq!(halls.hunter.act, Act::Prowl);
        assert!(halls.hunter.drawn || !light.contains(&halls.tile()));
    }
    halls.noise = noise_at(&halls.grid, Tile::new(1, 8), 2);
    halls.follow(None, Tricks::NONE);
    assert_eq!(halls.hunter.act, Act::Answer);
}

#[test]
fn the_starter_ships_the_ready_made_tree_for_a_maker_to_copy() {
    let shipped = include_str!("../../../templates/starter/assets/trees/hunter.tree");
    assert_eq!(shipped, HUNTER_TREE_TEXT);
}
