use std::collections::VecDeque;
use std::time::{Duration, Instant};

use tickora_core::path::AssetPath;
use tickora_project::{Command, Edit, Json, ObjectId};

use crate::wire::{count, member, object, refused, text};

pub const RESTS_AFTER_NO: Duration = Duration::from_secs(120);
const MOST_WAITING: usize = 8;
const MOST_ANSWERS_KEPT: usize = 32;

#[derive(Clone, Debug, PartialEq)]
pub enum Question {
    DeleteFile(AssetPath),
    Settings(Json),
    PlayInWindow(Option<AssetPath>),
    DeleteObjects {
        level: AssetPath,
        ids: Vec<ObjectId>,
    },
    BringBack(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answered {
    Yes(String),
    No,
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply {
    Yes(String),
    No,
    Waiting(u64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Waiting {
    pub number: u64,
    pub about: Question,
}

#[derive(Clone, Debug)]
pub struct Questions {
    rests_after_no: Duration,
    refused: Vec<(Question, Instant)>,
    asked: u64,
    waiting: VecDeque<Waiting>,
    answered: VecDeque<(Waiting, Answered)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HeldBack {
    pub level: AssetPath,
    pub ids: Option<Vec<ObjectId>>,
    pub was_refused: bool,
}

impl HeldBack {
    fn of(about: &Question, was_refused: bool) -> Option<HeldBack> {
        let (level, ids) = match about {
            Question::DeleteObjects { level, ids } => (level, Some(ids.clone())),
            Question::DeleteFile(file) => (file, None),
            Question::Settings(_) | Question::PlayInWindow(_) | Question::BringBack(_) => {
                return None;
            }
        };
        Some(HeldBack {
            level: level.clone(),
            ids,
            was_refused,
        })
    }

    pub(crate) fn why(&self, file: &AssetPath) -> String {
        let why = if self.was_refused {
            "the person said no to deleting this a moment ago, and that holds for a part of it too"
        } else {
            "the person is being asked about deleting this; wait for the answer"
        };
        format!("{file}: {why}. Nothing was changed")
    }

    pub(crate) fn holds(&self, command: &Command) -> bool {
        let Edit::Delete(id) = &command.edit else {
            return false;
        };
        let ids = self.ids.as_ref();
        command.file == self.level && ids.is_none_or(|ids| ids.contains(id))
    }
}

impl Default for Questions {
    fn default() -> Questions {
        Questions::resting(RESTS_AFTER_NO)
    }
}

impl Question {
    fn is_like(&self, other: &Question) -> bool {
        let is_play = |it: &Question| matches!(it, Question::PlayInWindow(_));
        let is_return = |it: &Question| matches!(it, Question::BringBack(_));
        let emptied = |it: &Question| match it {
            Question::DeleteObjects { level, .. } => Some(level.clone()),
            _ => None,
        };
        let is_same_level = emptied(self).is_some() && emptied(self) == emptied(other);
        self == other
            || is_same_level
            || (is_play(self) && is_play(other))
            || (is_return(self) && is_return(other))
    }

    pub(crate) fn to_json(&self) -> Json {
        match self {
            Question::DeleteFile(file) => object(vec![("delete_file", text(file.as_str()))]),
            Question::Settings(set) => object(vec![("settings", set.clone())]),
            Question::PlayInWindow(level) => {
                let level = level
                    .as_ref()
                    .map_or(Json::Null, |file| text(file.as_str()));
                object(vec![("play_in_window", level)])
            }
            Question::DeleteObjects { level, ids } => {
                let ids = ids.iter().map(|id| text(id.as_str())).collect();
                object(vec![
                    ("delete_objects", Json::List(ids)),
                    ("level", text(level.as_str())),
                ])
            }
            Question::BringBack(backup) => object(vec![("bring_back", text(backup))]),
        }
    }

    pub(crate) fn read(json: &Json) -> Result<Question, String> {
        if let Some(file) = member(json, "delete_file").and_then(Json::text) {
            return Ok(Question::DeleteFile(AssetPath::new(file)?));
        }
        if let Some(set) = member(json, "settings") {
            return Ok(Question::Settings(set.clone()));
        }
        if let Some(backup) = member(json, "bring_back").and_then(Json::text) {
            return Ok(Question::BringBack(backup.to_string()));
        }
        if let Some(Json::List(ids)) = member(json, "delete_objects") {
            let level = member(json, "level").and_then(Json::text);
            let ids = ids
                .iter()
                .map(|id| ObjectId::new(id.text().unwrap_or_default()));
            return Ok(Question::DeleteObjects {
                level: AssetPath::new(level.unwrap_or_default())?,
                ids: ids.collect::<Result<_, _>>()?,
            });
        }
        match member(json, "play_in_window") {
            Some(Json::Null) => Ok(Question::PlayInWindow(None)),
            Some(Json::Text(file)) => Ok(Question::PlayInWindow(Some(AssetPath::new(file)?))),
            _ => Err(
                "a question is about \"delete_file\", \"delete_objects\", \"settings\", \"bring_back\" or \"play_in_window\""
                    .to_string(),
            ),
        }
    }
}

impl Answered {
    fn to_json(&self) -> Json {
        let answer = |word: &str| ("answer", text(word));
        let ok = ("ok", Json::Flag(true));
        match self {
            Answered::Yes(done) => object(vec![ok, answer("yes"), ("done", text(done))]),
            Answered::No => object(vec![ok, answer("no")]),
            Answered::Failed(why) => refused(&format!(
                "the person said yes, but it could not be done: {why}"
            )),
        }
    }
}

impl Reply {
    pub(crate) fn read(json: &Json) -> Option<Reply> {
        let done = || {
            member(json, "done")
                .and_then(Json::text)
                .unwrap_or_default()
        };
        match member(json, "answer").and_then(Json::text)? {
            "yes" => Some(Reply::Yes(done().to_string())),
            "no" => Some(Reply::No),
            "waiting" => {
                let number = member(json, "question").and_then(crate::wire::number)?;
                Some(Reply::Waiting(number))
            }
            _ => None,
        }
    }
}

fn still_waiting(number: u64) -> Json {
    object(vec![
        ("ok", Json::Flag(true)),
        ("answer", text("waiting")),
        ("question", count(usize::try_from(number).unwrap_or(0))),
    ])
}

impl Questions {
    pub fn resting(rests_after_no: Duration) -> Questions {
        Questions {
            rests_after_no,
            refused: Vec::new(),
            asked: 0,
            waiting: VecDeque::new(),
            answered: VecDeque::new(),
        }
    }

    fn rests_for(&mut self, about: &Question) -> Option<Duration> {
        let rests = self.rests_after_no;
        self.refused.retain(|(_, at)| at.elapsed() < rests);
        let mut refused = self.refused.iter();
        let (_, at) = refused.find(|(known, _)| known.is_like(about))?;
        Some(rests.saturating_sub(at.elapsed()))
    }

    pub fn refuse(&mut self, about: Question) {
        self.refused.retain(|(known, _)| !known.is_like(&about));
        self.refused.push((about, Instant::now()));
    }

    pub fn held_back(&self) -> Vec<HeldBack> {
        let rests = |at: &Instant| at.elapsed() < self.rests_after_no;
        let refused = self.refused.iter().filter(|(_, at)| rests(at));
        let refused = refused.filter_map(|(about, _)| HeldBack::of(about, true));
        let waiting = self.waiting.iter();
        let waiting = waiting.filter_map(|it| HeldBack::of(&it.about, false));
        refused.chain(waiting).collect()
    }

    pub fn ask(
        &mut self,
        about: &Question,
        again: Option<u64>,
        check: impl FnOnce(&Question) -> Result<(), String>,
    ) -> Json {
        if let Some(number) = again {
            let is_it = |known: &Waiting| known.number == number && known.about == *about;
            if self.waiting.iter().any(is_it) {
                return still_waiting(number);
            }
            let mut answered = self.answered.iter();
            return match answered.find(|(known, _)| is_it(known)) {
                Some((_, answer)) => answer.to_json(),
                None => refused(&format!(
                    "the editor knows no question {number} about this; ask without a number"
                )),
            };
        }
        if let Some(known) = self.waiting.iter().find(|known| known.about == *about) {
            return still_waiting(known.number);
        }
        if let Some(left) = self.rests_for(about) {
            return refused(&format!(
                "the person said no to this a moment ago; do not ask again before {} seconds have passed, and then only with a new reason",
                left.as_secs() + 1
            ));
        }
        if self.waiting.len() >= MOST_WAITING {
            return refused("too many questions wait for the person; ask again later");
        }
        if let Err(why) = check(about) {
            return refused(&why);
        }
        self.asked += 1;
        self.waiting.push_back(Waiting {
            number: self.asked,
            about: about.clone(),
        });
        still_waiting(self.asked)
    }

    pub fn first(&self) -> Option<&Waiting> {
        self.waiting.front()
    }

    pub fn settle(&mut self, answer: Answered) {
        let Some(first) = self.waiting.pop_front() else {
            return;
        };
        if answer == Answered::No {
            let about = first.about.clone();
            let waiting = std::mem::take(&mut self.waiting).into_iter();
            let (alike, others): (VecDeque<_>, VecDeque<_>) =
                waiting.partition(|it| it.about.is_like(&about));
            self.waiting = others;
            let alike = alike.into_iter().map(|it| (it, Answered::No));
            self.answered.extend(alike);
            self.refuse(about);
        }
        self.answered.push_back((first, answer));
        while self.answered.len() > MOST_ANSWERS_KEPT {
            self.answered.pop_front();
        }
    }

    pub fn forget(&mut self) {
        self.waiting.clear();
        self.answered.clear();
        self.refused.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn about(file: &str) -> Question {
        Question::DeleteFile(AssetPath::new(file).unwrap())
    }

    fn told(json: &Json) -> Option<Reply> {
        Reply::read(json)
    }

    #[test]
    fn an_answer_belongs_to_the_question_that_was_asked() {
        let mut questions = Questions::resting(Duration::ZERO);
        let (one, two) = (about("items/a.item.json"), about("items/b.item.json"));
        let fits = |_: &Question| Ok(());
        assert_eq!(
            told(&questions.ask(&one, None, fits)),
            Some(Reply::Waiting(1))
        );
        assert_eq!(
            told(&questions.ask(&one, None, fits)),
            Some(Reply::Waiting(1))
        );
        assert_eq!(
            told(&questions.ask(&two, None, fits)),
            Some(Reply::Waiting(2))
        );
        questions.settle(Answered::No);
        assert_eq!(told(&questions.ask(&one, Some(1), fits)), Some(Reply::No));
        assert_eq!(told(&questions.ask(&two, Some(1), fits)), None);
        assert_eq!(
            told(&questions.ask(&two, Some(2), fits)),
            Some(Reply::Waiting(2))
        );
        assert_eq!(
            told(&questions.ask(&one, None, fits)),
            Some(Reply::Waiting(3))
        );
        questions.forget();
        assert_eq!(told(&questions.ask(&two, Some(2), fits)), None);
        assert!(questions.first().is_none());
    }

    #[test]
    fn a_no_holds_for_a_while_and_for_each_level_to_play() {
        let level = |name: &str| {
            let file = AssetPath::new(&format!("levels/{name}.level.json"));
            Question::PlayInWindow(Some(file.unwrap()))
        };
        let fits = |_: &Question| Ok(());
        let mut questions = Questions::resting(Duration::from_secs(60));
        questions.ask(&level("a"), None, fits);
        questions.ask(&about("items/a.item.json"), None, fits);
        questions.ask(&level("b"), None, fits);
        questions.settle(Answered::No);
        assert_eq!(
            told(&questions.ask(&level("b"), Some(3), fits)),
            Some(Reply::No)
        );
        assert_eq!(questions.first().map(|it| it.number), Some(2));
        let again = questions.ask(&level("c"), None, fits);
        let why = member(&again, "why").and_then(Json::text).unwrap();
        assert!(
            why.contains("said no") && why.contains("60 seconds"),
            "{why}"
        );
        questions.settle(Answered::Yes(String::new()));
        let other = about("items/a.item.json");
        assert_eq!(
            told(&questions.ask(&other, None, fits)),
            Some(Reply::Waiting(4))
        );
    }

    #[test]
    fn a_no_to_many_objects_holds_for_fewer_of_the_same_level() {
        let many = |level: &str, ids: &[&str]| Question::DeleteObjects {
            level: AssetPath::new(&format!("levels/{level}.level.json")).unwrap(),
            ids: ids.iter().map(|id| ObjectId::new(id).unwrap()).collect(),
        };
        let fits = |_: &Question| Ok(());
        let mut questions = Questions::resting(Duration::from_secs(60));
        questions.ask(&many("a", &["mesh-aaaa", "mesh-bbbb"]), None, fits);
        questions.settle(Answered::No);
        assert_eq!(
            told(&questions.ask(&many("a", &["mesh-aaaa"]), None, fits)),
            None
        );
        let other = questions.ask(&many("b", &["mesh-aaaa"]), None, fits);
        assert_eq!(told(&other), Some(Reply::Waiting(2)));
    }

    #[test]
    fn a_no_to_one_backup_holds_for_every_other() {
        let back = |name: &str| Question::BringBack(name.to_string());
        let fits = |_: &Question| Ok(());
        let mut questions = Questions::resting(Duration::from_secs(60));
        questions.ask(&back("one"), None, fits);
        questions.settle(Answered::No);
        assert_eq!(told(&questions.ask(&back("other"), None, fits)), None);
        let file = about("items/a.item.json");
        let asked = questions.ask(&file, None, fits);
        assert_eq!(told(&asked), Some(Reply::Waiting(2)));
    }

    #[test]
    fn a_question_reads_back_as_it_was_written() {
        let attic = AssetPath::new("levels/attic.level.json").unwrap();
        for about in [
            about("items/a.item.json"),
            Question::Settings(object(vec![("saving", text("menu"))])),
            Question::PlayInWindow(None),
            Question::BringBack("2026-01-01_10-00-00_opened".to_string()),
            Question::PlayInWindow(Some(attic.clone())),
            Question::DeleteObjects {
                level: attic,
                ids: vec![ObjectId::new("mesh-aaaa").unwrap()],
            },
        ] {
            assert_eq!(Question::read(&about.to_json()), Ok(about));
        }
        assert!(Question::read(&object(vec![("play_in_window", count(1))])).is_err());
    }

    #[test]
    fn what_cannot_be_done_is_not_asked() {
        let mut questions = Questions::default();
        let gone = |_: &Question| Err("it is not there".to_string());
        let answer = questions.ask(&about("items/a.item.json"), None, gone);
        assert_eq!(answer, refused("it is not there"));
        assert!(questions.first().is_none());
    }
}
