use egui::{Align2, Context, CursorIcon, Key, Painter, Rect, TextStyle, Vec2, vec2};
use tickora_project::{Object, Word};
use tickora_script::rows::{Fact, Row, Test, Whom};
use tickora_script::wiring;

use crate::details::Details;
use crate::fields::{Spot, Target, shown_name, title};
use crate::look;
use crate::open::OpenProject;
use crate::selection::Selection;
use crate::when::{Deal, Step, actions, facts, owner, row_at, said};

pub(crate) const INVITATION: &str = "Click the thing you mean, here or in the Outliner. Esc: none";
const ASIDE: f32 = 12.0;
const AROUND: Vec2 = Vec2::new(10.0, 6.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wants {
    Told { place: usize, inside: Option<usize> },
    Asked { place: usize },
    Other(Spot),
}

pub(crate) struct Picking {
    target: Target,
    wants: Wants,
    from: Option<Selection>,
    refused: Option<String>,
}

fn keeps(words: Vec<Word>, now: Option<&String>) -> Option<String> {
    let same = |word: &&Word| Some(&word.name) == now;
    let kept = words.iter().find(same).or(words.first());
    kept.map(|word| word.name.clone())
}

impl Picking {
    pub fn new(target: &Target, wants: Wants) -> Picking {
        Picking {
            target: target.clone(),
            wants,
            from: None,
            refused: None,
        }
    }

    pub fn is_for(&self, target: &Target, wants: Wants) -> bool {
        self.target == *target && self.wants == wants
    }

    pub fn says(&self) -> &str {
        self.refused.as_deref().unwrap_or(INVITATION)
    }

    fn deal(&self, project: &OpenProject, object: &Object) -> Result<(Deal, String), String> {
        let level = project.level().ok_or("no level is open")?;
        let name = shown_name(object);
        let kind = project.project().kinds().get(object.kind());
        let kind = kind.ok_or_else(|| format!("{name} is of a kind that is not known"))?;
        let whom = if self.target == Target::Object(object.id().clone()) {
            Whom::Me
        } else {
            Whom::Object(wiring::called(level, object))
        };
        let nothing = || {
            let kind = title(object.kind());
            format!("{name} is a {kind} and does nothing. Click a door, a lamp or a sound")
        };
        let ask = |is: bool, now: Option<&String>| {
            let reading = keeps(facts(kind), now).ok_or_else(nothing)?;
            let fact = Fact::Reads {
                whom: whom.clone(),
                reading,
            };
            Ok::<Test, String>(Test { fact, is })
        };
        let tell = |now: Option<&String>| {
            let action = keeps(actions(kind), now).ok_or_else(nothing)?;
            let whom = whom.clone();
            Ok::<Row, String>(Row::Do { whom, action })
        };
        Ok(match self.wants {
            Wants::Told { place, inside } => {
                let row = tell(None)?;
                let name = format!("Add {} to", said(&row));
                (Deal::Step(place, Step::Add(inside, row)), name)
            }
            Wants::Asked { place } => {
                let row = Row::OnlyIf {
                    test: ask(true, None)?,
                    otherwise: Vec::new(),
                };
                let name = format!("Add {} to", said(&row));
                (Deal::Step(place, Step::Add(None, row)), name)
            }
            Wants::Other(spot) => {
                let before = row_at(project, &owner(&self.target), spot)?;
                let row = match &before {
                    Row::OnlyIf { test, otherwise } => {
                        let now = match &test.fact {
                            Fact::Reads { reading, .. } => Some(reading),
                            Fact::Remembered(_) | Fact::Carries { .. } => None,
                        };
                        Row::OnlyIf {
                            test: ask(test.is, now)?,
                            otherwise: otherwise.clone(),
                        }
                    }
                    Row::Do { action, .. } => tell(Some(action))?,
                    _ => return Err("this step is no longer there".to_string()),
                };
                let name = format!("Change {} to {} of", said(&before), said(&row));
                (Deal::Step(spot.event, Step::Put(spot, row)), name)
            }
        })
    }
}

impl Details {
    pub(crate) fn pick(&mut self, context: &Context, project: &OpenProject, now: &mut Selection) {
        let Some(mut picking) = self.picking.take() else {
            return;
        };
        let from = picking.from.get_or_insert_with(|| now.clone()).clone();
        let is_given_up = context.input(|input| input.key_pressed(Key::Escape));
        let is_there = |target: &Target| match (target, project.level()) {
            (Target::Object(id), Some(level)) => level.object(id).is_some(),
            (Target::World, level) => level.is_some(),
            (Target::Material(_) | Target::Carried(_), Some(_)) => false,
            (_, None) => false,
        };
        if is_given_up || !is_there(&picking.target) {
            return;
        }
        let has_clicked = *now != from;
        let clicked = now.main().cloned().filter(|_| has_clicked);
        if has_clicked {
            *now = from;
            context.request_repaint();
        }
        let level = project.level();
        let object = match &clicked {
            Some(Target::Object(id)) => level.and_then(|level| level.object(id)),
            _ => None,
        };
        if let Some(object) = object {
            match picking.deal(project, object) {
                Ok((deal, name)) => {
                    self.ask(&picking.target, deal, name);
                    return;
                }
                Err(reason) => picking.refused = Some(reason),
            }
        }
        self.picking = Some(picking);
    }
}

pub(crate) fn invite(painter: &Painter, says: &str, view: Rect) {
    let look = look::of(painter.ctx());
    let font = TextStyle::Body.resolve(&painter.ctx().global_style());
    let text = painter.layout_no_wrap(says.to_string(), font, look.colors.bright_text);
    let at = view.center_top() + vec2(0.0, ASIDE + AROUND.y);
    let place = Align2::CENTER_TOP.anchor_size(at, text.size());
    painter.rect_filled(place.expand2(AROUND), look.round(), look.colors.icon_back);
    painter.galley(place.min, text, look.colors.bright_text);
    painter.ctx().set_cursor_icon(CursorIcon::Crosshair);
}
