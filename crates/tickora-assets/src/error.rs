use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    Missing,
    BadPath,
    Unreadable,
    Malformed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssetError {
    pub file: String,
    pub problem: Problem,
    pub reason: String,
}

impl AssetError {
    pub fn new(file: impl fmt::Display, problem: Problem, reason: impl fmt::Display) -> Self {
        AssetError {
            file: file.to_string(),
            problem,
            reason: reason.to_string(),
        }
    }

    pub fn malformed(file: impl fmt::Display, reason: impl fmt::Display) -> Self {
        AssetError::new(file, Problem::Malformed, reason)
    }

    pub(crate) fn within(mut self, label: &str) -> Self {
        self.file = format!("{label}: {}", self.file);
        self
    }
}

impl fmt::Display for AssetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.file, self.reason)
    }
}

impl std::error::Error for AssetError {}
