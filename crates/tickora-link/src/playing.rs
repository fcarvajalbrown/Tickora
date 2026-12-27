use tickora_project::Json;

use crate::wire::{count, member, number, object, text};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayOrder {
    Start,
    Stop,
    Look,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Playing {
    pub is_starting: bool,
    pub is_playing: bool,
    pub is_in_window: bool,
    pub level: Option<String>,
    pub ticks: u64,
    pub kept: Option<String>,
    pub broke: Option<String>,
}

impl PlayOrder {
    pub const ALL: [PlayOrder; 3] = [PlayOrder::Start, PlayOrder::Stop, PlayOrder::Look];

    pub fn name(self) -> &'static str {
        match self {
            PlayOrder::Start => "start",
            PlayOrder::Stop => "stop",
            PlayOrder::Look => "look",
        }
    }

    pub fn named(name: &str) -> Option<PlayOrder> {
        PlayOrder::ALL
            .into_iter()
            .find(|order| order.name() == name)
    }
}

impl Playing {
    pub fn to_json(&self) -> Json {
        let maybe = |value: &Option<String>| value.as_deref().map_or(Json::Null, text);
        object(vec![
            ("ok", Json::Flag(true)),
            ("starting", Json::Flag(self.is_starting)),
            ("playing", Json::Flag(self.is_playing)),
            ("in_window", Json::Flag(self.is_in_window)),
            ("level", maybe(&self.level)),
            ("ticks", count(usize::try_from(self.ticks).unwrap_or(0))),
            ("kept", maybe(&self.kept)),
            ("broke", maybe(&self.broke)),
        ])
    }

    pub(crate) fn read(json: &Json) -> Playing {
        let maybe = |name: &str| member(json, name).and_then(Json::text).map(str::to_string);
        Playing {
            is_starting: member(json, "starting") == Some(&Json::Flag(true)),
            is_playing: member(json, "playing") == Some(&Json::Flag(true)),
            is_in_window: member(json, "in_window") == Some(&Json::Flag(true)),
            level: maybe("level"),
            ticks: member(json, "ticks").and_then(number).unwrap_or(0),
            kept: maybe("kept"),
            broke: maybe("broke"),
        }
    }
}
