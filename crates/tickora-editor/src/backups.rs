use egui::{Context, Grid, ScrollArea, Ui, ViewportCommand};
use tickora_core::path::AssetPath;
use tickora_project::backup::{DAYS_KEPT, MOST_BYTES, NEWEST_KEPT};
use tickora_project::{BACKUP_FOLDER, Backup, Clash, Keep, Why};

use crate::app::{Answer, EditorApp, Said, question};
use crate::orders::Order;
use crate::outside::also_undone;

pub(crate) const SECONDS_UNTIL_KEPT: f64 = 10.0;
pub(crate) const MOST_SHOWN: usize = 8;
const TALLEST_LIST: f32 = 320.0;

pub(crate) enum Asks {
    Outside(Vec<Clash>),
    NeverSaved(Backup),
    BringBack(Backup),
    Clashes(Backup, Vec<Clash>),
}

#[derive(Default)]
pub(crate) struct Safety {
    is_wanted: bool,
    is_new_project: bool,
    kept: Option<u64>,
    unsaved_since: Option<f64>,
    pub asks: Vec<Asks>,
    pub later: Vec<Clash>,
    pub unreadable: Vec<String>,
    pub deleted: Vec<AssetPath>,
    pub refused: Option<String>,
    pub undone_is_kept: bool,
    shown: Vec<(Backup, Vec<AssetPath>)>,
}

pub(crate) fn ago(seconds: u64) -> String {
    let (count, unit) = match seconds {
        0..60 => return "Just now".to_string(),
        60..3_600 => (seconds / 60, "minute"),
        3_600..86_400 => (seconds / 3_600, "hour"),
        _ => (seconds / 86_400, "day"),
    };
    let many = if count == 1 { "" } else { "s" };
    format!("{count} {unit}{many} ago")
}

pub(crate) fn shortened(lines: impl ExactSizeIterator<Item = String>) -> String {
    let more = lines.len().saturating_sub(MOST_SHOWN);
    let mut lines: Vec<String> = lines.take(MOST_SHOWN).collect();
    if more > 0 {
        lines.push(format!("and {more} more"));
    }
    lines.join("\n")
}

fn both(clashes: &[Clash], mine: &str, theirs: &str) -> String {
    let lines = clashes.iter().map(|clash| {
        let Clash { file, what, .. } = clash;
        format!(
            "{file}, {what}. {mine}: {}. {theirs}: {}.",
            clash.mine, clash.theirs
        )
    });
    shortened(lines)
}

fn listed(files: &[AssetPath]) -> String {
    shortened(files.iter().map(ToString::to_string))
}

impl Safety {
    pub fn for_a_new_project(&mut self) {
        *self = Safety {
            is_wanted: self.is_wanted,
            is_new_project: true,
            ..Safety::default()
        };
    }

    pub fn is_wanted(&self) -> bool {
        self.is_wanted
    }

    pub fn is_asking(&self) -> bool {
        !self.asks.is_empty()
    }
}

impl EditorApp {
    pub fn keep_backups(&mut self) {
        self.safety.is_wanted = true;
        if let Some(project) = &mut self.project {
            project.keep_backups();
            self.safety.for_a_new_project();
        }
    }

    pub(crate) fn has_lost_its_graphics(&self) -> bool {
        let graphics = self.graphics.as_ref();
        graphics.is_some_and(|graphics| graphics.device.loss().is_some())
    }

    pub(crate) fn leave_without_graphics(&mut self, context: &Context) {
        self.finish_details();
        if let Some(project) = &mut self.project {
            project.keep_unsaved_work();
        }
        context.send_viewport_cmd(ViewportCommand::Close);
    }

    pub(crate) fn keep_work_safe(&mut self, context: &Context) {
        if std::mem::take(&mut self.safety.is_new_project) && !self.is_open_elsewhere() {
            self.look_for_work_never_saved();
        }
        let Some(project) = &mut self.project else {
            return;
        };
        if project.backups().is_none() || self.safety.kept == Some(project.revision()) {
            return;
        }
        if !project.has_unsaved_changes() {
            project.keep_unsaved_work();
            self.safety.kept = Some(project.revision());
            self.safety.unsaved_since = None;
            return;
        }
        let now = context.input(|input| input.time);
        let since = *self.safety.unsaved_since.get_or_insert(now);
        let left = SECONDS_UNTIL_KEPT - (now - since);
        if left > 0.0 {
            context.request_repaint_after_secs(left as f32);
            return;
        }
        project.keep_unsaved_work();
        self.safety.unsaved_since = None;
        if project.backup_problem().is_none() {
            self.safety.kept = Some(project.revision());
        }
    }

