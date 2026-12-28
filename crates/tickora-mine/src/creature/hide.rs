use std::sync::{Arc, OnceLock};

use tickora_render::{Image, Layer, Material, MeshInstance, Scene3};

use super::{
    Detailed, Joint, TICKS_A_SECOND, apart, flag, material, mix, smooth, towards, turn,
    without_a_body,
};
use crate::component::Hide;
use crate::hide::{DROP_TICKS, Stage};
use crate::shared;
use crate::sim::Mine;

pub const MESH_NAME: &str = "hide_body";
pub const SCALE: f64 = 0.32;
const FAR_MESH_FROM_CM: f64 = 400.0;
const CRAWL_CYCLE_CM: f64 = 46.0;
const SHRINKS_TICKS: f64 = 20.0;
const CHANGES_A_TICK: f64 = 1.0 / 6.0;
const TURNS_DEGREES: f64 = 14.0;
const TURNS_ON_THE_PLAYER_DEGREES: f64 = 40.0;
const JUMP_CM: f64 = 60.0;
const CLIPS: [&str; 6] = ["hang", "shrink", "crawl", "drop", "burst", "fly"];
const HANG: usize = 0;
const SHRINK: usize = 1;
const CRAWL: usize = 2;
const DROP: usize = 3;
const BURST: usize = 4;
const FLY: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub at: [f64; 3],
    pub heading: f64,
    pub weights: [f64; CLIPS.len()],
    pub crawled: f64,
    pub dropped: f64,
    pub time: f64,
    at_the_player: bool,
}

impl Body {
    pub fn of(mine: &Mine, tick: u64, eye: [f64; 3]) -> Option<Body> {
        let hide: &Hide = mine.hide();
        let shrunk = smooth(f64::from(hide.lit) / SHRINKS_TICKS);
        let mut weights = [0.0; CLIPS.len()];
        match hide.stage {
            Stage::Away => return None,
            Stage::Hanging => (weights[HANG], weights[SHRINK]) = (1.0 - shrunk, shrunk),
            Stage::Dropping => weights[DROP] = 1.0,
            Stage::Bursting => weights[BURST] = 1.0,
            Stage::Flying => weights[FLY] = 1.0,
            Stage::Crawling => weights[CRAWL] = 1.0,
        }
        let at = mine.hide_location();
        let at = [at.x.to_f64(), at.y.to_f64(), at.z.to_f64()];
        let at_the_player = hide.stage.comes_at_the_player();
        let next = mine.grid().centre(hide.next);
        let toward = if at_the_player {
            [eye[0] - at[0], eye[1] - at[1]]
        } else {
            [next.x.to_f64() - at[0], next.y.to_f64() - at[1]]
        };
        Some(Body {
            at,
            heading: toward[1].atan2(toward[0]).to_degrees(),
            weights,
            crawled: 0.0,
            dropped: f64::from(hide.timer) / f64::from(DROP_TICKS) * flag(weights[DROP] > 0.0),
            time: tick as f64,
            at_the_player,
        })
    }

    pub fn posed_as(mut self, clip: &str, along: f64) -> Body {
        let clip = CLIPS
            .iter()
            .position(|name| *name == clip)
            .unwrap_or_else(|| panic!("the hide has no clip {clip}"));
        self.weights = [0.0; CLIPS.len()];
        self.weights[clip] = 1.0;
        self.time =
            along * f64::from(parts().skin.near.seconds(parts().clips[clip])) * TICKS_A_SECOND;
        self.crawled = along * CRAWL_CYCLE_CM;
        self.dropped = along;
        self
    }

    pub fn layers(&self) -> [Layer; CLIPS.len()] {
        let parts = parts();
        std::array::from_fn(|clip| {
            let length = f64::from(parts.skin.near.seconds(parts.clips[clip]));
            let along = match clip {
                CRAWL => (self.crawled / CRAWL_CYCLE_CM).rem_euclid(1.0),
                DROP => self.dropped.clamp(0.0, 1.0),
                _ => (self.time / TICKS_A_SECOND / length).rem_euclid(1.0),
            };
            Layer {
                clip: parts.clips[clip],
                seconds: (along * length) as f32,
                weight: self.weights[clip] as f32,
            }
        })
    }

    fn after(self, truth: Body) -> Body {
        let delta: [f64; 3] = std::array::from_fn(|i| truth.at[i] - self.at[i]);
        let moved = delta[0].hypot(delta[1]);
        if moved > JUMP_CM {
            return truth;
        }
        let limit = if truth.at_the_player {
            TURNS_ON_THE_PLAYER_DEGREES
        } else {
            TURNS_DEGREES
        };
        Body {
            heading: self.heading + turn(self.heading, truth.heading).clamp(-limit, limit),
            weights: std::array::from_fn(|clip| {
                towards(self.weights[clip], truth.weights[clip], CHANGES_A_TICK)
            }),
            crawled: self.crawled + moved,
            dropped: truth.dropped.max(self.dropped * flag(truth.at_the_player)),
            ..truth
        }
    }

