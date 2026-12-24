use tickora_core::noise::Location;
use tickora_render::{MeshInstance, Rotator};

use super::{Frame, tunnel_yaw};
use crate::component::Prop;
use crate::grid::Tile;
use crate::objects::FRESH_WOOD;

const PROP_SKEW_DEGREES: f64 = 12.0;
const PROP_RADIUS_CM: f64 = 7.0;

impl Frame<'_> {
    pub(super) fn tools(&mut self, seen: &[Tile]) {
        let mine = self.mine;
        for (entity, _) in mine.world().query::<Prop>() {
            let at = mine.location(entity);
            let tile = mine.grid().tile_at(at.x, at.y);
            if seen.contains(&tile) {
                self.lay_the_prop(tile, at);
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
}
