use tickora_audio::component::PlaySound;
use tickora_core::hash::StateHasher;
use tickora_core::input::InputLog;
use tickora_core::sim::Runner;
use tickora_mine::component::Player;
use tickora_mine::dream::mare::{self, Stage};
use tickora_mine::dream::place::Node;
use tickora_mine::dream::words::Line;
use tickora_mine::dream::{GATE_TICKS, in_the_cage};
use tickora_mine::sim::{DREAM_AFTER_TICKS, KNOCK_WARNING_TICKS, WEAK_WARNING_TICKS};
use tickora_mine::{Command, Dream, Mine, Outcome, Start, Tile, creature};
use tickora_mine::{look, sounds};
use tickora_play::hunter::Act;
use tickora_render::Scene3;

const MOST_TRIANGLES: usize = 25_000 + creature::MOST_TRIANGLES_NEAR;

struct Night {
    runner: Runner<Mine>,
    log: InputLog<Command>,
}

impl Night {
    fn of(mine: Mine) -> Self {
        Night {
            runner: Runner::new(mine, 1),
            log: InputLog::new(),
        }
    }

    fn at(seed: u64, change: impl FnOnce(Dream) -> Dream) -> Self {
        let mine = Mine::starting(seed, Start::Dream)
            .dreaming(Dream::already_in_the_stable)
            .dreaming(change);
        Night::of(mine)
    }

    fn dream(&self) -> &Dream {
        self.runner.sim().dream().expect("the night is a dream")
    }

    fn heard(&self) -> Vec<String> {
        let played = self.dream().world().query::<PlaySound>();
        let name = |sound| sounds::sound_bank().name(sound).unwrap().to_string();
        played
            .into_iter()
            .map(|(_, played)| name(played.sound))
            .collect()
    }

    fn go(&mut self, commands: &[Command], ticks: u32) {
        for command in commands {
            self.log.push(self.runner.tick(), *command);
        }
        for _ in 0..ticks {
            self.runner.step(&self.log);
        }
    }
}

const AHEAD: Command = Command::Move {
    forward: 1,
    right: 0,
};
const STILL: Command = Command::Move {
    forward: 0,
    right: 0,
};

fn first_gangway(dream: &Dream) -> (usize, Tile, i32) {
    let place = dream.place();
    let index = place
        .links
        .iter()
        .position(|link| link.is_gangway)
        .expect("every layout has gangways");
    let link = &place.links[index];
    let beside = |tile: Tile| {
        tile.neighbours()
            .into_iter()
            .find(|next| place.node_at(*next).is_some())
    };
    let stand = link.tiles.iter().find_map(|tile| beside(*tile)).unwrap();
    let on = stand
        .neighbours()
        .into_iter()
        .find(|next| link.tiles.contains(next))
        .unwrap();
    let ahead = f64::from(stand.row - on.row);
    let aside = f64::from(on.column - stand.column);
    let yaw = (aside.atan2(ahead).to_degrees() * 100.0) as i32;
    (index, stand, yaw)
}

fn at_a_gangway(seed: u64) -> (Night, usize) {
    let plain = Night::at(seed, |dream| dream);
    let (index, stand, yaw) = first_gangway(plain.dream());
    let night = Night::at(seed, |dream| dream.standing_at(stand, yaw, 0));
    (night, index)
}

fn holds(night: &Night, link: usize) -> bool {
    let place = night.dream().place();
    !night
        .dream()
        .grid()
        .blocks_walking(place.links[link].tiles[0])
}

#[test]
fn the_cage_rings_goes_dark_and_opens_by_itself() {
    let mut night = Night::of(Mine::starting(3, Start::Dream));
    assert!(night.dream().is_arriving() && in_the_cage(night.dream()));
    night.go(&[AHEAD, Command::Lamp], 300);
    assert!(night.dream().is_dark() && in_the_cage(night.dream()));
    night.go(&[], 200);
    assert!(!night.dream().is_arriving() && !night.dream().is_dark());
    night.go(&[], 120);
    assert!(!in_the_cage(night.dream()));
}

#[test]
fn a_bell_rings_once() {
    let plain = Night::at(2, |dream| dream);
    let pillar = plain.dream().place().pillars[0];
    let mut night = Night::at(2, |dream| dream.standing_at(pillar.stand, 0, 0));
    assert_eq!(night.dream().line(), Some(Line::RingTheBell));
    night.go(&[Command::Use], 2);
    let rung = |night: &Night| night.dream().bells().filter(|bell| bell.rung).count();
    assert_eq!(rung(&night), 1);
    assert_ne!(night.dream().line(), Some(Line::RingTheBell));
}

