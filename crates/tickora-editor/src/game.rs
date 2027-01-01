use std::cell::RefCell;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Once};
use std::time::Duration;

use tickora_app::{
    Action, BoxesRun, ButtonInput, Game, KeyInput, MouseScrollDelta, Options, PadEvent, Picture,
    Place, Running,
};
use tickora_assets::AssetSet;
use tickora_core::debugging::{Values, Watched};
use tickora_level::{Added, Source};
use tickora_objects::{CreatureMind, Watcher};
use tickora_project::Warning;

thread_local! {
    static WHERE: RefCell<Option<String>> = const { RefCell::new(None) };
}

static WATCH: Once = Once::new();

pub trait Guest {
    fn key(&mut self, input: KeyInput) -> Action;
    fn text(&mut self, text: &str);
    fn button(&mut self, input: ButtonInput) -> Action;
    fn wheel(&mut self, turn: MouseScrollDelta);
    fn pad(&mut self, id: usize, event: PadEvent) -> Action;
    fn pointer(&mut self, x: f64, y: f64);
    fn mouse(&mut self, dx: f64, dy: f64);
    fn focus(&mut self, focused: bool) -> Action;
    fn hold_mouse(&mut self, held: bool);
    fn frame(&mut self, elapsed: Duration) -> Action;
    fn frame_watched(&mut self, elapsed: Duration, watcher: &mut Watcher) -> Action;
    fn minds(&self) -> Option<Vec<CreatureMind>>;
    fn draw(&mut self, width: u32, height: u32) -> Picture;
    fn everything(&mut self, width: u32, height: u32) -> Picture;
    fn record_to(&mut self, path: PathBuf);
    fn open_sound(&mut self);
    fn ticks(&self) -> u64;
    fn change(&mut self, project: &Path, start: &str) -> Result<(), String>;
    fn wear(&mut self, folder: &Path, assets: &Arc<AssetSet>) -> bool;
    fn boxes_run(&mut self) -> BoxesRun;
    fn be_watched(&mut self, by: Watched);
    fn values(&self, object: Option<&str>) -> Option<Values>;
    fn order(&mut self, text: &str) -> Result<(), String>;
    fn take_answer(&mut self) -> Option<Result<String, String>>;
}

impl<G: Game> Guest for Running<G> {
    fn key(&mut self, input: KeyInput) -> Action {
        Running::key(self, input)
    }

    fn text(&mut self, text: &str) {
        Running::text(self, text);
    }

    fn button(&mut self, input: ButtonInput) -> Action {
        Running::button(self, input)
    }

    fn wheel(&mut self, turn: MouseScrollDelta) {
        Running::wheel(self, turn);
    }

    fn pad(&mut self, id: usize, event: PadEvent) -> Action {
        Running::pad(self, id, event)
    }

    fn pointer(&mut self, x: f64, y: f64) {
        Running::pointer(self, x, y);
    }

    fn mouse(&mut self, dx: f64, dy: f64) {
        Running::mouse(self, dx, dy);
    }

    fn focus(&mut self, focused: bool) -> Action {
        Running::focus(self, focused)
    }

    fn hold_mouse(&mut self, held: bool) {
        Running::hold_mouse(self, held);
    }

    fn frame(&mut self, elapsed: Duration) -> Action {
        Running::frame(self, elapsed)
    }

    fn frame_watched(&mut self, elapsed: Duration, watcher: &mut Watcher) -> Action {
        self.frame_seen_by(elapsed, |sim| {
            if let Some(glance) = G::glance(sim) {
                watcher.look(glance);
            }
        })
    }

    fn minds(&self) -> Option<Vec<CreatureMind>> {
        G::minds(self.game().stage().sim())
    }

    fn draw(&mut self, width: u32, height: u32) -> Picture {
        Running::draw(self, width, height)
    }

    fn everything(&mut self, width: u32, height: u32) -> Picture {
        Running::everything(self, width, height)
    }

    fn record_to(&mut self, path: PathBuf) {
        self.game_mut().stage_mut().record_to(path);
    }

    fn open_sound(&mut self) {
        Running::open_sound(self);
    }

    fn boxes_run(&mut self) -> BoxesRun {
        self.game_mut().boxes_run()
    }

    fn be_watched(&mut self, by: Watched) {
        Running::be_watched(self, Some(by));
    }

    fn values(&self, object: Option<&str>) -> Option<Values> {
        self.game().values(object)
    }

    fn order(&mut self, text: &str) -> Result<(), String> {
        Running::order(self, text)
    }

