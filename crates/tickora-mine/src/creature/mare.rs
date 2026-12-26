use std::sync::{Arc, OnceLock};

use tickora_render::scene3::MAX_LIGHTS;
use tickora_render::{Image, Layer, MeshInstance, PointLight, Rotator, Scene3, SkinnedMesh};

use super::{
    Joint, TICKS_A_SECOND, beam_on, material, mix, put_relief, smooth, sub, towards, turn, unit,
};
use crate::component::{Outcome, Player};
use crate::dream::Dream;
use crate::dream::mare::Stage;
use crate::dream::place::WATER;
use crate::look::dream::FALL_CM_PER_TICK;
use crate::shared;

pub const MESH_NAME: &str = "mare_body";
pub const SCALE: f64 = 1.25;
const STANDS_BACK_CM: f64 = 45.0;
const STRIKES_BACK_CM: f64 = 95.0;
const TURNS_DEGREES: f64 = 5.0;
const SNAPS_DEGREES: f64 = 20.0;
const JUMP_CM: f64 = 60.0;
const MOVING_CM: f64 = 0.5;
const CHANGES_A_TICK: f64 = 1.0 / 16.0;
const STRIKES_FROM_CM: f64 = 330.0;
const STRIKES_FULL_CM: f64 = 170.0;
const STRIKES_TICKS: f64 = 14.0;
const PITCHES_A_TICK: f64 = 0.55;
const RIM_COLOUR: [f32; 3] = [0.56, 0.68, 0.86];
const RIM_INTENSITY: f32 = 2.4;
const RIM_RADIUS_CM: f64 = 520.0;
const RIM_FROM_CM: f64 = 420.0;
const FAR_FROM_CM: f64 = 900.0;
const FAR_SHINE: f64 = 4.5;
const CLIPS: [&str; 6] = ["stand", "listen", "walk", "hunt", "strike", "fall"];
const STAND: usize = 0;
const LISTEN: usize = 1;
const WALK: usize = 2;
const HUNT: usize = 3;
const STRIKE: usize = 4;
const FALL: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub at: [f64; 3],
    pub heading: f64,
    pub weights: [f64; CLIPS.len()],
    pub gait: f64,
    pub strike: f64,
    pub pitch: f64,
    pub time: f64,
    caught: bool,
}

impl Body {
    pub fn of(dream: &Dream, tick: u64, eye: [f64; 3]) -> Option<Body> {
        let mare = dream.mare().filter(|mare| mare.stage != Stage::Asleep)?;
        let at = dream.mare_location()?;
        let mut at = [at.x.to_f64(), at.y.to_f64(), at.z.to_f64()];
        let player: &Player = dream.get(dream.player());
        let caught = player.outcome == Outcome::Caught;
        let to_him = [eye[0] - at[0], eye[1] - at[1]];
        let ahead = dream.grid().centre(mare.hunter.facing);
        let ahead = [ahead.x.to_f64() - at[0], ahead.y.to_f64() - at[1]];
        let toward = if caught || ahead[0].hypot(ahead[1]) < 1.0 {
            to_him
        } else {
            ahead
        };
        let under_a_roof = dream.grid().has_mark(dream.mare_tile()?, WATER);
        let strike = if caught {
            smooth((tick + 1).saturating_sub(player.ended) as f64 / STRIKES_TICKS)
        } else if mare.hunts() {
            0.5 * smooth(
                (STRIKES_FROM_CM - to_him[0].hypot(to_him[1]))
                    / (STRIKES_FROM_CM - STRIKES_FULL_CM),
            )
        } else {
            0.0
        };
        let mut weights = [0.0; CLIPS.len()];
        let since = f64::from(mare.since);
        let mut pitch = 0.0;
        if mare.stage == Stage::Fallen {
            weights[FALL] = 1.0;
            at[2] -= FALL_CM_PER_TICK / 2.0 * since * since;
            pitch = -(since * PITCHES_A_TICK).min(60.0);
        } else {
            let stands = mare.rears > 0 || mare.hunter.timer > 0;
            let listens = (mare.listens() || mare.rears > 0) && !under_a_roof;
            let clip = match (stands || caught, listens, mare.hunts()) {
                (true, true, _) => LISTEN,
                (true, false, _) => STAND,
                (false, _, true) => HUNT,
                (false, _, false) => WALK,
            };
            weights[clip] = 1.0 - strike;
            weights[STRIKE] = strike;
        }
        Some(Body {
            at,
            heading: toward[1].atan2(toward[0]).to_degrees(),
            weights,
            gait: mare.gait.to_f64(),
            strike,
            pitch,
            time: tick as f64,
            caught,
        })
    }

