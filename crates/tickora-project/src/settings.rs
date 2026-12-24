use std::collections::BTreeMap;

use crate::json::Json;
use crate::kind::{Kind, Value};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settings(BTreeMap<String, Value>);

impl Settings {
    pub(crate) fn read(kind: Option<&Kind>, json: &Json) -> Result<Settings, String> {
        let Json::Object(members) = json else {
            return Err(format!(
                "settings should be an object, found {}",
                json.what()
            ));
        };
        let mut settings = Settings::default();
        for (name, item) in members {
            match kind.filter(|kind| kind.setting(name).is_some()) {
                Some(kind) => settings.set_json(kind, name, item)?,
                None => {
                    let value = Value::Unknown(item.clone());
                    settings.0.insert(name.clone(), value);
                }
            }
        }
        if let Some(kind) = kind {
            settings.check_complete(kind)?;
        }
        Ok(settings)
    }

    pub(crate) fn check_complete(&self, kind: &Kind) -> Result<(), String> {
        let missing = kind
            .settings()
            .find(|setting| setting.default.is_none() && !self.0.contains_key(&setting.name));
        match missing {
            Some(setting) => Err(format!(
                "has no {:?}, which should be {}",
                setting.name,
                setting.takes.wants()
            )),
            None => Ok(()),
        }
    }

    pub(crate) fn set_json(&mut self, kind: &Kind, name: &str, json: &Json) -> Result<(), String> {
        let setting = known(kind, name)?;
        let value = setting
            .takes
            .read(json)
            .map_err(|reason| format!("{name:?} {reason}"))?;
        self.set(kind, name, value)
    }

    pub(crate) fn set(&mut self, kind: &Kind, name: &str, value: Value) -> Result<(), String> {
        let value = self.settle(kind, name, Some(value))?;
        self.swap(name, value);
        Ok(())
    }

    pub(crate) fn settle(
        &self,
        kind: &Kind,
        name: &str,
        value: Option<Value>,
    ) -> Result<Option<Value>, String> {
        let Some(value) = value else {
            return match kind.setting(name) {
                None if self.0.contains_key(name) => Ok(None),
                None => known(kind, name).map(|_| None),
                Some(setting) if setting.default.is_some() => Ok(None),
                Some(_) => Err(format!("{name:?} has no default to go back to")),
            };
        };
        let setting = known(kind, name)?;
        let value = setting
            .takes
            .accept(value)
            .map_err(|reason| format!("{name:?} {reason}"))?;
        Ok(Some(value).filter(|value| setting.default.as_ref() != Some(value)))
    }

    pub(crate) fn settled(mut self, kind: &Kind) -> Result<Settings, String> {
        for (name, value) in std::mem::take(&mut self.0) {
            if kind.setting(&name).is_some() {
                self.set(kind, &name, value)?;
            } else {
                self.0.insert(name, value);
            }
        }
        self.check_complete(kind)?;
        Ok(self)
    }

    pub(crate) fn swap(&mut self, name: &str, value: Option<Value>) -> Option<Value> {
        match value {
            Some(value) => self.0.insert(name.to_string(), value),
            None => self.0.remove(name),
        }
    }

    pub fn get<'a>(&'a self, kind: &'a Kind, name: &str) -> Option<&'a Value> {
        self.0
            .get(name)
            .or_else(|| kind.setting(name)?.default.as_ref())
    }

    pub fn written(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.0.iter().map(|(name, value)| (name.as_str(), value))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn unknown<'a>(&'a self, kind: &'a Kind) -> impl Iterator<Item = &'a str> {
        self.written()
            .map(|(name, _)| name)
            .filter(|name| kind.setting(name).is_none())
    }

    pub(crate) fn to_json(&self) -> Json {
        Json::Object(
            self.0
                .iter()
                .map(|(name, value)| (name.clone(), value.to_json()))
                .collect(),
        )
    }
}

fn known<'a>(kind: &'a Kind, name: &str) -> Result<&'a crate::kind::Setting, String> {
    kind.setting(name)
        .ok_or_else(|| format!("the kind {:?} has no setting {name:?}", kind.name()))
}
