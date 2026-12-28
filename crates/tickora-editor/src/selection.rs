use tickora_project::{Level, Object, ObjectId};

use crate::fields::Target;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    targets: Vec<Target>,
}

impl Selection {
    pub fn only(target: Option<Target>) -> Selection {
        Selection {
            targets: target.into_iter().collect(),
        }
    }

    pub fn of(ids: impl IntoIterator<Item = ObjectId>) -> Selection {
        Selection {
            targets: ids.into_iter().map(Target::Object).collect(),
        }
    }

    pub fn main(&self) -> Option<&Target> {
        self.targets.last()
    }

    pub fn targets(&self) -> impl Iterator<Item = &Target> {
        self.targets.iter()
    }

    pub fn is_only(&self, id: &ObjectId) -> bool {
        matches!(&self.targets[..], [Target::Object(own)] if own == id)
    }

    pub fn contains(&self, target: &Target) -> bool {
        self.targets.contains(target)
    }

    pub fn add(&mut self, target: Target) {
        let alone = target == Target::World;
        self.targets
            .retain(|held| !alone && *held != Target::World && *held != target);
        self.targets.push(target);
    }

    pub fn toggle(&mut self, target: Target) {
        if self.contains(&target) {
            self.targets.retain(|held| *held != target);
        } else {
            self.add(target);
        }
    }

    pub fn let_go(&mut self, ids: &[ObjectId]) {
        self.targets.retain(|held| match held {
            Target::Object(id) => !ids.contains(id),
            Target::World | Target::Material(_) | Target::Carried(_) => true,
        });
    }

    pub fn objects<'a>(&'a self, level: &'a Level) -> impl DoubleEndedIterator<Item = &'a Object> {
        self.targets.iter().filter_map(|target| match target {
            Target::Object(id) => level.object(id),
            Target::World | Target::Material(_) | Target::Carried(_) => None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(id: &str) -> Target {
        Target::Object(ObjectId::new(id).unwrap())
    }

    #[test]
    fn the_last_one_chosen_is_the_main_one_and_the_world_stands_alone() {
        let mut selection = Selection::only(Some(target("mesh-a")));
        selection.toggle(target("mesh-b"));
        assert_eq!(selection.main(), Some(&target("mesh-b")));
        selection.add(target("mesh-a"));
        assert_eq!(selection.main(), Some(&target("mesh-a")));
        assert!(selection.contains(&target("mesh-b")));
        selection.toggle(target("mesh-a"));
        assert_eq!(selection, Selection::only(Some(target("mesh-b"))));
        selection.add(Target::World);
        assert_eq!(selection, Selection::only(Some(Target::World)));
        selection.toggle(target("mesh-b"));
        assert_eq!(selection, Selection::only(Some(target("mesh-b"))));
    }
}