#[test]
fn a_bell_wakes_her_and_calls_her_even_early() {
    let plain = Night::at(2, |dream| dream);
    let pillar = plain.dream().place().pillars[0];
    let mut night = Night::at(2, |dream| dream.standing_at(pillar.stand, 0, 0));
    assert_eq!(her(&night).stage, Stage::Asleep);
    night.go(&[Command::Use], 2);
    assert!(night.dream().sleep().woken);
    assert_eq!(her(&night).stage, Stage::Awake);
    assert_eq!(her(&night).hunter.act, Act::Answer);
    assert_eq!(her(&night).hunter.target, pillar.stand);
}

fn her(night: &Night) -> mare::Mare {
    *night.dream().mare().expect("she is there")
}

fn on_the_ledge(columns: i32) -> Night {
    let his = Tile::new(38, 6);
    Night::at(3, |dream| {
        dream
            .standing_at(his, 9_000, 0)
            .with_the_lamp_out()
            .with_the_mare_at(Tile::new(38, 6 + columns), his, Act::Comb)
    })
}

#[test]
fn she_never_sees_him_however_near_he_stands() {
    let mut night = on_the_ledge(3);
    let listening = her(&night).hunter;
    for _ in 0..100 {
        night.go(&[], 1);
        let hunter = her(&night).hunter;
        assert!(!hunter.sees_quarry && hunter.notice == 0);
        assert_ne!(hunter.act.mode(), tickora_play::Mode::Hunt);
    }
    assert_eq!(listening.act, Act::Comb);
    let mut lit = on_the_ledge(8);
    lit.go(&[], 30);
    assert_ne!(her(&lit).hunter.act.mode(), tickora_play::Mode::Hunt);
}

#[test]
fn a_run_near_her_makes_her_scream_and_hunt_and_a_far_one_only_draws_her() {
    let mut near = on_the_ledge(5);
    near.go(&[AHEAD, Command::Run(true)], 45);
    assert_eq!(her(&near).hunter.act.mode(), tickora_play::Mode::Hunt);
    assert!(her(&near).rears > 0);
    let mut far = on_the_ledge(14);
    far.go(
        &[
            Command::Look {
                yaw: 18_000,
                pitch: 0,
            },
            AHEAD,
            Command::Run(true),
        ],
        45,
    );
    assert_eq!(her(&far).hunter.act, Act::Answer);
}

#[test]
fn her_touch_kills() {
    let mut night = on_the_ledge(1);
    night.go(&[], 2);
    if night.dream().outcome() == Outcome::Playing {
        night.go(&[AHEAD], 60);
    }
    assert_eq!(night.dream().outcome(), Outcome::Caught);
}

#[test]
fn she_falls_with_the_gangway_she_stands_on_and_stays_down() {
    let plain = Night::at(4, |dream| dream);
    let (index, stand, yaw) = first_gangway(plain.dream());
    let tiles = plain.dream().place().links[index].tiles.clone();
    let middle = tiles[tiles.len() / 2];
    let mut night = Night::at(4, |dream| {
        dream
            .standing_at(stand, yaw, 0)
            .with_the_lamp_out()
            .with_the_mare_at(middle, stand, Act::Comb)
            .with_gangway_down(index, 0)
    });
    assert_eq!(her(&night).stage, Stage::Fallen);
    assert!(night.dream().beast_fell());
    let at = night.dream().mare_location();
    night.go(&[Command::Lamp], 400);
    assert_eq!(night.dream().mare_location(), at);
    assert_eq!(her(&night).stage, Stage::Fallen);
    assert_eq!(night.dream().outcome(), Outcome::Playing);
}

#[test]
fn the_same_seed_gives_the_same_night() {
    let hash = |seed: u64| {
        let plain = Night::at(seed, |dream| dream);
        let bell = plain.dream().place().pillars[0].stand;
        let mut night = Night::at(seed, |dream| dream.standing_at(bell, 0, 0));
        night.go(&[Command::Use], 900);
        (night.runner.state_hash(), her(&night).hunter.target)
    };
    assert_eq!(hash(7), hash(7));
    assert_ne!(hash(7).0, hash(8).0);
}

#[test]
fn a_knocked_prop_drops_the_gangway_after_a_warning() {
    let (mut night, gangway) = at_a_gangway(4);
    assert_eq!(night.dream().line(), Some(Line::KnockThePropOut));
    night.go(&[Command::Use], KNOCK_WARNING_TICKS - 5);
    assert!(holds(&night, gangway));
    night.go(&[], 10);
    assert!(!holds(&night, gangway));
    assert_eq!(night.dream().outcome(), Outcome::Playing);
}

