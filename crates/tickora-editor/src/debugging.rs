use egui::Context;
use tickora_core::debugging::{Mark, Spot};
use tickora_core::path::AssetPath;
use tickora_link::{Debug, Debugged, Debugging, refused};
use tickora_project::{Json, graph_of, is_shared};

use crate::app::{EditorApp, Said};
use crate::debugger::{Wish, function_in, where_is};
use crate::open::OpenProject;
use crate::panel::Panel;
use crate::selection::Selection;
use crate::stops::Stops;

const NOT_PLAYED_HERE: &str =
    "no game is played in the 3D view of the editor; start one with tickora_play";
const NO_SCRIPT: &str = "That file is not in the project any more";

impl EditorApp {
    pub fn stops(&self) -> &Stops {
        &self.stops
    }

    pub(crate) fn follow_the_debugger(&mut self, context: &Context) {
        if let Some(project) = &self.project {
            self.stops.follow(project);
        }
        let Some(play) = &mut self.play else {
            self.stood_at = None;
            self.debugger.told = None;
            return;
        };
        let marks = self.stops.marks().map(|(mark, _)| mark);
        if !marks.eq(play.watched().borrow().marks()) {
            let marks = self.stops.marks().map(|(mark, _)| mark.clone());
            play.watched().borrow_mut().set_marks(marks);
        }
        if let Some(answer) = play.take_answer() {
            self.debugger.told = Some(answer);
        }
        let stands = play.stands().then(|| play.stands_at());
        if stands == self.stood_at {
            return;
        }
        let stopped_now = stands.is_some() && self.stood_at.is_none();
        self.stood_at.clone_from(&stands);
        if stopped_now {
            play.detach(context);
            self.open(Panel::Debugger);
            self.bring_forward(Panel::Debugger);
        }
        if let Some(Some(mark)) = stands {
            self.see_the_mark(&mark);
        }
        context.request_repaint();
    }

    fn see_the_mark(&mut self, mark: &Mark) {
        match &mark.spot {
            Spot::Line(_) => {
                self.details.script.see(mark);
                self.open(Panel::Script);
                self.bring_forward(Panel::Script);
            }
            Spot::Box { .. } if self.draws(&mark.file) => {
                self.graph.see(mark);
                self.open(Panel::Graph);
                self.bring_forward(Panel::Graph);
            }
            Spot::Box { .. } => {
                self.said = Some(Said::Done(format!("It is drawn: {}", where_is(mark))));
            }
        }
    }

    fn draws(&self, file: &str) -> bool {
        let level = self.project.as_ref().map(OpenProject::file);
        let own = level.and_then(graph_of);
        is_shared(file) || own.is_some_and(|own| own.as_str() == file)
    }

    fn see_the_function(&mut self, name: &str) {
        let Some(project) = &self.project else {
            return;
        };
        let level = self
            .play
            .as_ref()
            .map_or(project.file(), |play| play.file());
        if let Some(mark) = function_in(project, level, name) {
            self.see_the_mark(&mark);
            return;
        }
        let drawn = graph_of(level).map_or_else(String::new, |file| file.to_string());
        let words = format!("{name} is in no script; look for it in {drawn}");
        self.said = Some(Said::Done(words));
    }

    fn text_of(&self, mark: &Mark) -> Result<String, String> {
        let file = AssetPath::new(&mark.file)?;
        let project = self.project.as_ref().ok_or(NO_SCRIPT)?;
        let text = project.project().script(&file).ok_or(NO_SCRIPT)?;
        Ok(text.to_string())
    }

    pub(crate) fn put_a_mark(&mut self, mark: &Mark) -> Result<Mark, String> {
        let text = self.text_of(mark)?;
        self.stops.put(mark, &text)
    }

    pub(crate) fn debug_for_the_agent(&mut self, asked: &Debugging) -> Json {
        let did = match (&asked.what, &mut self.play) {
            (Debug::Look, _) => Ok(()),
            (Debug::Mark(mark), _) => self.put_a_mark(mark).map(drop),
            (Debug::TakeAway(mark), _) if self.stops.take_away(mark) => Ok(()),
            (Debug::TakeAway(mark), _) => Err(format!("there is no mark at {}", where_is(mark))),
            (_, None) => Err(NOT_PLAYED_HERE.to_string()),
            (Debug::Order(order), Some(play)) => {
                play.follow_order(*order);
                Ok(())
            }
            (Debug::Say(said), Some(play)) => {
                self.debugger.told = None;
                play.say(said)
            }
        };
        match did {
            Ok(()) => self.what_the_debugger_knows(asked.about.as_deref()),
            Err(why) => refused(&why),
        }
    }

    fn what_the_debugger_knows(&mut self, about: Option<&str>) -> Json {
        let marks = self.stops.marks().map(|(mark, _)| mark.clone()).collect();
        let Some(play) = &mut self.play else {
            return Debugged {
                marks,
                ..Debugged::default()
            }
            .to_json();
        };
        let values = play.values(about);
        let debugger = play.watched().borrow();
        Debugged {
            is_playing: true,
            stands: debugger.stands(),
            is_on_its_way: debugger.is_on_its_way(),
            ticks: play.ticks(),
            now: debugger.now(),
            ran: debugger.rows(),
            marks,
            values,
            answer: self.debugger.told.clone(),
        }
        .to_json()
    }

    fn turn_a_mark(&mut self, mark: &Mark) {
        let turned = self
            .text_of(mark)
            .and_then(|text| self.stops.turn(mark, &text));
        if let Err(why) = turned {
            self.said = Some(Said::Failed(why));
        }
    }

    pub(crate) fn do_as_the_debugger_wishes(&mut self, context: &Context) {
        if let Some(mark) = self.details.script.take_mark() {
            if let Some(project) = &mut self.project {
                self.details.script.finish(project);
            }
            self.turn_a_mark(&mark);
            context.request_repaint();
        }
        if let Some(mark) = self.graph.take_mark() {
            self.turn_a_mark(&mark);
            context.request_repaint();
        }
        for wish in self.debugger.take_wishes() {
            context.request_repaint();
            match wish {
                Wish::Select(target) => self.selection = Selection::only(Some(target)),
                Wish::See(mark) => self.see_the_mark(&mark),
                Wish::Function(name) => self.see_the_function(&name),
                Wish::Mark(mark) => self.turn_a_mark(&mark),
                Wish::TakeAway(mark) => drop(self.stops.take_away(&mark)),
                Wish::Order(order) => {
                    if let Some(play) = &mut self.play {
                        play.follow_order(order);
                    }
                }
                Wish::Say(order) => {
                    if let Some(play) = &mut self.play {
                        self.debugger.told = play.say(&order).err().map(Err);
                    }
                }
                Wish::Forget => {
                    if let Some(play) = &self.play {
                        play.watched().borrow_mut().forget_rows();
                    }
                }
            }
        }
    }
}
