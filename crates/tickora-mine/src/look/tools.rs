use tickora_core::noise::Location;
use tickora_render::{MeshInstance, Rotator};

use super::{Frame, centre, gallery, tunnel_yaw};
use crate::component::{Pickaxe, Prop};
use crate::grid::{COAL_PILE, Grid, Tile};
use crate::objects::FRESH_WOOD;

const LEAN_FOOT_CM: f64 = 84.0;
const LEAN_DEGREES: f64 = 20.0;
const PICKAXE_FOOT_CM: f64 = 34.0;

fn wall_beside(grid: &Grid, tile: Tile) -> f64 {
    tile.neighbours()
        .iter()
        .rposition(|next| grid.is_rock(*next))
        .map_or(0.0, |side| side as f64 * 90.0)
}

const PILE_OUT_CM: f64 = 86.0;
const PILE_SCALE: f64 = 1.4;
const TUMBLE_DEGREES: f64 = 17.0;
const PROP_SKEW_DEGREES: f64 = 12.0;
const PROP_RADIUS_CM: f64 = 7.0;

impl Frame<'_> {
    pub(super) fn tools(&mut self, seen: &[Tile]) {
        let mine = self.mine;
        for (entity, _) in mine.world().query::<Pickaxe>() {
            let at = mine.location(entity);
            let tile = mine.grid().tile_at(at.x, at.y);
            if seen.contains(&tile) {
                self.lean_the_pickaxe(tile);
            }
        }
        for (entity, _) in mine.world().query::<Prop>() {
            let at = mine.location(entity);
            let tile = mine.grid().tile_at(at.x, at.y);
            if seen.contains(&tile) {
                self.lay_the_prop(tile, at);
            }
        }
    }

    pub(super) fn coal(&mut self, seen: &[Tile]) {
        let mine = self.mine;
        let grid = self.grid();
        for tile in grid.marked(COAL_PILE) {
            if seen.contains(&tile) {
                let away = wall_beside(self.grid(), tile);
                let [x, y] = gallery::offset(centre(self.grid(), tile), away, PILE_OUT_CM, 0.0);
                let mesh = self.assets.events.coal_pile.clone();
                let mut pile = MeshInstance::new(mesh, [x, y, 0.0]);
                pile.scale = PILE_SCALE;
                self.instances.push(pile);
            }
        }
        for (toss, at) in mine.thrown() {
            if seen.contains(&mine.grid().tile_at(at.x, at.y)) {
                let mesh = self.assets.events.coal_lump.clone();
                let place = [at.x.to_f64(), at.y.to_f64(), at.z.to_f64()];
                let mut lump = MeshInstance::new(mesh, place);
                let turn = f64::from(toss.flown) * TUMBLE_DEGREES;
                lump.rotation = Rotator::new(turn, turn * 0.4, 0.0);
                self.instances.push(lump);
            }
        }
    }

    fn lay_the_prop(&mut self, tile: Tile, at: Location) {
        let along = tunnel_yaw(self.grid(), tile).unwrap_or(0.0);
        let floor = [at.x.to_f64(), at.y.to_f64(), at.z.to_f64() + PROP_RADIUS_CM];
        let mut lying = MeshInstance::new(self.assets.objects.prop.clone(), floor);
        lying.rotation = Rotator::new(90.0, along + PROP_SKEW_DEGREES, 0.0);
        lying.color = Some(FRESH_WOOD);
        self.instances.push(lying);
    }

    fn lean_the_pickaxe(&mut self, tile: Tile) {
        let away = wall_beside(self.grid(), tile);
        let lean = LEAN_DEGREES.to_radians();
        let out = LEAN_FOOT_CM + PICKAXE_FOOT_CM * lean.sin();
        let [x, y] = gallery::offset(centre(self.grid(), tile), away, out, 0.0);
        let up = PICKAXE_FOOT_CM * lean.cos();
        let mesh = self.assets.objects.pickaxe.clone();
        let mut leaning = MeshInstance::new(mesh, [x, y, up]);
        leaning.rotation = Rotator::new(0.0, away + 90.0, -LEAN_DEGREES);
        self.instances.push(leaning);
    }
}
