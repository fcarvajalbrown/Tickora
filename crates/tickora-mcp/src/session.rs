use crate::host::Host;
use crate::registry::Registry;

pub struct Session {
    registry: Registry,
    name: String,
    host: Box<dyn Host>,
}

impl Session {
    pub fn start(registry: Registry, name: &str, seed: u64) -> Result<Self, String> {
        let host = registry.create(name, seed)?;
        Ok(Session {
            registry,
            name: name.to_string(),
            host,
        })
    }

    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn host(&self) -> &dyn Host {
        self.host.as_ref()
    }

    pub fn host_mut(&mut self) -> &mut dyn Host {
        self.host.as_mut()
    }

    pub fn replace_host(&mut self, host: Box<dyn Host>) {
        self.host = host;
    }
}
