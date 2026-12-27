use tickora_audio::component::{PlaySound, SoundEmitter};
use tickora_core::fx::Fx;
use tickora_core::input::InputLog;
use tickora_core::noise::Noise;
use tickora_core::rng::Rng;
use tickora_core::sim::Runner;
use tickora_mine::grid::{
    FALLEN_ARCH, FALLEN_ROOF, FUEL_CAN, GENERATOR, LIFT, MONSTER, WAY_DOWN, WEAK_ROOF,
};
use tickora_mine::{
    Command, ENTRANCE_WARNING_TICKS, FIRST_BELL_TICKS, GIVE_WAY_TICKS, Grid, LAST_WARNING_TICKS,
    Mine, Mode, Monster, Outcome, Player, ROOF_LOUDNESS, SETTLE_WARNING_TICKS, Start, Tile,
    WEAK_WARNING_TICKS, look, monster, movement, power, sounds,
};

const AHEAD: Command = Command::Move {
    forward: 1,
    right: 0,
};
const STOP: Command = Command::Move {
    forward: 0,
    right: 0,
};
const EAST: Command = Command::Look {
    yaw: 9_000,
    pitch: 0,
};
const WEAK_HALL: &str =
    "##############\n#S....w.....L#\n##############\n#M........G###\n##############\n";
const HELD_HALL: &str = "##########\n#SPM...LG#\n##########\n";
const FALLING_GALLERY: &str = "########\n#Sw.M..#\n#G####L#\n########\n";

struct Game {
    runner: Runner<Mine>,
    log: InputLog<Command>,
}

impl Game {
    fn of(mine: Mine, seed: u64) -> Game {
        Game {
            runner: Runner::new(mine, seed),
            log: InputLog::new(),
        }
    }

    fn on(map: &str) -> Game {
        let grid = Grid::parse(map).unwrap();
        Game::of(Mine::with_grid(grid, Rng::from_seed(1)), 1)
    }

    fn mine(&self) -> &Mine {
        self.runner.sim()
    }

    fn press(&mut self, commands: &[Command]) {
        for command in commands {
            self.log.push(self.runner.tick(), *command);
        }
        self.wait(1);
    }

    fn wait(&mut self, ticks: u64) {
        for _ in 0..ticks {
            self.runner.step(&self.log);
        }
    }

    fn until(&mut self, limit: u64, done: impl Fn(&Game) -> bool) -> bool {
        (0..limit).any(|_| {
            self.wait(1);
            done(self)
        })
    }

    fn tile(&self) -> Tile {
        let at = self.mine().location(self.mine().player());
        self.mine().grid().tile_at(at.x, at.y)
    }

    fn heard(&self, sound: &str) -> bool {
        let id = sounds::sound_bank().id(sound).unwrap();
        self.mine()
            .world()
            .query::<PlaySound>()
            .into_iter()
            .any(|(_, play)| play.sound == id)
    }

    fn loop_gain(&self, sound: &str) -> Fx {
        let id = sounds::sound_bank().id(sound).unwrap();
        self.mine()
            .world()
            .query::<SoundEmitter>()
            .into_iter()
            .filter(|(_, emitter)| emitter.sound == id)
            .map(|(_, emitter)| emitter.gain)
            .fold(Fx::ZERO, Fx::max)
    }

    fn walk_out_of_the_lamp_room(&mut self) {
        self.press(&[EAST, AHEAD]);
        self.wait(75);
        self.press(&[STOP, Command::Use]);
        self.press(&[
            Command::Look {
                yaw: -18_000,
                pitch: 0,
            },
            AHEAD,
        ]);
        self.wait(75);
        self.press(&[EAST]);
        assert!(self.until(600, |game| game.tile().column == 3));
        self.wait(35);
        self.press(&[EAST, Command::Run(true)]);
    }
}

fn weak(grid: &Grid) -> Vec<Tile> {
    grid.marked(WEAK_ROOF)
}

