use tickora_core::input::InputLog;
use tickora_core::sim::Runner;
use tickora_mine::dream::component::Errand;
use tickora_mine::dream::place::Node;
use tickora_mine::dream::words::Line;
use tickora_mine::dream::{GATE_TICKS, in_the_cage};
use tickora_mine::look;
use tickora_mine::sim::{KNOCK_WARNING_TICKS, WEAK_WARNING_TICKS};
use tickora_mine::{Command, Dream, Mine, Outcome, Start, Tile};
use tickora_render::Scene3;

const MOST_TRIANGLES: usize = 25_000;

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
    let mut night = Night::at(2, |dream| {
        dream.standing_at(pillar.stand, 0, 0).with_a_stand_in()
    });
    let errand = |night: &Night| night.dream().stand_in().expect("she is there").0.errand;
    assert_eq!(errand(&night), Errand::Away);
    night.go(&[Command::Use], 2);
    assert!(night.dream().sleep().woken);
    assert_eq!(errand(&night), Errand::Bell);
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
        assert!(!line.english().is_empty() && !line.spanish().is_empty());
        assert_ne!(line.english(), line.spanish());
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
                let mine = Mine::starting(seed, Start::Dream)
                    .dreaming(Dream::already_in_the_stable)
                    .dreaming(|dream| dream.standing_at(stand, turn * 4_500, 0));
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
