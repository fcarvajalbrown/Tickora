use tickora_mine::component::Prop;
use tickora_mine::grid::FALLEN_ROOF;
use tickora_mine::power::Action;
use tickora_mine::{Grid, Mode, Tile};

use super::{Bot, Nerve, Tool, landing};

const WORTH_DROPPING_TILES: u32 = 6;
const LONGER_WAY_TILES: usize = 4;
const PROP_TRIP_TILES: u32 = 2;
const PROP_TRIPS: u32 = 2;
const PATIENCE_TICKS: u64 = 7_200;

impl Bot {
    fn may_prop(&self) -> bool {
        !self.forbidden.contains(&Tool::Props)
    }

    pub(super) fn drop_the_roof_behind(&mut self) {
        let Some(roof) = self.mine().propped_roof_in_reach() else {
            return;
        };
        let hunter = self.threat().filter(|threat| threat.mode == Mode::Hunt);
        let Some(hunter) = hunter.filter(|_| self.may_prop() && self.tile() != roof) else {
            return;
        };
        let before = self.gap(self.tile());
        let mut fallen = self.grid().clone();
        fallen
            .set_cell(roof, FALLEN_ROOF)
            .expect("the legend has rubble");
        let after = fallen
            .path(hunter.tile, self.tile())
            .map_or(u32::MAX, |path| path.len() as u32);
        let lift = landing(self);
        let way = |grid: &Grid| grid.path(self.tile(), lift).map(|path| path.len());
        let still_near = way(&fallen).is_some_and(|steps| {
            way(self.grid()).is_some_and(|now| steps <= now + LONGER_WAY_TILES)
        });
        if still_near && after >= before.saturating_add(WORTH_DROPPING_TILES) {
            self.use_it();
        }
    }

    fn bare_roofs(&self) -> Vec<Tile> {
        let arch = self.grid().arch();
        self.mine()
            .roofs()
            .filter(|roof| Some(roof.tile) != arch && !roof.is_propped() && !roof.is_fallen())
            .map(|roof| roof.tile)
            .filter(|tile| self.knows(*tile) && self.walk_to(*tile).is_some())
            .collect()
    }

    fn loose_props(&self) -> Vec<Tile> {
        let mine = self.mine();
        mine.world()
            .query::<Prop>()
            .into_iter()
            .map(|(prop, _)| {
                let at = mine.location(prop);
                self.grid().tile_at(at.x, at.y)
            })
            .filter(|tile| self.knows(*tile) && self.walk_to(*tile).is_some())
            .collect()
    }

    fn nearest(&self, tiles: Vec<Tile>) -> Option<(u32, Tile)> {
        tiles
            .into_iter()
            .filter_map(|tile| self.walk_to(tile).map(|steps| (steps, tile)))
            .min()
    }

    fn next_errand(&self) -> Option<(u32, Tile)> {
        let roof = self.nearest(self.bare_roofs())?;
        if self.mine().has_prop() {
            Some(roof)
        } else {
            self.nearest(self.loose_props())
        }
    }

    pub(super) fn prop_a_roof_close_by(&mut self) -> bool {
        let willing = self.may_prop() && self.nerve == Nerve::Careful && !self.coming();
        if !willing || self.prop_trips >= PROP_TRIPS && !self.mine().has_prop() {
            return false;
        }
        match self.next_errand() {
            Some((steps, tile)) if steps <= PROP_TRIP_TILES => {
                self.run_the_errand(tile);
                true
            }
            _ => false,
        }
    }

    fn run_the_errand(&mut self, tile: Tile) {
        self.go(tile);
        if !self.playing() || self.tile() != tile {
            return;
        }
        let carried = self.mine().has_prop();
        let offered = self.mine().prompt();
        let set = offered == Some(Action::SetProp(tile).prompt());
        let take = offered.is_some_and(|prompt| prompt.ends_with("TAKE THE PROP"));
        if set && carried || take && !carried {
            self.use_it();
            self.prop_trips += u32::from(take);
        }
    }

    pub(super) fn prop_every_roof(&mut self) {
        let until = self.tick() + PATIENCE_TICKS;
        while self.playing() && self.tick() < until && self.may_prop() {
            let before = self.tick();
            if self.coming() {
                self.hide();
            } else if let Some((_, tile)) = self.next_errand() {
                self.run_the_errand(tile);
            } else {
                return;
            }
            if self.tick() == before {
                self.stand_by();
            }
        }
    }
}