#[test]
fn walking_under_a_weak_roof_only_makes_it_groan() {
    let mut game = Game::on(WEAK_HALL);
    game.press(&[EAST, AHEAD]);
    assert!(game.until(600, |game| game.tile() == Tile::new(1, 6)));
    let mut groans = 0;
    while game.tile() == Tile::new(1, 6) {
        groans += u32::from(game.heard(sounds::ROOF_GROAN));
        assert_eq!(game.mine().prompt(), Some("CRACKED ROOF, DO NOT RUN"));
        game.wait(1);
    }
    game.wait(300);
    assert!(groans >= 2, "{groans}");
    assert!(
        game.mine()
            .roofs()
            .all(|roof| !roof.is_cracking() && !roof.is_fallen())
    );
    assert_eq!(game.mine().outcome(), Outcome::Playing);
}

#[test]
fn running_under_one_cracks_it_and_a_player_who_keeps_going_is_clear() {
    let mut game = Game::on(WEAK_HALL);
    game.press(&[EAST, AHEAD, Command::Run(true)]);
    assert!(game.until(600, |game| game.heard(sounds::ROOF_CRACK)));
    assert_eq!(game.tile(), Tile::new(1, 6));
    assert_eq!(game.mine().prompt(), Some("THE ROOF IS COMING DOWN"));
    game.wait(u64::from(WEAK_WARNING_TICKS) - 1);
    assert_eq!(game.mine().grid().cell(Tile::new(1, 6)), FALLEN_ROOF);
    assert!(game.heard(sounds::ROOF_FALL));
    let loudest = game.mine().world().query::<Noise>();
    assert!(
        loudest
            .into_iter()
            .any(|(_, noise)| noise.loudness == ROOF_LOUDNESS)
    );
    assert_eq!(game.mine().outcome(), Outcome::Playing);
    assert!(!game.mine().hunting_ground().blocks_walking(Tile::new(1, 7)));
    assert!(game.mine().hunting_ground().blocks_walking(Tile::new(1, 6)));
}

#[test]
fn stopping_under_a_cracking_roof_kills_and_a_restart_puts_it_back() {
    let mut game = Game::on(WEAK_HALL);
    game.press(&[EAST, AHEAD, Command::Run(true)]);
    assert!(game.until(600, |game| game.heard(sounds::ROOF_CRACK)));
    game.wait(10);
    game.press(&[STOP]);
    game.wait(u64::from(WEAK_WARNING_TICKS));
    assert_eq!(game.mine().outcome(), Outcome::Crushed);
    game.press(&[Command::Restart]);
    assert_eq!(game.mine().outcome(), Outcome::Playing);
    assert_eq!(game.mine().grid().cell(Tile::new(1, 6)), b'w');
}

#[test]
fn walking_out_from_under_a_cracking_roof_is_always_in_time() {
    let mut game = Game::on(WEAK_HALL);
    game.press(&[EAST, AHEAD, Command::Run(true)]);
    assert!(game.until(600, |game| game.heard(sounds::ROOF_CRACK)));
    game.press(&[Command::Run(false)]);
    game.wait(u64::from(WEAK_WARNING_TICKS) + 5);
    assert_eq!(game.mine().outcome(), Outcome::Playing);
    let at = game.mine().location(game.mine().player());
    assert!(movement::free(game.mine().grid(), at.x, at.y));
}

#[test]
fn a_monster_is_never_inside_the_rubble() {
    for wait in 0..40 {
        let mut game = Game::on(FALLING_GALLERY);
        game.wait(wait);
        game.press(&[EAST, AHEAD, Command::Run(true)]);
        for _ in 0..400 {
            game.wait(1);
            let mine = game.mine();
            let at = mine.location(mine.monster());
            assert!(!mine.grid().blocks_walking(mine.grid().tile_at(at.x, at.y)));
        }
    }
}

#[test]
fn a_prop_knocked_out_at_the_right_moment_pins_the_monster_and_is_heard() {
    let mut game = Game::on(HELD_HALL);
    game.press(&[Command::Use]);
    assert!(game.heard(sounds::PROP_KNOCK));
    let pinned = |game: &Game| {
        let mine = game.mine();
        mine.get::<Monster>(mine.monster()).is_pinned()
    };
    assert!(game.until(90, pinned));
    assert!(game.heard(sounds::ROOF_FALL) && game.heard(sounds::MONSTER_EXHALE));
    assert_eq!(game.loop_gain(sounds::MONSTER_HUNT_LOOP), Fx::ZERO);
    let quiet = u64::from(monster::PINNED_TICKS - monster::STIRS_TICKS);
    assert!(!game.until(quiet - 2, |game| game.heard(sounds::MONSTER_GROWL)));
    assert!(game.until(2, |game| game.heard(sounds::MONSTER_GROWL)));
    let wakes = u64::from(monster::STIRS_TICKS) + 1;
    assert!(game.until(wakes, |game| game.heard(sounds::ROCK_SCRAPE)));
    assert!(!pinned(&game));
    assert!(game.until(60, |game| game.heard(sounds::ROOF_FALL)));
    assert_eq!(game.mine().grid().cell(Tile::new(1, 2)), FALLEN_ROOF);
    assert_eq!(game.mine().outcome(), Outcome::Playing);
}

