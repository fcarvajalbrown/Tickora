use super::scene3::Scene3;
use super::{FrameCost, Renderer, Variant, layers, stains};
use crate::scene::ViewMode;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Needs {
    lamp_boxes: bool,
    occlusion: bool,
    layers: bool,
    stains: bool,
    stained_layers: bool,
}

impl Needs {
    pub fn lamp_boxes(&self) -> bool {
        self.lamp_boxes
    }
}

impl Scene3 {
    pub fn needs(&self) -> Needs {
        let (stains, stained_layers) = stains::needed(self);
        let is_layered = |group| {
            let material = layers::material(self, group, ViewMode::Lit);
            let pictures = layers::pictures(self, group, &material, ViewMode::Lit);
            pictures.layered.is_some()
        };
        Needs {
            lamp_boxes: self.lamp_boxes_ahead || self.has_lamp_boxes(),
            occlusion: self.ssao.active(),
            layers: self.groups().iter().any(is_layered),
            stains,
            stained_layers,
        }
    }
}

impl Renderer {
    pub fn build_lamp_boxes_ahead(&self, scene: &Scene3) -> FrameCost {
        let _frame = self.graphics.lock_frame();
        let mut cost = FrameCost::default();
        self.build_boxed(scene, &mut cost);
        cost
    }

    pub(super) fn build_boxed(&self, scene: &Scene3, cost: &mut FrameCost) {
        let here = (scene.lamp_boxes_ahead || scene.has_lamp_boxes()).then(|| scene.needs());
        let boxed = here.iter().chain(&scene.levels_ahead);
        for needs in boxed.filter(|needs| needs.lamp_boxes) {
            self.build(needs, false, cost);
            self.build(needs, true, cost);
        }
    }

    fn build(&self, needs: &Needs, boxed: bool, cost: &mut FrameCost) {
        let variant = Variant {
            occluded: needs.occlusion,
            boxed,
        };
        if variant.occluded {
            self.mesh.occlusion_passes(&self.device, cost);
        }
        self.mesh.lit_as(&self.device, variant, false, cost);
        self.air_as(boxed, cost);
        if needs.layers {
            self.mesh.layered(&self.device, false, variant, cost);
        }
        if needs.stains {
            self.stains.build(self, needs.stained_layers, variant, cost);
        }
    }
}
