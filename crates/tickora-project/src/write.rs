use std::collections::BTreeMap;

use crate::json::Json;
use crate::kind::vector_json;
use crate::level::{Level, Object};
use crate::number::Hundredths;

pub const FORMAT: &str = "tickora-level";
pub const VERSION: u32 = 0;

struct Members(Vec<(String, Json)>);

impl Members {
    fn add(&mut self, name: &str, json: Json) {
        self.0.push((name.to_string(), json));
    }

    fn add_text(&mut self, name: &str, text: &str) {
        if !text.is_empty() {
            self.add(name, Json::Text(text.to_string()));
        }
    }

    fn finish(mut self, extra: &BTreeMap<String, Json>) -> Json {
        self.0.extend(
            extra
                .iter()
                .map(|(name, json)| (name.clone(), json.clone())),
        );
        Json::Object(self.0)
    }
}

fn object_json(object: &Object) -> Json {
    let mut members = Members(Vec::new());
    members.add_text("id", object.id().as_str());
    members.add("kind", Json::Text(object.kind().to_string()));
    members.add_text("name", &object.name);
    members.add_text("folder", &object.folder);
    members.add("at", vector_json(&object.at));
    if object.turn != [Hundredths::ZERO; 3] {
        members.add("turn", vector_json(&object.turn));
    }
    if !object.settings.is_empty() {
        members.add("set", object.settings.to_json());
    }
    members.finish(&object.extra)
}

impl Level {
    pub fn write(&self) -> String {
        let mut members = Members(Vec::new());
        members.add("format", Json::Text(format!("{FORMAT} {VERSION}")));
        members.add("name", Json::Text(self.name.clone()));
        if !self.world.is_empty() {
            members.add("world", self.world.to_json());
        }
        let objects = self.objects().map(object_json).collect();
        members.add("objects", Json::List(objects));
        members.finish(&self.extra).print()
    }
}
