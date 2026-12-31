use std::time::Instant;

use super::timer::EffectCost;
use crate::scene3::MAX_SHADOW_SPOTS;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameCost {
    pub geometry_ms: f64,
    pub shadows_ms: f64,
    pub textures_ms: f64,
    pub pipelines_ms: f64,
    pub record_ms: f64,
    pub mirror_ms: f64,
    pub submit_ms: f64,
    pub gpu_wait_ms: f64,
    pub acquire_ms: f64,
    pub present_ms: f64,
    pub textures_uploaded: u32,
    pub pipelines_created: u32,
    pub allocations: u32,
    pub uploaded_kb: u32,
    pub chunks_baked: u32,
    pub triangles: u32,
    pub shadow_triangles: u32,
    pub particles: u32,
    pub panes: u32,
    pub mirrors: u32,
    pub mirror_triangles: u32,
    pub shadow_triangles_of: [u32; MAX_SHADOW_SPOTS],
    pub effects: Option<EffectCost>,
}

pub(super) fn milliseconds(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

pub(super) fn kilobytes(bytes: usize) -> u32 {
    (bytes as u64).div_ceil(1024) as u32
}
