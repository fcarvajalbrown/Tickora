use tickora_mine::component::Prop;
use tickora_mine::grid::FALLEN_ROOF;
use tickora_mine::power::Action;
use tickora_mine::{Grid, Mode, Tile};

use super::tally::KNOCK;
use super::{Bot, Nerve, Tool, landing};

const WORTH_DROPPING_TILES: u32 = 6;
const LONGER_WAY_TILES: u32 = 4;
const PROP_TRIP_TILES: u32 = 2;
const PROP_TRIPS: u32 = 2;
const PATIENCE_TICKS: u64 = 7_200;

impl Bot {
    pub(super) fn is_coming_down(&self, tile: Tile) -> bool {
        let mine = self.mine();
        tile != self.tile()
            && self
                .senses
                .as_ref()
                .is_none_or(|senses| senses.notices_the_crack(mine, tile))
            && mine
                .roofs()
                .any(|roof| roof.tile == tile && roof.is_cracking())
    }

    fn may_prop(&self) -> bool {
        !self.forbidden.contains(&Tool::Props)
    }

    pub(super) fn drop_the_roof_behind(&mut self) {
        let Some(roof) = self.mine().propped_roof_in_reach() else {
            return;
        };
        let hunter = self.threat().filter(|threat| threat.mode == Mode::Hunt);
        let Some(hunter) = hunter.filter(|_| self.tile() != roof) else {
            return;
        };
        let before = self.gap(self.tile());
        let mut fallen = self.grid().clone();
        fallen
            .set_cell(roof, FALLEN_ROOF)
            .expect("the legend has rubble");
        let here = self.tile();
        let way = |grid: &Grid, from: Tile| {
            let known = |tile: Tile| tile == here || tile == from || self.knows(tile);
            let distances = grid.walking_distances_through(from, known);
            grid.distance_in(&distances, here)
        };
        let after = match way(self.grid(), hunter.tile) {
            Some(_) => way(&fallen, hunter.tile).unwrap_or(u32::MAX),
            None => before,
        };
        let lift = landing(self);
        let still_near = way(self.grid(), lift).is_none_or(|now| {
            way(&fallen, lift).is_some_and(|steps| steps <= now + LONGER_WAY_TILES)
        });
        let cuts_it_off = after >= before.saturating_add(WORTH_DROPPING_TILES);
        let worth_it = still_near && (cuts_it_off || self.would_land_on_it(roof, hunter.tile));
        if worth_it {
            self.watch(&KNOCK);
        }
        let knock = if self.may_ask(Tool::Props) {
            self.ask(2) == 1
        } else {
            worth_it && self.may_prop() && !self.told_not_to(Tool::Props)
        };
        if knock {
            self.tally.add("knocks tried", 1);
            self.use_it();
        }
    }

    fn would_land_on_it(&self, roof: Tile, hunter: Tile) -> bool {
        let one_step = roof.neighbours().contains(&hunter);
        one_step && self.tile() != hunter && self.gap(roof) < self.gap(self.tile())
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

    pub(super) fn can_shore(&self) -> bool {
        (self.mine().has_prop() || !self.loose_props().is_empty()) && !self.bare_roofs().is_empty()
    }

    pub(super) fn shore_on_trial(&mut self) -> bool {
        if !self.may_ask(Tool::Props) || self.coming() || !self.can_shore() {
            return false;
        }
        if self.ask(2) == 0 {
            return false;
        }
        let until = self.tick() + PATIENCE_TICKS;
        let trips = self.prop_trips;
        while self.playing() && self.tick() < until && !self.cage_is_here() {
            let before = self.tick();
            if self.coming() {
                self.hide();
            } else if self.prop_trips > trips && !self.mine().has_prop() {
                return true;
            } else if let Some((_, tile)) = self.next_errand() {
                self.run_the_errand(tile);
            } else {
                return true;
            }
            if self.tick() == before {
                self.stand_by();
            }
        }
        true
    }

    pub(super) fn prop_a_roof_close_by(&mut self) -> bool {
        let willing = self.may_prop()
            && !self.told_not_to(Tool::Props)
            && self.nerve == Nerve::Careful
            && !self.coming();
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
            self.tally.add("props handled", 1);
            let failed = self.mine().has_prop() == carried;
            self.tally
                .add("props handled that failed", i64::from(failed));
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
