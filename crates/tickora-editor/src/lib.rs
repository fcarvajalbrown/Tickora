#![doc = include_str!("../README.md")]

pub use egui;

pub mod acts;
pub mod apart;
pub mod app;
mod backups;
mod browser;
pub mod canvas;
pub mod carried;
pub mod clip;
mod coloring;
pub mod command;
pub mod content;
mod converting;
mod debugger;
mod debugging;
mod deeds;
pub mod details;
mod dock;
pub mod facts;
pub mod fields;
mod files;
pub mod flight;
pub mod game;
pub mod graph;
pub mod graph_edits;
mod graph_fields;
pub mod graph_menu;
mod graph_view;
mod greeting;
pub mod handles;
mod icons;
mod items;
mod keys;
pub mod layout;
mod leads;
mod legend;
pub mod light;
mod linked;
mod links;
pub mod look;
mod making;
pub mod marks;
pub mod material;
mod menus;
mod meters;
pub mod minds;
pub mod moves;
mod naming;
pub mod open;
pub mod orders;
pub mod outliner;
mod outside;
mod overlay;
pub mod panel;
mod picking;
pub mod picture;
mod placing;
pub mod play;
pub mod remembered;
mod returning;
pub mod samples;
pub mod selection;
pub mod settings;
mod several;
pub mod shades;
pub mod sight;
pub mod small;
pub mod stops;
pub mod terminal;
pub mod tools;
pub mod view;
mod when;
mod windows;
mod writing;

use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use eframe::{AppCreator, NativeOptions};
use egui::{IconData, ViewportBuilder};
use egui_wgpu::{WgpuSetup, WgpuSetupExisting};
use tickora_app::{Game, report};
use tickora_render::{AdapterChoice, GraphicsDevice, Image};

use crate::apart::Shown;
use crate::app::EditorApp;
use crate::canvas::Graphics;
use crate::game::{Adds, LinkedGame};
use crate::layout::{LayoutFile, WindowPlace};
use crate::look::ThemeFile;
use crate::open::OpenProject;
use crate::settings::SettingsFile;

pub const TITLE: &str = "Tickora Editor";
const APP_ID: &str = "tickora-editor";
const LAYOUT_FILE: &str = "editor-layout.json";
const THEME_FILE: &str = "editor-theme.json";
pub const SMALLEST_WINDOW: [f32; 2] = [640.0, 360.0];
const ICON: &[u8] = include_bytes!("../../../assets/brand/icon-192.png");

pub fn layout_path() -> PathBuf {
    tickora_app::data::folder("editor").join(LAYOUT_FILE)
}

pub fn settings_path() -> PathBuf {
    tickora_app::data::folder("editor").join(tickora_link::EDITOR_SETTINGS)
}

pub fn theme_path() -> PathBuf {
    tickora_app::data::folder("editor").join(THEME_FILE)
}

pub fn run<G: Game + 'static>(home: &Path) -> ExitCode {
    command::start(Some(LinkedGame::new::<G>(home)))
}

pub fn run_adding<G: Game + 'static>(home: &Path, adds: Adds) -> ExitCode {
    command::start(Some(LinkedGame::new::<G>(home).adding(adds)))
}

pub(crate) fn open_window(
    layout: LayoutFile,
    settings: SettingsFile,
    theme: Option<ThemeFile>,
    (project, older): (Option<OpenProject>, Option<PathBuf>),
    game: Option<LinkedGame>,
) -> Result<(), String> {
    let graphics = GraphicsDevice::new(AdapterChoice::from_env()?)?;
    let options = window_options(&graphics, layout.window())?;
    let device = graphics.clone();
    let create: AppCreator = Box::new(move |creation| {
        let panels = creation
            .wgpu_render_state
            .clone()
            .ok_or("the window has no graphics card")?;
        let mut app = EditorApp::new(&creation.egui_ctx, layout)
            .with_graphics(Graphics { device, panels })
            .with_settings(settings)
            .with_game(game)
            .with_play_apart(Shown::InAWindow);
        app.play_with_sound();
        app.play_with_controllers();
        app.remember_the_levels();
        app.keep_backups();
        let app = match &theme {
            Some(theme) => app.with_theme(theme),
            None => app,
        };
        let mut app = app.with_project(project).with_shells().with_link();
        if let Some(older) = older {
            app.wish_project(older);
        }
        Ok(Box::new(app))
    });
    let ran = catch_unwind(AssertUnwindSafe(|| {
        eframe::run_native(TITLE, options, create)
    }));
    if let Some(loss) = graphics.loss() {
        report::failed(TITLE, &without_graphics(&loss.reason), None);
        return Err("the editor closed because its graphics stopped".to_string());
    }
    match ran {
        Ok(ended) => ended.map_err(|error| format!("the editor window failed: {error}")),
        Err(panic) => resume_unwind(panic),
    }
}

fn without_graphics(reason: &str) -> String {
    format!(
        "The graphics stopped working, so the editor has to close. This can happen when the \
         graphics driver restarts or is updated.\n\
         What was not saved is kept: open the project again and the editor offers to bring it \
         back.\n\
         Details: {reason}"
    )
}

fn window_options(graphics: &GraphicsDevice, place: WindowPlace) -> Result<NativeOptions, String> {
    let icon = Image::from_png(ICON)?;
    let mut options = NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title(TITLE)
            .with_app_id(APP_ID)
            .with_icon(IconData {
                rgba: icon.pixels,
                width: icon.width,
                height: icon.height,
            })
            .with_min_inner_size(SMALLEST_WINDOW)
            .with_inner_size(place.size)
            .with_maximized(place.maximized),
        centered: true,
        ..NativeOptions::default()
    };
    options.wgpu_options.wgpu_setup = WgpuSetup::Existing(WgpuSetupExisting {
        instance: graphics.instance().clone(),
        adapter: graphics.adapter().clone(),
        device: graphics.device().clone(),
        queue: graphics.queue().clone(),
    });
    Ok(options)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_gets_our_device_and_the_size_it_had() {
        let graphics = GraphicsDevice::new(AdapterChoice::from_env().unwrap()).unwrap();
        let place = WindowPlace {
            size: [1234.0, 777.0],
            maximized: false,
        };
        let options = window_options(&graphics, place).unwrap();
        let window = &options.viewport;
        assert_eq!(window.inner_size, Some(place.size.into()));
        assert_eq!(window.maximized, Some(false));
        assert_eq!(window.title.as_deref(), Some(TITLE));
        assert_eq!(window.icon.as_ref().map(|icon| icon.width), Some(192));
        let state = pollster::block_on(egui_wgpu::RenderState::create(
            &options.wgpu_options,
            graphics.instance(),
            None,
            egui_wgpu::RendererOptions::default(),
        ))
        .unwrap();
        assert_eq!(&state.device, graphics.device());
        assert_eq!(&state.queue, graphics.queue());
    }

    #[test]
    #[cfg(not(debug_assertions))]
    fn the_server_of_an_agent_reads_the_settings_this_editor_writes() {
        let read = tickora_link::settings_of_the_person();
        assert!(read.is_none_or(|read| read == super::settings_path()));
    }
}
