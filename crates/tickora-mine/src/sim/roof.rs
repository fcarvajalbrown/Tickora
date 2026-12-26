use tickora_core::ecs::{Entity, World};
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_play::collapse::Stage;
use tickora_play::mover::{approach, clear_of};
use tickora_play::{Collapse, CollapseTuning, Spot};

use super::{Mine, grounded, place, put};
use crate::component::{Monster, Outcome, Player};
use crate::grid::{FALLEN_ARCH, FALLEN_ROOF, Grid, PROPPED_ROOF, Tile, WEAK_ROOF};
use crate::words::Words;
use crate::{monster, movement, power, sounds};

pub const ROOF_LOUDNESS: Fx = Fx::from_int(3);
pub const WEAK_WARNING_TICKS: u32 = 90;
pub const ENTRANCE_WARNING_TICKS: u32 = 30;
pub const LAST_WARNING_TICKS: u32 = 600;
pub const SETTLE_TICKS: u32 = 600;
pub const WEAK_ROOF_NOTICE_CM: i32 = 120;
const CARRY_CM_PER_TICK: Fx = Fx::from_int(12);
const ANSWER_TICKS: u32 = 150;
const ANSWER_FROM_CM: i32 = 2_000;
const WEAK: CollapseTuning = CollapseTuning {
    fallen_cell: FALLEN_ROOF,
    settle_ticks: SETTLE_TICKS,
};
const ENTRANCE: CollapseTuning = CollapseTuning {
    fallen_cell: FALLEN_ARCH,
    settle_ticks: SETTLE_TICKS,
};

pub(super) fn stand_roofs(world: &mut World, grid: &Grid) -> Vec<Entity> {
    let bare = grid
        .marked(WEAK_ROOF)
        .into_iter()
        .filter(|tile| !grid.has_mark(*tile, PROPPED_ROOF));
    let propped = grid.marked(PROPPED_ROOF).into_iter();
    bare.chain(grid.arch())
        .map(Collapse::standing)
        .chain(propped.map(Collapse::propped))
        .map(|state| {
            let roof = place(world, grounded(grid, grid.centre(state.tile)));
            put(world, roof, state);
            roof
        })
        .collect()
}

