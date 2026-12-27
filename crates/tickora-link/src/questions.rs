use std::collections::VecDeque;

use tickora_core::path::AssetPath;
use tickora_project::Json;

use crate::wire::{count, member, object, refused, text};

const MOST_WAITING: usize = 8;
const MOST_ANSWERS_KEPT: usize = 32;

#[derive(Clone, Debug, PartialEq)]
pub enum Question {
    DeleteFile(AssetPath),
    Settings(Json),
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

#[derive(Clone, Debug, Default)]
pub struct Questions {
    asked: u64,
    waiting: VecDeque<Waiting>,
    answered: VecDeque<(Waiting, Answered)>,
}

impl Question {
    pub(crate) fn to_json(&self) -> Json {
        match self {
            Question::DeleteFile(file) => object(vec![("delete_file", text(file.as_str()))]),
            Question::Settings(set) => object(vec![("settings", set.clone())]),
        }
    }

    pub(crate) fn read(json: &Json) -> Result<Question, String> {
        if let Some(file) = member(json, "delete_file").and_then(Json::text) {
            return Ok(Question::DeleteFile(AssetPath::new(file)?));
        }
        match member(json, "settings") {
            Some(set) => Ok(Question::Settings(set.clone())),
            None => Err("a question is about \"delete_file\" or \"settings\"".to_string()),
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
        if let Some(first) = self.waiting.pop_front() {
            self.answered.push_back((first, answer));
        }
        while self.answered.len() > MOST_ANSWERS_KEPT {
            self.answered.pop_front();
        }
    }

    pub fn forget(&mut self) {
        self.waiting.clear();
        self.answered.clear();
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
        let mut questions = Questions::default();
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
    fn what_cannot_be_done_is_not_asked() {
        let mut questions = Questions::default();
        let gone = |_: &Question| Err("it is not there".to_string());
        let answer = questions.ask(&about("items/a.item.json"), None, gone);
        assert_eq!(answer, refused("it is not there"));
        assert!(questions.first().is_none());
    }
}
