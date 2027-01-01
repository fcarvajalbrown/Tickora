use tickora_core::debugging::Watched;

use crate::desk::Desk;
use crate::host::Host;
use crate::registry::Registry;

pub struct Session {
    registry: Registry,
    name: String,
    host: Result<Box<dyn Host>, String>,
    desk: Desk,
    debugger: Watched,
}

impl Session {
    pub fn start(registry: Registry, name: &str, seed: u64) -> Result<Self, String> {
        registry.check_name(name)?;
        let debugger = Watched::default();
        let mut host = registry.create(name, seed);
        if let Ok(host) = &mut host {
            host.be_debugged(&debugger);
        }
        Ok(Session {
            debugger,
            registry,
            name: name.to_string(),
            host,
            desk: Desk::default(),
        })
    }

    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn host(&self) -> &dyn Host {
        self.live()
            .expect("a tool that needs the game is refused while it cannot start")
    }

    pub fn host_mut(&mut self) -> &mut dyn Host {
        self.host
            .as_deref_mut()
            .expect("a tool that needs the game is refused while it cannot start")
    }

    pub(crate) fn live(&self) -> Result<&dyn Host, &str> {
        match &self.host {
            Ok(host) => Ok(host.as_ref()),
            Err(reason) => Err(reason),
        }
    }

    pub fn desk_mut(&mut self) -> &mut Desk {
        &mut self.desk
    }

    pub fn debugger(&self) -> &Watched {
        &self.debugger
    }

    pub fn replace_host(&mut self, mut host: Box<dyn Host>) {
        let mut debugger = self.debugger.borrow_mut();
        debugger.let_go();
        debugger.forget_rows();
        host.be_debugged(&self.debugger);
        self.host = Ok(host);
    }
}