    fn look_for_work_never_saved(&mut self) {
        let Some(project) = &mut self.project else {
            return;
        };
        let Some(backups) = project.backups() else {
            return;
        };
        for backup in backups.never_saved().unwrap_or_default() {
            match project.plan_to_bring_back(&backup, Keep::Mine) {
                Ok(plan) if plan.is_empty() && plan.clashes().is_empty() => {
                    let _ = backups.remove(&backup);
                }
                Ok(_) => self.safety.asks.push(Asks::NeverSaved(backup)),
                Err(reason) => {
                    let _ = backups.leave(&backup);
                    self.said = Some(Said::Failed(reason));
                }
            }
        }
    }

    pub(crate) fn ask_about_files(&mut self, context: &Context) {
        if self.safety.asks.is_empty() {
            return;
        }
        let asks = self.safety.asks.remove(0);
        let answer = self.ask(context, &asks);
        let Some(answer) = answer else {
            self.safety.asks.insert(0, asks);
            return;
        };
        match (asks, answer) {
            (Asks::Outside(clashes), Answer::Save) => self.settle_clashes(&clashes, Keep::Mine),
            (Asks::Outside(clashes), Answer::GoOn) => self.settle_clashes(&clashes, Keep::Theirs),
            (Asks::Outside(clashes), Answer::Stay) => {
                let words = "Two versions stay as they are. Saving asks again";
                self.said = Some(Said::Failed(words.to_string()));
                self.safety.later = clashes;
            }
            (Asks::NeverSaved(backup) | Asks::BringBack(backup), Answer::Save) => {
                self.bring_back(backup, None);
            }
            (Asks::NeverSaved(backup), _) => self.leave_in_the_list(&backup),
            (Asks::BringBack(_), _) => {}
            (Asks::Clashes(backup, seen), Answer::Save) => {
                self.bring_back(backup, Some((seen, Keep::Mine)));
            }
            (Asks::Clashes(backup, seen), Answer::GoOn) => {
                self.bring_back(backup, Some((seen, Keep::Theirs)));
            }
            (Asks::Clashes(backup, _), Answer::Stay) => self.leave_in_the_list(&backup),
        }
        context.request_repaint();
    }

    fn ask(&self, context: &Context, asks: &Asks) -> Option<Answer> {
        match asks {
            Asks::Outside(clashes) => {
                let about = both(clashes, "Yours", "The other");
                let about = format!(
                    "{about}\nEverything else is taken from both. Undo takes the other program's change back."
                );
                let answers = ["Keep Mine", "Take the Other", "Decide Later"];
                let asks = "Another program changed what you changed too. Which one stays?";
                question(context, asks, &about, answers)
            }
            Asks::NeverSaved(backup) => {
                let about = format!(
                    "The editor stopped before this was saved. The copy is from: {}.\n{}\nIt comes back as one step that Undo takes away. Your files stay as they are until you save.",
                    ago(backup.seconds_ago()).to_lowercase(),
                    listed(&backup.files()),
                );
                let answers = ["Bring It Back", "Leave It", ""];
                question(context, "Bring back what was not saved?", &about, answers)
            }
            Asks::BringBack(backup) => {
                let project = self.project.as_ref()?;
                let plan = project.plan_to_bring_back(backup, Keep::Mine).ok();
                let at_once = plan.iter().flat_map(|plan| plan.written_at_once());
                let at_once: Vec<AssetPath> = at_once.cloned().collect();
                let mut about = format!(
                    "{}, {}.\n{}\nThey come back as one step that Undo takes away, and are written when you save.",
                    backup.why().about(),
                    ago(backup.seconds_ago()).to_lowercase(),
                    listed(&backup.files()),
                );
                if !at_once.is_empty() {
                    about += &format!(
                        "\nNot part of that step, and written at once after a backup of what is there now:\n{}",
                        listed(&at_once)
                    );
                }
                let answers = ["Bring Back", "", "Cancel"];
                question(context, "Bring back this backup?", &about, answers)
            }
            Asks::Clashes(_, clashes) => {
                let about = both(clashes, "Now", "In the backup");
                let asks = "This was changed after the backup was made. Which one stays?";
                let answers = ["Keep What Is There", "Take the Backup", "Cancel"];
                question(context, asks, &about, answers)
            }
        }
    }

    fn leave_in_the_list(&mut self, backup: &Backup) {
        let backups = self.project.as_ref().and_then(|it| it.backups());
        let is_waiting = backup.why() == Why::Unsaved;
        let Some(backups) = backups.filter(|_| is_waiting) else {
            return;
        };
        self.said = Some(match backups.leave(backup) {
            Ok(()) => Said::Done("It stays under File, Backups".to_string()),
            Err(reason) => Said::Failed(reason),
        });
    }

