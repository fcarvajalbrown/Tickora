use std::fmt;

use rhai::EvalAltResult;

use crate::limits;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reason {
    TooManyOperations,
    TooDeep,
    TextTooLong,
    TooManyVariables,
    Other(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mistake {
    pub file: String,
    pub line: Option<usize>,
    pub at: Option<String>,
    pub function: String,
    pub reason: Reason,
}

impl Mistake {
    pub(crate) fn new(file: &str, function: &str, error: &EvalAltResult) -> Mistake {
        let mut mistake = Mistake {
            file: file.to_string(),
            line: None,
            at: None,
            function: function.to_string(),
            reason: Reason::TooDeep,
        };
        let mut inmost = error;
        while let EvalAltResult::ErrorInFunctionCall(name, source, inner, _) = inmost {
            mistake.function = name.clone();
            if !source.is_empty() {
                mistake.file = source.clone();
            }
            inmost = inner;
        }
        mistake.line = inmost.position().line();
        mistake.reason = match inmost {
            EvalAltResult::ErrorTerminated(..) | EvalAltResult::ErrorTooManyOperations(..) => {
                Reason::TooManyOperations
            }
            EvalAltResult::ErrorStackOverflow(..) => Reason::TooDeep,
            EvalAltResult::ErrorDataTooLarge(..) => Reason::TextTooLong,
            EvalAltResult::ErrorTooManyVariables(..) => Reason::TooManyVariables,
            other => {
                let mut bare = other.to_string();
                if let Some(at) = bare.rfind(" (line ") {
                    bare.truncate(at);
                }
                Reason::Other(bare)
            }
        };
        mistake
    }
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Reason::TooManyOperations => {
                write!(f, "was stopped after {} operations", limits::OPERATIONS)
            }
            Reason::TooDeep => write!(
                f,
                "was stopped after {} functions inside functions",
                limits::DEPTH
            ),
            Reason::TextTooLong => {
                write!(f, "made a text longer than {} bytes", limits::TEXT)
            }
            Reason::TooManyVariables => {
                write!(f, "uses more than {} variables", limits::VARIABLES)
            }
            Reason::Other(text) => f.write_str(text),
        }
    }
}

impl fmt::Display for Mistake {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.file)?;
        if let Some(line) = self.line {
            write!(f, " line {line}")?;
        }
        write!(f, ", \"{}\"", self.function)?;
        if let Some(at) = &self.at {
            write!(f, ", box {at}")?;
        }
        write!(f, ": {}", self.reason)
    }
}

impl std::error::Error for Mistake {}