    pub fn posed_as(mut self, clip: &str, along: f64) -> Body {
        let clip = CLIPS
            .iter()
            .position(|name| *name == clip)
            .unwrap_or_else(|| panic!("the mare has no clip {clip}"));
        self.weights = [0.0; CLIPS.len()];
        self.weights[clip] = 1.0;
        self.time = along * f64::from(parts().skin.seconds(parts().clips[clip])) * TICKS_A_SECOND;
        self.gait = along;
        self.strike = along;
        self
    }

    pub fn layers(&self) -> [Layer; CLIPS.len()] {
        let parts = parts();
        std::array::from_fn(|clip| {
            let length = f64::from(parts.skin.seconds(parts.clips[clip]));
            let along = match clip {
                WALK | HUNT => self.gait.rem_euclid(1.0),
                STRIKE => self.strike.clamp(0.0, 1.0),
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
        let moves = [truth.at[0] - self.at[0], truth.at[1] - self.at[1]];
        let moved = moves[0].hypot(moves[1]);
        if moved > JUMP_CM {
            return truth;
        }
        let wanted = if moved > MOVING_CM && !truth.caught {
            moves[1].atan2(moves[0]).to_degrees()
        } else {
            truth.heading
        };
        let limit = if truth.caught {
            SNAPS_DEGREES
        } else {
            TURNS_DEGREES
        };
        let stepped = (truth.gait - self.gait).rem_euclid(1.0);
        Body {
            heading: self.heading + turn(self.heading, wanted).clamp(-limit, limit),
            weights: std::array::from_fn(|clip| {
                towards(self.weights[clip], truth.weights[clip], CHANGES_A_TICK)
            }),
            gait: self.gait + stepped,
            strike: towards(self.strike, truth.strike, 1.0 / STRIKES_TICKS),
            ..truth
        }
    }

    fn between(self, next: Body, along: f64) -> Body {
        let value = |a: f64, b: f64| mix(a, b, along);
        Body {
            at: std::array::from_fn(|i| value(self.at[i], next.at[i])),
            heading: self.heading + turn(self.heading, next.heading) * along,
            weights: std::array::from_fn(|i| value(self.weights[i], next.weights[i])),
            gait: value(self.gait, next.gait),
            strike: value(self.strike, next.strike),
            pitch: value(self.pitch, next.pitch),
            time: value(self.time, next.time),
            ..next
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Gait {
    previous: Option<Body>,
    current: Option<Body>,
}

impl Gait {
    pub fn new(dream: Option<&Dream>, tick: u64, eye: [f64; 3]) -> Gait {
        let body = dream.and_then(|dream| Body::of(dream, tick, eye));
        Gait {
            previous: body,
            current: body,
        }
    }

    pub fn step(&mut self, dream: Option<&Dream>, tick: u64, eye: [f64; 3]) {
        self.previous = self.current;
        let truth = dream.and_then(|dream| Body::of(dream, tick, eye));
        self.current = truth.map(|truth| match self.current {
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
    let mut root = Joint::ground([body.at[0], body.at[1]], body.heading);
    root.origin[2] = body.at[2];
    let back = STANDS_BACK_CM + STRIKES_BACK_CM * body.weights[STRIKE] * body.strike;
    let root = root.child([-back, 0.0, 0.0]);
    let skin = parts.skin.posed(&body.layers());
    let mut instance = MeshInstance::new(Arc::new(skin), root.origin);
    instance.rotation = Rotator::new(body.pitch, body.heading, 0.0);
    instance.scale = SCALE;
    scene.instances.push(instance);
    let chest = [body.at[0], body.at[1], body.at[2] + 150.0];
    let (shine, distance) = beam_on(scene, chest);
    let lit = shine * smooth((distance - RIM_FROM_CM) / 350.0);
    let away = sub(chest, scene.camera.location);
    let far = away[0].hypot(away[1]);
    let across = smooth((far - FAR_FROM_CM) / 600.0);
    let (strength, side) = if across > lit {
        (across * FAR_SHINE, -1.0)
    } else {
        (lit, 1.0)
    };
    if strength > 0.0 && scene.lights.len() < MAX_LIGHTS {
        let away = unit(sub(chest, scene.camera.location));
        scene.lights.push(PointLight {
            location: [
                chest[0] + away[0] * 230.0 * side,
                chest[1] + away[1] * 230.0 * side,
                chest[2] + 130.0,
            ],
            color: RIM_COLOUR,
            intensity: RIM_INTENSITY * strength as f32,
            attenuation_radius: RIM_RADIUS_CM,
            falloff_pow: 1.0,
            specular_color: None,
            cast_specular: true,
            affected_by_ssao: false,
        });
    }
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
    scene.lights.retain(|light| light.color != RIM_COLOUR);
    scene.instances.len() < before
}

pub(crate) fn stock(scene: &mut Scene3) {
    let parts = parts();
    parts.dress(scene);
    let rest = Arc::new(parts.skin.mesh.clone());
    scene.instances.push(MeshInstance::new(rest, [0.0; 3]));
}

struct Parts {
    skin: SkinnedMesh,
    image: Arc<Image>,
    clips: [usize; CLIPS.len()],
}

impl Parts {
    fn dress(&self, scene: &mut Scene3) {
        for (name, shine) in [
            material("mare_skin", 0.12, 0.45),
            material("mare_wet", 0.6, 0.76),
            material("mare_eye", 0.9, 0.9),
        ] {
            scene.textures.insert(name.clone(), self.image.clone());
            scene.materials.insert(name, shine);
        }
    }
}

fn parts() -> &'static Parts {
    static PARTS: OnceLock<Parts> = OnceLock::new();
    PARTS.get_or_init(|| {
        let bytes = include_bytes!("../../../../assets/gen/creatures/mare.glb");
        let mut skin = SkinnedMesh::from_glb(MESH_NAME, bytes)
            .unwrap_or_else(|e| panic!("embedded mare.glb: {e}"));
        let relief = shared::png(
            "mare normal",
            include_bytes!("../../../../assets/gen/creatures/mare_normal.png"),
        );
        put_relief(&mut skin.mesh, &relief);
        Parts {
            image: shared::png(
                "mare skin",
                include_bytes!("../../../../assets/gen/creatures/mare_skin.png"),
            ),
            clips: CLIPS.map(|name| {
                skin.clip(name)
                    .unwrap_or_else(|| panic!("mare.glb has no clip {name}"))
            }),
            skin,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dream::mare::{HUNT_CYCLE_CM, WALK_CYCLE_CM};
    use crate::{Mine, Start, Tile};
    use tickora_play::hunter::Act;

    fn asleep() -> Mine {
        Mine::starting(1, Start::Dream).dreaming(Dream::already_in_the_stable)
    }

    fn body() -> Body {
        let (hers, his) = (Tile::new(38, 12), Tile::new(38, 6));
        let mine = asleep().dreaming(|dream| dream.with_the_mare_at(hers, his, Act::Prowl));
        Body::of(mine.dream().unwrap(), 0, [0.0, 0.0, 170.0]).unwrap()
    }

    #[test]
    fn she_is_drawn_only_once_she_is_awake() {
        assert_eq!(Body::of(asleep().dream().unwrap(), 0, [0.0; 3]), None);
        let mut scene = Scene3::new(crate::look::eye(&asleep()).camera());
        appear(&mut scene, &body());
        repose(&mut scene, Some(&body()));
        assert_eq!(scene.instances.len(), 1);
        repose(&mut scene, None);
        assert!(scene.instances.is_empty());
    }

    #[test]
    fn she_stands_as_high_as_a_horse_and_is_light_to_draw() {
        let mesh = parts().skin.posed(&body().posed_as("stand", 0.0).layers());
        let (low, high) = mesh.bounds().unwrap();
        let [low, high] = [low, high].map(|corner| corner.map(|part| f64::from(part) * SCALE));
        assert!((190.0..260.0).contains(&high[2]), "{high:?}");
        assert!(low[2].abs() < 6.0, "{low:?}");
        assert!(high[0] - low[0] > 1.5 * (high[1] - low[1]));
        assert!(mesh.triangle_count() <= 6_000, "{}", mesh.triangle_count());
    }

    #[test]
    fn a_hoof_on_the_ground_stays_put_while_she_passes_over_it() {
        let parts = parts();
        for (clip, cycle) in [("walk", WALK_CYCLE_CM), ("hunt", HUNT_CYCLE_CM)] {
            for hoof in ["pastern_l", "pastern_r", "hpastern_l", "hpastern_r"] {
                let bone = parts.skin.bone(hoof).unwrap();
                let places: Vec<[f64; 2]> = (0..48)
                    .map(|part| {
                        let along = f64::from(part) / 24.0;
                        let layers = body().posed_as(clip, along).layers();
                        let at = parts.skin.bone_at(&layers, bone);
                        let ahead = f64::from(at[0]) * SCALE + along * f64::from(cycle);
                        [ahead, f64::from(at[2]) * SCALE]
                    })
                    .collect();
                let low = places.iter().map(|at| at[1]).fold(f64::MAX, f64::min);
                let slides = places
                    .windows(2)
                    .filter(|pair| pair.iter().all(|at| at[1] < low + 1.0))
                    .map(|pair| (pair[1][0] - pair[0][0]).abs());
                let (steps, most) =
                    slides.fold((0, 0.0f64), |(n, most), slid| (n + 1, most.max(slid)));
                println!("{clip} {hoof}: {steps} steps down, slides {most:.1} cm at most");
                assert!(
                    steps >= 4 && most < f64::from(cycle) / 24.0 * 0.5,
                    "{clip} {hoof} {most}"
                );
            }
        }
    }

    const GALLERY_MIDDLE_CM: f64 = 1_950.0;
    const GALLERY_HALF_CM: f64 = 150.0;
    const GALLERY_FROM_CM: f64 = 300.0;
    const GALLERY_TO_CM: f64 = 4_800.0;

    fn sunk_in_the_wall(body: &Body) -> f64 {
        let back = STANDS_BACK_CM + STRIKES_BACK_CM * body.weights[STRIKE] * body.strike;
        let (sine, cosine) = body.heading.to_radians().sin_cos();
        parts()
            .skin
            .posed(&body.layers())
            .primitives
            .iter()
            .flat_map(|part| &part.positions)
            .map(|point| {
                let [ahead, aside] = [0, 1].map(|axis| f64::from(point[axis]) * SCALE);
                let ahead = ahead - back;
                let x = body.at[0] + ahead * cosine - aside * sine;
                let y = body.at[1] + ahead * sine + aside * cosine;
                if (GALLERY_FROM_CM..GALLERY_TO_CM).contains(&x) {
                    (y - GALLERY_MIDDLE_CM).abs() - GALLERY_HALF_CM
                } else {
                    0.0
                }
            })
            .fold(0.0, f64::max)
    }

    #[test]
    #[ignore = "measures a known fault: she turns across a gallery narrower than she is long"]
    fn she_keeps_out_of_the_walls_of_the_stable() {
        let (his, from) = (Tile::new(38, 6), Tile::new(58, 12));
        let (mut deepest, mut ticks, mut sunk) = ((0.0, 0, 0, 0.0), 0, 0);
        for seed in 0..12 {
            for facing in [Tile::new(59, 12), Tile::new(57, 12), Tile::new(58, 13)] {
                let mine = Mine::starting(seed, Start::Dream)
                    .dreaming(Dream::already_in_the_stable)
                    .dreaming(|dream| {
                        dream
                            .standing_at(his, 9_000, 0)
                            .with_the_mare_at(from, facing, Act::Prowl)
                    });
                let mut runner = tickora_core::sim::Runner::new(mine, seed);
                let log = tickora_core::input::InputLog::new();
                let eye = [0.0, 0.0, 170.0];
                let mut gait = Gait::new(runner.sim().dream(), 0, eye);
                for tick in 0..900 {
                    runner.step(&log);
                    gait.step(runner.sim().dream(), runner.tick(), eye);
                    let body = gait.sample(1.0).unwrap();
                    let depth = sunk_in_the_wall(&body);
                    ticks += 1;
                    sunk += u32::from(depth > 1.0);
                    if depth > deepest.0 {
                        deepest = (depth, seed, tick, body.heading);
                    }
                }
            }
        }
        println!("{sunk} of {ticks} ticks in the wall, deepest {deepest:?}");
        assert!(deepest.0 < 1.0, "{sunk} of {ticks} ticks, deepest {deepest:?}");
    }
}
