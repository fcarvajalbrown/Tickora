use egui::text::{CCursor, CCursorRange, LayoutJob, TextFormat};
use egui::{
    Align, Align2, Color32, Context, FontId, Id, ScrollArea, TextEdit, TextStyle, Ui, vec2,
};
use tickora_core::debugging::{Mark, Spot};
use tickora_core::path::AssetPath;
use tickora_project::{Author, Command, Edit, Kinds, script_of};
use tickora_script::check;
use tickora_script::rows::Script;
use tickora_script::words::WORDS;

use crate::coloring::{Part, parts};
use crate::details::call;
use crate::look;
use crate::open::OpenProject;
use crate::stops::Stops;

pub(crate) const FIELD: &str = "Script";
const GUTTER: &str = "Lines of the script";
const REST_SECONDS: f64 = 1.0;
const LINES_ABOVE: usize = 4;
const LINES_BELOW: usize = 40;
const WORDS_OF_AN_OBJECT: [&str; 4] = ["me", "who", "setting", "is_player"];

#[derive(Clone, Debug, PartialEq, Eq)]
struct Mistaken {
    line: Option<usize>,
    reason: String,
}

struct Draft {
    file: AssetPath,
    from: String,
    text: String,
    typed_at: f64,
}

#[derive(Default)]
pub(crate) struct Writing {
    file: Option<AssetPath>,
    draft: Option<Draft>,
    goes_to: Option<usize>,
    shows: Option<usize>,
    marks: Option<Mark>,
    found: Option<(u64, AssetPath, Vec<Mistaken>)>,
    lost: Option<String>,
}

fn gutter_name() -> Id {
    Id::unique("the lines of the script")
}

fn line_at(text: &str, letter: usize) -> usize {
    1 + text.chars().take(letter).filter(|it| *it == '\n').count()
}

fn field() -> Id {
    Id::unique("the script")
}

fn found(project: &OpenProject, file: &AssetPath) -> Vec<Mistaken> {
    let saving = project.folder().about().saving.unwrap_or_default();
    let checked = check(project.project(), project.file(), saving);
    let here = checked.found.into_iter();
    here.filter(|it| it.file.as_deref() == Some(file.as_str()))
        .map(|it| Mistaken {
            line: it.line,
            reason: it.reason,
        })
        .collect()
}

fn unreadable(file: &AssetPath, text: &str) -> Option<Mistaken> {
    let mistake = Script::read(file.as_str(), text).err()?;
    Some(Mistaken {
        line: mistake.line,
        reason: mistake.reason.to_string(),
    })
}

fn is_known(word: &str, kinds: &Kinds) -> bool {
    let is_it = |it: &String| it == word;
    WORDS.iter().any(|(known, _)| *known == word)
        || WORDS_OF_AN_OBJECT.contains(&word)
        || kinds.iter().chain([kinds.world()]).any(|kind| {
            kind.actions().iter().any(|it| is_it(&it.name))
                || kind.readings().iter().any(|it| is_it(&it.name))
        })
}

fn start_of_line(text: &str, line: usize) -> usize {
    let lines = text.split_inclusive('\n').take(line.saturating_sub(1));
    lines.map(|line| line.chars().count()).sum()
}

fn colored(ui: &Ui, text: &str, kinds: &Kinds, bad: &[usize], stands: Option<usize>) -> LayoutJob {
    let look = look::of(ui.ctx());
    let colors = &look.terminal;
    let font = TextStyle::Monospace.resolve(ui.style());
    let mut job = LayoutJob::default();
    let mut line = 1;
    for (place, part) in parts(text, |word| is_known(word, kinds)) {
        let color = match part {
            Part::Plain => look.colors.text,
            Part::Word => colors.bright_magenta,
            Part::Known => colors.bright_blue,
            Part::Text => colors.bright_green,
            Part::Number => colors.bright_yellow,
            Part::Comment => look.colors.quiet_text,
        };
        for piece in text[place].split_inclusive('\n') {
            let background = if bad.contains(&line) {
                look.colors.warning.gamma_multiply(0.25)
            } else if stands == Some(line) {
                look.colors.accent.gamma_multiply(0.35)
            } else {
                Color32::TRANSPARENT
            };
            let format = TextFormat {
                font_id: font.clone(),
                color,
                background,
                ..TextFormat::default()
            };
            job.append(piece, 0.0, format);
            line += usize::from(piece.ends_with('\n'));
        }
    }
    job
}

impl Writing {
    pub fn open(&mut self, file: Option<AssetPath>, line: Option<usize>) {
        self.file = file;
        self.goes_to = line;
    }

