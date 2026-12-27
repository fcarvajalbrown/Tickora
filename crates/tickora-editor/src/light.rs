use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread::{Builder, available_parallelism};
use std::time::{Duration, Instant};

use egui::Context;
use tickora_core::path::AssetPath;
use tickora_level::{BakedLight, Baking};
use tickora_project::{LightBytes, light_of};
use tickora_render::bake::Progress;

use crate::app::{EditorApp, Said};

const LOOKED_AT_EVERY: Duration = Duration::from_millis(100);
const STOPPED: &str = "The bake stopped by itself";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Light {
    #[default]
    NoBox,
    NotBaked,
    Baked,
    Old,
    Wrong(String),
}

struct Looking {
    told: Receiver<Result<bool, String>>,
}

struct Running {
    level: AssetPath,
    progress: Arc<Progress>,
    told: Receiver<Result<Vec<u8>, String>>,
    began: Instant,
}

#[derive(Default)]
pub(crate) struct LightWork {
    seen: Option<u64>,
    now: Light,
    looking: Option<Looking>,
    running: Option<Running>,
}

pub(crate) struct Finished {
    pub level: AssetPath,
    pub bytes: Result<Vec<u8>, String>,
    pub seconds: f64,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.progress.stop();
    }
}

fn beside<T: Send + 'static>(
    context: &Context,
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<Receiver<T>, String> {
    let (tell, told) = channel();
    let context = context.clone();
    Builder::new()
        .name("light".to_string())
        .spawn(move || {
            let _ = tell.send(work());
            context.request_repaint();
        })
        .map_err(|error| format!("the bake cannot start: {error}"))?;
    Ok(told)
}

fn threads_that_leave_one_free() -> usize {
    let all = available_parallelism().map_or(1, usize::from);
    all.saturating_sub(1).max(1)
}

impl LightWork {
    pub fn now(&self) -> &Light {
        &self.now
    }

    pub fn share(&self) -> Option<f32> {
        let running = self.running.as_ref()?;
        Some(running.progress.share())
    }

    pub fn says(&self) -> String {
        if let Some(share) = self.share() {
            return format!("Light: baking, {:.0}%", share * 100.0);
        }
        match &self.now {
            Light::NoBox => "Light: not baked, there is no light box".to_string(),
            Light::NotBaked => "Light: not baked".to_string(),
            Light::Baked => "Light: baked".to_string(),
            Light::Old => "Light: older than the level".to_string(),
            Light::Wrong(reason) => format!("Light: {reason}"),
        }
    }

    pub fn needs_a_look(&self, revision: u64) -> bool {
        self.looking.is_none() && self.seen != Some(revision)
    }

    pub fn look(
        &mut self,
        context: &Context,
        revision: u64,
        baking: Option<Result<Baking, String>>,
        light: Option<LightBytes>,
    ) {
        self.seen = Some(revision);
        self.now = match (baking, light) {
            (None, None) => Light::NoBox,
            (None, Some(_)) => Light::Old,
            (Some(Err(reason)), _) => Light::Wrong(reason),
            (Some(Ok(_)), None) => Light::NotBaked,
            (Some(Ok(baking)), Some(light)) => {
                match beside(context, move || baking.is_of(&light)) {
                    Ok(told) => {
                        self.looking = Some(Looking { told });
                        return;
                    }
                    Err(reason) => Light::Wrong(reason),
                }
            }
        };
    }

    pub fn hear_the_look(&mut self, waits: bool) {
        let Some(looking) = &self.looking else {
            return;
        };
        let told = if waits {
            looking.told.recv().map_err(|_| TryRecvError::Disconnected)
        } else {
            looking.told.try_recv()
        };
        self.now = match told {
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Light::Wrong(STOPPED.to_string()),
            Ok(Ok(true)) => Light::Baked,
            Ok(Ok(false)) => Light::Old,
            Ok(Err(reason)) => Light::Wrong(reason),
        };
        self.looking = None;
    }

    pub fn begin(
        &mut self,
        context: &Context,
        level: &AssetPath,
        baking: Baking,
    ) -> Result<(), String> {
        let progress = Arc::new(Progress::default());
        let shared = progress.clone();
        let threads = threads_that_leave_one_free();
        let told = beside(context, move || baking.bake(threads, &shared))?;
        self.running = Some(Running {
            level: level.clone(),
            progress,
            told,
            began: Instant::now(),
        });
        Ok(())
    }

    pub fn take_finished(&mut self) -> Option<Finished> {
        let running = self.running.as_ref()?;
        let bytes = match running.told.try_recv() {
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err(STOPPED.to_string()),
            Ok(bytes) => bytes,
        };
        let running = self.running.take()?;
        Some(Finished {
            level: running.level.clone(),
            bytes,
            seconds: running.began.elapsed().as_secs_f64(),
        })
    }
}

pub(crate) fn read(light: Option<&LightBytes>) -> Option<BakedLight> {
    BakedLight::read(light?).ok()
}

impl EditorApp {
    pub(crate) fn bake_the_light(&mut self, context: &Context) -> bool {
        let Some(project) = &mut self.project else {
            return false;
        };
        match project.begin_the_bake(context) {
            Ok(said) => {
                self.said = said.map(Said::Done);
                true
            }
            Err(reason) => {
                self.said = Some(Said::Failed(reason));
                false
            }
        }
    }

    pub(crate) fn tend_the_light(&mut self, context: &Context) {
        let is_busy = self.view.is_dragging()
            || self.details.is_changing()
            || self.material.is_changing();
        let Some(project) = &mut self.project else {
            return;
        };
        if !is_busy && let Some(finished) = project.light_work_mut().take_finished() {
            self.said = Some(match project.keep_the_light(finished) {
                Ok(done) => Said::Done(done),
                Err(reason) => Said::Failed(reason),
            });
        }
        project.look_at_the_light(context);
        if project.light_work().share().is_some() {
            context.request_repaint_after(LOOKED_AT_EVERY);
        }
    }

    pub fn wait_for_the_look_at_the_light(&mut self) {
        if let Some(project) = &mut self.project {
            project.light_work_mut().hear_the_look(true);
        }
    }
}

pub(crate) fn light_beside(level: &AssetPath) -> Result<AssetPath, String> {
    light_of(level).ok_or_else(|| format!("{level} has no name for its light"))
}
