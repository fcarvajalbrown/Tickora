use std::sync::{Arc, OnceLock};

use tickora_play::Grid;
use tickora_render::scene3::MAX_LIGHTS;
use tickora_render::{Image, Layer, Mesh, MeshInstance, PointLight, Rotator, Scene3};

use super::room::{self, NECK_JOINTS};
use super::{
    Detailed, Joint, TICKS_A_SECOND, apart, beam_on, material, mix, smooth, sub, towards, turn,
    unit, without_a_body,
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
const BENDS_A_TICK: f64 = 2.5;
const STEPS_ASIDE_CM: f64 = 20.0;
const COMES_BACK_CM: f64 = 8.0;
const FAR_MESH_FROM_CM: f64 = 1_000.0;
const NECK_BONES: [&str; NECK_JOINTS] = ["neck1", "neck2", "neck3", "neck4", "head"];
const NECK_LINE_CM: [[f32; 3]; NECK_JOINTS + 1] = [
    [50.0, 0.0, 118.0],
    [72.0, 0.0, 133.0],
    [92.0, 0.0, 150.0],
    [109.0, 0.0, 163.0],
    [124.0, 0.0, 172.0],
    [160.0, 0.0, 136.0],
];
const MOVING_CM: f64 = 0.5;
const CHANGES_A_TICK: f64 = 1.0 / 16.0;
const STRIKES_FROM_CM: f64 = 330.0;
const STRIKES_FULL_CM: f64 = 170.0;
const STRIKES_TICKS: f64 = 14.0;
const PITCHES_A_TICK: f64 = 0.55;
const SHADE: [f32; 4] = [0.16, 0.16, 0.18, 1.0];
const RIM_COLOUR: [f32; 3] = [0.56, 0.68, 0.86];
const RIM_INTENSITY: f32 = 2.4;
const RIM_RADIUS_CM: f64 = 520.0;
const RIM_FROM_CM: f64 = 420.0;
const FAR_FROM_CM: f64 = 900.0;
const FAR_SHINE: f64 = 4.5;
const GLEAMS: f64 = 3.0;
const GLEAMS_BEHIND: f64 = 0.3;
const CLIPS: [&str; 6] = ["stand", "listen", "walk", "hunt", "strike", "fall"];
const STAND: usize = 0;
const LISTEN: usize = 1;
const WALK: usize = 2;
const HUNT: usize = 3;
const STRIKE: usize = 4;
const FALL: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Backdrop {
    Lamp,
    Gleam(f64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub at: [f64; 3],
    pub heading: f64,
    pub weights: [f64; CLIPS.len()],
    pub gait: f64,
    pub strike: f64,
    pub pitch: f64,
    pub time: f64,
    pub bend: f64,
    pub aside: [f64; 2],
    way: Option<f64>,
    caught: bool,
    backdrop: Option<Backdrop>,
}

impl Body {
    fn stood(&self) -> [f64; 2] {
        [self.at[0] + self.aside[0], self.at[1] + self.aside[1]]
    }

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
        let tile = dream.mare_tile()?;
        let wanted = toward[1].atan2(toward[0]).to_degrees();
        let free = caught || mare.stage == Stage::Fallen;
        let way = room::way_along(tile).filter(|_| !free);
        let heading = room::heading_along(way, wanted, wanted, true);
        let bend = room::bend_to(way, heading, wanted);
        let body = Body {
            at,
            heading,
            bend,
            aside: [0.0; 2],
            way,
            backdrop: None,
            weights,
            gait: mare.gait.to_f64(),
            strike,
            pitch,
            time: tick as f64,
            caught,
        };
        let aside = if free {
            [0.0; 2]
        } else {
            let neck = body.neck_line();
            room::aside(dream.grid(), tile, [at[0], at[1]], heading, &neck)
        };
        Some(Body { aside, ..body })
    }

    pub fn walking_by(at: [f64; 3], heading: f64, gait: f64, tick: u64) -> Body {
        let mut weights = [0.0; CLIPS.len()];
        weights[WALK] = 1.0;
        Body {
            at,
            heading,
            weights,
            gait,
            strike: 0.0,
            pitch: 0.0,
            time: tick as f64,
            bend: 0.0,
            aside: [0.0; 2],
            way: None,
            caught: false,
            backdrop: None,
        }
    }

    pub fn against(self, backdrop: Backdrop) -> Body {
        Body {
            backdrop: Some(backdrop),
            ..self
        }
    }

    pub fn stepping_to(self, next: Body, along: f64) -> Body {
        let stepped = (next.gait - self.gait).rem_euclid(1.0);
        let next = Body {
            gait: self.gait + stepped,
            ..next
        };
        self.between(next, along)
    }

    pub fn posed_as(mut self, clip: &str, along: f64) -> Body {
        let clip = CLIPS
            .iter()
            .position(|name| *name == clip)
            .unwrap_or_else(|| panic!("the mare has no clip {clip}"));
        self.weights = [0.0; CLIPS.len()];
        self.weights[clip] = 1.0;
        self.time =
            along * f64::from(parts().skin.near.seconds(parts().clips[clip])) * TICKS_A_SECOND;
        self.gait = along;
        self.strike = along;
        self
    }

    pub fn layers(&self) -> [Layer; CLIPS.len()] {
        let parts = parts();
        std::array::from_fn(|clip| {
            let length = f64::from(parts.skin.near.seconds(parts.clips[clip]));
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

    fn neck_line(&self) -> Vec<[f64; 2]> {
        let parts = parts();
        let last = NECK_JOINTS - 1;
        let asked: Vec<(usize, [f32; 3])> = NECK_LINE_CM
            .iter()
            .enumerate()
            .map(|(at, point)| (parts.neck[at.min(last)], *point))
            .collect();
        let line = parts.skin.near.carried(&self.layers(), &asked);
        let flat = |at: &[f32; 3]| [at[0], at[1]].map(f64::from);
        let line: Vec<[f64; 2]> = line.iter().map(flat).collect();
        let (sine, cosine) = (self.bend / NECK_JOINTS as f64).to_radians().sin_cos();
        let mut bent = line.clone();
        for joint in (0..NECK_JOINTS).rev() {
            let from = line[joint];
            for at in &mut bent[joint + 1..] {
                let [x, y] = [at[0] - from[0], at[1] - from[1]];
                *at = [
                    from[0] + x * cosine - y * sine,
                    from[1] + x * sine + y * cosine,
                ];
            }
        }
        bent.iter()
            .map(|[ahead, right]| [ahead * SCALE - STANDS_BACK_CM, right * SCALE])
            .collect()
    }

    fn after(self, truth: Body, grid: &Grid) -> Body {
        let moves = [truth.at[0] - self.at[0], truth.at[1] - self.at[1]];
        let moved = moves[0].hypot(moves[1]);
        if moved > JUMP_CM {
            return truth;
        }
        let stands = moved <= MOVING_CM;
        let wanted = if stands || truth.caught {
            truth.heading + truth.bend
        } else {
            moves[1].atan2(moves[0]).to_degrees()
        };
        let along = room::heading_along(truth.way, self.heading, wanted, stands);
        let limit = if truth.caught {
            SNAPS_DEGREES
        } else {
            TURNS_DEGREES
        };
        let heading = self.heading + turn(self.heading, along).clamp(-limit, limit);
        let bend = towards(
            self.bend,
            room::bend_to(truth.way, heading, wanted),
            BENDS_A_TICK,
        );
        let stepped = (truth.gait - self.gait).rem_euclid(1.0);
        let next = Body {
            heading,
            bend,
            weights: std::array::from_fn(|clip| {
                towards(self.weights[clip], truth.weights[clip], CHANGES_A_TICK)
            }),
            gait: self.gait + stepped,
            strike: towards(self.strike, truth.strike, 1.0 / STRIKES_TICKS),
            ..truth
        };
        let (aside, step) = if truth.caught || truth.weights[FALL] > 0.0 {
            ([0.0; 2], COMES_BACK_CM)
        } else {
            let at = [truth.at[0], truth.at[1]];
            let tile = room::tile_under(grid, at);
            let aside = room::aside(grid, tile, at, heading, &next.neck_line());
            (aside, STEPS_ASIDE_CM)
        };
        Body {
            aside: std::array::from_fn(|axis| towards(self.aside[axis], aside[axis], step)),
            ..next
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
            bend: value(self.bend, next.bend),
            aside: std::array::from_fn(|i| value(self.aside[i], next.aside[i])),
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
            Some(body) => match dream {
                Some(dream) => body.after(truth, dream.grid()),
                None => truth,
            },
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
    let stood = body.stood();
    let mut root = Joint::ground(stood, body.heading);
    root.origin[2] = body.at[2];
    let back = STANDS_BACK_CM + STRIKES_BACK_CM * body.weights[STRIKE] * body.strike;
    let root = root.child([-back, 0.0, 0.0]);
    let mesh = parts.posed(body, apart(scene, stood));
    let mut instance = MeshInstance::new(Arc::new(mesh), root.origin);
    instance.rotation = Rotator::new(body.pitch, body.heading, 0.0);
    instance.scale = SCALE;
    instance.color = (body.backdrop == Some(Backdrop::Lamp)).then_some(SHADE);
    scene.instances.push(instance);
    rim(scene, body);
}

pub(crate) fn stand_in(scene: &mut Scene3, body: &Body) {
    scene.instances.push(without_a_body(MESH_NAME));
    rim(scene, body);
}

fn rim(scene: &mut Scene3, body: &Body) {
    if body.backdrop == Some(Backdrop::Lamp) {
        return;
    }
    let stood = body.stood();
    let chest = [stood[0], stood[1], body.at[2] + 150.0];
    let (shine, distance) = beam_on(scene, chest);
    let lit = shine * smooth((distance - RIM_FROM_CM) / 350.0);
    let away = sub(chest, scene.camera.location);
    let far = away[0].hypot(away[1]);
    let across = smooth((far - FAR_FROM_CM) / 600.0);
    let (strength, side) = if let Some(Backdrop::Gleam(part)) = body.backdrop {
        (GLEAMS * part, GLEAMS_BEHIND)
    } else if across > lit {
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
            kept_in: None,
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
    parts.skin.stock(scene);
}

struct Parts {
    skin: Detailed,
    image: Arc<Image>,
    clips: [usize; CLIPS.len()],
    neck: [usize; NECK_JOINTS],
}

impl Parts {
    fn posed(&self, body: &Body, apart: f64) -> Mesh {
        let skin = self.skin.seen_from(apart);
        let layers = body.layers();
        let mut mesh = skin.posed(&layers);
        if body.bend == 0.0 {
            return mesh;
        }
        let pivots = self.neck.map(|bone| skin.bone_at(&layers, bone));
        let each = body.bend / NECK_JOINTS as f64;
        for (part, rest) in mesh.primitives.iter_mut().zip(&skin.mesh.primitives) {
            for (vertex, rest) in rest.positions.iter().enumerate() {
                if room::neck_share(0, f64::from(rest[0])) == 0.0 {
                    continue;
                }
                for (joint, pivot) in pivots.iter().enumerate().rev() {
                    let share = room::neck_share(joint, f64::from(rest[0]));
                    let (sine, cosine) = ((each * share).to_radians() as f32).sin_cos();
                    let turned = |x: f32, y: f32| [x * cosine - y * sine, x * sine + y * cosine];
                    let at = &mut part.positions[vertex];
                    let [x, y] = turned(at[0] - pivot[0], at[1] - pivot[1]);
                    [at[0], at[1]] = [x + pivot[0], y + pivot[1]];
                    let normal = &mut part.normals[vertex];
                    [normal[0], normal[1]] = turned(normal[0], normal[1]);
                    if let Some(map) = &mut part.normal_map {
                        let tangent = &mut map.tangents[vertex];
                        [tangent[0], tangent[1]] = turned(tangent[0], tangent[1]);
                    }
                }
            }
        }
        mesh
    }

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
        let relief = shared::png(
            "mare normal",
            include_bytes!("../../../../assets/gen/creatures/mare_normal.png"),
        );
        let skin = Detailed::read(
            MESH_NAME,
            include_bytes!("../../../../assets/gen/creatures/mare.glb"),
            include_bytes!("../../../../assets/gen/creatures/mare_far.glb"),
            &relief,
            FAR_MESH_FROM_CM,
        );
        Parts {
            image: shared::png(
                "mare skin",
                include_bytes!("../../../../assets/gen/creatures/mare_skin.png"),
            ),
            clips: CLIPS.map(|name| skin.clip(name)),
            neck: NECK_BONES.map(|name| skin.bone(name)),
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
        let mesh = parts()
            .skin
            .near
            .posed(&body().posed_as("stand", 0.0).layers());
        let (low, high) = mesh.bounds().unwrap();
        let [low, high] = [low, high].map(|corner| corner.map(|part| f64::from(part) * SCALE));
        assert!((190.0..260.0).contains(&high[2]), "{high:?}");
        assert!(low[2].abs() < 6.0, "{low:?}");
        assert!(high[0] - low[0] > 1.5 * (high[1] - low[1]));
        parts().skin.is_light_enough();
    }

    #[test]
    fn a_hoof_on_the_ground_stays_put_while_she_passes_over_it() {
        let parts = parts();
        for (clip, cycle) in [("walk", WALK_CYCLE_CM), ("hunt", HUNT_CYCLE_CM)] {
            for hoof in ["pastern_l", "pastern_r", "hpastern_l", "hpastern_r"] {
                let bone = parts.skin.bone(hoof);
                let places: Vec<[f64; 2]> = (0..48)
                    .map(|part| {
                        let along = f64::from(part) / 24.0;
                        let layers = body().posed_as(clip, along).layers();
                        let at = parts.skin.near.bone_at(&layers, bone);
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

    const MOST_SUNK_CM: f64 = 12.0;

    fn sunk_in_the_walls(body: &Body, grid: &Grid) -> f64 {
        let back = STANDS_BACK_CM + STRIKES_BACK_CM * body.weights[STRIKE] * body.strike;
        let (sine, cosine) = body.heading.to_radians().sin_cos();
        parts()
            .posed(body, f64::MAX)
            .primitives
            .iter()
            .flat_map(|part| part.positions.iter().step_by(3))
            .map(|point| {
                let [ahead, right] = [0, 1].map(|axis| f64::from(point[axis]) * SCALE);
                let ahead = ahead - back;
                room::sunk_in_rock(
                    grid,
                    [
                        body.at[0] + body.aside[0] + ahead * cosine - right * sine,
                        body.at[1] + body.aside[1] + ahead * sine + right * cosine,
                    ],
                )
            })
            .fold(0.0, f64::max)
    }

    #[test]
    fn she_keeps_out_of_the_walls_wherever_she_stops_and_turns() {
        let his = Tile::new(38, 6);
        let (mut deepest, mut looks, mut sunk) = ((0.0, String::new()), 0, 0);
        for (from, facing) in [
            (Tile::new(56, 12), Tile::new(57, 12)),
            (Tile::new(56, 13), Tile::new(56, 12)),
            (Tile::new(53, 12), Tile::new(53, 13)),
            (Tile::new(39, 12), Tile::new(38, 12)),
            (Tile::new(39, 16), Tile::new(39, 17)),
        ] {
            for seed in 0..3 {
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
                let before = looks;
                for tick in 0..600 {
                    runner.step(&log);
                    let dream = runner.sim().dream();
                    gait.step(dream, runner.tick(), eye);
                    let (Some(dream), Some(body)) = (dream, gait.sample(1.0)) else {
                        break;
                    };
                    if body.caught || body.weights[FALL] > 0.0 {
                        break;
                    }
                    if tick % 5 != 0 {
                        continue;
                    }
                    let depth = sunk_in_the_walls(&body, dream.grid());
                    looks += 1;
                    sunk += u32::from(depth > 1.0);
                    if depth > deepest.0 {
                        deepest = (depth, format!("seed {seed} tick {tick} {body:?}"));
                    }
                }
                assert!(looks > before, "seed {seed} {from:?} was never looked at");
            }
        }
        println!("{sunk} of {looks} looks in the wall, deepest {deepest:?}");
        assert!(deepest.0 < MOST_SUNK_CM, "{sunk} of {looks}, {deepest:?}");
    }

    #[test]
    fn standing_across_the_stable_would_put_her_in_the_wall_without_the_mend() {
        let mine = asleep().dreaming(|dream| {
            dream.with_the_mare_at(Tile::new(56, 12), Tile::new(56, 11), Act::Prowl)
        });
        let dream = mine.dream().unwrap();
        let mended = Body::of(dream, 0, [0.0, 0.0, 170.0]).unwrap();
        let across = Body {
            heading: -90.0,
            bend: 0.0,
            aside: [0.0; 2],
            ..mended
        };
        assert!(sunk_in_the_walls(&across, dream.grid()) > 40.0);
        assert!(sunk_in_the_walls(&mended, dream.grid()) < MOST_SUNK_CM);
        assert!(mended.bend.abs() > 40.0, "{mended:?}");
    }

    #[test]
    fn a_bent_neck_moves_the_head_and_leaves_the_legs() {
        let straight = Body {
            bend: 0.0,
            ..body().posed_as("stand", 0.0)
        };
        let bent = Body {
            bend: room::BENDS_DEGREES,
            ..straight
        };
        let [before, after] = [straight, bent].map(|body| parts().posed(&body, 0.0));
        let rest = &parts().skin.near.mesh;
        let (mut head, mut legs) = (0.0f32, 0.0f32);
        for ((before, after), rest) in before
            .primitives
            .iter()
            .zip(&after.primitives)
            .zip(&rest.primitives)
        {
            for ((a, b), rest) in before
                .positions
                .iter()
                .zip(&after.positions)
                .zip(&rest.positions)
            {
                let moved = (a[0] - b[0]).hypot(a[1] - b[1]);
                if rest[0] > 150.0 {
                    head = head.max(b[1] - a[1]);
                } else if rest[0] < 55.0 {
                    legs = legs.max(moved);
                }
            }
        }
        assert!(head > 25.0, "{head}");
        assert_eq!(legs, 0.0);
    }
}