#[test]
fn a_gangway_bears_a_walk_and_not_a_run() {
    let (mut walker, gangway) = at_a_gangway(4);
    walker.go(&[AHEAD], 60);
    walker.go(&[STILL], WEAK_WARNING_TICKS + 60);
    assert!(holds(&walker, gangway));
    let (mut runner, gangway) = at_a_gangway(4);
    runner.go(&[AHEAD, Command::Run(true)], 40);
    runner.go(&[STILL], WEAK_WARNING_TICKS + 60);
    assert!(!holds(&runner, gangway));
    assert_eq!(runner.dream().outcome(), Outcome::Fallen);
}

#[test]
fn whoever_falls_wakes_in_the_stable_of_the_same_dream() {
    let (mut night, _) = at_a_gangway(4);
    night.go(&[AHEAD, Command::Run(true)], 40);
    night.go(&[STILL], WEAK_WARNING_TICKS + 60);
    assert_eq!(night.runner.sim().story(), Outcome::Fallen);
    let layout = night.dream().place().links.clone();
    night.go(&[Command::Restart], 2);
    let dream = night.dream();
    assert_eq!(dream.outcome(), Outcome::Playing);
    assert_eq!(dream.player_tile().row, dream.place().stable().row);
    assert_eq!(dream.place().links, layout);
    assert_eq!(dream.sleep().deaths, 1);
    assert!(!dream.is_arriving() && dream.gangways().all(|state| state.fall.is_propped()));
}

#[test]
fn beginning_again_leaves_the_dream_and_restarting_does_not() {
    let boarded = || Night::of(Mine::starting(1, Start::Surface).escaped());
    let mut night = boarded();
    night.go(&[], DREAM_AFTER_TICKS as u32 + 1);
    assert!(night.runner.sim().dream().is_some());
    night.go(&[Command::Restart], 1);
    assert!(night.runner.sim().dream().is_some());
    night.go(&[Command::Begin, AHEAD], 1);
    let mine = night.runner.sim();
    assert!(mine.dream().is_none() && mine.on_surface() && !mine.has_lamp());
    assert_eq!(mine.story(), Outcome::Playing);
    let player: &Player = mine.get(mine.player());
    assert_eq!(player.forward, 1);

    let mut asleep = Night::at(1, |dream| dream);
    asleep.go(&[Command::Begin], 1);
    assert!(asleep.dream().is_arriving());
}

#[test]
fn the_shutter_he_wakes_with_is_part_of_the_state() {
    let hash = |dream: Dream| {
        let mut hasher = StateHasher::new();
        dream.hash_state(&mut hasher);
        hasher.finish()
    };
    let open = || Dream::new(5, 1_000, false);
    let shut = Dream::new(5, 1_000, true);
    assert_eq!(hash(open()), hash(open()));
    assert_ne!(hash(open().with_the_shutter(true)), hash(shut));
}

#[test]
fn the_gate_can_be_left_and_taken_up_again() {
    let crank = Night::at(5, |dream| dream).dream().place().crank();
    let mut night = Night::at(5, |dream| dream.standing_at(crank, 0, 0));
    night.go(&[Command::Hold(true)], 200);
    let wound = night.dream().gate().wound;
    assert!(wound > 100 && wound < 200, "{wound}");
    night.go(&[Command::Hold(false)], 100);
    assert!(night.dream().gate().wound - wound <= 1);
    night.go(&[Command::Hold(true)], GATE_TICKS + 100);
    assert!(night.dream().gate_is_open());
}

#[test]
fn no_layout_has_a_dead_end_and_a_seed_always_draws_the_same() {
    for seed in 0..1_000 {
        let mine = Mine::starting(seed, Start::Dream);
        let place = mine.dream().unwrap().place();
        let from = place.grid.walking_distances(place.crank());
        let reached = |tile: Tile| place.grid.distance_in(&from, tile).is_some();
        assert!(reached(place.start()) && reached(place.stable()));
        assert!(place.pillars.iter().all(|pillar| reached(pillar.stand)));
        let rock = |tile: Tile| {
            place
                .link_at(tile)
                .is_some_and(|link| place.links[link].is_gangway)
        };
        let bare = place.grid.closed_off(b'#', rock).unwrap();
        let from = bare.walking_distances(place.crank());
        assert!(
            place
                .pillars
                .iter()
                .all(|pillar| bare.distance_in(&from, pillar.stand).is_some()),
            "seed {seed} leaves a pillar alone once every gangway is down"
        );
        assert_eq!(place.node_at(place.crank()), Some(Node::GateLedge));
        let again = Mine::starting(seed, Start::Dream);
        assert_eq!(again.dream().unwrap().place().links, place.links);
    }
}

