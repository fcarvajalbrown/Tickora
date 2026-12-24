use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PhysicsError {
    Setup(String),
    Taken,
    Unknown,
    Level { part: String, reason: String },
    File(String),
}

impl PhysicsError {
    pub(crate) fn setup(reason: impl Into<String>) -> PhysicsError {
        PhysicsError::Setup(reason.into())
    }

    pub(crate) fn part(part: &str, reason: impl Into<String>) -> PhysicsError {
        PhysicsError::Level {
            part: part.to_string(),
            reason: reason.into(),
        }
    }
}

impl fmt::Display for PhysicsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PhysicsError::Setup(reason) => write!(f, "the body {reason}"),
            PhysicsError::Taken => write!(f, "this entity already has a body"),
            PhysicsError::Unknown => write!(f, "this entity has no body"),
            PhysicsError::Level { part, reason } => write!(f, "{part}: {reason}"),
            PhysicsError::File(reason) => write!(f, "the collision file {reason}"),
        }
    }
}

impl std::error::Error for PhysicsError {}