impl Mine {
    pub fn roofs(&self) -> impl Iterator<Item = &Collapse> + '_ {
        self.roofs.iter().map(|roof| self.get::<Collapse>(*roof))
    }

    pub fn with_fallen_roof(mut self, tile: Tile, ticks_ago: u32) -> Self {
        let fallen = if self.grid.arch() == Some(tile) {
            FALLEN_ARCH
        } else {
            FALLEN_ROOF
        };
        for roof in self.roofs.clone() {
            if self.get::<Collapse>(roof).tile == tile {
                let state = Collapse {
                    tile,
                    stage: Stage::Fallen,
                    ticks: ticks_ago.min(SETTLE_TICKS),
                };
                *self.edit(roof) = state;
                self.grid
                    .set_cell(tile, fallen)
                    .expect("the legend has both kinds of rubble");
            }
        }
        self.refresh_hunting_ground();
        self.lamplight = power::lit_tiles(&self.grid);
        self
    }

    pub fn entrance(&self) -> Option<&Collapse> {
        self.roofs()
            .find(|roof| Some(roof.tile) == self.grid.arch())
    }

    pub(super) fn player_tile(&self) -> Tile {
        let at = self.location(self.player);
        self.grid.tile_at(at.x, at.y)
    }

    pub(super) fn crack_entrance(&mut self, warning_ticks: u32) {
        let arch = self.grid.arch();
        let roof = self
            .roofs
            .iter()
            .copied()
            .find(|roof| Some(self.get::<Collapse>(*roof).tile) == arch);
        if let Some(roof) = roof {
            self.crack(roof, warning_ticks);
        }
    }

    fn crack(&mut self, roof: Entity, warning_ticks: u32) {
        if self.edit::<Collapse>(roof).crack(warning_ticks) {
            let mut at = self.location(roof);
            at.z += Fx::from_int(200);
            let is_entrance = Some(self.get::<Collapse>(roof).tile) == self.grid.arch();
            let sound = if is_entrance {
                sounds::ENTRANCE_CRACK
            } else {
                sounds::ROOF_CRACK
            };
            self.play(sound, at);
        }
    }

    pub(super) fn groan_overhead(&mut self) {
        let here = self.player_tile();
        let bare = |roof: &Collapse| roof.tile == here && !roof.is_propped();
        if self.grid.has_mark(here, WEAK_ROOF) && self.roofs().any(bare) {
            let mut at = self.location(self.player);
            at.z += Fx::from_int(200);
            self.play(sounds::ROOF_GROAN, at);
        }
    }

    pub(super) fn work_roofs(&mut self) {
        let here = self.player_tile();
        let player: Player = *self.get(self.player);
        let running = player.sprinting() && (player.forward != 0 || player.right != 0);
        if self.grid.way_down() == Some(here) {
            self.crack_entrance(ENTRANCE_WARNING_TICKS);
        }
        for roof in self.roofs.clone() {
            let state: Collapse = *self.get(roof);
            let is_entrance = Some(state.tile) == self.grid.arch();
            if running && !is_entrance && state.tile == here {
                self.crack(roof, WEAK_WARNING_TICKS);
            }
            let state: Collapse = *self.get(roof);
            let falls_now = state.is_cracking() && state.ticks <= 1;
            if is_entrance && falls_now && self.player_tile() == state.tile {
                self.carry_through(state.tile);
                continue;
            }
            if falls_now && self.falls_on_the_monster(state.tile) {
                continue;
            }
            let (state, fell) = self.step_roof(roof);
            if fell {
                self.bury(state.tile, self.location(roof), is_entrance);
            } else if is_entrance && state.is_fallen() && state.ticks == ANSWER_TICKS {
                self.answer_from_below();
            }
        }
    }

    pub(super) fn settle_roofs(&mut self) {
        for roof in self.roofs.clone() {
            if self.get::<Collapse>(roof).is_fallen() {
                self.step_roof(roof);
            }
        }
    }

    fn step_roof(&mut self, roof: Entity) -> (Collapse, bool) {
        let mut state: Collapse = *self.get(roof);
        let is_entrance = Some(state.tile) == self.grid.arch();
        let tuning = if is_entrance { ENTRANCE } else { WEAK };
        let fell = state
            .step(&tuning, &mut self.grid)
            .expect("the legend has both kinds of rubble");
        *self.edit(roof) = state;
        (state, fell)
    }

    fn carry_through(&mut self, arch: Tile) {
        let inside = self.grid.centre(Tile::new(arch.row - 1, arch.column));
        let from = self.location(self.player);
        let to = approach(from, inside, CARRY_CM_PER_TICK);
        *self.edit::<Location>(self.player) = grounded(&self.grid, to);
    }

    fn bury(&mut self, tile: Tile, at: Location, is_entrance: bool) {
        self.refresh_hunting_ground();
        self.lamplight = power::lit_tiles(&self.grid);
        self.play(sounds::ROOF_FALL, at);
        let here = self.player_tile();
        if here == tile {
            self.edit::<Player>(self.player).outcome = Outcome::Crushed;
            return;
        }
        let stood = self.location(self.player);
        let clear = clear_of(&self.grid, movement::HALF_WIDTH_CM, stood, tile);
        *self.edit::<Location>(self.player) = grounded(&self.grid, clear);
        if !is_entrance {
            self.make_noise(self.near_side_of(tile), ROOF_LOUDNESS);
        } else if here.row > tile.row {
            self.edit::<Player>(self.player).outcome = Outcome::ShutOut;
        } else {
            self.edit::<Player>(self.player).descended = true;
        }
    }

    pub(super) fn near_side_of(&self, tile: Tile) -> Location {
        let hunter = self.location(self.monster);
        let ground = &self.hunting_ground;
        let distances = ground.walking_distances(ground.tile_at(hunter.x, hunter.y));
        tile.neighbours()
            .into_iter()
            .filter_map(|next| {
                ground
                    .distance_in(&distances, next)
                    .map(|steps| (steps, next))
            })
            .min()
            .map_or(self.grid.centre(tile), |(_, next)| self.grid.centre(next))
    }

    pub(super) fn lies_on_the_monster(&self, tile: Tile) -> bool {
        let at = self.location(self.monster);
        let monster: &Monster = self.get(self.monster);
        monster.hunter.is_burdened() && self.grid.tile_at(at.x, at.y) == tile
    }

    fn falls_on_the_monster(&mut self, tile: Tile) -> bool {
        let at = self.location(self.monster);
        if self.grid.tile_at(at.x, at.y) != tile {
            return false;
        }
        let before: Monster = *self.get(self.monster);
        if !before.hunter.is_burdened() {
            monster::pin(&mut self.world, self.monster, tile);
            self.play(sounds::ROOF_FALL, self.grid.centre(tile));
            self.monster_is_pinned(before.mode);
        }
        true
    }

    pub(super) fn move_monster_off(&mut self, tile: Tile) {
        let at = self.location(self.monster);
        if self.grid.tile_at(at.x, at.y) != tile {
            return;
        }
        let quarry = self.location(self.player);
        let side = tile
            .neighbours()
            .into_iter()
            .filter(|next| !self.hunting_ground.blocks_walking(*next))
            .map(|next| self.grid.centre(next))
            .max_by_key(|side| movement::distance(*side, quarry));
        if let Some(side) = side {
            *self.edit::<Location>(self.monster) = side;
        }
    }

    fn answer_from_below(&mut self) {
        let from = self.location(self.player);
        let toward = self.location(self.monster);
        let at = approach(from, toward, Fx::from_int(ANSWER_FROM_CM));
        self.distant_growl(at);
    }

    pub(super) fn danger(&self) -> Option<Words> {
        let near = |roof: &Collapse| {
            Spot::tile((), &self.grid, roof.tile, WEAK_ROOF_NOTICE_CM)
                .in_reach(self.location(self.player))
        };
        let descended = self.get::<Player>(self.player).descended;
        self.roofs()
            .filter(|roof| descended || Some(roof.tile) != self.grid.arch())
            .any(|roof| roof.is_cracking() && near(roof))
            .then_some(Words::new(
                "THE ROOF IS COMING DOWN",
                "EL TECHO SE VIENE ABAJO",
            ))
    }

    pub(super) fn bad_roof(&self) -> Option<Words> {
        self.roofs()
            .filter(|roof| self.grid.has_mark(roof.tile, WEAK_ROOF) && !roof.is_propped())
            .any(|roof| {
                Spot::tile((), &self.grid, roof.tile, WEAK_ROOF_NOTICE_CM)
                    .in_reach(self.location(self.player))
            })
            .then_some(Words::new(
                "CRACKED ROOF, DO NOT RUN",
                "TECHO AGRIETADO, NO CORRAS",
            ))
    }
}