#[test]
fn everything_stays_in_reach_for_every_combination_of_falls() {
    let whole = Grid::mine();
    let weak = weak(&whole);
    assert_eq!(weak.len(), 7);
    for falls in 0..1 << (weak.len() + 1) {
        let mut grid = Grid::mine();
        for (index, tile) in weak.iter().enumerate() {
            if falls >> index & 1 == 1 {
                grid.set_cell(*tile, FALLEN_ROOF).unwrap();
            }
        }
        if falls >> weak.len() & 1 == 1 {
            grid.set_cell(whole.arch().unwrap(), FALLEN_ARCH).unwrap();
        }
        let ground = grid.hunting_ground();
        let from = whole.start_tile(Start::Underground);
        for mark in [LIFT, GENERATOR, MONSTER, FUEL_CAN] {
            for goal in whole.marked(mark) {
                let beside = goal.neighbours().into_iter().chain([goal]);
                let reached = beside
                    .filter(|tile| !ground.blocks_walking(*tile))
                    .any(|tile| ground.path(from, tile).is_some());
                assert!(reached, "{falls:b} {mark} {goal:?}");
            }
        }
        let open = ground.tiles().filter(|tile| !ground.blocks_walking(*tile));
        for tile in open {
            assert!(
                ground.path(from, tile).is_some(),
                "{falls:b} cuts off {tile:?}"
            );
        }
    }
}

#[test]
fn the_way_in_falls_behind_a_player_who_goes_down_and_the_monster_may_come_up_to_it() {
    let mut game = Game::of(Mine::new(3), 3);
    game.walk_out_of_the_lamp_room();
    let way = game.mine().grid().marked(WAY_DOWN)[0];
    let arch = game.mine().grid().arch().unwrap();
    assert!(game.until(900, |game| game.tile() == way));
    assert!(game.mine().entrance().unwrap().is_cracking());
    assert!(game.mine().hunting_ground().blocks_walking(way));
    game.wait(u64::from(ENTRANCE_WARNING_TICKS));
    assert!(game.mine().entrance().unwrap().is_fallen());
    assert_eq!(game.mine().outcome(), Outcome::Playing);
    assert!(game.mine().grid().blocks_sight(arch));
    assert!(!game.mine().hunting_ground().blocks_walking(way));
    assert!(!game.mine().on_surface());
    assert!(game.until(200, |game| game.heard(sounds::MONSTER_GROWL)));
    let monster: Monster = *game.mine().get(game.mine().monster());
    assert!(matches!(monster.mode, Mode::Patrol | Mode::Investigate));
    assert!(game.loop_gain(sounds::WIND_LOOP) < Fx::from_ratio(1, 8));
}

#[test]
fn the_player_cannot_be_under_the_arch_when_it_falls_even_turning_back_at_a_run() {
    let mut game = Game::of(Mine::new(3), 3);
    game.walk_out_of_the_lamp_room();
    let way = game.mine().grid().marked(WAY_DOWN)[0];
    assert!(game.until(900, |game| game.tile() == way));
    game.press(&[Command::Look {
        yaw: 18_000,
        pitch: 0,
    }]);
    game.wait(300);
    assert_eq!(game.mine().outcome(), Outcome::Playing);
    let arch = game.mine().grid().arch().unwrap();
    assert_eq!(game.tile(), Tile::new(arch.row - 1, arch.column));
}

