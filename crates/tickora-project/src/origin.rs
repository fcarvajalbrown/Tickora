use tickora_core::path::AssetPath;

use crate::command::Edit;
use crate::project::{Author, Change, Project};
use crate::script::{graph_of, script_of};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Origin {
    pub is_ours: bool,
    pub holds_work_of_another: bool,
}

impl Origin {
    pub fn may_be_taken_back(self) -> bool {
        self.is_ours && !self.holds_work_of_another
    }
}

fn makes(change: &Change, file: &AssetPath) -> bool {
    let nothing_before = matches!(
        change.undone().edit,
        Edit::DeleteFile | Edit::Script(None) | Edit::Text(None)
    );
    nothing_before && change.done().file == *file
}

pub(crate) fn a_step_made_it(project: &Project, file: &AssetPath) -> bool {
    let mut changes = project.done().flat_map(|step| step.changes());
    changes.any(|change| makes(change, file))
}

pub(crate) fn another_worked_in_it(project: &Project, file: &AssetPath) -> bool {
    let beside = [script_of(file), graph_of(file)];
    let touches = |change: &Change| {
        let touched = &change.done().file;
        touched == file || beside.iter().flatten().any(|it| it == touched)
    };
    let mut is_worked_in = false;
    for step in project.done().rev() {
        let mut changes = step.changes().iter();
        if changes.clone().any(|change| makes(change, file)) {
            return step.by() == Author::Agent && is_worked_in;
        }
        is_worked_in |= step.by() != Author::Agent && changes.any(touches);
    }
    false
}
