use egui::{Context, Event, InputState, Key, KeyboardShortcut, Modifiers};

use crate::shades::Shade;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    NewProject,
    OpenProject,
    NewLevel,
    Save,
    SaveAs,
    Backups,
    TakeBackDropped,
    Exit,
    Undo,
    Redo,
    RedoToo,
    Cut,
    Copy,
    Paste,
    PasteHere,
    Duplicate,
    Delete,
    Rename,
    SelectAll,
    SelectNothing,
    SelectKind,
    SelectMesh,
    GoTo,
    Hide,
    ShowAll,
    BakeLight,
    Drop,
    SnapToGrid,
    ResetShape,
    Browse,
    MoveTool,
    TurnTool,
    SizeTool,
    Lit,
    Unlit,
    Wireframe,
    LitWireframe,
    Triangles,
    LightOnly,
    Culling,
    Cost,
    Collision,
    Triggers,
    Senses,
    Minds,
    OneMind,
    Grid,
    Icons,
    Play,
    PlayApart,
    Stop,
    Preferences,
    Keys,
    About,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    File,
    Edit,
    Select,
    View,
    Play,
    Help,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Needs {
    Nothing,
    Project,
    Objects,
}

#[derive(Clone, Copy, Debug)]
pub struct Known {
    pub act: Act,
    pub part: Part,
    pub needs: Needs,
    pub name: &'static str,
    pub about: &'static str,
    pub keys: Option<KeyboardShortcut>,
}

const fn known(
    act: Act,
    part: Part,
    needs: Needs,
    name: &'static str,
    about: &'static str,
) -> Known {
    Known {
        act,
        part,
        needs,
        name,
        about,
        keys: None,
    }
}

const SHIFT_COMMAND: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);

impl Known {
    const fn on(self, with: Modifiers, key: Key) -> Known {
        Known {
            keys: Some(KeyboardShortcut::new(with, key)),
            ..self
        }
    }

    pub fn plain_name(&self) -> &'static str {
        self.name.trim_end_matches('.')
    }

    pub fn keys_text(&self, context: &Context) -> String {
        self.keys
            .map_or_else(String::new, |keys| context.format_shortcut(&keys))
    }
}

