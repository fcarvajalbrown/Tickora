use std::collections::BTreeMap;

use crate::json::Json;
use crate::kind::vector_json;
use crate::level::{Level, Object};
use crate::line::list_json;
use crate::number::Hundredths;

pub const FORMAT: &str = "tickora-level";
pub const VERSION: u32 = 0;

#[derive(Default)]
pub(crate) struct Members(Vec<(String, Json)>);

impl Members {
    pub(crate) fn add(&mut self, name: &str, json: Json) {
        self.0.push((name.to_string(), json));
    }

    pub(crate) fn add_text(&mut self, name: &str, text: &str) {
        if !text.is_empty() {
            self.add(name, Json::Text(text.to_string()));
        }
    }

    pub(crate) fn finish(mut self, extra: &BTreeMap<String, Json>) -> Json {
        self.0.extend(
            extra
                .iter()
                .map(|(name, json)| (name.clone(), json.clone())),
        );
        Json::Object(self.0)
    }
}

impl Object {
    pub fn to_json(&self) -> Json {
        let mut members = Members::default();
        members.add_text("id", self.id().as_str());
        members.add("kind", Json::Text(self.kind().to_string()));
        members.add_text("name", &self.name);
        members.add_text("folder", &self.folder);
        members.add("at", vector_json(&self.at));
        if self.turn != [Hundredths::ZERO; 3] {
            members.add("turn", vector_json(&self.turn));
        }
        if !self.settings.is_empty() {
            members.add("set", self.settings.to_json());
        }
        if !self.on.is_empty() {
            members.add("on", list_json(&self.on));
        }
        members.finish(&self.extra)
    }
}

impl Level {
    pub fn write(&self) -> String {
        let mut members = Members::default();
        members.add("format", Json::Text(format!("{FORMAT} {VERSION}")));
        members.add("name", Json::Text(self.name.clone()));
        if !self.world.is_empty() {
            members.add("world", self.world.to_json());
        }
        if !self.on.is_empty() {
            members.add("on", list_json(&self.on));
        }
        let objects = self.objects().map(Object::to_json).collect();
        members.add("objects", Json::List(objects));
        members.finish(&self.extra).print()
    }
}
