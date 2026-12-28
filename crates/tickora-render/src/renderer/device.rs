use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::timer;
use super::{AdapterChoice, AdapterInfo, choose_adapter, device_type, new_instance};

static ONE_SOFTWARE_DEVICE_AT_A_TIME: Mutex<()> = Mutex::new(());
static ONE_BUILD_AT_A_TIME: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug)]
pub struct GraphicsDevice {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    info: AdapterInfo,
    software: bool,
    one_frame_at_a_time: Arc<Mutex<()>>,
}

pub(super) struct FrameGuard<'a> {
    _own: MutexGuard<'a, ()>,
    _process: Option<MutexGuard<'static, ()>>,
}

impl GraphicsDevice {
    pub fn new(choice: AdapterChoice) -> Result<Self, String> {
        let instance = new_instance();
        let adapter = choose_adapter(&instance, choice, None)?;
        GraphicsDevice::on_adapter(instance, adapter)
    }

    pub fn with_sides_up_to(choice: AdapterChoice, most: u32) -> Result<Self, String> {
        let instance = new_instance();
        let adapter = choose_adapter(&instance, choice, None)?;
        let limits = wgpu::Limits {
            max_texture_dimension_1d: most,
            max_texture_dimension_2d: most,
            ..resolution_of(&adapter)
        };
        GraphicsDevice::on_adapter_within(instance, adapter, limits)
    }

    pub(super) fn on_adapter(
        instance: wgpu::Instance,
        adapter: wgpu::Adapter,
    ) -> Result<Self, String> {
        let limits = resolution_of(&adapter);
        GraphicsDevice::on_adapter_within(instance, adapter, limits)
    }

    fn on_adapter_within(
        instance: wgpu::Instance,
        adapter: wgpu::Adapter,
        limits: wgpu::Limits,
    ) -> Result<Self, String> {
        let raw = adapter.get_info();
        let info = AdapterInfo {
            name: raw.name.clone(),
            backend: raw.backend.to_str().to_string(),
            device_type: device_type(raw.device_type).to_string(),
        };
        let software = raw.device_type == wgpu::DeviceType::Cpu;
        let _loading = software.then(|| unpoisoned(&ONE_SOFTWARE_DEVICE_AT_A_TIME));
        let _building = lock_building();
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("tickora"),
            required_features: timer::features(&adapter),
            required_limits: limits,
            ..Default::default()
        }))
        .map_err(|e| format!("adapter {} refused a device: {e}", info.name))?;
        Ok(GraphicsDevice {
            instance,
            adapter,
            device,
            queue,
            info,
            software,
            one_frame_at_a_time: Arc::default(),
        })
    }

    pub fn instance(&self) -> &wgpu::Instance {
        &self.instance
    }

    pub fn adapter(&self) -> &wgpu::Adapter {
        &self.adapter
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub fn build<T>(&self, pipelines: impl FnOnce(&wgpu::Device) -> T) -> T {
        let _building = lock_building();
        pipelines(&self.device)
    }

    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    pub fn info(&self) -> &AdapterInfo {
        &self.info
    }

    pub fn largest_side(&self) -> u32 {
        self.device.limits().max_texture_dimension_2d
    }

    pub(super) fn software(&self) -> bool {
        self.software
    }

    pub(super) fn lock_frame(&self) -> FrameGuard<'_> {
        FrameGuard {
            _process: self
                .software
                .then(|| unpoisoned(&ONE_SOFTWARE_DEVICE_AT_A_TIME)),
            _own: unpoisoned(&self.one_frame_at_a_time),
        }
    }
}

fn resolution_of(adapter: &wgpu::Adapter) -> wgpu::Limits {
    wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits())
}

pub(super) fn lock_building() -> MutexGuard<'static, ()> {
    unpoisoned(&ONE_BUILD_AT_A_TIME)
}

fn unpoisoned(lock: &Mutex<()>) -> MutexGuard<'_, ()> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}