    fn between(self, next: Body, along: f64) -> Body {
        let value = |a: f64, b: f64| mix(a, b, along);
        Body {
            at: std::array::from_fn(|i| value(self.at[i], next.at[i])),
            heading: self.heading + turn(self.heading, next.heading) * along,
            weights: std::array::from_fn(|i| value(self.weights[i], next.weights[i])),
            crawled: value(self.crawled, next.crawled),
            dropped: value(self.dropped, next.dropped),
            time: value(self.time, next.time),
            at_the_player: next.at_the_player,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Gait {
    previous: Option<Body>,
    current: Option<Body>,
}

impl Gait {
    pub fn new(mine: &Mine, tick: u64, eye: [f64; 3]) -> Gait {
        let body = Body::of(mine, tick, eye);
        Gait {
            previous: body,
            current: body,
        }
    }

    pub fn step(&mut self, mine: &Mine, tick: u64, eye: [f64; 3]) {
        self.previous = self.current;
        self.current = Body::of(mine, tick, eye).map(|truth| match self.current {
            Some(body) => body.after(truth),
            None => truth,
        });
    }

    pub fn sample(&self, alpha: f64) -> Option<Body> {
        match (self.previous, self.current) {
            (Some(from), Some(to)) => Some(from.between(to, alpha)),
            (_, current) => current,
        }
    }
}

pub fn appear(scene: &mut Scene3, body: &Body) {
    let parts = parts();
    parts.dress(scene);
    let root = Joint::ground([body.at[0], body.at[1]], body.heading);
    let skin = parts.skin.seen_from(apart(scene, [body.at[0], body.at[1]]));
    let mut instance = MeshInstance::new(Arc::new(skin.posed(&body.layers())), body.at);
    instance.rotation = root.rotation();
    instance.scale = SCALE;
    scene.instances.push(instance);
}

pub(crate) fn stand_in(scene: &mut Scene3) {
    scene.instances.push(without_a_body(MESH_NAME));
}

pub fn repose(scene: &mut Scene3, body: Option<&Body>) {
    if let (true, Some(body)) = (vanish(scene), body) {
        appear(scene, body);
    }
}

pub fn vanish(scene: &mut Scene3) -> bool {
    let before = scene.instances.len();
    scene
        .instances
        .retain(|instance| instance.mesh.name != MESH_NAME);
    scene.instances.len() < before
}

pub(crate) fn stock(scene: &mut Scene3) {
    let parts = parts();
    parts.dress(scene);
    parts.skin.stock(scene);
}

struct Parts {
    skin: Detailed,
    image: Arc<Image>,
    clips: [usize; CLIPS.len()],
}

impl Parts {
    fn dress(&self, scene: &mut Scene3) {
        for (name, shine) in materials() {
            scene.textures.insert(name.clone(), self.image.clone());
            scene.materials.insert(name, shine);
        }
    }
}

fn materials() -> [(String, Material); 3] {
    [
        material("hide_skin", 0.34, 0.62),
        material("hide_belly", 0.20, 0.60),
        material("hide_wet", 1.6, 0.65),
    ]
}

fn parts() -> &'static Parts {
    static PARTS: OnceLock<Parts> = OnceLock::new();
    PARTS.get_or_init(|| {
        let relief = shared::png(
            "hide normal",
            include_bytes!("../../../../assets/gen/creatures/hide_normal.png"),
        );
        let skin = Detailed::read(
            MESH_NAME,
            include_bytes!("../../../../assets/gen/creatures/hide.glb"),
            include_bytes!("../../../../assets/gen/creatures/hide_far.glb"),
            &relief,
            FAR_MESH_FROM_CM,
        );
        Parts {
            image: shared::png(
                "hide skin",
                include_bytes!("../../../../assets/gen/creatures/hide_skin.png"),
            ),
            clips: CLIPS.map(|name| skin.clip(name)),
            skin,
        }
    })
}

pub fn triangle_count() -> usize {
    parts().skin.near.mesh.triangle_count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Start, Tile};

    const PLACE: Tile = Tile { row: 11, column: 7 };

    fn body() -> Body {
        let mine = Mine::starting(1, Start::Underground).with_the_hide_at(PLACE);
        Body::of(&mine, 0, [0.0, 0.0, 170.0]).unwrap()
    }

    fn bounds(body: &Body) -> [[f64; 3]; 2] {
        let mesh = parts().skin.near.posed(&body.layers());
        let (low, high) = mesh.bounds().unwrap();
        [low, high].map(|corner| corner.map(|part| f64::from(part) * SCALE))
    }

    #[test]
    fn it_is_small_like_a_bat_and_light_to_draw() {
        let open = bounds(&body().posed_as("fly", 0.0));
        let span = open[1][1] - open[0][1];
        assert!((45.0..85.0).contains(&span), "{span} cm");
        parts().skin.is_light_enough();
    }

    #[test]
    fn it_holds_the_roof_while_it_hangs_and_crawls_and_leaves_room_for_a_head() {
        for clip in ["hang", "shrink", "crawl"] {
            for part in 0..12 {
                let [low, high] = bounds(&body().posed_as(clip, f64::from(part) / 12.0));
                assert!(
                    high[2] > -7.0 && high[2] < 9.0,
                    "{clip} {part} top {}",
                    high[2]
                );
                assert!(low[2] > -80.0, "{clip} {part} foot {}", low[2]);
            }
        }
    }

    #[test]
    fn every_material_of_its_body_is_dressed() {
        let known = materials().map(|(name, _)| name);
        for primitive in &parts().skin.near.mesh.primitives {
            assert!(
                known.contains(&primitive.material),
                "{}",
                primitive.material
            );
        }
    }

    #[test]
    fn it_is_drawn_only_while_it_is_there() {
        let away = Mine::starting(1, Start::Underground);
        assert_eq!(Body::of(&away, 0, [0.0; 3]), None);
        let mut scene = Scene3::new(crate::look::eye(&away).camera());
        appear(&mut scene, &body());
        repose(&mut scene, Some(&body()));
        assert_eq!(scene.instances.len(), 1);
        repose(&mut scene, None);
        assert!(scene.instances.is_empty());
    }
}