    pub fn see(&mut self, mark: &Mark) {
        if let (Ok(file), Spot::Line(line)) = (AssetPath::new(&mark.file), &mark.spot) {
            self.file = Some(file);
            self.shows = Some(*line);
        }
    }

    pub fn take_mark(&mut self) -> Option<Mark> {
        self.marks.take()
    }

    pub fn is_writing(&self) -> bool {
        self.draft.is_some()
    }

    pub fn has_keyboard(&self, context: &Context) -> bool {
        context.memory(|memory| memory.has_focus(field()))
    }

    fn shown(&self, project: &OpenProject) -> Option<AssetPath> {
        let own = script_of(project.file());
        self.file.clone().or(own)
    }

    pub fn finish(&mut self, project: &mut OpenProject) {
        let Some(draft) = self.draft.take() else {
            return;
        };
        let file = draft.file;
        let now = project.project().script(&file).unwrap_or_default();
        if draft.text == now {
            return;
        }
        self.lost = (now != draft.from).then(|| {
            "It was changed elsewhere while you wrote. Yours is kept; Undo shows the other"
                .to_string()
        });
        let edit = Edit::Script(Some(draft.text));
        let commands = vec![Command::new(&file, edit)];
        let name = format!("Write {file}");
        if let Err(refusal) = project.run(Author::Person, &name, commands) {
            self.lost = Some(refusal.to_string());
        }
    }

    pub fn end(&mut self, context: &Context, project: &mut OpenProject) {
        let Some(draft) = &self.draft else {
            return;
        };
        let rested = context.input(|input| input.time) - draft.typed_at;
        if rested >= REST_SECONDS || !self.has_keyboard(context) {
            self.finish(project);
            context.request_repaint();
        } else {
            let left = std::time::Duration::from_secs_f64(REST_SECONDS - rested);
            context.request_repaint_after(left);
        }
    }

    fn mistakes(&mut self, project: &OpenProject, file: &AssetPath) -> Vec<Mistaken> {
        if let Some(draft) = self.draft.as_ref().filter(|it| it.file == *file) {
            return unreadable(file, &draft.text).into_iter().collect();
        }
        let at = project.revision();
        let is_now = |it: &(u64, AssetPath, _)| it.0 == at && it.1 == *file;
        if !self.found.as_ref().is_some_and(is_now) {
            self.found = Some((at, file.clone(), found(project, file)));
        }
        let found = self.found.as_ref();
        found.map_or_else(Vec::new, |(.., found)| found.clone())
    }

