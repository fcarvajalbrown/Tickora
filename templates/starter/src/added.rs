use tickora_level::{Added, Source};
use tickora_project::Warning;

use crate::level::Plan;

pub fn to_the_level(source: Source) -> Added {
    let plan = Plan::of(source.level.clone(), source.kinds.clone(), None);
    let warnings = match plan {
        Ok(plan) => plan.warnings,
        Err(reason) => vec![Warning {
            object: None,
            reason: format!("the game cannot play this level: {reason}"),
        }],
    };
    Added {
        warnings,
        ..Added::default()
    }
}
