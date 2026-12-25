use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};
use std::sync::{Arc, OnceLock};

use tickora_render::mesh::vertex_tangents;
use tickora_render::scene3::MAX_LIGHTS;
use tickora_render::{Image, Material, Mesh, MeshInstance, PointLight, Primitive, Rotator, Scene3};

use crate::component::{Mode, Monster, Outcome, Player};
use crate::shared;
use crate::sim::Mine;

#[cfg(feature = "creature-ideas")]
pub mod ideas;

pub const CYCLE_CM: f64 = 150.0;
pub const DUTY: f64 = 0.65;
const PAW_PHASE: [f64; 4] = [0.0, 0.5, 0.75, 0.25];
const PAW_HOME: [[f64; 2]; 4] = [[80.0, -64.0], [80.0, 64.0], [-64.0, -48.0], [-64.0, 48.0]];
const PAW_LIFT: [f64; 4] = [22.0, 22.0, 15.0, 15.0];
const WRIST_CM: [f64; 4] = [19.0, 19.0, 14.0, 14.0];
const UPPER_CM: [f64; 4] = [62.0, 62.0, 55.0, 55.0];
const LOWER_CM: [f64; 4] = [68.0, 68.0, 55.0, 55.0];
const HIPS: [f64; 3] = [-55.0, 0.0, 82.0];
const SHOULDER: [f64; 3] = [92.0, 50.0, 14.0];
const HIP: [f64; 3] = [2.0, 30.0, -2.0];
const NECK: [f64; 3] = [113.0, 0.0, 3.0];
const HINGE: [f64; 3] = [0.0, 0.0, -8.0];
const MOVING_CM: f64 = 0.5;
const JUMP_CM: f64 = 60.0;
const TURN_DEGREES: f64 = 8.0;
const SNAP_DEGREES: f64 = 24.0;
const SETTLE: f64 = 0.16;
const LUNGE_FROM_CM: f64 = 270.0;
const LUNGE_FULL_CM: f64 = 130.0;
const LUNGE_BACK_CM: f64 = 68.0;
const LUNGE_TICKS: f64 = 9.0;
const REACH_AHEAD_CM: f64 = 56.0;
const REACH_ASIDE_CM: f64 = 12.0;
const EYE_SOCKETS: [[f64; 3]; 2] = [[24.6, -9.5, 5.5], [23.6, 12.5, 2.6]];
const EYE_SIZES: [f64; 2] = [1.0, 0.68];
const EYE_GLOW: [f32; 2] = [1.0, 0.38];
const EYE_COLOUR: [f32; 3] = [1.0, 0.78, 0.4];
const EYE_DULL: f64 = 0.3;
const RIM_COLOUR: [f32; 3] = [0.56, 0.63, 0.8];
const RIM_INTENSITY: f32 = 1.5;
const RIM_RADIUS_CM: f64 = 430.0;
const RIM_FROM_CM: f64 = 480.0;
const FLARE_COLOUR: [f32; 3] = [1.0, 0.7, 0.4];
const FLARE_INTENSITY: f32 = 15.0;
const FLARE_RADIUS_CM: f64 = 220.0;
const FLARE_FACE: [f64; 3] = [24.0, 1.5, 4.0];
const FLARE_OFF_FACE_CM: [f64; 3] = [48.0, 20.0, -16.0];
const FLARE_EYE_SIZE: f64 = 1.05;
const FLARE_EYE_GLOW: f64 = 0.7;
const FLARE_CATCHES_TICKS: f64 = 3.0;
const FLARE_HOLDS_TICKS: f64 = 52.0;
const FLARE_DIES_TICKS: f64 = 22.0;
const CREASE_COSINE: f32 = 0.62;
const RELIEF: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub at: [f64; 2],
    pub heading: f64,
    pub walked: f64,
    pub paws: [[f64; 3]; 4],
    pub hunt: f64,
    pub listen: f64,
    pub lunge: f64,
    pub flare: f64,
    pub time: f64,
}

impl Body {
    pub fn of(mine: &Mine, tick: u64, eye: [f64; 3]) -> Body {
        let at = mine.location(mine.monster());
        let monster: &Monster = mine.get(mine.monster());
        let at = [at.x.to_f64(), at.y.to_f64()];
        let facing = mine.grid().centre(monster.facing);
        let toward = [facing.x.to_f64() - at[0], facing.y.to_f64() - at[1]];
        let watching = monster.sees_player || mine.outcome() == Outcome::Caught;
        let toward = if !watching && toward[0].hypot(toward[1]) > 1.0 {
            toward
        } else {
            [eye[0] - at[0], eye[1] - at[1]]
        };
        let mut body = Body {
            at,
            heading: toward[1].atan2(toward[0]).to_degrees(),
            walked: monster.stride.to_f64(),
            paws: [[0.0; 3]; 4],
            hunt: flag(monster.mode == Mode::Hunt),
            listen: flag(
                monster.mode == Mode::Search || monster.mode == Mode::Patrol && monster.timer > 0,
            ),
            lunge: lunge_goal(mine, tick, at, eye),
            flare: flare_at(mine, tick),
            time: tick as f64,
        };
        body.stand();
        body
    }

