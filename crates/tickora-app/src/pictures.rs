use std::collections::VecDeque;
use std::fmt::Debug;
use std::time::Duration;

use tickora_render::{AdapterChoice, Image, OffscreenSurface, PerspectiveCamera, Renderer, Scene3};
use winit::keyboard::KeyCode;

use crate::game::{Action, Game, KeyInput, Picture};
use crate::pacing::TICK_RATE;
use crate::running::Running;

const TICK: Duration = Duration::from_nanos((1_000_000_000 / TICK_RATE) as u64 + 1);
const SAME_COLOUR: u8 = 2;
pub const FONT_WITH_MANY_LETTERS: &[u8] =
    include_bytes!("../../../assets/fonts/inter/Inter-Medium.ttf");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Showing {
    pub size: (u32, u32),
    pub every: u64,
    pub around: u64,
    pub flat_for: u64,
}

impl Default for Showing {
    fn default() -> Self {
        Showing {
            size: (160, 90),
            every: 60,
            around: 20,
            flat_for: 120,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    pub asked: u64,
    pub drawn: u64,
    pub parts: Vec<String>,
    pub longest_flat: u64,
}

pub struct Screen {
    renderer: Renderer,
    target: OffscreenSurface,
    showing: Showing,
    loaded: bool,
}

struct Moment {
    frame: u64,
    place: String,
    picture: Picture,
}

struct Seen {
    frame: u64,
    flat: bool,
    place: String,
}

pub fn play_in_pictures<G: Game, P: PartialEq + Debug>(
    running: &mut Running<G>,
    ticks: u64,
    bot: impl FnMut(&mut Running<G>, u64) -> P,
) -> Result<Shown, String> {
    Screen::open(Showing::default())?.play(running, ticks, bot)
}

pub fn hold<G: Game>(running: &mut Running<G>, code: KeyCode, pressed: bool) -> Action {
    let action = running.key(KeyInput {
        code,
        pressed,
        repeat: false,
        synthetic: false,
    });
    if action == Action::TakeMouse {
        running.hold_mouse(true);
    }
    action
}

pub fn tap<G: Game>(running: &mut Running<G>, code: KeyCode) -> Action {
    let action = hold(running, code, true);
    hold(running, code, false);
    action
}

impl Screen {
    pub fn open(showing: Showing) -> Result<Screen, String> {
        let renderer = Renderer::new(AdapterChoice::from_env()?)?;
        let target = renderer.offscreen(showing.size.0, showing.size.1)?;
        Ok(Screen {
            renderer,
            target,
            showing,
            loaded: false,
        })
    }

    pub fn show(&mut self, showing: Showing) -> Result<(), String> {
        let (width, height) = showing.size;
        self.renderer
            .resize_offscreen(&mut self.target, width, height)?;
        self.showing = showing;
        Ok(())
    }

    pub fn play<G: Game, P: PartialEq + Debug>(
        &mut self,
        running: &mut Running<G>,
        ticks: u64,
        mut bot: impl FnMut(&mut Running<G>, u64) -> P,
    ) -> Result<Shown, String> {
        let Showing {
            size: (width, height),
            every,
            around,
            flat_for,
        } = self.showing;
        self.load(running)?;
        let mut shown = Shown::default();
        let mut part: Option<P> = None;
        let mut before: VecDeque<Moment> = VecDeque::new();
        let mut seen = Vec::new();
        let mut drawn_until = 0;
        for frame in 0..ticks {
            let now = bot(running, frame);
            let changed = part.as_ref() != Some(&now);
            if changed {
                shown.parts.push(format!("{now:?}"));
                part = Some(now);
                drawn_until = frame + around;
                for moment in before.drain(..) {
                    seen.push(self.draw(&moment)?);
                }
            }
            let picture = running.draw(width, height);
            let named = shown.parts.last().map_or("", String::as_str);
            let place = format!("{named}, tick {}", running.game().stage().ticks());
            usable(&picture).map_err(|error| format!("{place}: {error}"))?;
            let moment = Moment {
                frame,
                place,
                picture,
            };
            if frame <= drawn_until || frame.is_multiple_of(every.max(1)) || frame + 1 == ticks {
                seen.push(self.draw(&moment)?);
            } else {
                before.push_back(moment);
            }
            while before
                .front()
                .is_some_and(|moment| moment.frame + around <= frame)
            {
                before.pop_front();
            }
            running.frame(TICK);
        }
        shown.asked = ticks;
        shown.drawn = seen.len() as u64;
        let (longest, place) = longest_flat(seen);
        shown.longest_flat = longest;
        if longest > flat_for {
            return Err(format!(
                "{place}: a single flat colour for {longest} ticks, and {flat_for} are allowed"
            ));
        }
        Ok(shown)
    }

    fn load<G: Game>(&mut self, running: &mut Running<G>) -> Result<(), String> {
        if self.loaded {
            return Ok(());
        }
        let (width, height) = self.showing.size;
        let everything = running.everything(width, height);
        self.loaded = true;
        self.renderer
            .preload_offscreen(&mut self.target, &everything.scene, &everything.display)
            .map_err(|error| format!("the first picture: {error}"))
    }

    fn draw(&mut self, moment: &Moment) -> Result<Seen, String> {
        let Picture {
            scene,
            overlay,
            display,
            view,
        } = &moment.picture;
        let wrong = |error| format!("{}: {error}", moment.place);
        self.renderer
            .draw3(
                &mut self.target,
                scene,
                &scene.camera,
                *view,
                display,
                overlay,
            )
            .map_err(wrong)?;
        let unusable = self
            .renderer
            .unusable_light(&self.target, scene, *view)
            .map_err(wrong)?;
        if unusable > 0 {
            return Err(wrong(format!(
                "the light of {unusable} pixels is not a number or too strong"
            )));
        }
        let image = self.renderer.read_offscreen(&self.target).map_err(wrong)?;
        Ok(Seen {
            frame: moment.frame,
            flat: is_flat(&image),
            place: moment.place.clone(),
        })
    }
}

fn usable(picture: &Picture) -> Result<(), String> {
    let scene: &Scene3 = &picture.scene;
    scene.check(&picture.display)?;
    let PerspectiveCamera {
        location,
        rotation,
        fov,
    } = scene.camera;
    PerspectiveCamera::new(location, rotation, fov).map_err(|error| format!("camera {error}"))?;
    for instance in &scene.instances {
        let turned = [
            instance.rotation.pitch,
            instance.rotation.yaw,
            instance.rotation.roll,
            instance.scale,
        ];
        let colour = instance.color.unwrap_or_default().map(f64::from);
        let numbers = instance.location.iter().chain(&turned).chain(&colour);
        if numbers.into_iter().any(|value| !value.is_finite()) {
            return Err(format!(
                "the place or colour of {:?} is not a number",
                instance.mesh.name
            ));
        }
    }
    Ok(())
}

fn is_flat(image: &Image) -> bool {
    let first = [0, 1, 2].map(|channel| image.pixels[channel]);
    image.pixels.chunks_exact(4).all(|pixel| {
        pixel
            .iter()
            .zip(first)
            .all(|(value, first)| value.abs_diff(first) <= SAME_COLOUR)
    })
}

fn longest_flat(mut seen: Vec<Seen>) -> (u64, String) {
    seen.sort_by_key(|seen| seen.frame);
    let mut longest = (0, String::new());
    let mut since = None;
    for picture in seen {
        if !picture.flat {
            since = None;
            continue;
        }
        let began = *since.get_or_insert(picture.frame);
        let lasted = picture.frame - began + 1;
        if lasted > longest.0 {
            longest = (lasted, picture.place);
        }
    }
    longest
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use tickora_render::{Mesh, MeshInstance, PixelRect, Primitive};

    use super::*;
    use crate::options::Options;
    use crate::toy::Toy;

    const TINY: Showing = Showing {
        size: (32, 18),
        every: 50,
        around: 5,
        flat_for: 1_000,
    };

    fn shown(showing: Showing, ticks: u64, paints: fn(u64, &mut Scene3)) -> Result<Shown, String> {
        let mut running = Running::<Toy>::start(1, &Options::default()).unwrap();
        running.focus(true);
        running.game_mut().paints = paints;
        Screen::open(showing)
            .unwrap()
            .play(&mut running, ticks, |running, _| {
                running.game().stage.ticks() / 120
            })
    }

    fn wall(color: [f32; 4]) -> MeshInstance {
        let mesh = Mesh {
            name: "wall".to_string(),
            primitives: vec![Primitive {
                material: "wall".to_string(),
                base_color: [1.0; 4],
                positions: vec![[0.0, -90.0, -90.0], [0.0, 90.0, -90.0], [0.0, 0.0, 90.0]],
                normals: vec![[-1.0, 0.0, 0.0]; 3],
                uvs: vec![[0.0; 2]; 3],
                colors: Vec::new(),
                indices: vec![0, 1, 2, 0, 2, 1],
                normal_map: None,
            }],
        };
        let mut wall = MeshInstance::new(Arc::new(mesh), [200.0, 0.0, 0.0]);
        wall.color = Some(color);
        wall
    }

    #[test]
    fn every_tick_is_asked_and_the_ticks_around_a_change_are_drawn() {
        let shown = shown(TINY, 240, |_, _| {}).unwrap();
        assert_eq!((shown.asked, shown.parts.len()), (240, 2));
        assert_eq!(shown.parts, ["0", "1"]);
        let around_the_start = 6;
        let around_the_change = 5 + 6;
        let one_in_fifty = 4;
        let the_last = 1;
        let expected = around_the_start + around_the_change + one_in_fifty + the_last;
        assert_eq!(shown.drawn, expected);
    }

    #[test]
    fn one_refused_tick_between_two_drawn_ones_is_found_and_named() {
        let refused = shown(TINY, 200, |tick, scene| {
            if tick == 77 {
                scene.exposure = 0.0;
            }
        });
        assert_eq!(
            refused.unwrap_err(),
            "0, tick 77: exposure must be finite and above 0, got 0"
        );
    }

    #[test]
    fn a_colour_that_lasts_too_long_is_found_and_a_wall_ends_it() {
        let strict = Showing {
            every: 10,
            flat_for: 60,
            ..TINY
        };
        let dark = shown(strict, 100, |_, _| {}).unwrap_err();
        assert!(
            dark.contains("a single flat colour for 100 ticks"),
            "{dark}"
        );
        let lit = shown(strict, 100, |tick, scene| {
            scene.ambient = [1.0; 3];
            if tick % 50 >= 40 {
                scene.instances.push(wall([1.0; 4]));
            }
        });
        assert!(
            lit.as_ref().is_ok_and(|lit| lit.longest_flat < 60),
            "{lit:?}"
        );
    }

    #[test]
    fn a_number_that_is_none_is_found_in_the_scene_and_in_its_light() {
        let named = shown(TINY, 5, |_, scene| {
            scene.instances.push(wall([f32::NAN, 1.0, 1.0, 1.0]));
        });
        assert!(named.unwrap_err().contains("\"wall\" is not a number"));
        let lit = shown(TINY, 5, |_, scene| {
            scene.ambient = [f32::NAN; 3];
            scene.instances.push(wall([1.0; 4]));
        });
        let lit = lit.unwrap_err();
        assert!(
            lit.contains("pixels is not a number or too strong"),
            "{lit}"
        );
    }

    #[test]
    fn text_on_one_colour_is_a_picture() {
        let mut running = Running::<Toy>::start(1, &Options::default()).unwrap();
        let mut picture = running.draw(32, 18);
        let mut screen = Screen::open(TINY).unwrap();
        let mut flat = |picture: &Picture| {
            let moment = Moment {
                frame: 0,
                place: String::new(),
                picture: picture.clone(),
            };
            screen.draw(&moment).unwrap().flat
        };
        assert!(flat(&picture));
        picture.overlay.push(PixelRect {
            x0: 4,
            y0: 4,
            x1: 8,
            y1: 8,
            color: [255; 4],
        });
        assert!(!flat(&picture));
    }
}