#[cfg(test)]
mod tests {
    use tickora_core::rng::Rng;
    use tickora_core::sim::{Runner, Sim as _};

    use super::*;
    use crate::Command;
    use crate::component::{Act, Belt, Director, Mode};
    use crate::monster::{BACKS_CM_PER_TICK, PINNED_TICKS};
    use crate::power::Action;

    const HALL: &str = "##########\n#SwM...LG#\n##########\n";
    const CUPBOARD: &str = "##########\n#S...LG#w#\n#M########\n##########\n";
    const ROOF: Tile = Tile::new(1, 2);
    const LEAVES_TICKS: u32 = PINNED_TICKS + 150 / BACKS_CM_PER_TICK as u32 + 2;

    fn under(layout: &str, roof: Tile, player: Location) -> Mine {
        let grid = Grid::parse(layout).unwrap();
        let mut mine = Mine::with_grid(grid, Rng::from_seed(3));
        *mine.edit(mine.monster) = mine.grid.centre(roof);
        *mine.edit(mine.player) = player;
        mine.edit::<Monster>(mine.monster).hunter.act = Act::Chase;
        mine.edit::<Monster>(mine.monster).mode = Mode::Hunt;
        let index = mine.roofs().position(|state| state.tile == roof).unwrap();
        mine.crack(mine.roofs[index], 1);
        mine
    }