pub const ACTS: [Known; 54] = {
    use Act as A;
    use Needs::{Nothing, Objects, Project};
    use Part::{Edit, File, Help, Play, Select, View};
    const PLAIN: Modifiers = Modifiers::NONE;
    const COMMAND: Modifiers = Modifiers::COMMAND;
    [
        known(
            A::NewProject,
            File,
            Nothing,
            "New Project...",
            "Make a game to start from",
        ),
        known(
            A::OpenProject,
            File,
            Nothing,
            "Open Project...",
            "Open the folder of a project",
        )
        .on(COMMAND, Key::O),
        known(
            A::NewLevel,
            File,
            Project,
            "New Level...",
            "Add an empty level to the project",
        )
        .on(COMMAND, Key::N),
        known(
            A::Save,
            File,
            Project,
            "Save",
            "Save every level that changed",
        )
        .on(COMMAND, Key::S),
        known(
            A::SaveAs,
            File,
            Project,
            "Save Level As...",
            "Save this level under another name",
        )
        .on(SHIFT_COMMAND, Key::S),
        known(
            A::Backups,
            File,
            Project,
            "Backups...",
            "See the copies the editor made and bring one back",
        ),
        known(
            A::TakeBackDropped,
            File,
            Project,
            "Take Back Dropped Files",
            "Remove the files you dropped last, and put back what they replaced",
        ),
        known(A::Exit, File, Nothing, "Exit", "Close the editor"),
        known(A::Undo, Edit, Project, "Undo", "Take the last step back").on(COMMAND, Key::Z),
        known(A::Redo, Edit, Project, "Redo", "Do the step again").on(COMMAND, Key::Y),
        known(A::RedoToo, Edit, Project, "Redo", "Do the step again").on(SHIFT_COMMAND, Key::Z),
        known(
            A::Cut,
            Edit,
            Objects,
            "Cut",
            "Copy what is selected and delete it",
        )
        .on(COMMAND, Key::X),
        known(
            A::Copy,
            Edit,
            Objects,
            "Copy",
            "Put what is selected on the clipboard, as text",
        )
        .on(COMMAND, Key::C),
        known(
            A::Paste,
            Edit,
            Project,
            "Paste",
            "Add the objects of the clipboard where they were",
        )
        .on(COMMAND, Key::V),
        known(
            A::PasteHere,
            Edit,
            Project,
            "Paste Here",
            "Add the objects of the clipboard here",
        ),
        known(
            A::Duplicate,
            Edit,
            Objects,
            "Duplicate",
            "Add a copy one step aside",
        )
        .on(COMMAND, Key::D),
        known(
            A::Delete,
            Edit,
            Objects,
            "Delete",
            "Delete what is selected",
        )
        .on(PLAIN, Key::Delete),
        known(
            A::Rename,
            Edit,
            Objects,
            "Rename",
            "Write another name in Details",
        )
        .on(PLAIN, Key::F2),
        known(
            A::Drop,
            Edit,
            Objects,
            "Drop to Floor",
            "Let it down to the surface below it",
        )
        .on(PLAIN, Key::End),
        known(
            A::SnapToGrid,
            Edit,
            Objects,
            "Snap to Grid",
            "Move it to the nearest step of the grid",
        )
        .on(COMMAND, Key::End),
        known(
            A::ResetShape,
            Edit,
            Objects,
            "Reset Turn and Size",
            "Take its turn away and give it its first size",
        ),
        known(
            A::BakeLight,
            Edit,
            Project,
            "Bake Light",
            "Work out the light that floor and walls throw back, beside the editor, for the light boxes of this level",
        ),
        known(
            A::Play,
            Play,
            Project,
            "Play",
            "Play the level as it is now",
        )
        .on(Modifiers::ALT, Key::P),
        known(
            A::PlayApart,
            Play,
            Project,
            "Play in Window",
            "Play the level as it is now in a window of its own",
        )
        .on(Modifiers::ALT.plus(Modifiers::SHIFT), Key::P),
        known(A::Stop, Play, Project, "Stop", "Stop the game").on(PLAIN, Key::Escape),
        known(
            A::Preferences,
            Edit,
            Nothing,
            "Preferences...",
            "The mouse and the look of the editor",
        )
        .on(COMMAND, Key::Comma),
        known(
            A::SelectAll,
            Select,
            Project,
            "Select All",
            "Select every object that is not hidden",
        )
        .on(COMMAND, Key::A),
        known(
            A::SelectNothing,
            Select,
            Objects,
            "Select Nothing",
            "Let go of what is selected",
        )
        .on(PLAIN, Key::Escape),
        known(
            A::SelectKind,
            Select,
            Objects,
            "Select All of This Kind",
            "Select every object of the same kind",
        ),
        known(
            A::SelectMesh,
            Select,
            Objects,
            "Select All with This Mesh",
            "Select every object with the same model",
        ),
        known(
            A::GoTo,
            View,
            Project,
            "Go To",
            "Bring the selection into view, or the whole level when nothing is selected",
        )
        .on(PLAIN, Key::F),
        known(
            A::Hide,
            View,
            Objects,
            "Hide",
            "Hide it in the editor only; the game still has it. Undo does not bring it back, Show All does",
        )
        .on(PLAIN, Key::H),
        known(
            A::ShowAll,
            View,
            Project,
            "Show All",
            "Show everything that was hidden",
        )
        .on(COMMAND, Key::H),
        known(
            A::Browse,
            View,
            Objects,
            "Show in Content Browser",
            "Find its model among the files",
        )
        .on(COMMAND, Key::B),
        known(A::MoveTool, View, Project, "Move", "Handles that move").on(PLAIN, Key::W),
        known(A::TurnTool, View, Project, "Turn", "Handles that turn").on(PLAIN, Key::E),
        known(
            A::SizeTool,
            View,
            Project,
            "Size",
            "Handles that change the size",
        )
        .on(PLAIN, Key::R),
        known(
            A::Lit,
            View,
            Project,
            "Lit",
            "Draw the level as the game does",
        )
        .on(Modifiers::ALT, Key::Num4),
        known(
            A::Unlit,
            View,
            Project,
            "Unlit",
            "Draw the level without lights",
        )
        .on(Modifiers::ALT, Key::Num3),
        known(
            A::Wireframe,
            View,
            Project,
            "Wireframe",
            "Draw only the edges of the triangles, also those behind others",
        )
        .on(Modifiers::ALT, Key::Num2),
        known(
            A::LitWireframe,
            View,
            Project,
            "Lit Wireframe",
            "Draw the level as the game does, with the edges of its triangles",
        ),
        known(
            A::Triangles,
            View,
            Project,
            "Triangles",
            "Colour each object by how many triangles it has",
        ),
        known(
            A::LightOnly,
            View,
            Project,
            "Light Only",
            "Grey surfaces with the real light",
        )
        .on(Modifiers::ALT, Key::Num6),
        known(
            A::Culling,
            View,
            Project,
            "Culling",
            "Keep what the engine skips from here in red, then fly around to see it",
        ),
        known(
            A::Cost,
            View,
            Project,
            "Graphics Cost",
            "Brighter where the graphics card draws a pixel more often, with the time of each part",
        )
        .on(Modifiers::ALT, Key::Num8),
        known(
            A::Collision,
            View,
            Project,
            "Collision",
            "Outline what is solid",
        ),
        known(
            A::Triggers,
            View,
            Project,
            "Triggers",
            "Outline areas, triggers, checkpoints, echo zones, light boxes and exits",
        ),
        known(
            A::Senses,
            View,
            Project,
            "Creature Senses",
            "Show how far each creature sees and hears",
        ),
        known(
            A::Minds,
            View,
            Project,
            "Creature Minds",
            "While the game plays here, draw what creatures sense and plan: where each goes and why, whom it sees, what it hears",
        ),
        known(
            A::OneMind,
            View,
            Project,
            "Only the Chosen Creature",
            "Creature Minds draws only the creature that is chosen in the panel of that name",
        ),
        known(
            A::Grid,
            View,
            Project,
            "Grid",
            "Show the ground at height 0 with a line for each metre",
        ),
        known(
            A::Icons,
            View,
            Project,
            "Icons",
            "Show lights, areas and other objects without a model",
        )
        .on(PLAIN, Key::G),
        known(
            A::Keys,
            Help,
            Nothing,
            "Keys and Mouse",
            "Every key and every move of the mouse",
        )
        .on(PLAIN, Key::F1),
        known(
            A::About,
            Help,
            Nothing,
            "About Tickora",
            "Version, computer and licences",
        ),
    ]
};