    pub fn stand(&mut self) {
        self.paws = std::array::from_fn(|paw| self.home(paw));
    }

    pub fn stride(&mut self, walked: f64) {
        self.walked = walked;
        self.paws = std::array::from_fn(|paw| {
            let phase = self.phase(paw);
            let front = DUTY * CYCLE_CM / 2.0;
            if phase < DUTY {
                self.ground(paw, front - phase * CYCLE_CM)
            } else {
                let along = smooth((phase - DUTY) / (1.0 - DUTY));
                let mut at = self.ground(paw, front * (2.0 * along - 1.0));
                at[2] = PAW_LIFT[paw] * (PI * along).sin();
                at
            }
        });
    }

    fn phase(&self, paw: usize) -> f64 {
        (self.walked / CYCLE_CM + PAW_PHASE[paw]).fract()
    }

    fn home(&self, paw: usize) -> [f64; 3] {
        self.ground(paw, 0.0)
    }

    fn within_reach(&self, paw: usize, at: [f64; 3]) -> [f64; 3] {
        let [home_x, home_y] = PAW_HOME[paw];
        let (sin, cos) = self.heading.to_radians().sin_cos();
        let (dx, dy) = (at[0] - self.at[0], at[1] - self.at[1]);
        let x = (dx * cos + dy * sin).clamp(home_x - REACH_AHEAD_CM, home_x + REACH_AHEAD_CM);
        let y = (dy * cos - dx * sin).clamp(home_y - REACH_ASIDE_CM, home_y + REACH_ASIDE_CM);
        [
            self.at[0] + cos * x - sin * y,
            self.at[1] + sin * x + cos * y,
            at[2],
        ]
    }

    fn ground(&self, paw: usize, ahead: f64) -> [f64; 3] {
        let [x, y] = PAW_HOME[paw];
        let (sin, cos) = self.heading.to_radians().sin_cos();
        let x = x + ahead;
        [
            self.at[0] + cos * x - sin * y,
            self.at[1] + sin * x + cos * y,
            0.0,
        ]
    }
}

#[derive(Clone, Debug)]
pub struct Gait {
    previous: Body,
    current: Body,
    planted: [[f64; 3]; 4],
    swinging: [bool; 4],
}

impl Gait {
    pub fn new(mine: &Mine, tick: u64, eye: [f64; 3]) -> Gait {
        Gait::from_body(Body::of(mine, tick, eye))
    }

    pub fn from_body(body: Body) -> Gait {
        Gait {
            previous: body,
            current: body,
            planted: body.paws,
            swinging: [false; 4],
        }
    }

    pub fn step(&mut self, mine: &Mine, tick: u64, eye: [f64; 3]) {
        let monster: &Monster = mine.get(mine.monster());
        let caught = mine.outcome() == Outcome::Caught;
        self.follow(Body::of(mine, tick, eye), monster.sees_player, caught);
    }

    pub fn follow(&mut self, truth: Body, watching: bool, caught: bool) {
        let delta = [
            truth.at[0] - self.current.at[0],
            truth.at[1] - self.current.at[1],
        ];
        let moved = delta[0].hypot(delta[1]);
        if moved > JUMP_CM {
            *self = Gait::from_body(truth);
            return;
        }
        self.previous = self.current;
        let body = &mut self.current;
        let wanted = if moved > MOVING_CM && !watching && !caught {
            delta[1].atan2(delta[0]).to_degrees()
        } else {
            truth.heading
        };
        let limit = if caught { SNAP_DEGREES } else { TURN_DEGREES };
        body.heading += turn(body.heading, wanted).clamp(-limit, limit);
        body.at = truth.at;
        body.time = truth.time;
        body.flare = truth.flare;
        body.hunt = towards(body.hunt, truth.hunt, 0.05);
        body.listen = towards(body.listen, truth.listen, 0.04);
        body.lunge = towards(body.lunge, truth.lunge, 1.0 / LUNGE_TICKS);
        if moved > MOVING_CM {
            body.walked += moved;
            self.walk();
        } else {
            self.settle();
        }
        for paw in 0..4 {
            self.current.paws[paw] = self.current.within_reach(paw, self.current.paws[paw]);
        }
    }