    fn beside() -> Location {
        Grid::parse(HALL).unwrap().centre(Tile::new(1, 1))
    }

    fn wait(runner: &mut Runner<Mine>, ticks: u32) {
        runner.run(&tickora_core::input::InputLog::new(), u64::from(ticks));
    }

    fn monster_tile(mine: &Mine) -> Tile {
        let at = mine.location(mine.monster);
        mine.grid.tile_at(at.x, at.y)
    }

    #[test]
    fn a_roof_stays_on_the_back_of_the_monster_until_it_is_out() {
        let mut runner = Runner::new(under(HALL, ROOF, beside()), 3);
        wait(&mut runner, 1);
        assert_eq!(runner.sim().get::<Director>(runner.sim().monster).shaken, 1);
        for tick in 1..PINNED_TICKS {
            let mine = runner.sim();
            let monster: &Monster = mine.get(mine.monster);
            assert!(monster.is_pinned(), "{tick}");
            assert_eq!(monster.mode, Mode::Search);
            assert_eq!(monster_tile(mine), ROOF);
            assert!(!mine.hunting_ground.blocks_walking(ROOF));
            wait(&mut runner, 1);
        }
        wait(&mut runner, LEAVES_TICKS - PINNED_TICKS);
        let mine = runner.sim();
        assert_eq!(monster_tile(mine), Tile::new(1, 3));
        assert!(mine.hunting_ground.blocks_walking(ROOF));
        assert_eq!(mine.outcome(), Outcome::Playing);
        wait(&mut runner, 2_000);
        assert_eq!(runner.sim().outcome(), Outcome::Playing);
    }

    #[test]
    fn a_player_still_under_the_roof_when_the_monster_leaves_is_crushed() {
        let mut aside = Grid::parse(HALL).unwrap().centre(ROOF);
        aside.x += Fx::from_int(100);
        let mut runner = Runner::new(under(HALL, ROOF, aside), 3);
        wait(&mut runner, PINNED_TICKS);
        assert_eq!(runner.sim().outcome(), Outcome::Playing);
        wait(&mut runner, LEAVES_TICKS - PINNED_TICKS);
        assert_eq!(runner.sim().outcome(), Outcome::Crushed);
    }

    #[test]
    fn nobody_props_the_roof_that_lies_on_the_monster() {
        let mut mine = under(HALL, ROOF, beside());
        let offers = |mine: &Mine| matches!(mine.action(), Some(Action::SetProp(_)));
        mine.step(0, &[], &mut Rng::from_seed(3));
        mine.edit::<Belt>(mine.player).prop.take(1, 1);
        assert!(!offers(&mine));
        mine.edit::<Monster>(mine.monster).hunter.act = Act::Comb;
        assert!(offers(&mine));
        mine.apply(Command::Use);
        assert!(mine.roofs().all(Collapse::is_propped));
    }

    #[test]
    fn a_monster_with_no_way_out_is_never_buried() {
        let closed = Tile::new(1, 8);
        let mut runner = Runner::new(under(CUPBOARD, closed, beside()), 3);
        for _ in 0..3 * PINNED_TICKS {
            wait(&mut runner, 1);
            let mine = runner.sim();
            assert_eq!(monster_tile(mine), closed);
            assert!(!mine.grid.blocks_walking(closed));
        }
    }

    #[test]
    fn a_pinned_monster_is_part_of_the_hash_and_repeats() {
        let play = || {
            let mut runner = Runner::new(under(HALL, ROOF, beside()), 3);
            (0..LEAVES_TICKS)
                .map(|_| {
                    wait(&mut runner, 1);
                    runner.state_hash()
                })
                .collect::<Vec<_>>()
        };
        let hashes = play();
        assert_eq!(hashes, play());
        assert!(hashes.windows(2).all(|pair| pair[0] != pair[1]));
    }
}
