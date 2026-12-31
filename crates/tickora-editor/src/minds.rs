use egui::{Align2, Color32, ComboBox, Painter, Rect, ScrollArea, TextStyle, Ui, vec2};
use tickora_level::Lens;
use tickora_level::minds::LEGEND;
use tickora_objects::{CreatureMind, Watcher};
use tickora_render::PerspectiveCamera;

use crate::fields::Target;
use crate::legend::{self, Row};
use crate::selection::Selection;
use crate::sight::Sight;

const OVER_ITS_HEAD_CM: f64 = 205.0;
const AROUND: f32 = 4.0;
const BACK: Color32 = Color32::from_black_alpha(190);
const NOT_PLAYING: &str = "Play the level here to see what its creatures sense and plan";
const NOT_TOLD: &str = "This game does not tell what its creatures sense and plan";
const NOBODY: &str = "No creature is in this level now";

#[derive(Default)]
pub struct MindsPanel {
    chosen: Option<String>,
    selected: Option<Target>,
}

fn of(watcher: Option<&Watcher>) -> &[CreatureMind] {
    let minds = watcher.and_then(|watcher| watcher.minds.as_deref());
    minds.unwrap_or_default()
}

impl MindsPanel {
    pub(crate) fn follow(&mut self, watcher: Option<&Watcher>, selection: &Selection) {
        let minds = of(watcher);
        let is_here = |id: &str| minds.iter().any(|mind| mind.id == id);
        if self.selected.as_ref() != selection.main() {
            self.selected = selection.main().cloned();
            if let Some(Target::Object(id)) = &self.selected
                && is_here(id.as_str())
            {
                self.chosen = Some(id.to_string());
            }
        }
        if !self.chosen.as_deref().is_some_and(is_here) {
            self.chosen = minds.first().map(|mind| mind.id.clone());
        }
    }

    pub fn chosen(&self) -> Option<&str> {
        self.chosen.as_deref()
    }

    pub fn choose(&mut self, creature: &str) {
        self.chosen = Some(creature.to_string());
    }

    pub(crate) fn show(&mut self, ui: &mut Ui, watcher: Option<&Watcher>) {
        let Some(watcher) = watcher else {
            says(ui, NOT_PLAYING);
            return;
        };
        let Some(minds) = &watcher.minds else {
            says(ui, NOT_TOLD);
            return;
        };
        let chosen = self.chosen.as_deref();
        let Some(mind) = minds.iter().find(|mind| Some(mind.id.as_str()) == chosen) else {
            says(ui, NOBODY);
            return;
        };
        let mut wanted = mind.id.clone();
        ComboBox::from_id_salt("whose mind")
            .width(ui.available_width())
            .selected_text(mind.title())
            .show_ui(ui, |ui| {
                for mind in minds {
                    ui.selectable_value(&mut wanted, mind.id.clone(), mind.title());
                }
            });
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (what, words) in watcher.tells(mind) {
                    ui.horizontal_wrapped(|ui| {
                        ui.weak(what);
                        ui.label(words);
                    });
                }
                ui.separator();
                ui.weak("Noises of the last second");
                for (_, noise) in watcher.noises() {
                    ui.label(noise.told());
                }
            });
        self.chosen = Some(wanted);
    }
}

fn says(ui: &mut Ui, text: &str) {
    ui.centered_and_justified(|ui| ui.weak(text));
}

pub(crate) fn legend(watcher: &Watcher) -> Vec<Row> {
    if watcher.minds.is_none() {
        return vec![Row::words(NOT_TOLD)];
    }
    let rows = LEGEND.into_iter().map(|([red, green, blue, _], means)| {
        let color = Color32::from_rgb(red, green, blue);
        Row::sign(color, means)
    });
    rows.collect()
}

fn above_the_others(mut wanted: Rect, taken: &[Rect]) -> Rect {
    while let Some(under) = taken.iter().find(|it| it.intersects(wanted)) {
        wanted = wanted.translate(vec2(0.0, under.top() - AROUND - wanted.bottom()));
    }
    wanted
}

pub(crate) fn draw_words(
    ui: &Ui,
    place: Rect,
    (camera, (width, height)): (PerspectiveCamera, (u32, u32)),
    watcher: &Watcher,
    only: Option<&str>,
) {
    let sight = Sight {
        lens: Lens::new(camera, width, height),
        place,
    };
    let painter: Painter = ui.painter().with_clip_rect(place);
    let font = TextStyle::Body.resolve(ui.style());
    let mut taken: Vec<Rect> = Vec::new();
    for mind in of(Some(watcher)) {
        if only.is_some_and(|only| only != mind.id) {
            continue;
        }
        let [x, y, z] = [mind.at.x, mind.at.y, mind.at.z].map(|part| part.to_f64());
        let Some(at) = sight.point([x, y, z + OVER_ITS_HEAD_CM]) else {
            continue;
        };
        let words = format!("{}: {}", mind.title(), mind.does);
        let text = painter.layout_no_wrap(words, font.clone(), Color32::WHITE);
        let size = text.size() + vec2(AROUND, AROUND) * 2.0;
        let back = above_the_others(Align2::CENTER_BOTTOM.anchor_size(at, size), &taken);
        taken.push(back);
        painter.rect_filled(back, AROUND, BACK);
        painter.galley(back.min + vec2(AROUND, AROUND), text, Color32::WHITE);
    }
    legend::draw(ui, &painter, place, &legend(watcher));
}

#[cfg(test)]
mod tests {
    use egui::pos2;

    use super::*;

    #[test]
    fn the_words_over_creatures_side_by_side_never_cover_each_other() {
        let mut taken: Vec<Rect> = Vec::new();
        for left in [0.0, 30.0, 10.0, 60.0, 200.0] {
            let wanted = Rect::from_min_size(pos2(left, 100.0), vec2(90.0, 20.0));
            let placed = above_the_others(wanted, &taken);
            assert_eq!((placed.left(), placed.size()), (left, wanted.size()));
            assert!(taken.iter().all(|it| !it.intersects(placed)), "{taken:?}");
            taken.push(placed);
        }
        assert_eq!(taken[0].top(), 100.0);
        assert_eq!(taken[4].top(), 100.0);
    }
}
