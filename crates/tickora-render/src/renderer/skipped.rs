use crate::camera::PerspectiveCamera;
use crate::scene3::Scene3;

pub const CULLS: bool = false;

pub fn skipped(
    scene: &Scene3,
    _camera: &PerspectiveCamera,
    (_width, _height): (u32, u32),
) -> Vec<bool> {
    vec![false; scene.instances.len()]
}