#[test]
fn a_player_who_never_goes_down_is_called_warned_and_shut_out() {
    let mut game = Game::of(Mine::new(5), 5);
    assert!(game.loop_gain(sounds::STOVE_LOOP) == Fx::ONE);
    let prompts = [
        (FIRST_BELL_TICKS, "THE SHIFT BELL, TAKE A LAMP"),
        (
            SETTLE_WARNING_TICKS,
            "THE WAY IN WILL NOT HOLD, TAKE A LAMP",
        ),
        (GIVE_WAY_TICKS, "THE WAY IN WILL NOT HOLD, TAKE A LAMP"),
    ];
    for (at, text) in prompts {
        game.wait(u64::from(at) - game.runner.tick());
        assert_ne!(game.mine().prompt(), Some(text));
        game.wait(1);
        assert_eq!(game.mine().prompt(), Some(text));
        assert_eq!(game.heard(sounds::SHIFT_BELL), at == FIRST_BELL_TICKS);
    }
    assert_eq!(game.loop_gain(sounds::STOVE_LOOP), Fx::ZERO);
    assert_eq!(game.mine().outcome(), Outcome::Playing);
    game.wait(u64::from(LAST_WARNING_TICKS));
    assert_eq!(game.mine().outcome(), Outcome::ShutOut);
    assert_eq!(
        game.mine().get::<Monster>(game.mine().monster()).mode,
        Mode::Patrol
    );
}

fn row(game: &Game) -> i32 {
    game.tile().row
}

fn on_the_shed_path(steps: u64) -> Game {
    let waited = GIVE_WAY_TICKS - 1_200;
    let mut game = Game::of(Mine::new(5).after_waiting(waited), 5);
    game.walk_out_of_the_lamp_room();
    game.press(&[Command::Run(false)]);
    game.wait(steps);
    game.press(&[STOP]);
    game.wait(u64::from(GIVE_WAY_TICKS - waited) + 1 - game.runner.tick());
    assert!(game.mine().entrance().unwrap().is_cracking());
    game
}

#[test]
fn going_down_in_the_last_warning_never_kills() {
    let mut rows = Vec::new();
    for steps in [0, 60, 120, 180, 240, 300, 360] {
        for delay in (0..=600).step_by(40) {
            for run in [true, false] {
                let mut game = on_the_shed_path(steps);
                let arch = game.mine().grid().arch().unwrap();
                rows.push(row(&game) - arch.row);
                game.wait(delay);
                game.press(&[AHEAD, Command::Run(run)]);
                for _ in 0..800 {
                    let before = game.mine().location(game.mine().player());
                    game.wait(1);
                    let after = game.mine().location(game.mine().player());
                    let moved = movement::distance(before, after);
                    assert!(moved <= Fx::from_int(50), "{steps} {delay} {run} {moved:?}");
                    let above = row(&game) > arch.row;
                    let told_to_stop = game.mine().prompt() == Some("THE ROOF IS COMING DOWN");
                    assert!(!(above && told_to_stop), "{steps} {delay} {run}");
                }
                let outcome = game.mine().outcome();
                assert_ne!(outcome, Outcome::Crushed, "{steps} {delay} {run}");
                assert!(game.mine().entrance().unwrap().is_fallen());
                if run && delay <= 180 {
                    assert_eq!(outcome, Outcome::Playing, "{steps} {delay}");
                }
            }
        }
    }
    assert!(rows.iter().max() >= Some(&6) && rows.iter().min() <= Some(&2));
}

#[test]
fn a_player_who_waits_under_the_arch_or_turns_back_there_is_carried_through() {
    for back in [false, true] {
        let mut game = on_the_shed_path(0);
        let arch = game.mine().grid().arch().unwrap();
        game.press(&[AHEAD]);
        assert!(game.until(900, |game| game.tile() == arch));
        game.wait(20);
        game.press(&[STOP]);
        while game.mine().entrance().unwrap().ticks > 1 {
            game.wait(1);
        }
        if back {
            game.press(&[
                Command::Look {
                    yaw: 18_000,
                    pitch: 0,
                },
                AHEAD,
                Command::Run(true),
            ]);
        }
        assert!(game.until(120, |game| game.mine().entrance().unwrap().is_fallen()));
        assert_eq!(game.mine().outcome(), Outcome::Playing);
        assert_eq!(row(&game), arch.row - 1);
        assert!(game.mine().get::<Player>(game.mine().player()).descended);
        let at = game.mine().location(game.mine().player());
        assert!(movement::free(game.mine().grid(), at.x, at.y));
    }
}

fn view_is_still(game: &mut Game) -> bool {
    (0..120).all(|_| {
        game.wait(1);
        let eye = look::eye(game.mine());
        let camera = look::scene3(game.mine(), game.runner.tick(), eye).camera;
        camera.rotation.pitch == eye.pitch && camera.rotation.yaw == eye.yaw
    })
}

