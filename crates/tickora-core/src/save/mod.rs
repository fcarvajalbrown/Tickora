pub mod file;

use std::fmt;

use rmp_serde::config::BytesMode;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::hash::StateHasher;

const MAGIC: [u8; 4] = *b"TKSV";
const CHECK_LEN: usize = 8;
const HEADER_LEN: usize = MAGIC.len() + 4;

pub const FORMAT: u32 = 1;
pub const ENDING: &str = "tksave";
pub const PROGRESS: &str = "progress";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveError {
    NotASave,
    Newer(u32),
    Unknown(u32),
    Damaged,
    Missing(String),
    Extra(String),
    Misfit { part: String, reason: String },
    Other(String),
}

impl SaveError {
    pub fn misfit(part: &str, reason: impl fmt::Display) -> SaveError {
        SaveError::Misfit {
            part: part.to_string(),
            reason: reason.to_string(),
        }
    }
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SaveError::NotASave => write!(f, "this is not a saved game"),
            SaveError::Newer(format) => write!(
                f,
                "this save was made by a newer version (save format {format}, this one reads {FORMAT})"
            ),
            SaveError::Unknown(format) => write!(f, "save format {format} is not known"),
            SaveError::Damaged => write!(f, "this save is damaged"),
            SaveError::Missing(part) => write!(f, "the save has no {part}"),
            SaveError::Extra(part) => {
                write!(f, "the save holds {part}, which this game does not have")
            }
            SaveError::Misfit { part, reason } => {
                write!(f, "{part} in the save does not fit this game: {reason}")
            }
            SaveError::Other(reason) => write!(f, "{reason}"),
        }
    }
}

impl std::error::Error for SaveError {}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Parts(Vec<(String, Vec<u8>)>);

impl Parts {
    pub fn put(&mut self, name: &str, value: &impl Serialize) -> Result<(), SaveError> {
        self.keep(name, rmp_serde::to_vec_named(value))
    }

    pub fn put_packed(&mut self, name: &str, value: &impl Serialize) -> Result<(), SaveError> {
        self.keep(name, packed(value))
    }

    fn keep(
        &mut self,
        name: &str,
        bytes: Result<Vec<u8>, rmp_serde::encode::Error>,
    ) -> Result<(), SaveError> {
        if self.position(name).is_some() {
            return Err(SaveError::misfit(name, "it is written twice"));
        }
        let bytes = bytes.map_err(|error| SaveError::misfit(name, error))?;
        self.0.push((name.to_string(), bytes));
        Ok(())
    }

    fn position(&self, name: &str) -> Option<usize> {
        self.0.iter().position(|(known, _)| known == name)
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|(name, _)| name.as_str())
    }

    pub fn take<T: DeserializeOwned>(&mut self, name: &str) -> Result<T, SaveError> {
        let at = self
            .position(name)
            .ok_or_else(|| SaveError::Missing(name.to_string()))?;
        let (_, bytes) = self.0.remove(at);
        let mut rest = bytes.as_slice();
        let value = rmp_serde::from_read(&mut rest).map_err(|e| SaveError::misfit(name, e))?;
        if rest.is_empty() {
            Ok(value)
        } else {
            Err(SaveError::misfit(name, "it is longer than expected"))
        }
    }

    pub fn take_if_there<T: DeserializeOwned>(
        &mut self,
        name: &str,
    ) -> Result<Option<T>, SaveError> {
        self.position(name).map(|_| self.take(name)).transpose()
    }

    pub fn has(&self, name: &str) -> bool {
        self.position(name).is_some()
    }

    pub fn forget(&mut self, name: &str) {
        self.0.retain(|(known, _)| known != name);
    }

    pub fn finish(self) -> Result<(), SaveError> {
        match self.0.into_iter().next() {
            Some((name, _)) => Err(SaveError::Extra(name)),
            None => Ok(()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Save {
    pub game: String,
    pub start: Option<String>,
    pub seed: u64,
    pub tick: u64,
    pub state_hash: u64,
    pub replay_hash: u64,
    pub inputs: Vec<u8>,
    pub parts: Parts,
}

type Written = (
    String,
    Option<String>,
    [u64; 4],
    Vec<u8>,
    Vec<(String, Vec<u8>)>,
);

fn packed(value: &impl Serialize) -> Result<Vec<u8>, rmp_serde::encode::Error> {
    let mut bytes = Vec::new();
    let mut writer = rmp_serde::Serializer::new(&mut bytes).with_bytes(BytesMode::ForceAll);
    value.serialize(&mut writer)?;
    Ok(bytes)
}

fn check(bytes: &[u8]) -> [u8; CHECK_LEN] {
    let mut hasher = StateHasher::new();
    hasher.write_bytes(bytes);
    hasher.finish().to_le_bytes()
}

impl Save {
    pub fn has_progress(&self) -> bool {
        self.parts.has(PROGRESS)
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, SaveError> {
        let numbers = [self.seed, self.tick, self.state_hash, self.replay_hash];
        let whole = (
            &self.game,
            &self.start,
            numbers,
            &self.inputs,
            &self.parts.0,
        );
        let mut bytes = MAGIC.to_vec();
        bytes.extend(FORMAT.to_le_bytes());
        let packed = packed(&whole).map_err(|error| SaveError::Other(error.to_string()))?;
        bytes.extend(packed);
        bytes.extend(check(&bytes));
        Ok(bytes)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Save, SaveError> {
        if !bytes.starts_with(&MAGIC) {
            return Err(SaveError::NotASave);
        }
        let format = bytes.get(MAGIC.len()..HEADER_LEN);
        let format = format.ok_or(SaveError::Damaged)?;
        let format = u32::from_le_bytes([format[0], format[1], format[2], format[3]]);
        let body = bytes.len().checked_sub(CHECK_LEN);
        let body = body.filter(|end| *end >= HEADER_LEN);
        let (whole, found) = bytes.split_at(body.ok_or(SaveError::Damaged)?);
        if check(whole) != found {
            return Err(SaveError::Damaged);
        }
        match format {
            FORMAT => {}
            newer if newer > FORMAT => return Err(SaveError::Newer(newer)),
            other => return Err(SaveError::Unknown(other)),
        }
        let written: Written =
            rmp_serde::from_slice(&whole[HEADER_LEN..]).map_err(|_| SaveError::Damaged)?;
        let (game, start, [seed, tick, state_hash, replay_hash], inputs, parts) = written;
        Ok(Save {
            game,
            start,
            seed,
            tick,
            state_hash,
            replay_hash,
            inputs,
            parts: Parts(parts),
        })
    }
}
