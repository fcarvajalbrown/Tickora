use std::collections::BTreeMap;

use serde_json::{Value, json};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Record {
    pub bot: String,
    pub variant: String,
    pub seed: u64,
    pub won: bool,
    pub result: String,
    pub cause: String,
    pub place: String,
    pub ticks: u64,
    pub hash: u64,
    pub counts: BTreeMap<String, i64>,
}

impl Record {
    pub fn key(&self) -> (String, String, u64) {
        (self.variant.clone(), self.bot.clone(), self.seed)
    }

    pub fn count(&self, name: &str) -> i64 {
        self.counts.get(name).copied().unwrap_or(0)
    }

    pub fn to_line(&self) -> String {
        json!({
            "bot": self.bot,
            "variant": self.variant,
            "seed": self.seed,
            "won": self.won,
            "result": self.result,
            "cause": self.cause,
            "place": self.place,
            "ticks": self.ticks,
            "hash": format!("{:016x}", self.hash),
            "counts": self.counts,
        })
        .to_string()
    }

    pub fn from_line(line: &str) -> Option<Record> {
        let value: Value = serde_json::from_str(line).ok()?;
        let text = |name: &str| Some(value.get(name)?.as_str()?.to_string());
        Some(Record {
            bot: text("bot")?,
            variant: text("variant")?,
            seed: value.get("seed")?.as_u64()?,
            won: value.get("won")?.as_bool()?,
            result: text("result")?,
            cause: text("cause")?,
            place: text("place")?,
            ticks: value.get("ticks")?.as_u64()?,
            hash: u64::from_str_radix(&text("hash")?, 16).ok()?,
            counts: value
                .get("counts")?
                .as_object()?
                .iter()
                .map(|(name, count)| Some((name.clone(), count.as_i64()?)))
                .collect::<Option<_>>()?,
        })
    }
}
