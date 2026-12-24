use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LevelError {
    pub object: Option<String>,
    pub line: Option<usize>,
    pub reason: String,
}

impl LevelError {
    pub fn new(reason: impl fmt::Display) -> Self {
        LevelError {
            object: None,
            line: None,
            reason: reason.to_string(),
        }
    }

    pub fn about(object: impl fmt::Display, reason: impl fmt::Display) -> Self {
        LevelError {
            object: Some(object.to_string()),
            ..LevelError::new(reason)
        }
    }
}

impl fmt::Display for LevelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.line, &self.object) {
            (Some(line), Some(object)) => write!(f, "line {line}, near {object}: ")?,
            (Some(line), None) => write!(f, "line {line}: ")?,
            (None, Some(object)) => write!(f, "{object}: ")?,
            (None, None) => {}
        }
        f.write_str(&self.reason)
    }
}

impl std::error::Error for LevelError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Warning {
    pub object: Option<String>,
    pub reason: String,
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(object) = &self.object {
            write!(f, "{object}: ")?;
        }
        f.write_str(&self.reason)
    }
}
