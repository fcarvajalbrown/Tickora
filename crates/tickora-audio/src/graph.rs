use tickora_core::fx::Fx;

use crate::music::MUSIC;

pub const MASTER: &str = "master";
pub const EFFECTS: &str = "sfx";
pub const VOICES: &str = "voices";
pub const LEVEL_STEPS: u32 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Levels {
    pub music: u32,
    pub effects: u32,
    pub voices: u32,
    #[serde(skip)]
    pub headphones: bool,
}

impl Levels {
    pub const FULL: Levels = Levels {
        music: LEVEL_STEPS,
        effects: LEVEL_STEPS,
        voices: LEVEL_STEPS,
        headphones: false,
    };
}

impl Default for Levels {
    fn default() -> Self {
        Levels::FULL
    }
}

fn share_of(steps: u32) -> Fx {
    let most = i64::from(LEVEL_STEPS);
    let steps = i64::from(steps).min(most);
    Fx::from_ratio(steps * steps, most * most)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SubmixId(pub u32);

impl SubmixId {
    pub const MASTER: SubmixId = SubmixId(0);
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubmixDef {
    pub name: String,
    pub parent: String,
    pub gain: Fx,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MixGraph {
    names: Vec<String>,
    parents: Vec<Option<usize>>,
    gains: Vec<Fx>,
    levels: Vec<Fx>,
    children_first: Vec<usize>,
}

impl MixGraph {
    pub fn new(master_gain: Fx, submixes: &[SubmixDef]) -> Result<MixGraph, String> {
        let mut names = vec![MASTER.to_string()];
        for def in submixes {
            if names.contains(&def.name) {
                return Err(format!("submix {:?} is defined twice", def.name));
            }
            names.push(def.name.clone());
        }
        let mut parents = vec![None];
        for def in submixes {
            let parent = names
                .iter()
                .position(|name| *name == def.parent)
                .ok_or_else(|| {
                    format!(
                        "submix {:?} feeds unknown submix {:?}",
                        def.name, def.parent
                    )
                })?;
            parents.push(Some(parent));
        }
        let mut depths = Vec::with_capacity(names.len());
        for start in 0..names.len() {
            let mut depth = 0;
            let mut at = start;
            while let Some(parent) = parents[at] {
                depth += 1;
                if depth > names.len() {
                    return Err(format!("submix {:?} feeds itself", names[start]));
                }
                at = parent;
            }
            depths.push(depth);
        }
        let mut children_first: Vec<usize> = (1..names.len()).collect();
        children_first.sort_by_key(|&index| (core::cmp::Reverse(depths[index]), index));
        let mut gains = vec![master_gain];
        gains.extend(submixes.iter().map(|def| def.gain));
        let levels = vec![Fx::ONE; names.len()];
        Ok(MixGraph {
            names,
            parents,
            gains,
            levels,
            children_first,
        })
    }

    pub fn id(&self, name: &str) -> Option<SubmixId> {
        self.names
            .iter()
            .position(|known| known == name)
            .map(|index| SubmixId(index as u32))
    }

    pub fn name(&self, id: SubmixId) -> Option<&str> {
        self.names.get(id.0 as usize).map(String::as_str)
    }

    pub fn len(&self) -> usize {
        self.names.len()
    }

    pub fn is_empty(&self) -> bool {
        false
    }

    pub fn gain(&self, id: SubmixId) -> Option<Fx> {
        self.gains.get(id.0 as usize).copied()
    }

    pub fn set_levels(&mut self, levels: Levels) {
        let wanted = [
            (MUSIC, levels.music),
            (EFFECTS, levels.effects),
            (VOICES, levels.voices),
        ];
        for (name, steps) in wanted {
            if let Some(id) = self.id(name) {
                self.levels[id.0 as usize] = share_of(steps);
            }
        }
    }

    fn heard_gain(&self, at: usize) -> Fx {
        self.gains[at] * self.levels[at]
    }

    pub fn gain_to_master(&self, id: SubmixId) -> Fx {
        let mut at = id.0 as usize;
        let mut gain = Fx::ONE;
        while let Some(parent) = self.parents.get(at).copied().flatten() {
            gain *= self.heard_gain(at);
            at = parent;
        }
        gain
    }

    pub(crate) fn children_first(&self) -> impl Iterator<Item = (usize, usize, Fx)> + '_ {
        self.children_first.iter().map(|&index| {
            (
                index,
                self.parents[index].expect("only master has no parent"),
                self.heard_gain(index),
            )
        })
    }
}

impl Default for MixGraph {
    fn default() -> Self {
        MixGraph::new(Fx::ONE, &[]).expect("a graph with only master is valid")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(name: &str, parent: &str) -> SubmixDef {
        SubmixDef {
            name: name.to_string(),
            parent: parent.to_string(),
            gain: Fx::ONE,
        }
    }

    #[test]
    fn submixes_resolve_by_name_and_mix_children_before_parents() {
        let graph = MixGraph::new(
            Fx::ONE,
            &[
                def("music", "master"),
                def("footsteps", "sfx"),
                def("sfx", "master"),
            ],
        )
        .unwrap();
        assert_eq!(graph.id("master"), Some(SubmixId::MASTER));
        assert_eq!(graph.id("sfx"), Some(SubmixId(3)));
        let order: Vec<(usize, usize)> = graph.children_first().map(|(c, p, _)| (c, p)).collect();
        assert_eq!(order, [(2, 3), (1, 0), (3, 0)]);
    }

    #[test]
    fn the_way_to_the_master_multiplies_every_gain_but_the_masters() {
        let half = |name: &str, parent: &str| SubmixDef {
            gain: Fx::from_ratio(1, 2),
            ..def(name, parent)
        };
        let submixes = [half("steps", "sfx"), half("sfx", "master")];
        let graph = MixGraph::new(Fx::from_int(3), &submixes).unwrap();
        let steps = graph.id("steps").unwrap();
        assert_eq!(graph.gain_to_master(steps), Fx::from_ratio(1, 4));
        assert_eq!(graph.gain_to_master(SubmixId::MASTER), Fx::ONE);
    }

    #[test]
    fn a_cycle_is_rejected() {
        let error = MixGraph::new(Fx::ONE, &[def("a", "b"), def("b", "a")]).unwrap_err();
        assert!(error.contains("feeds itself"), "{error}");
        assert!(MixGraph::new(Fx::ONE, &[def("a", "a")]).is_err());
    }

    #[test]
    fn unknown_parents_and_duplicates_are_rejected() {
        assert!(MixGraph::new(Fx::ONE, &[def("a", "nowhere")]).is_err());
        assert!(MixGraph::new(Fx::ONE, &[def("a", "master"), def("a", "master")]).is_err());
        assert!(MixGraph::new(Fx::ONE, &[def("master", "master")]).is_err());
    }
}
