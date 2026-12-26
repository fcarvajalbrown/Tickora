use tickora_core::noise::Location;
use tickora_project::Object;

use crate::volume::Volume;

#[derive(Clone, Debug)]
pub(crate) struct CreaturePlan {
    at: Location,
}

impl CreaturePlan {
    pub fn new(object: &Object) -> CreaturePlan {
        CreaturePlan {
            at: Volume::place_of(object),
        }
    }

    pub fn start(&self) -> Location {
        self.at
    }
}
