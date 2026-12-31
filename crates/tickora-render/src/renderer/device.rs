use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use super::ready::Ready;
use super::timer;
use super::{AdapterChoice, AdapterInfo, choose_adapter, device_type, new_instance};

static ONE_SOFTWARE_DEVICE_AT_A_TIME: Mutex<()> = Mutex::new(());
static ONE_BUILD_AT_A_TIME: Mutex<()> = Mutex::new(());
const LONGEST_ANSWER: Duration = Duration::from_secs(2);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loss {
    pub reason: String,
    pub may_return: bool,
}

impl Loss {
    fn told(reason: wgpu::DeviceLostReason, message: &str) -> Loss {
        let is_out_of_memory = message.to_lowercase().contains("memory");
        let message = match (reason, message.is_empty()) {
            (_, false) => message.to_string(),
            (wgpu::DeviceLostReason::Destroyed, true) => "the device was destroyed".to_string(),
            (_, true) => "the driver gave no reason".to_string(),
        };
        Loss {
            reason: format!("the graphics card was lost: {message}"),
            may_return: !is_out_of_memory,
        }
    }
}

#[derive(Clone, Debug)]
pub struct GraphicsDevice {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    info: AdapterInfo,
    software: bool,
    one_frame_at_a_time: Arc<Mutex<()>>,
    loss: Arc<OnceLock<Loss>>,
    pub(super) ready: Arc<Ready>,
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

    pub(super) fn on_adapter(
        instance: wgpu::Instance,
        adapter: wgpu::Adapter,
    ) -> Result<Self, String> {
        let raw = adapter.get_info();
        let info = AdapterInfo {
            name: raw.name.clone(),
            backend: raw.backend.to_str().to_string(),
            device_type: device_type(raw.device_type).to_string(),
            driver: [raw.driver.as_str(), raw.driver_info.as_str()]
                .join(" ")
                .trim()
                .to_string(),
        };
        let software = raw.device_type == wgpu::DeviceType::Cpu;
        let _loading = software.then(|| unpoisoned(&ONE_SOFTWARE_DEVICE_AT_A_TIME));
        let _building = lock_building();
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("tickora"),
            required_features: timer::features(&adapter),
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            ..Default::default()
        }))
        .map_err(|e| format!("adapter {} refused a device: {e}", info.name))?;
        let loss = Arc::new(OnceLock::new());
        let heard = loss.clone();
        device.set_device_lost_callback(move |reason, message| {
            let _ = heard.set(Loss::told(reason, &message));
        });
        Ok(GraphicsDevice {
            instance,
            adapter,
            device,
            queue,
            info,
            software,
            one_frame_at_a_time: Arc::default(),
            loss,
            ready: Arc::default(),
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

    pub fn loss(&self) -> Option<&Loss> {
        self.loss.get()
    }

    pub fn find_loss(&self) -> Option<&Loss> {
        if self.loss().is_none() {
            let _frame = self.lock_frame();
            let _ = catch_unwind(AssertUnwindSafe(|| {
                self.queue.submit([]);
                self.device.poll(wgpu::PollType::Wait {
                    submission_index: None,
                    timeout: Some(LONGEST_ANSWER),
                })
            }));
        }
        self.loss()
    }

    pub fn unless_lost<T>(&self, work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
        let done = catch_unwind(AssertUnwindSafe(work));
        let loss = match &done {
            Ok(_) => self.loss(),
            Err(_) => self.find_loss(),
        };
        match (loss, done) {
            (Some(loss), _) => Err(loss.reason.clone()),
            (None, Ok(done)) => done,
            (None, Err(panic)) => resume_unwind(panic),
        }
    }

    pub fn info(&self) -> &AdapterInfo {
        &self.info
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

pub(super) fn lock_building() -> MutexGuard<'static, ()> {
    unpoisoned(&ONE_BUILD_AT_A_TIME)
}

fn unpoisoned(lock: &Mutex<()>) -> MutexGuard<'_, ()> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_removed_card_may_return_and_a_full_one_may_not() {
        let told = |message| Loss::told(wgpu::DeviceLostReason::Unknown, message);
        let removed = told("Device is lost");
        assert_eq!(removed.reason, "the graphics card was lost: Device is lost");
        assert!(removed.may_return);
        assert!(told("").may_return);
        assert!(!told("Out of memory").may_return);
        assert!(!told("Not enough memory left.").may_return);
        assert!(Loss::told(wgpu::DeviceLostReason::Destroyed, "").may_return);
    }
}