    fn walk(&mut self) {
        for (paw, lift) in PAW_LIFT.into_iter().enumerate() {
            let phase = self.current.phase(paw);
            let front = DUTY * CYCLE_CM / 2.0;
            if phase < DUTY {
                if self.swinging[paw] {
                    self.planted[paw] = self.current.ground(paw, front - phase * CYCLE_CM);
                    self.swinging[paw] = false;
                }
                self.planted[paw] = self.current.within_reach(paw, self.planted[paw]);
                self.current.paws[paw] = self.planted[paw];
            } else {
                self.swinging[paw] = true;
                let along = smooth((phase - DUTY) / (1.0 - DUTY));
                let land = self.current.ground(paw, (1.0 - phase) * CYCLE_CM + front);
                let from = self.planted[paw];
                self.current.paws[paw] = [
                    mix(from[0], land[0], along),
                    mix(from[1], land[1], along),
                    lift * (PI * along).sin(),
                ];
            }
        }
    }

    fn settle(&mut self) {
        for (paw, lift) in PAW_LIFT.into_iter().enumerate() {
            let home = self.current.home(paw);
            let at = &mut self.current.paws[paw];
            let off = (home[0] - at[0]).hypot(home[1] - at[1]);
            at[0] = mix(at[0], home[0], SETTLE);
            at[1] = mix(at[1], home[1], SETTLE);
            at[2] = (off * 0.2).min(lift * 0.6);
            self.planted[paw] = [at[0], at[1], 0.0];
            self.swinging[paw] = false;
        }
    }

    pub fn sample(&self, alpha: f64) -> Body {
        let (from, to) = (&self.previous, &self.current);
        let value = |a: f64, b: f64| mix(a, b, alpha);
        Body {
            at: std::array::from_fn(|i| value(from.at[i], to.at[i])),
            heading: from.heading + turn(from.heading, to.heading) * alpha,
            walked: value(from.walked, to.walked),
            paws: std::array::from_fn(|paw| {
                std::array::from_fn(|i| value(from.paws[paw][i], to.paws[paw][i]))
            }),
            hunt: value(from.hunt, to.hunt),
            listen: value(from.listen, to.listen),
            lunge: value(from.lunge, to.lunge),
            flare: value(from.flare, to.flare),
            time: value(from.time, to.time),
        }
    }
}

fn lunge_goal(mine: &Mine, tick: u64, at: [f64; 2], eye: [f64; 3]) -> f64 {
    let player: &Player = mine.get(mine.player());
    if mine.outcome() == Outcome::Caught {
        return smooth(tick.saturating_sub(player.ended) as f64 / LUNGE_TICKS);
    }
    let monster: &Monster = mine.get(mine.monster());
    if !monster.sees_player {
        return 0.0;
    }
    let distance = (eye[0] - at[0]).hypot(eye[1] - at[1]);
    smooth((LUNGE_FROM_CM - distance) / (LUNGE_FROM_CM - LUNGE_FULL_CM))
}

fn flare_at(mine: &Mine, tick: u64) -> f64 {
    if mine.outcome() != Outcome::Caught {
        return 0.0;
    }
    let player: &Player = mine.get(mine.player());
    flare_after(tick.saturating_sub(player.ended) as f64)
}

fn flare_after(since: f64) -> f64 {
    let caught = smooth((since + 1.0) / FLARE_CATCHES_TICKS);
    let gutter = 1.0 - smooth((since - FLARE_HOLDS_TICKS) / FLARE_DIES_TICKS);
    let flicker = 0.9 + 0.1 * (since * 1.7).sin() * (since * 0.6).cos();
    caught * gutter * flicker
}

fn flare(scene: &mut Scene3, face: Joint, strength: f64) {
    let at = face.origin;
    let eye = scene.camera.location;
    let toward = unit(sub(eye, at));
    let aside = unit([-toward[1], toward[0], 0.0]);
    let [ahead, side, up] = FLARE_OFF_FACE_CM;
    let location = add(
        add(at, scaled(toward, ahead)),
        add(scaled(aside, side), [0.0, 0.0, up]),
    );
    scene.lights.truncate(MAX_LIGHTS - 1);
    scene.lights.push(PointLight {
        location,
        color: FLARE_COLOUR,
        intensity: FLARE_INTENSITY * strength as f32,
        attenuation_radius: FLARE_RADIUS_CM,
        falloff_pow: 1.0,
        specular_color: None,
        cast_specular: true,
        affected_by_ssao: false,
    });
}