impl Act {
    pub const MARKS: [Act; 5] = [
        Act::Collision,
        Act::Triggers,
        Act::Senses,
        Act::Minds,
        Act::OneMind,
    ];

    pub fn is_for_the_game(self) -> bool {
        matches!(self, Act::Minds | Act::OneMind)
    }

    pub fn known(self) -> &'static Known {
        let mut acts = ACTS.iter();
        acts.find(|known| known.act == self)
            .expect("every act is in the table")
    }

    pub fn is_a_switch(self) -> bool {
        matches!(self, Act::Grid | Act::Icons) || Act::MARKS.contains(&self)
    }

    pub fn is_offered(self) -> bool {
        Shade::of(self).is_none_or(Shade::is_offered)
    }

    pub fn changes_the_view(self) -> bool {
        self.is_a_switch() || Shade::of(self).is_some()
    }

    pub fn works_while_writing(self) -> bool {
        matches!(self.known().part, Part::File | Part::Play)
            || matches!(self, Act::Keys | Act::Preferences)
    }

    pub fn works_in_the_browser(self) -> bool {
        self.works_while_writing() || self.is_of_history()
    }

    pub fn is_of_history(self) -> bool {
        matches!(self, Act::Undo | Act::Redo | Act::RedoToo)
    }
}

fn strength(keys: &KeyboardShortcut) -> usize {
    let held = keys.modifiers;
    [held.alt, held.shift, held.command || held.ctrl]
        .into_iter()
        .filter(|is| *is)
        .count()
}

pub enum Typed {
    Act(Act),
    Paste(String),
}

fn is_plain_escape(input: &InputState) -> bool {
    input.events.iter().any(|event| match event {
        Event::Key {
            key: Key::Escape,
            pressed: true,
            modifiers,
            ..
        } => modifiers.is_none(),
        _ => false,
    })
}

pub fn typed(context: &Context, allowed: impl Fn(Act) -> bool) -> Option<Typed> {
    let mut known: Vec<(Act, KeyboardShortcut)> = ACTS
        .iter()
        .filter_map(|known| Some((known.act, known.keys?)))
        .collect();
    known.sort_by_key(|(_, keys)| std::cmp::Reverse(strength(keys)));
    context.input_mut(|input| {
        let from_the_clipboard = input.events.iter().find_map(|event| match event {
            Event::Copy => Some(Typed::Act(Act::Copy)),
            Event::Cut => Some(Typed::Act(Act::Cut)),
            Event::Paste(text) => Some(Typed::Paste(text.clone())),
            _ => None,
        });
        let is_allowed = |typed: &Typed| match typed {
            Typed::Act(act) => allowed(*act),
            Typed::Paste(_) => allowed(Act::Paste),
        };
        from_the_clipboard.filter(is_allowed).or_else(|| {
            known
                .into_iter()
                .filter(|(act, _)| allowed(*act))
                .find_map(|(act, keys)| {
                    let is_meant = keys.logical_key != Key::Escape || is_plain_escape(input);
                    (is_meant && input.consume_shortcut(&keys)).then_some(Typed::Act(act))
                })
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_stop_and_select_nothing_share_a_key_and_every_act_is_there_once() {
        for (at, one) in ACTS.iter().enumerate() {
            for other in &ACTS[..at] {
                assert_ne!(one.act, other.act);
                let of_escape = [one.act, other.act];
                let either =
                    of_escape.contains(&Act::Stop) && of_escape.contains(&Act::SelectNothing);
                let differ = one.keys.is_none() || one.keys != other.keys;
                assert!(differ || either, "{}", one.name);
            }
            assert!(!one.about.is_empty() && !one.name.is_empty());
        }
    }
}