#[test]
fn every_line_is_said_in_english_and_in_spanish() {
    for line in Line::ALL {
        assert!(!line.words().english.is_empty() && !line.words().spanish.is_empty());
        assert_ne!(line.words().english, line.words().spanish);
    }
}

fn triangles(scene: &Scene3) -> usize {
    scene
        .instances
        .iter()
        .flat_map(|instance| &instance.mesh.primitives)
        .map(|primitive| primitive.indices.len() / 3)
        .sum()
}

#[test]
fn no_view_of_the_dream_is_too_heavy() {
    let mut heaviest = (0, String::new());
    for seed in 0..12 {
        let plain = Night::at(seed, |dream| dream);
        let place = plain.dream().place().clone();
        let mut stands: Vec<Tile> = place.pillars.iter().map(|pillar| pillar.stand).collect();
        stands.extend([place.start(), place.stable(), place.lair(), place.crank()]);
        stands.extend([Tile::new(41, 12), Tile::new(38, 12), Tile::new(38, 5)]);
        for stand in stands {
            for turn in 0..8 {
                let step = [
                    (-2, 0),
                    (-1, 1),
                    (0, 1),
                    (1, 1),
                    (2, 0),
                    (1, -1),
                    (0, -1),
                    (-1, -1),
                ];
                let (down, right) = step[turn as usize];
                let beside = Tile::new(stand.row + down, stand.column + right);
                let hers = if plain.dream().grid().blocks_walking(beside) {
                    stand
                } else {
                    beside
                };
                let mine = Mine::starting(seed, Start::Dream)
                    .dreaming(Dream::already_in_the_stable)
                    .dreaming(|dream| dream.standing_at(stand, turn * 4_500, 0))
                    .dreaming(|dream| dream.with_the_mare_at(hers, stand, Act::Comb));
                let scene = look::scene3(&mine, 40, look::eye(&mine));
                let triangles = triangles(&scene);
                if triangles > heaviest.0 {
                    heaviest = (triangles, format!("seed {seed} {stand:?} turn {turn}"));
                }
            }
        }
    }
    println!("heaviest view: {heaviest:?}");
    assert!(heaviest.0 < MOST_TRIANGLES, "{heaviest:?}");
}

#[test]
fn each_way_of_winning_has_its_own_words_picture_and_sounds() {
    use tickora_mine::dream::LAST_PICTURE_TICKS;
    use tickora_mine::words::{SHE_FELL, SHE_FOLLOWED};
    use tickora_mine::{Mine, Start, look};

    let ended = |beast_fell: bool| {
        let mine = Mine::starting(3, Start::Dream).dreaming(|dream| dream.won(beast_fell));
        let ending = mine.dream().expect("he dreams").ending();
        let shown = |tick: u64| {
            let scene = look::scene3(&mine, tick, look::eye(&mine));
            let count = |name: &str| {
                let named = |instance: &&tickora_render::MeshInstance| instance.mesh.name == name;
                scene.instances.iter().filter(named).count()
            };
            [
                count("dream_dropped_halter"),
                count("dream_hoof_mark"),
                count("rack_lantern"),
            ]
        };
        let before = shown(LAST_PICTURE_TICKS - 1);
        let after = shown(LAST_PICTURE_TICKS);
        let mut night = Night::of(mine);
        let mut heard = Vec::new();
        for _ in 0..900 {
            night.go(&[], 1);
            heard.extend(night.heard());
        }
        (ending, before, after, heard)
    };
    let (words, before, after, heard) = ended(true);
    assert_eq!(words, Some(SHE_FELL));
    assert_eq!(before, [0, 0, 0]);
    assert_eq!(after[..2], [0, 0]);
    assert!(after[2] > 0);
    assert!(heard.is_empty(), "{heard:?}");
    let (words, before, after, heard) = ended(false);
    assert_eq!(words, Some(SHE_FOLLOWED));
    assert_eq!(before, [0, 0, 0]);
    assert!(after[0] == 1 && after[1] > 4 && after[2] > 0, "{after:?}");
    assert_eq!(heard.iter().filter(|name| *name == "mare_step").count(), 12);
    assert_eq!(heard.last().map(String::as_str), Some("mare_snort"));
}
