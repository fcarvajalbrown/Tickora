use super::scene3::Scene3;
use super::{FrameCost, Renderer, Variant, layers, relief, stains};
use crate::relief::Relief;
use crate::scene::ViewMode;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Needs {
    lamp_boxes: bool,
    occlusion: bool,
    layers: bool,
    stains: bool,
    stained_layers: bool,
    raised: relief::Raised,
    stained_raised: relief::Raised,
}

impl Needs {
    pub fn lamp_boxes(&self) -> bool {
        self.lamp_boxes
    }
}

impl Scene3 {
    pub fn needs(&self) -> Needs {
        let (stains, stained_layers) = stains::needed(self);
        let mut has_layers = false;
        let mut raised = relief::Raised::default();
        for group in &self.groups() {
            let material = layers::material(self, group, ViewMode::Lit);
            let pictures = layers::pictures(self, group, &material, ViewMode::Lit, Relief::Full);
            let layered = pictures.layered.is_some();
            has_layers |= layered;
            raised.add(pictures.is_raised(), layered);
        }
        Needs {
            lamp_boxes: self.lamp_boxes_ahead || self.has_lamp_boxes(),
            occlusion: self.ssao.active(),
            layers: has_layers,
            stains,
            stained_layers,
            raised,
            stained_raised: stains::needed_on_relief(self),
        }
    }
}

impl Renderer {
    pub fn build_lamp_boxes_ahead(&self, scene: &Scene3) -> FrameCost {
        let _frame = self.graphics.lock_frame();
        let mut cost = FrameCost::default();
        self.build_boxed(scene, Relief::default(), &mut cost);
        cost
    }

    pub(super) fn build_boxed(&self, scene: &Scene3, level: Relief, cost: &mut FrameCost) {
        let here = (scene.lamp_boxes_ahead || scene.has_lamp_boxes()).then(|| scene.needs());
        let boxed = here.iter().chain(&scene.levels_ahead);
        for needs in boxed.filter(|needs| needs.lamp_boxes) {
            self.build(needs, level, false, cost);
            self.build(needs, level, true, cost);
        }
    }

    fn build(&self, needs: &Needs, level: Relief, boxed: bool, cost: &mut FrameCost) {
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
        if level == Relief::Off {
            return;
        }
        for layered in needs.raised.kinds() {
            let asked = relief::Asked {
                level,
                layered,
                probed: false,
                variant,
            };
            self.mesh.raised(&self.device, asked, cost);
        }
        for layered in needs.stained_raised.kinds() {
            self.stains
                .build_raised(self, level, variant, layered, cost);
        }
    }
}