fn rim(scene: &mut Scene3, at: [f64; 2], shine: f64, distance: f64) {
    let strength = shine * smooth((distance - RIM_FROM_CM) / 350.0);
    if strength > 0.0 && scene.lights.len() < MAX_LIGHTS {
        let eye = scene.camera.location;
        let away = unit([at[0] - eye[0], at[1] - eye[1], 0.0]);
        scene.lights.push(PointLight {
            location: [at[0] + away[0] * 170.0, at[1] + away[1] * 170.0, 185.0],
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

fn flag(on: bool) -> f64 {
    if on { 1.0 } else { 0.0 }
}

fn mix(from: f64, to: f64, along: f64) -> f64 {
    from + (to - from) * along
}

fn towards(from: f64, to: f64, step: f64) -> f64 {
    from + (to - from).clamp(-step, step)
}

fn turn(from: f64, to: f64) -> f64 {
    (to - from + 180.0).rem_euclid(360.0) - 180.0
}

fn smooth(value: f64) -> f64 {
    let value = value.clamp(0.0, 1.0);
    value * value * (3.0 - 2.0 * value)
}

type Vector = [f64; 3];

fn add(a: Vector, b: Vector) -> Vector {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: Vector, b: Vector) -> Vector {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scaled(a: Vector, by: f64) -> Vector {
    [a[0] * by, a[1] * by, a[2] * by]
}

fn dot(a: Vector, b: Vector) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(a: Vector) -> Vector {
    let length = dot(a, a).sqrt();
    if length < 1e-9 {
        [0.0, 0.0, 1.0]
    } else {
        scaled(a, 1.0 / length)
    }
}

fn across(a: Vector, axis: Vector) -> Vector {
    unit(sub(a, scaled(axis, dot(a, axis))))
}

#[derive(Clone, Copy)]
struct Joint {
    origin: Vector,
    forward: Vector,
    right: Vector,
    up: Vector,
}

impl Joint {
    fn ground(at: [f64; 2], heading: f64) -> Joint {
        let (sin, cos) = heading.to_radians().sin_cos();
        Joint {
            origin: [at[0], at[1], 0.0],
            forward: [cos, sin, 0.0],
            right: [-sin, cos, 0.0],
            up: [0.0, 0.0, 1.0],
        }
    }

    fn point(&self, local: Vector) -> Vector {
        add(
            self.origin,
            add(
                scaled(self.forward, local[0]),
                add(scaled(self.right, local[1]), scaled(self.up, local[2])),
            ),
        )
    }

    fn child(&self, local: Vector) -> Joint {
        Joint {
            origin: self.point(local),
            ..*self
        }
    }

    fn pitched(self, degrees: f64) -> Joint {
        let (sin, cos) = degrees.to_radians().sin_cos();
        Joint {
            forward: add(scaled(self.forward, cos), scaled(self.up, sin)),
            up: add(scaled(self.up, cos), scaled(self.forward, -sin)),
            ..self
        }
    }

    fn yawed(self, degrees: f64) -> Joint {
        let (sin, cos) = degrees.to_radians().sin_cos();
        Joint {
            forward: add(scaled(self.forward, cos), scaled(self.right, sin)),
            right: add(scaled(self.right, cos), scaled(self.forward, -sin)),
            ..self
        }
    }

    fn rolled(self, degrees: f64) -> Joint {
        let (sin, cos) = degrees.to_radians().sin_cos();
        Joint {
            right: add(scaled(self.right, cos), scaled(self.up, -sin)),
            up: add(scaled(self.up, cos), scaled(self.right, sin)),
            ..self
        }
    }

    fn bone(from: Vector, to: Vector, up: Vector) -> Joint {
        let forward = unit(sub(to, from));
        let up = across(up, forward);
        let right = [
            up[1] * forward[2] - up[2] * forward[1],
            up[2] * forward[0] - up[0] * forward[2],
            up[0] * forward[1] - up[1] * forward[0],
        ];
        Joint {
            origin: from,
            forward,
            right,
            up,
        }
    }

    fn rotation(&self) -> Rotator {
        let [x, y, z] = self.forward;
        let pitch = z.clamp(-1.0, 1.0).asin();
        let yaw = y.atan2(x);
        let (sp, cp) = pitch.sin_cos();
        let (sy, cy) = yaw.sin_cos();
        let level_right = [-sy, cy, 0.0];
        let level_up = [-sp * cy, -sp * sy, cp];
        let roll = dot(self.up, level_right).atan2(dot(self.up, level_up));
        Rotator::new(pitch.to_degrees(), yaw.to_degrees(), roll.to_degrees())
    }
}

fn reach(root: Vector, target: Vector, upper: f64, lower: f64, pole: Vector) -> (Vector, Vector) {
    let line = sub(target, root);
    let direction = unit(line);
    let distance = dot(line, line)
        .sqrt()
        .clamp((upper - lower).abs() + 4.0, upper + lower - 1.0);
    let bend = across(pole, direction);
    let cos = ((upper * upper + distance * distance - lower * lower) / (2.0 * upper * distance))
        .clamp(-1.0, 1.0);
    let sin = (1.0 - cos * cos).sqrt();
    let elbow = add(
        root,
        add(scaled(direction, upper * cos), scaled(bend, upper * sin)),
    );
    (elbow, add(root, scaled(direction, distance)))
}

fn beam_on(scene: &Scene3, at: Vector) -> (f64, f64) {
    let Some(beam) = scene.spots.iter().find(|spot| spot.gobo.is_some()) else {
        return (0.0, 0.0);
    };
    let [forward, _, _] = beam.rotation.axes();
    let line = sub(at, beam.location);
    let distance = dot(line, line).sqrt();
    let inside = dot(unit(line), forward);
    let edge = (beam.fov / 2.0 + 8.0).to_radians().cos();
    (smooth((inside - edge) / ((1.0 - edge) * 0.6)), distance)
}

pub fn appear(scene: &mut Scene3, body: &Body) {
    #[cfg(feature = "creature-ideas")]
    if let Some(idea) = ideas::chosen() {
        ideas::appear(scene, body, idea);
        return;
    }
    let (shine, distance) = beam_on(scene, [body.at[0], body.at[1], 135.0]);
    let assets = assets();
    scene.textures.extend(
        assets
            .textures
            .iter()
            .map(|(name, image)| (name.clone(), image.clone())),
    );
    scene.materials.extend(
        assets
            .materials
            .iter()
            .map(|(name, material)| (name.clone(), *material)),
    );
    let mut put = |mesh: &Arc<Mesh>, joint: Joint| {
        let mut instance = MeshInstance::new(mesh.clone(), joint.origin);
        instance.rotation = joint.rotation();
        scene.instances.push(instance);
    };
    let mut eyes = Vec::new();
    let stride = TAU * body.walked / CYCLE_CM;
    let (hunt, listen, lunge) = (body.hunt, body.listen, body.lunge);
    let breath = (body.time / 34.0).sin();
    let scan = (body.time * TAU / 150.0).sin();
    let bob = 3.0 * (2.0 * stride).cos();
    let root = Joint::ground(body.at, body.heading);
    let hips = root
        .child([
            HIPS[0] - LUNGE_BACK_CM * lunge,
            HIPS[1],
            HIPS[2] + bob + breath - 9.0 * hunt * (1.0 - lunge) + 5.0 * listen + 6.0 * lunge,
        ])
        .yawed(2.5 * stride.sin())
        .pitched(0.6 * breath - 3.0 * hunt + 8.0 * listen + 25.0 * lunge)
        .rolled(4.0 * stride.sin() * (1.0 - lunge));
    put(&assets.torso, hips);

    let neck = hips
        .child(add(
            NECK,
            [5.0 * hunt, 0.0, 9.0 * listen + breath + 44.0 * lunge],
        ))
        .pitched(
            -hips.forward[2].asin().to_degrees() - 12.0 + 5.0 * hunt + 20.0 * listen + 14.0 * lunge,
        )
        .yawed(36.0 * scan * listen * (1.0 - lunge))
        .rolled(-10.0 * scan * listen - 8.0 * lunge);
    put(&assets.head, neck);
    let glow = mix(
        EYE_DULL,
        0.55 + 3.4 * ((distance - 350.0) / 650.0).clamp(0.0, 1.5),
        shine,
    )
    .max(FLARE_EYE_GLOW * body.flare) as f32;
    let grown = (0.6 + ((distance - 300.0) / 400.0).clamp(0.0, 1.9) * shine)
        .max(FLARE_EYE_SIZE * body.flare);
    for side in 0..2 {
        eyes.push((
            neck.child(EYE_SOCKETS[side]),
            EYE_SIZES[side] * grown,
            glow * EYE_GLOW[side],
        ));
    }
    let face = neck.child(FLARE_FACE);
    let gape = 2.0 + breath + 6.0 * hunt + 2.0 * listen;
    put(
        &assets.jaw,
        neck.child([HINGE[0], 2.5 * lunge, HINGE[2] - 6.0 * lunge])
            .yawed(6.0 * lunge)
            .rolled(10.0 * lunge)
            .pitched(-mix(gape, 33.0, lunge)),
    );

    for paw in 0..4 {
        let front = paw < 2;
        let side = if paw % 2 == 0 { -1.0 } else { 1.0 };
        let socket = if front { SHOULDER } else { HIP };
        let socket = hips.point([socket[0], socket[1] * side, socket[2]]);
        let mut foot = body.paws[paw];
        let mut wrist = add(foot, [0.0, 0.0, WRIST_CM[paw]]);
        let mut claws = 0.0;
        if front {
            let high = add(
                socket,
                add(
                    scaled(root.forward, 62.0),
                    add(
                        scaled(root.right, side * (26.0 - 6.0 * lunge)),
                        [0.0, 0.0, if side < 0.0 { 22.0 } else { 2.0 }],
                    ),
                ),
            );
            wrist = std::array::from_fn(|i| mix(wrist[i], high[i], lunge));
            claws = 30.0 * lunge;
        }
        let pole = if front {
            add(
                scaled(root.forward, -0.75),
                add(scaled(root.right, side), [0.0, 0.0, 0.45]),
            )
        } else {
            add(
                scaled(root.forward, 1.0),
                add(scaled(root.right, side * 0.55), [0.0, 0.0, 0.2]),
            )
        };
        let (elbow, end) = reach(socket, wrist, UPPER_CM[paw], LOWER_CM[paw], pole);
        let (upper, lower, end_mesh) = if front {
            (&assets.arm, &assets.forearm, &assets.hand)
        } else {
            (&assets.thigh, &assets.shin, &assets.foot)
        };
        put(upper, Joint::bone(socket, elbow, pole));
        put(lower, Joint::bone(elbow, end, pole));
        foot = sub(end, [0.0, 0.0, WRIST_CM[paw]]);
        let splay = if front { 9.0 } else { 14.0 };
        put(
            end_mesh,
            Joint::ground([foot[0], foot[1]], body.heading + splay * side)
                .child([0.0, 0.0, foot[2]])
                .pitched(claws - 1.2 * body.paws[paw][2] * (1.0 - lunge)),
        );
    }
    for (joint, size, glow) in eyes {
        let mut instance = MeshInstance::new(assets.eye.clone(), joint.origin);
        instance.rotation = joint.rotation();
        instance.scale = size;
        let [r, g, b] = EYE_COLOUR.map(|channel| channel * glow);
        instance.color = Some([r, g, b, 1.0]);
        scene.instances.push(instance);
    }
    rim(scene, body.at, shine, distance);
    if body.flare > 0.0 {
        flare(scene, face, body.flare);
    }
}

pub fn repose(scene: &mut Scene3, body: &Body) {
    if vanish(scene) {
        appear(scene, body);
    }
}

pub fn vanish(scene: &mut Scene3) -> bool {
    let assets = assets();
    let before = scene.instances.len();
    scene
        .instances
        .retain(|instance| !assets.owns(&instance.mesh) && !is_an_idea(&instance.mesh));
    scene
        .lights
        .retain(|light| light.color != RIM_COLOUR && light.color != FLARE_COLOUR);
    scene.instances.len() < before
}

#[cfg(feature = "creature-ideas")]
fn is_an_idea(mesh: &Arc<Mesh>) -> bool {
    ideas::owns(mesh)
}

#[cfg(not(feature = "creature-ideas"))]
fn is_an_idea(_: &Arc<Mesh>) -> bool {
    false
}

pub(crate) fn stock(scene: &mut Scene3) {
    let assets = assets();
    scene.textures.extend(assets.textures.clone());
    scene.materials.extend(assets.materials.clone());
    let meshes = [
        &assets.torso,
        &assets.head,
        &assets.jaw,
        &assets.arm,
        &assets.forearm,
        &assets.hand,
        &assets.thigh,
        &assets.shin,
        &assets.foot,
        &assets.eye,
    ];
    scene
        .instances
        .extend(meshes.map(|mesh| MeshInstance::new(mesh.clone(), [0.0; 3])));
}

struct Assets {
    torso: Arc<Mesh>,
    head: Arc<Mesh>,
    jaw: Arc<Mesh>,
    arm: Arc<Mesh>,
    forearm: Arc<Mesh>,
    hand: Arc<Mesh>,
    thigh: Arc<Mesh>,
    shin: Arc<Mesh>,
    foot: Arc<Mesh>,
    eye: Arc<Mesh>,
    textures: BTreeMap<String, Arc<Image>>,
    materials: BTreeMap<String, Material>,
}

impl Assets {
    fn owns(&self, mesh: &Arc<Mesh>) -> bool {
        [
            &self.torso,
            &self.head,
            &self.jaw,
            &self.arm,
            &self.forearm,
            &self.hand,
            &self.thigh,
            &self.shin,
            &self.foot,
            &self.eye,
        ]
        .into_iter()
        .any(|own| Arc::ptr_eq(own, mesh))
    }
}

macro_rules! mesh {
    ($name:literal) => {
        load_mesh(
            $name,
            include_bytes!(concat!("../../../assets/gen/mine/meshes/", $name, ".glb")),
        )
    };
}

macro_rules! texture {
    ($name:literal) => {
        (
            $name.to_string(),
            shared::png(
                $name,
                include_bytes!(concat!("../../../assets/gen/mine/textures/", $name, ".png")),
            ),
        )
    };
}

fn load_mesh(name: &str, bytes: &[u8]) -> Arc<Mesh> {
    let mut mesh =
        Mesh::from_glb(name, bytes).unwrap_or_else(|e| panic!("embedded {name}.glb: {e}"));
    for primitive in &mut mesh.primitives {
        shared::normal_map(primitive);
        if primitive.material == "hide" {
            smooth_normals(primitive);
        }
    }
    Arc::new(mesh)
}

fn smooth_normals(primitive: &mut Primitive) {
    let key = |at: [f32; 3]| at.map(|value| (value * 20.0).round() as i32);
    let mut around: BTreeMap<[i32; 3], Vec<[f32; 3]>> = BTreeMap::new();
    for (&at, &normal) in primitive.positions.iter().zip(&primitive.normals) {
        around.entry(key(at)).or_default().push(normal);
    }
    let smoothed = primitive
        .positions
        .iter()
        .zip(&primitive.normals)
        .map(|(&at, &own)| {
            let mut sum = [0.0f32; 3];
            for normal in &around[&key(at)] {
                let cosine: f32 = (0..3).map(|i| own[i] * normal[i]).sum();
                if cosine > CREASE_COSINE {
                    sum = std::array::from_fn(|i| sum[i] + normal[i]);
                }
            }
            let length = sum.iter().map(|v| v * v).sum::<f32>().sqrt();
            sum.map(|v| v / length)
        })
        .collect();
    primitive.normals = smoothed;
    if let Some(map) = &mut primitive.normal_map {
        map.scale *= RELIEF;
        map.tangents = vertex_tangents(
            &primitive.positions,
            &primitive.normals,
            &primitive.uvs,
            &primitive.indices,
        );
    }
}

fn material(name: &str, specular: f32, power: f32) -> (String, Material) {
    let shine = Material {
        specular: [specular; 3],
        specular_power: power,
    };
    (name.to_string(), shine)
}

fn assets() -> &'static Assets {
    static ASSETS: OnceLock<Assets> = OnceLock::new();
    ASSETS.get_or_init(|| Assets {
        torso: mesh!("monster_torso"),
        head: mesh!("monster_head"),
        jaw: mesh!("monster_jaw"),
        arm: mesh!("monster_arm"),
        forearm: mesh!("monster_forearm"),
        hand: mesh!("monster_hand"),
        thigh: mesh!("monster_thigh"),
        shin: mesh!("monster_shin"),
        foot: mesh!("monster_foot"),
        eye: mesh!("monster_eye"),
        textures: BTreeMap::from([texture!("bone"), texture!("hide"), texture!("slate")]),
        materials: BTreeMap::from([
            material("hide", 0.12, 0.42),
            material("slate", 0.08, 0.45),
            material("bone", 0.12, 0.55),
            material("fang", 0.2, 0.6),
            material("eye", 0.8, 0.7),
            material("maw", 0.12, 0.6),
        ]),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Start;

    #[test]
    fn the_catch_flare_lights_at_once_holds_until_the_fade_and_goes_out() {
        assert!(flare_after(0.0) > 0.2);
        for since in [5.0, 15.0, 25.0, 45.0] {
            assert!(flare_after(since) > 0.75, "{since}");
        }
        assert_eq!(flare_after(FLARE_HOLDS_TICKS + FLARE_DIES_TICKS), 0.0);
    }

    fn standing(heading: f64) -> Gait {
        let mut body = Body::of(&Mine::starting(1, Start::Underground), 0, [0.0, 0.0, 170.0]);
        body.heading = heading;
        body.walked = 0.0;
        body.stand();
        Gait::from_body(body)
    }

    fn advance(gait: &mut Gait, cm: f64) {
        gait.previous = gait.current;
        let (sin, cos) = gait.current.heading.to_radians().sin_cos();
        gait.current.at[0] += cos * cm;
        gait.current.at[1] += sin * cm;
        gait.current.walked += cm;
        gait.walk();
    }

    #[test]
    fn a_paw_on_the_ground_stays_put_while_the_body_walks_over_it_in_any_heading() {
        for heading in 0..8 {
            let mut gait = standing(f64::from(heading) * 45.0 - 45.0);
            for _ in 0..60 {
                advance(&mut gait, 3.0);
            }
            let mut planted = 0;
            let mut swung = 0;
            for _ in 0..200 {
                let before: [f64; 4] = std::array::from_fn(|paw| gait.current.phase(paw));
                advance(&mut gait, 3.0);
                for (paw, &was) in before.iter().enumerate() {
                    let now = gait.current.phase(paw);
                    let [a, b] = [gait.previous.paws[paw], gait.current.paws[paw]];
                    let moved = (a[0] - b[0]).hypot(a[1] - b[1]);
                    if was < DUTY && now < DUTY && now > was {
                        assert!(moved < 1e-9, "heading {heading} paw {paw} slid {moved}");
                        planted += 1;
                    } else if was >= DUTY && now >= DUTY {
                        assert!(moved > 1.0, "heading {heading} paw {paw} hung");
                        swung += 1;
                    }
                }
            }
            assert!(planted > 300 && swung > 100, "{planted} {swung}");
        }
    }

    #[test]
    fn a_right_angle_turn_keeps_every_paw_under_its_shoulder() {
        let mut gait = standing(0.0);
        let mut truth = gait.current;
        for tick in 0..120 {
            if tick < 60 {
                truth.at[0] += 3.0;
            } else {
                truth.at[1] += 3.0;
                truth.heading = 90.0;
            }
            gait.follow(truth, false, false);
            let body = gait.current;
            let (sin, cos) = body.heading.to_radians().sin_cos();
            for (paw, at) in body.paws.iter().enumerate() {
                let (dx, dy) = (at[0] - body.at[0], at[1] - body.at[1]);
                let [x, y] = PAW_HOME[paw];
                let ahead = (dx * cos + dy * sin - x).abs();
                let aside = (dy * cos - dx * sin - y).abs();
                assert!(ahead < REACH_AHEAD_CM + 1e-6, "{tick} {paw} {ahead}");
                assert!(aside < REACH_ASIDE_CM + 1e-6, "{tick} {paw} {aside}");
            }
        }
        assert!(turn(gait.current.heading, 90.0).abs() < 1e-6);
    }

    #[test]
    fn a_frame_between_two_ticks_lies_between_them_and_turns_the_short_way() {
        let mut gait = standing(170.0);
        gait.current.heading = -170.0;
        gait.current.at[0] += 6.0;
        let half = gait.sample(0.5);
        assert!((half.at[0] - gait.previous.at[0] - 3.0).abs() < 1e-9);
        assert!((half.heading - 180.0).abs() < 1e-9);
    }

    #[test]
    fn the_gait_follows_the_monster_without_touching_the_rules() {
        let mine = Mine::starting(3, Start::Underground);
        let mut runner = tickora_core::sim::Runner::new(Mine::starting(3, Start::Underground), 3);
        let mut plain = tickora_core::sim::Runner::new(mine, 3);
        let log = tickora_core::input::InputLog::new();
        let eye = [0.0, 0.0, 170.0];
        let mut gait = Gait::new(runner.sim(), 0, eye);
        let start = gait.current.walked;
        for _ in 0..240 {
            runner.step(&log);
            plain.step(&log);
            gait.step(runner.sim(), runner.tick(), eye);
        }
        assert_eq!(runner.state_hash(), plain.state_hash());
        assert!(gait.current.walked > start + CYCLE_CM);
    }

    #[test]
    fn a_bone_points_where_it_is_told_even_straight_down() {
        for to in [[0.0, 0.0, -50.0], [0.1, 0.0, -50.0], [30.0, -40.0, 20.0]] {
            let joint = Joint::bone([0.0; 3], to, [-1.0, 0.3, 0.2]);
            let [forward, _, up] = joint.rotation().axes();
            for axis in 0..3 {
                assert!((forward[axis] - joint.forward[axis]).abs() < 1e-6, "{to:?}");
                assert!((up[axis] - joint.up[axis]).abs() < 1e-6, "{to:?}");
            }
        }
    }

    #[test]
    fn the_monster_costs_under_six_thousand_triangles() {
        let assets = assets();
        let once = [&assets.torso, &assets.head, &assets.jaw];
        let each = [
            &assets.eye,
            &assets.arm,
            &assets.forearm,
            &assets.hand,
            &assets.thigh,
            &assets.shin,
            &assets.foot,
        ];
        let total: usize = once.iter().map(|mesh| mesh.triangle_count()).sum::<usize>()
            + each
                .iter()
                .map(|mesh| 2 * mesh.triangle_count())
                .sum::<usize>();
        assert!(total < 6_000, "{total} triangles");
    }
}