    fn take_answer(&mut self) -> Option<Result<String, String>> {
        Running::take_answer(self)
    }

    fn ticks(&self) -> u64 {
        self.game().stage().ticks()
    }

    fn change(&mut self, project: &Path, start: &str) -> Result<(), String> {
        Running::change(
            self,
            Place {
                project: Some(project),
                start: Some(start),
            },
        )
    }

    fn wear(&mut self, folder: &Path, assets: &Arc<AssetSet>) -> bool {
        Running::wear(self, folder, assets)
    }
}

type Wear = fn(&Path, &Arc<AssetSet>) -> bool;
type Run = fn(Vec<String>) -> u8;
type Begin = fn(u64, &Options) -> Result<Box<dyn Guest>, String>;

pub type Adds = fn(Source) -> Added;

pub struct LinkedGame {
    title: &'static str,
    home: PathBuf,
    reads_levels: bool,
    begin: Begin,
    run: Run,
    wear: Wear,
    program: PathBuf,
    adds: Option<Adds>,
}

impl LinkedGame {
    pub fn new<G: Game + 'static>(home: &Path) -> LinkedGame {
        LinkedGame {
            title: G::TITLE,
            home: home.to_path_buf(),
            reads_levels: G::HAS_PROJECT,
            begin: |seed, options| Ok(Box::new(Running::<G>::start(seed, options)?)),
            run: tickora_app::run_from::<G>,
            wear: G::wear,
            program: std::env::current_exe().unwrap_or_default(),
            adds: None,
        }
    }

    pub fn adding(mut self, adds: Adds) -> LinkedGame {
        self.adds = Some(adds);
        self
    }

    pub(crate) fn adds(&self, source: Source) -> Added {
        let Some(adds) = self.adds else {
            return Added::default();
        };
        guarded(|| adds(source)).unwrap_or_else(|reason| Added {
            warnings: vec![Warning {
                object: None,
                reason: format!("{} cannot add to this level: {reason}", self.title),
            }],
            ..Added::default()
        })
    }

    pub fn with_program(mut self, program: &Path) -> LinkedGame {
        self.program = program.to_path_buf();
        self
    }

    pub(crate) fn program(&self) -> &Path {
        &self.program
    }

    pub(crate) fn wear(&self, folder: &Path, assets: &Arc<AssetSet>) -> bool {
        (self.wear)(folder, assets)
    }

    pub(crate) fn run(&self, words: Vec<String>) -> u8 {
        (self.run)(words)
    }

    pub fn home(&self) -> &Path {
        &self.home
    }

    pub(crate) fn plays(&self, project: &Path) -> Result<(), String> {
        let title = self.title;
        if !self.reads_levels {
            return Err(format!("{title} does not read its levels from a project"));
        }
        let same = |one: &Path, other: &Path| {
            let whole = |path: &Path| path.canonicalize().ok();
            whole(one).is_some() && whole(one) == whole(other)
        };
        if !same(&self.home, project) {
            let home = self.home.display();
            return Err(format!(
                "This editor can only play {title}, the project in {home}"
            ));
        }
        Ok(())
    }

    pub(crate) fn begin(&self, seed: u64, options: &Options) -> Result<Box<dyn Guest>, String> {
        guarded(|| (self.begin)(seed, options))?
    }
}

pub(crate) fn guarded<T>(act: impl FnOnce() -> T) -> Result<T, String> {
    WATCH.call_once(|| {
        let print = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            let place = info.location().map(ToString::to_string);
            let _ = WHERE.try_with(|seen| seen.replace(place));
            print(info);
        }));
    });
    panic::catch_unwind(AssertUnwindSafe(act)).map_err(|panic| {
        let words = panic
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| panic.downcast_ref::<&str>().copied())
            .unwrap_or("it gave no reason");
        let place = WHERE.take();
        let place = place.map_or(String::new(), |place| format!(" ({place})"));
        format!("{words}{place}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_becomes_its_words_and_its_place() {
        assert_eq!(guarded(|| 7), Ok(7));
        let plain = guarded(|| panic!("the door is gone")).unwrap_err();
        assert!(plain.starts_with("the door is gone ("), "{plain}");
        assert!(plain.contains("game.rs:"), "{plain}");
        let made = guarded(|| panic!("{} doors", 2)).unwrap_err();
        assert!(made.starts_with("2 doors ("), "{made}");
        let silent = guarded(|| std::panic::panic_any(7)).unwrap_err();
        assert!(silent.starts_with("it gave no reason"), "{silent}");
    }
}