#[test]
fn a_fall_that_ends_the_run_still_settles_and_the_view_comes_to_rest() {
    let mut crushed = Game::on(WEAK_HALL);
    crushed.press(&[EAST, AHEAD, Command::Run(true)]);
    assert!(crushed.until(600, |game| game.heard(sounds::ROOF_CRACK)));
    crushed.press(&[STOP]);
    assert!(crushed.until(200, |game| game.mine().outcome() == Outcome::Crushed));
    let mut shut_out = Game::of(Mine::new(5), 5);
    shut_out.wait(u64::from(GIVE_WAY_TICKS + LAST_WARNING_TICKS) + 1);
    assert_eq!(shut_out.mine().outcome(), Outcome::ShutOut);
    for mut game in [crushed, shut_out] {
        let ended = game.mine().outcome();
        game.wait(60);
        assert!(
            game.mine()
                .roofs()
                .any(|roof| roof.is_fallen() && roof.ticks >= 60)
        );
        assert!(view_is_still(&mut game));
        assert_eq!(game.mine().outcome(), ended);
    }
}

#[test]
fn without_head_movement_a_cracking_roof_leaves_the_view_still() {
    let mut game = Game::on(WEAK_HALL);
    game.press(&[EAST, AHEAD, Command::Run(true)]);
    assert!(game.until(600, |game| game.heard(sounds::ROOF_CRACK)));
    let turns = |game: &Game, head_movement: f64| {
        let (mine, tick) = (game.mine(), game.runner.tick());
        let eye = look::eye(mine);
        let supply = look::Supply::of(true);
        let camera = look::scene3_steadied(mine, tick, eye, supply, head_movement).camera;
        (camera.rotation.pitch - eye.pitch).abs() + (camera.rotation.yaw - eye.yaw).abs()
    };
    let mut most: f64 = 0.0;
    for _ in 0..10 {
        most = most.max(turns(&game, 1.0));
        assert_eq!(turns(&game, 0.0), 0.0);
        game.wait(1);
    }
    assert!(most > 0.0);
}

#[test]
fn a_roof_left_cracking_when_the_run_ends_does_not_shake_the_view() {
    let caught_under_a_crack = (0..300).find_map(|wait| {
        let mut game = Game::on(FALLING_GALLERY);
        game.press(&[Command::Lamp]);
        game.wait(wait);
        game.press(&[EAST, AHEAD, Command::Run(true)]);
        let ended = game.until(600, |game| game.mine().outcome() != Outcome::Playing);
        let caught = game.mine().outcome() == Outcome::Caught;
        let cracking = game.mine().roofs().any(|roof| roof.is_cracking());
        (ended && caught && cracking).then_some(game)
    });
    let mut game = caught_under_a_crack.expect("some wait has the monster catch a runner there");
    assert!(view_is_still(&mut game));
}

#[test]
fn an_underground_start_never_hears_the_shift_bell() {
    let mut game = Game::of(Mine::starting(5, Start::Underground), 5);
    for _ in 0..u64::from(FIRST_BELL_TICKS) + 200 {
        game.wait(1);
        assert!(!game.heard(sounds::SHIFT_BELL));
    }
    assert_eq!(game.mine().waited(), 0);
}

#[test]
fn the_surface_has_its_own_beds_and_the_mine_has_draughts() {
    let above = Game::of(Mine::new(1), 1);
    let below = Game::of(Mine::starting(1, Start::Underground), 1);
    assert_eq!(above.loop_gain(sounds::WIND_LOOP), Fx::ONE);
    assert!(above.loop_gain(sounds::MINE_LOOP) < Fx::from_ratio(1, 4));
    assert_eq!(below.loop_gain(sounds::WIND_LOOP), Fx::ZERO);
    assert_eq!(below.loop_gain(sounds::MINE_LOOP), Fx::ONE);
    let grid = Grid::mine();
    for (row, column) in tickora_mine::grid::DRAUGHTS
        .into_iter()
        .chain(tickora_mine::grid::WET_TILES)
    {
        assert!(
            !grid.blocks_walking(Tile::new(row, column)),
            "{row} {column}"
        );
    }
    assert!(!power::lit_tiles(&grid).is_empty());
}