    fn head(&mut self, ui: &mut Ui, project: &OpenProject, file: &AssetPath, wrong: &[Mistaken]) {
        let warning = look::of(ui.ctx()).colors.warning;
        let own = script_of(project.file());
        let files = project.project().scripts().map(|(file, _)| file.clone());
        let mut files: Vec<AssetPath> = own.into_iter().chain(files).collect();
        files.sort();
        files.dedup();
        ui.horizontal(|ui| {
            ui.add_space(look::of(ui.ctx()).sizes.between_wide);
            let list = egui::ComboBox::from_id_salt("script file")
                .selected_text(file.as_str())
                .show_ui(ui, |ui| {
                    for one in files {
                        if ui.selectable_label(one == *file, one.as_str()).clicked() {
                            self.file = Some(one);
                        }
                    }
                });
            call(ui, &list.response, "Script file");
            if let Some(lost) = &self.lost {
                ui.colored_label(warning, lost);
            }
            if wrong.is_empty() {
                ui.weak("No mistakes");
            }
        });
        for mistake in wrong {
            ui.horizontal_wrapped(|ui| {
                ui.add_space(look::of(ui.ctx()).sizes.between_wide);
                if let Some(line) = mistake.line {
                    let button = ui.small_button(format!("Line {line}"));
                    if button.on_hover_text("Go to it").clicked() {
                        self.goes_to = Some(line);
                    }
                }
                ui.colored_label(warning, &mistake.reason);
            });
        }
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        project: &OpenProject,
        stops: &Stops,
        stands: Option<&Mark>,
    ) {
        let Some(file) = self.shown(project) else {
            return;
        };
        let is_gone = project.project().script(&file).is_none()
            && script_of(project.file()).as_ref() != Some(&file);
        if is_gone && self.draft.is_none() {
            self.file = None;
            return;
        }
        let wrong = self.mistakes(project, &file);
        let before = self.draft.is_some();
        self.head(ui, project, &file, &wrong);
        let bad: Vec<usize> = wrong.iter().filter_map(|it| it.line).collect();
        let now = project.project().script(&file).unwrap_or_default();
        let mut text = match self.draft.as_ref().filter(|it| it.file == file) {
            Some(draft) => draft.text.clone(),
            None => now.to_string(),
        };
        let kinds = project.project().kinds();
        let look = look::of(ui.ctx());
        let font: FontId = TextStyle::Monospace.resolve(ui.style());
        let height = ui.text_style_height(&TextStyle::Monospace);
        let digits = text.lines().count().max(100).to_string().len();
        let wide = ui.fonts_mut(|fonts| fonts.glyph_width(&font, '0')) * (digits + 4) as f32;
        let goes_to = self.goes_to.take();
        let shows = self.shows.take().or(goes_to);
        let marked = stops.lines_of(&file);
        let stands = stands.filter(|mark| mark.file == file.as_str());
        let stands = stands.and_then(|mark| match mark.spot {
            Spot::Line(line) => Some(line),
            Spot::Box { .. } => None,
        });
        ScrollArea::both()
            .auto_shrink(false)
            .id_salt((FIELD, &file))
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let (gutter, _) =
                        ui.allocate_exact_size(vec2(wide, height), egui::Sense::hover());
                    let mut layouter = |ui: &Ui, text: &dyn egui::TextBuffer, _: f32| {
                        let job = colored(ui, text.as_str(), kinds, &bad, stands);
                        ui.fonts_mut(|fonts| fonts.layout_job(job))
                    };
                    if let Some(line) = goes_to {
                        let at = CCursor::new(start_of_line(&text, line));
                        let mut state = TextEdit::load_state(ui.ctx(), field()).unwrap_or_default();
                        state.cursor.set_char_range(Some(CCursorRange::one(at)));
                        state.store(ui.ctx(), field());
                        ui.memory_mut(|memory| memory.request_focus(field()));
                    }
                    let hint =
                        "The steps you choose in Details are written here. You can write too";
                    let output = TextEdit::multiline(&mut text)
                        .id(field())
                        .code_editor()
                        .hint_text(hint)
                        .frame(egui::Frame::NONE)
                        .desired_width(f32::INFINITY)
                        .desired_rows(LINES_BELOW)
                        .layouter(&mut layouter)
                        .show(ui);
                    let all = egui::Rect::from_min_max(
                        gutter.min,
                        egui::pos2(gutter.right(), output.response.rect.bottom()),
                    );
                    let side = ui.interact(all, gutter_name(), egui::Sense::click());
                    call(ui, &side, GUTTER);
                    let side = side.on_hover_text("Click to stop the game at a line, or press F9");
                    let pressed = side.interact_pointer_pos().filter(|_| side.clicked());
                    let mut number = 1;
                    let mut starts = true;
                    for row in &output.galley.rows {
                        let top = output.galley_pos.y + row.pos.y;
                        let is_here = |at: egui::Pos2| (top..top + row.height()).contains(&at.y);
                        if pressed.is_some_and(is_here) {
                            self.marks = Some(Mark::line(file.as_str(), number));
                        }
                        if starts {
                            if marked.contains(&number) {
                                let middle =
                                    egui::pos2(gutter.left() + height / 2.0, top + height / 2.0);
                                let color = look.colors.warning;
                                ui.painter().circle_filled(middle, height * 0.3, color);
                            }
                            let color = if bad.contains(&number) {
                                look.colors.warning
                            } else {
                                look.colors.quiet_text
                            };
                            let at = egui::pos2(gutter.right() - height / 2.0, top);
                            let painter = ui.painter();
                            painter.text(at, Align2::RIGHT_TOP, number, font.clone(), color);
                            if shows == Some(number) {
                                let around = LINES_ABOVE as f32 * height;
                                let place = egui::Rect::from_min_size(at, vec2(1.0, height));
                                let place = place.expand2(vec2(0.0, around));
                                ui.scroll_to_rect(place, Some(Align::Center));
                            }
                        }
                        starts = row.ends_with_newline;
                        number += usize::from(starts);
                    }
                    call(ui, &output.response.response, FIELD);
                    let cursor = output.cursor_range.map(|range| range.primary.index);
                    if let Some(letter) = cursor
                        && self.has_keyboard(ui.ctx())
                        && ui.input_mut(|input| {
                            input.consume_key(egui::Modifiers::NONE, egui::Key::F9)
                        })
                    {
                        let line = line_at(&text, letter.into());
                        self.marks = Some(Mark::line(file.as_str(), line));
                    }
                    if output.response.response.changed() {
                        let from = match self.draft.take() {
                            Some(draft) => draft.from,
                            None => now.to_string(),
                        };
                        self.lost = None;
                        self.draft = Some(Draft {
                            file: file.clone(),
                            from,
                            text,
                            typed_at: ui.input(|input| input.time),
                        });
                    }
                });
            });
        if before != self.draft.is_some() {
            ui.ctx().request_repaint();
        }
    }
}