    fn bring_back(&mut self, backup: Backup, answered: Option<(Vec<Clash>, Keep)>) {
        let Some(project) = &mut self.project else {
            return;
        };
        let clashes = match project.plan_to_bring_back(&backup, Keep::Mine) {
            Ok(plan) => plan.clashes().to_vec(),
            Err(reason) => {
                self.said = Some(Said::Failed(reason));
                return;
            }
        };
        let (seen, keep) = answered.unwrap_or((Vec::new(), Keep::Mine));
        if !clashes.is_empty() && clashes != seen {
            self.safety.asks.insert(0, Asks::Clashes(backup, clashes));
            return;
        }
        let before = project.file().clone();
        let came = project.bring_back(&backup, keep);
        let is_kept = project.tells_of_kept_undone();
        self.said = Some(match came {
            Ok(true) => {
                let count = backup.files().len();
                let words = format!("Brought back {count} files. Undo takes the step away");
                Said::Done(also_undone(words, is_kept))
            }
            Ok(false) => Said::Done("Everything in this backup is there already".to_string()),
            Err(reason) => Said::Failed(reason),
        });
        if *project.file() != before {
            self.change_level_from(before);
        }
        let is_safe = self.project.as_mut().is_some_and(|project| {
            project.keep_unsaved_work();
            project.backup_problem().is_none()
        });
        if is_safe && matches!(self.said, Some(Said::Done(_))) {
            self.replaced(&backup);
        }
    }

    fn replaced(&mut self, backup: &Backup) {
        let backups = self.project.as_ref().and_then(|it| it.backups());
        if let Some(backups) = backups.filter(|_| backup.why() == Why::Unsaved)
            && let Err(reason) = backups.leave(backup)
        {
            self.said = Some(Said::Failed(reason));
        }
    }

    pub(crate) fn list_backups(&mut self) {
        let backups = self.project.as_ref().and_then(|it| it.backups());
        let all = backups.map_or(Ok(Vec::new()), |backups| backups.all());
        let all = all.unwrap_or_default().into_iter();
        self.safety.shown = all
            .filter(|backup| backup.why() != Why::Unsaved)
            .map(|backup| {
                let files = backup.files();
                (backup, files)
            })
            .collect();
    }

    pub(crate) fn ask_to_bring_back(&mut self, backup: Backup) {
        self.dialog = None;
        self.safety.asks.push(Asks::BringBack(backup));
    }

    pub(crate) fn backup_list(&self, ui: &mut Ui) -> Option<Order> {
        let mut chosen = None;
        ui.strong("Backups");
        ui.label(format!(
            "Copies of the files that changed, in {BACKUP_FOLDER} of this project. Kept are your newest {NEWEST_KEPT}, then the last one of each day for {DAYS_KEPT} days, and as many of an agent and of other programs. What an agent took away stays {DAYS_KEPT} days. All together up to {} MB. The newest copy of a file and your own last version are never removed.",
            MOST_BYTES / 1024 / 1024
        ));
        ui.add_space(8.0);
        if self.safety.shown.is_empty() {
            ui.weak("There is no backup yet");
        }
        ScrollArea::vertical()
            .max_height(TALLEST_LIST)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                Grid::new("backups")
                    .num_columns(4)
                    .striped(true)
                    .show(ui, |ui| {
                        for (backup, files) in &self.safety.shown {
                            ui.label(ago(backup.seconds_ago()));
                            ui.label(backup.why().about());
                            let count = match files.as_slice() {
                                [file] => file.to_string(),
                                files => format!("{} files", files.len()),
                            };
                            ui.weak(count).on_hover_text(listed(files));
                            let button = ui.small_button("Bring Back...");
                            let button = button.on_hover_text("Asks first, and can be undone");
                            if button.clicked() {
                                chosen = Some(Order::BringBack(backup.clone()));
                            }
                            ui.end_row();
                        }
                    });
            });
        chosen
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_age_is_told_in_the_largest_unit() {
        for (seconds, words) in [
            (0, "Just now"),
            (60, "1 minute ago"),
            (7_199, "1 hour ago"),
            (86_400 * 3, "3 days ago"),
        ] {
            assert_eq!(ago(seconds), words);
        }
    }

    #[test]
    fn a_long_list_is_cut_and_says_so() {
        let lines = (0..10).map(|number| number.to_string());
        assert!(shortened(lines).ends_with("7\nand 2 more"));
    }
}
