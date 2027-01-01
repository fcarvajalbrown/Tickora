use wgpu_profiler::{GpuProfiler, GpuProfilerQuery, GpuProfilerSettings};

const FRAMES_IN_FLIGHT: usize = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Shadows,
    Mirror,
    ContactShadows,
    Surfaces,
    Fog,
    Particles,
    Glass,
    Water,
    Bloom,
    Grade,
    SmoothEdges,
    Text,
}

impl Effect {
    pub const ALL: [Effect; 12] = [
        Effect::Shadows,
        Effect::Mirror,
        Effect::ContactShadows,
        Effect::Surfaces,
        Effect::Fog,
        Effect::Particles,
        Effect::Glass,
        Effect::Water,
        Effect::Bloom,
        Effect::Grade,
        Effect::SmoothEdges,
        Effect::Text,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Effect::Shadows => "shadows",
            Effect::Mirror => "mirror",
            Effect::ContactShadows => "contact_shadows",
            Effect::Surfaces => "surfaces",
            Effect::Fog => "fog",
            Effect::Particles => "particles",
            Effect::Glass => "glass",
            Effect::Water => "water",
            Effect::Bloom => "bloom",
            Effect::Grade => "grade",
            Effect::SmoothEdges => "smooth_edges",
            Effect::Text => "text",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EffectCost([f64; Effect::ALL.len()]);

impl EffectCost {
    pub fn milliseconds(&self, effect: Effect) -> f64 {
        self.0[effect as usize]
    }
}

pub(super) fn features(adapter: &wgpu::Adapter) -> wgpu::Features {
    let wanted = wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
    if adapter.features().contains(wanted) {
        wanted
    } else {
        wgpu::Features::empty()
    }
}

#[derive(Default)]
pub(super) struct Timer(Option<GpuProfiler>);

impl Timer {
    pub fn new(device: &wgpu::Device) -> Result<Self, String> {
        let timed = wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
        if !device.features().contains(timed) {
            return Ok(Timer(None));
        }
        let settings = GpuProfilerSettings {
            enable_timer_queries: true,
            enable_debug_groups: false,
            max_num_pending_frames: FRAMES_IN_FLIGHT,
        };
        let profiler = GpuProfiler::new(device, settings).map_err(failed)?;
        Ok(Timer(Some(profiler)))
    }

    pub fn works(&self) -> bool {
        self.0.is_some()
    }

    pub fn begin(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        effect: Effect,
    ) -> Option<GpuProfilerQuery> {
        let profiler = self.0.as_ref()?;
        Some(profiler.begin_query(effect.name(), encoder))
    }

    pub fn end(&self, encoder: &mut wgpu::CommandEncoder, query: Option<GpuProfilerQuery>) {
        if let (Some(profiler), Some(query)) = (&self.0, query) {
            profiler.end_query(encoder, query);
        }
    }

    pub fn resolve(&mut self, encoder: &mut wgpu::CommandEncoder) {
        if let Some(profiler) = &mut self.0 {
            profiler.resolve_queries(encoder);
        }
    }

    pub fn submitted(&mut self) -> Result<(), String> {
        match &mut self.0 {
            Some(profiler) => profiler.end_frame().map_err(failed),
            None => Ok(()),
        }
    }

    pub fn finished(&mut self, queue: &wgpu::Queue) -> Option<EffectCost> {
        let profiler = self.0.as_mut()?;
        let results = profiler.process_finished_frame(queue.get_timestamp_period())?;
        let mut cost = EffectCost::default();
        for effect in Effect::ALL {
            let spans = results
                .iter()
                .filter(|result| result.label == effect.name());
            cost.0[effect as usize] = spans
                .filter_map(|result| result.time.as_ref())
                .map(|time| (time.end - time.start).max(0.0) * 1000.0)
                .sum();
        }
        Some(cost)
    }
}

fn failed(error: impl std::fmt::Display) -> String {
    format!("timing the graphics card failed: {error}")
}
