use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tickora_core::home;
use tickora_core::path::AssetPath;
use tickora_project::{Command, Edit, Json};

use crate::questions::HeldBack;
use crate::wire::{count, member, number, object, text};

pub const EDITOR_SETTINGS: &str = "editor-settings.json";
pub const COUNTED_TOGETHER: Duration = Duration::from_secs(300);
const EDITOR: &str = "editor";
const USUAL_NUMBER: u32 = 50;
const BYTE_ORDER_MARK: char = '\u{feff}';

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    Allow,
    #[default]
    Ask,
    Deny,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ManyDeletes {
    pub rule: Rule,
    pub above: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stopped {
    pub now: usize,
    pub before: usize,
    pub many: ManyDeletes,
}

#[derive(Clone, Debug)]
pub struct Guard {
    pub many: ManyDeletes,
    pub held_back: Vec<HeldBack>,
    counted_together: Duration,
    recent: Vec<(Instant, usize)>,
}

impl Rule {
    pub const ALL: [Rule; 3] = [Rule::Allow, Rule::Ask, Rule::Deny];

    pub fn word(self) -> &'static str {
        match self {
            Rule::Allow => "allow",
            Rule::Ask => "ask",
            Rule::Deny => "deny",
        }
    }
}

impl Default for ManyDeletes {
    fn default() -> ManyDeletes {
        ManyDeletes {
            rule: Rule::default(),
            above: USUAL_NUMBER,
        }
    }
}

impl ManyDeletes {
    pub fn to_json(self) -> Json {
        object(vec![
            ("rule", text(self.rule.word())),
            ("above", count(self.above as usize)),
        ])
    }

    pub(crate) fn read(json: &Json) -> Option<ManyDeletes> {
        let word = member(json, "rule").and_then(Json::text)?;
        Some(ManyDeletes {
            rule: Rule::ALL.into_iter().find(|rule| rule.word() == word)?,
            above: u32::try_from(member(json, "above").and_then(number)?).ok()?,
        })
    }
}

impl Default for Guard {
    fn default() -> Guard {
        Guard::counting(COUNTED_TOGETHER)
    }
}

impl Guard {
    pub fn counting(counted_together: Duration) -> Guard {
        Guard {
            many: ManyDeletes::default(),
            held_back: Vec::new(),
            counted_together,
            recent: Vec::new(),
        }
    }

    pub fn recent(&self) -> usize {
        let counts = |at: &Instant| at.elapsed() < self.counted_together;
        let recent = self.recent.iter().filter(|(at, _)| counts(at));
        recent.map(|(_, deleted)| deleted).sum()
    }

    pub fn check(&self, now: usize) -> Result<(), Stopped> {
        let before = self.recent();
        let is_many = now > 0 && now + before > self.many.above as usize;
        if is_many && self.many.rule != Rule::Allow {
            return Err(Stopped {
                now,
                before,
                many: self.many,
            });
        }
        Ok(())
    }

    pub fn check_not_held_back<'a>(
        &self,
        commands: impl IntoIterator<Item = &'a Command>,
    ) -> Result<(), String> {
        for command in commands {
            let mut held_back = self.held_back.iter();
            let Some(held) = held_back.find(|held| held.holds(command)) else {
                continue;
            };
            return Err(held.why(&command.file));
        }
        Ok(())
    }

    pub fn check_may_go(&self, file: &AssetPath) -> Result<(), String> {
        let mut held_back = self.held_back.iter();
        let held = held_back.find(|held| held.level == *file && held.ids.is_none());
        held.map_or(Ok(()), |held| Err(held.why(file)))
    }

    pub fn count(&mut self, deleted: usize) {
        let together = self.counted_together;
        self.recent.retain(|(at, _)| at.elapsed() < together);
        if deleted > 0 {
            self.recent.push((Instant::now(), deleted));
        }
    }

    pub fn forget(&mut self) {
        self.recent.clear();
    }
}

impl Stopped {
    pub fn why(&self, what_to_do: &str) -> String {
        let Stopped { now, before, many } = self;
        let objects = |count: usize| match count {
            1 => "1 object".to_string(),
            count => format!("{count} objects"),
        };
        let minutes = COUNTED_TOGETHER.as_secs() / 60;
        let others = match before {
            0 => String::new(),
            before => format!(", after {} in the last {minutes} minutes", objects(*before)),
        };
        let above = many.above;
        let rule = match many.rule {
            Rule::Deny => format!("the person does not let an agent delete more than {above}"),
            _ => format!("above {above} the person has to agree"),
        };
        format!(
            "this would delete {}{others}, and {rule}. Nothing was changed. {what_to_do}",
            objects(*now)
        )
    }
}

pub fn deletes<'a>(commands: impl IntoIterator<Item = &'a Command>) -> usize {
    let commands = commands.into_iter();
    commands
        .filter(|command| matches!(command.edit, Edit::Delete(_)))
        .count()
}

pub fn settings_of_the_person() -> Option<PathBuf> {
    let folder = home::folder(EDITOR, |name| std::env::var_os(name))?;
    Some(folder.join(EDITOR_SETTINGS))
}

pub fn without_mark(text: &str) -> &str {
    text.strip_prefix(BYTE_ORDER_MARK).unwrap_or(text)
}

pub fn is_settings_of_the_person(name: &Path) -> bool {
    let name = name.file_name().and_then(|name| name.to_str());
    name.is_some_and(|name| name.eq_ignore_ascii_case(EDITOR_SETTINGS))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guard(rule: Rule, above: u32) -> Guard {
        Guard {
            many: ManyDeletes { rule, above },
            ..Guard::default()
        }
    }

    #[test]
    fn it_begins_with_a_question_above_fifty() {
        let guard = Guard::default();
        assert_eq!(guard.check(50), Ok(()));
        let stopped = guard.check(51).unwrap_err();
        assert_eq!((stopped.many.rule, stopped.many.above), (Rule::Ask, 50));
    }

    #[test]
    fn small_deletes_in_a_row_count_together_until_time_has_passed() {
        let mut guard = Guard::default();
        assert_eq!(guard.check(40), Ok(()));
        guard.count(40);
        let stopped = guard.check(40).unwrap_err();
        assert_eq!((stopped.now, stopped.before), (40, 40));
        assert!(stopped.why("").contains("after 40 objects"));
        assert_eq!(guard.check(10), Ok(()));
        assert_eq!(guard.check(0), Ok(()));
        guard.forget();
        assert_eq!(guard.check(40), Ok(()));

        let mut short = Guard::counting(Duration::ZERO);
        short.count(40);
        assert_eq!(short.check(40), Ok(()));
    }

    #[test]
    fn allow_never_stops_and_deny_says_so() {
        let mut free = guard(Rule::Allow, 1);
        free.count(500);
        assert_eq!(free.check(500), Ok(()));
        let why = guard(Rule::Deny, 3).check(4).unwrap_err().why("Ask.");
        assert!(
            why.contains("does not let") && why.ends_with("Ask."),
            "{why}"
        );
    }

    #[test]
    fn a_rule_reads_back_as_it_was_written() {
        for rule in Rule::ALL {
            let many = ManyDeletes { rule, above: 7 };
            assert_eq!(ManyDeletes::read(&many.to_json()), Some(many));
        }
        assert_eq!(ManyDeletes::read(&text("ask")), None);
    }
}
