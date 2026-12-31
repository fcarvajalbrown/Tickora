use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::demo::ArenaHost;
use crate::host::Host;
use crate::lighting::LightingHost;

type Factory = Box<dyn Fn(u64) -> Box<dyn Host>>;

struct Entry {
    name: String,
    about: String,
    factory: Factory,
}

#[derive(Default)]
pub struct Registry {
    entries: Vec<Entry>,
}

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn builtin() -> Self {
        Registry::new()
            .with(
                "arena",
                "the demo arena, with spawn and damage inputs",
                ArenaHost::new,
            )
            .with(
                "lighting",
                "a fixed room with spot lights, gobos and point lights that takes no inputs",
                LightingHost::new,
            )
    }

    pub fn with<H: Host + 'static>(
        mut self,
        name: &str,
        about: &str,
        factory: impl Fn(u64) -> H + 'static,
    ) -> Self {
        let entry = Entry {
            name: name.to_string(),
            about: about.to_string(),
            factory: Box::new(move |seed| Box::new(factory(seed))),
        };
        match self.entries.iter_mut().find(|known| known.name == name) {
            Some(known) => *known = entry,
            None => self.entries.push(entry),
        }
        self
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|entry| entry.name.as_str())
    }

    pub fn descriptions(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries
            .iter()
            .map(|entry| (entry.name.as_str(), entry.about.as_str()))
    }

    pub fn default_name(&self) -> Option<&str> {
        self.names().next()
    }

    pub fn create(&self, name: &str, seed: u64) -> Result<Box<dyn Host>, String> {
        let entry = self.entry(name)?;
        catch_unwind(AssertUnwindSafe(|| (entry.factory)(seed)))
            .map_err(|panic| reason(panic.as_ref()))
    }

    pub(crate) fn check_name(&self, name: &str) -> Result<(), String> {
        self.entry(name).map(drop)
    }

    fn entry(&self, name: &str) -> Result<&Entry, String> {
        self.entries
            .iter()
            .find(|entry| entry.name == name)
            .ok_or_else(|| format!("host must be {}, found {name:?}", self.choices()))
    }

    pub fn create_for(&self, host: Option<&str>, seed: u64) -> Result<Box<dyn Host>, String> {
        let name = host
            .or_else(|| self.default_name())
            .ok_or("no host is registered")?;
        self.create(name, seed)
    }

    pub fn describe(&self) -> String {
        let hosts: Vec<String> = self
            .entries
            .iter()
            .map(|entry| format!("\"{}\" ({})", entry.name, entry.about))
            .collect();
        hosts.join(", ")
    }

    fn choices(&self) -> String {
        let names: Vec<String> = self.names().map(|name| format!("\"{name}\"")).collect();
        match names.split_last() {
            None => "a registered host, and none is".to_string(),
            Some((only, [])) => only.clone(),
            Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
        }
    }
}

fn reason(panic: &(dyn Any + Send)) -> String {
    let text = panic.downcast_ref::<String>().map(String::as_str);
    text.or_else(|| panic.downcast_ref::<&str>().copied())
        .unwrap_or("it stopped without saying why")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_hosts_are_the_arena_first_and_the_lighting_room() {
        let registry = Registry::builtin();
        assert_eq!(registry.names().collect::<Vec<_>>(), ["arena", "lighting"]);
        assert_eq!(registry.default_name(), Some("arena"));
        assert_eq!(registry.create_for(None, 7).unwrap().seed(), 7);
    }

    #[test]
    fn an_unknown_name_lists_the_registered_ones() {
        let error = Registry::builtin().create("cellar", 0).err().unwrap();
        assert_eq!(
            error,
            "host must be \"arena\" or \"lighting\", found \"cellar\""
        );
        assert!(Registry::new().create_for(None, 0).is_err());
    }

    #[test]
    fn registering_a_name_again_replaces_it_in_place() {
        let registry = Registry::builtin().with("arena", "again", LightingHost::new);
        assert_eq!(registry.names().collect::<Vec<_>>(), ["arena", "lighting"]);
        assert!(registry.describe().starts_with("\"arena\" (again)"));
    }
}
