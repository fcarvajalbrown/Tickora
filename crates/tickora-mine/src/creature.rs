use std::sync::{Arc, OnceLock};

use tickora_core::fx::Fx;
use tickora_render::mesh::{NormalMap, vertex_tangents};
use tickora_render::scene3::MAX_LIGHTS;
use tickora_render::{
    Image, Layer, Material, Mesh, MeshInstance, PointLight, Rotator, Scene3, SkinnedMesh,
};

use crate::component::{Mode, Monster, Outcome, Player};
use crate::grid::{Grid, WEAK_ROOF};
use crate::look::{load_mesh, sags};
use crate::shared;
use crate::sim::Mine;

pub mod hide;
#[cfg(feature = "creature-ideas")]
pub mod ideas;
pub mod mare;
pub mod passing;
mod room;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Poses {
    Drawn,
    LeftToTheCaller,
}

pub const MOST_TRIANGLES_NEAR: usize = 50_000;
pub const MOST_TRIANGLES_FAR: usize = 7_000;
const STOOPER_FAR_FROM_CM: f64 = 800.0;
pub const CYCLE_CM: f64 = 160.0;
const MESH_PREFIX: &str = "monster_";
type Slab = ([f64; 2], f64, [f64; 3], f64);
const SLABS_ON_IT: [Slab; 2] = [
    ([58.0, -4.0], -2.0, [-9.0, 100.0, 4.0], 1.0),
    ([66.0, 6.0], 22.0, [7.0, 215.0, -6.0], 0.6),
];
const RESTS_WITHIN_CM: f64 = 32.0;
const FALLS_FROM_CM: f64 = 205.0;
const LOOKS_AHEAD_CM: f64 = 90.0;
const TICKS_A_SECOND: f64 = 60.0;
const SETS_OFF: f64 = 1.0 / 26.0;
const BENDS: f64 = 1.0 / 42.0;
const DROPS_TO_A_CHASE: f64 = 1.0 / 76.0;
const MOVING_CM: f64 = 0.5;
const JUMP_CM: f64 = 60.0;
const HEAVES: f64 = 1.0 / 30.0;
const BENT_STEP: f64 = 0.25;
const TREMBLES: f64 = 0.004;
const STRAINS: f64 = 0.03;
const TURN_DEGREES: f64 = 8.0;
const SNAP_DEGREES: f64 = 24.0;
const LUNGE_FROM_CM: f64 = 270.0;
const LUNGE_FULL_CM: f64 = 130.0;
const LUNGE_BACK_CM: f64 = 26.0;
const LUNGE_TICKS: f64 = 9.0;
const RIM_COLOUR: [f32; 3] = [0.56, 0.63, 0.8];
const RIM_INTENSITY: f32 = 1.5;
const RIM_RADIUS_CM: f64 = 430.0;
const RIM_FROM_CM: f64 = 480.0;
const FLARE_COLOUR: [f32; 3] = [1.0, 0.7, 0.4];
const FLARE_INTENSITY: f32 = 15.0;
const FLARE_RADIUS_CM: f64 = 220.0;
const FLARE_FACE: [f64; 3] = [16.0, 0.0, 6.0];
const FLARE_OFF_FACE_CM: [f64; 3] = [48.0, 20.0, -16.0];
const FLARE_CATCHES_TICKS: f64 = 3.0;
const FLARE_HOLDS_TICKS: f64 = 52.0;
const FLARE_DIES_TICKS: f64 = 22.0;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub at: [f64; 2],
    pub heading: f64,
    pub walked: f64,
    pub pace: f64,
    pub low: f64,
    pub hunt: f64,
    pub listen: f64,
    pub burden: f64,
    pub laden: bool,
    pub strain: f64,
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
        let watching =
            monster.sees_player || monster.hunter.notice > 0 || mine.outcome() == Outcome::Caught;
        let toward = if !watching && toward[0].hypot(toward[1]) > 1.0 {
            toward
        } else {
            [eye[0] - at[0], eye[1] - at[1]]
        };
        let heading = toward[1].atan2(toward[0]);
        Body {
            at,
            heading: heading.to_degrees(),
            walked: monster.stride.to_f64(),
            pace: 0.0,
            low: flag(monster.hunter.is_burdened() || under_a_low_roof(mine.grid(), at, heading)),
            hunt: flag(monster.mode == Mode::Hunt),
            listen: flag(monster.listens()),
            burden: flag(monster.hunter.is_burdened()),
            laden: monster.hunter.is_burdened(),
            strain: flag(monster.stirs()),
            lunge: lunge_goal(mine, tick, at, eye),
            flare: flare_at(mine, tick),
            time: tick as f64,
        }
    }

    pub fn stride(&mut self, walked: f64) {
        self.walked = walked;
        self.pace = 1.0;
    }

    fn bent_step(&self) -> f64 {
        let shakes = mix(TREMBLES, STRAINS, self.strain);
        BENT_STEP + shakes * (self.time * 0.9).sin() * (self.time * 0.23).cos()
    }

    pub fn layers(&self) -> [Layer; 7] {
        let body = body_parts();
        let step = (self.walked / CYCLE_CM).rem_euclid(1.0);
        let [pace, low, hunt, listen] = [self.pace, self.low, self.hunt, self.listen].map(smooth);
        let bowed = smooth(self.burden);
        let (still, calm, free) = (1.0 - pace, 1.0 - hunt, 1.0 - self.lunge);
        let upright = still * (1.0 - bowed);
        [
            body.stepping(body.walk, step, free * pace * calm * (1.0 - low)),
            body.stepping(body.low, step, free * pace * calm * low),
            body.stepping(body.hunt, step, free * pace * hunt),
            body.breathing(body.stand, self.time, free * upright * (1.0 - listen)),
            body.breathing(body.listen, self.time, free * upright * listen),
            body.stepping(body.low, self.bent_step(), free * still * bowed),
            body.stepping(body.attack, self.lunge, self.lunge),
        ]
    }
}

#[derive(Clone, Debug)]
pub struct Gait {
    previous: Body,
    current: Body,
}

impl Gait {
    pub fn new(mine: &Mine, tick: u64, eye: [f64; 3]) -> Gait {
        Gait::from_body(Body::of(mine, tick, eye))
    }

    pub fn from_body(body: Body) -> Gait {
        Gait {
            previous: body,
            current: body,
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
        let burdened = truth.burden > 0.0;
        let wanted = if moved > MOVING_CM && !watching && !caught && !burdened {
            delta[1].atan2(delta[0]).to_degrees()
        } else {
            truth.heading
        };
        let limit = if caught { SNAP_DEGREES } else { TURN_DEGREES };
        body.heading += turn(body.heading, wanted).clamp(-limit, limit);
        body.at = truth.at;
        body.time = truth.time;
        body.flare = truth.flare;
        body.hunt = towards(body.hunt, truth.hunt, DROPS_TO_A_CHASE);
        body.listen = towards(body.listen, truth.listen, 0.04);
        body.burden = towards(body.burden, truth.burden, BENDS);
        body.laden = truth.laden;
        body.strain = towards(body.strain, truth.strain, HEAVES);
        body.lunge = towards(body.lunge, truth.lunge, 1.0 / LUNGE_TICKS);
        body.pace = towards(body.pace, flag(moved > MOVING_CM), SETS_OFF);
        body.low = towards(body.low, truth.low, BENDS);
        let (sin, cos) = body.heading.to_radians().sin_cos();
        let backwards = burdened && delta[0] * cos + delta[1] * sin < 0.0;
        body.walked += if backwards { -moved } else { moved };
    }

    pub fn sample(&self, alpha: f64) -> Body {
        let (from, to) = (&self.previous, &self.current);
        let value = |a: f64, b: f64| mix(a, b, alpha);
        Body {
            at: std::array::from_fn(|i| value(from.at[i], to.at[i])),
            heading: from.heading + turn(from.heading, to.heading) * alpha,
            walked: value(from.walked, to.walked),
            pace: value(from.pace, to.pace),
            low: value(from.low, to.low),
            hunt: value(from.hunt, to.hunt),
            listen: value(from.listen, to.listen),
            burden: value(from.burden, to.burden),
            laden: to.laden,
            strain: value(from.strain, to.strain),
            lunge: value(from.lunge, to.lunge),
            flare: value(from.flare, to.flare),
            time: value(from.time, to.time),
        }
    }
}

fn under_a_low_roof(grid: &Grid, at: [f64; 2], heading: f64) -> bool {
    let (sin, cos) = heading.sin_cos();
    [0.0, LOOKS_AHEAD_CM].into_iter().any(|ahead| {
        let place =
            [at[0] + cos * ahead, at[1] + sin * ahead].map(|cm| Fx::from_int(cm.round() as i32));
        let tile = grid.tile_at(place[0], place[1]);
        !grid.on_surface(tile) && (sags(grid, tile) || grid.has_mark(tile, WEAK_ROOF))
    })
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
        kept_in: None,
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
            kept_in: None,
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
    let parts = body_parts();
    parts.dress(scene);
    let root = Joint::ground(body.at, body.heading).child([-LUNGE_BACK_CM * body.lunge, 0.0, 0.0]);
    let layers = body.layers();
    let skin = parts.skin.seen_from(apart(scene, body.at));
    let mesh = Arc::new(skin.posed(&layers));
    if body.burden > 0.0 {
        let head = parts.skin.near.bone_at(&layers, parts.head).map(f64::from);
        load(scene, body, root, &mesh, head[0]);
    }
    let mut instance = MeshInstance::new(mesh, root.origin);
    instance.rotation = root.rotation();
    scene.instances.push(instance);
    rim(scene, body.at, shine, distance);
    if body.flare > 0.0 {
        let head = parts.skin.near.bone_at(&layers, parts.head).map(f64::from);
        flare(scene, root.child(add(head, FLARE_FACE)), body.flare);
    }
}

pub(crate) fn stand_in(scene: &mut Scene3, body: &Body) {
    let (shine, distance) = beam_on(scene, [body.at[0], body.at[1], 135.0]);
    scene.instances.push(without_a_body(MESH_PREFIX));
    rim(scene, body.at, shine, distance);
    if body.flare > 0.0 {
        flare(scene, Joint::ground(body.at, body.heading), body.flare);
    }
}

fn without_a_body(name: &str) -> MeshInstance {
    let mesh = Mesh {
        name: name.to_string(),
        primitives: Vec::new(),
    };
    MeshInstance::new(Arc::new(mesh), [0.0; 3])
}

fn load(scene: &mut Scene3, body: &Body, root: Joint, mesh: &Mesh, head: f64) {
    let eased = smooth(body.burden);
    for ([back, aside], lift, turned, scale) in SLABS_ON_IT {
        let at = [head - back, aside];
        let rests = lift + highest_near(mesh, at);
        let height = if body.laden {
            mix(FALLS_FROM_CM, rests, eased)
        } else {
            rests * eased
        };
        let spot = root.child([at[0], at[1], height]);
        let mut slab = MeshInstance::new(slab().clone(), spot.origin);
        slab.rotation = Rotator::new(turned[0], body.heading + turned[1], turned[2]);
        slab.scale = scale;
        scene.instances.push(slab);
    }
}

fn highest_near(mesh: &Mesh, at: [f64; 2]) -> f64 {
    mesh.primitives
        .iter()
        .flat_map(|part| &part.positions)
        .map(|point| point.map(f64::from))
        .filter(|point| (point[0] - at[0]).hypot(point[1] - at[1]) < RESTS_WITHIN_CM)
        .map(|point| point[2])
        .fold(0.0, f64::max)
}

fn slab() -> &'static Arc<Mesh> {
    static SLAB: OnceLock<Arc<Mesh>> = OnceLock::new();
    SLAB.get_or_init(|| {
        let bytes = include_bytes!("../../../assets/gen/mine/meshes/rubble_slab.glb");
        load_mesh(&format!("{MESH_PREFIX}load"), bytes)
    })
}

pub fn repose(scene: &mut Scene3, body: &Body) {
    if vanish(scene) {
        appear(scene, body);
    }
}

pub fn vanish(scene: &mut Scene3) -> bool {
    let before = scene.instances.len();
    scene
        .instances
        .retain(|instance| !instance.mesh.name.starts_with(MESH_PREFIX));
    scene
        .lights
        .retain(|light| light.color != RIM_COLOUR && light.color != FLARE_COLOUR);
    scene.instances.len() < before
}

pub(crate) fn stock(scene: &mut Scene3) {
    let parts = body_parts();
    parts.dress(scene);
    parts.skin.stock(scene);
    let load = MeshInstance::new(slab().clone(), [0.0; 3]);
    scene.instances.push(load);
}

fn apart(scene: &Scene3, at: [f64; 2]) -> f64 {
    let eye = scene.camera.location;
    (at[0] - eye[0]).hypot(at[1] - eye[1])
}

struct Detailed {
    near: SkinnedMesh,
    far: SkinnedMesh,
    far_from_cm: f64,
}

impl Detailed {
    fn read(name: &str, near: &[u8], far: &[u8], relief: &Arc<Image>, far_from_cm: f64) -> Self {
        let read = |bytes| {
            let mut skin = SkinnedMesh::from_glb(name, bytes)
                .unwrap_or_else(|e| panic!("embedded mesh of {name}: {e}"));
            put_relief(&mut skin.mesh, relief);
            skin
        };
        Detailed {
            near: read(near),
            far: read(far),
            far_from_cm,
        }
    }

    fn seen_from(&self, apart: f64) -> &SkinnedMesh {
        if apart < self.far_from_cm {
            &self.near
        } else {
            &self.far
        }
    }

    fn clip(&self, name: &str) -> usize {
        let found = [&self.near, &self.far].map(|skin| skin.clip(name));
        match found {
            [Some(near), Some(far)] if near == far => near,
            _ => panic!("{} has the clip {name} at {found:?}", self.near.mesh.name),
        }
    }

    fn bone(&self, name: &str) -> usize {
        let found = [&self.near, &self.far].map(|skin| skin.bone(name));
        match found {
            [Some(near), Some(far)] if near == far => near,
            _ => panic!("{} has the bone {name} at {found:?}", self.near.mesh.name),
        }
    }

    fn stock(&self, scene: &mut Scene3) {
        for skin in [&self.near, &self.far] {
            let rest = Arc::new(skin.mesh.clone());
            scene.instances.push(MeshInstance::new(rest, [0.0; 3]));
        }
    }

    #[cfg(test)]
    fn is_light_enough(&self) {
        let [near, far] = [&self.near, &self.far].map(|skin| skin.mesh.triangle_count());
        assert!(near <= MOST_TRIANGLES_NEAR, "{near} triangles from near");
        assert!(far <= MOST_TRIANGLES_FAR, "{far} triangles from afar");
        assert!(
            far <= near,
            "{far} triangles from afar and {near} from near"
        );
        assert!(std::ptr::eq(
            self.seen_from(self.far_from_cm - 1.0),
            &self.near
        ));
        assert!(std::ptr::eq(self.seen_from(self.far_from_cm), &self.far));
    }
}

struct BodyParts {
    skin: Detailed,
    image: Arc<Image>,
    head: usize,
    walk: usize,
    low: usize,
    hunt: usize,
    stand: usize,
    listen: usize,
    attack: usize,
}

impl BodyParts {
    fn dress(&self, scene: &mut Scene3) {
        for (name, shine) in [
            material("stooper_skin", 0.10, 0.42),
            material("stooper_wet", 0.65, 0.78),
        ] {
            scene.textures.insert(name.clone(), self.image.clone());
            scene.materials.insert(name, shine);
        }
    }

    fn stepping(&self, clip: usize, along: f64, weight: f64) -> Layer {
        Layer {
            clip,
            seconds: along as f32 * self.skin.near.seconds(clip),
            weight: weight as f32,
        }
    }

    fn breathing(&self, clip: usize, ticks: f64, weight: f64) -> Layer {
        let length = f64::from(self.skin.near.seconds(clip));
        self.stepping(
            clip,
            (ticks / TICKS_A_SECOND / length).rem_euclid(1.0),
            weight,
        )
    }
}

fn body_parts() -> &'static BodyParts {
    static PARTS: OnceLock<BodyParts> = OnceLock::new();
    PARTS.get_or_init(|| {
        let name = format!("{MESH_PREFIX}stooper");
        let relief = shared::png(
            "stooper normal",
            include_bytes!("../../../assets/gen/creatures/stooper_normal.png"),
        );
        let skin = Detailed::read(
            &name,
            include_bytes!("../../../assets/gen/creatures/stooper.glb"),
            include_bytes!("../../../assets/gen/creatures/stooper_far.glb"),
            &relief,
            STOOPER_FAR_FROM_CM,
        );
        let clip = |name| skin.clip(name);
        BodyParts {
            image: shared::png(
                "stooper skin",
                include_bytes!("../../../assets/gen/creatures/stooper_skin.png"),
            ),
            head: skin.bone("head"),
            walk: clip("walk"),
            low: clip("low"),
            hunt: clip("hunt"),
            stand: clip("stand"),
            listen: clip("listen"),
            attack: clip("attack"),
            skin,
        }
    })
}

fn put_relief(mesh: &mut Mesh, relief: &Arc<Image>) {
    for primitive in &mut mesh.primitives {
        primitive.normal_map = Some(NormalMap {
            image: relief.clone(),
            scale: 1.0,
            tangents: vertex_tangents(
                &primitive.positions,
                &primitive.normals,
                &primitive.uvs,
                &primitive.indices,
            ),
        });
    }
}

fn material(name: &str, specular: f32, power: f32) -> (String, Material) {
    let shine = Material {
        specular: [specular; 3],
        specular_power: power,
        ..Material::MATTE
    };
    (name.to_string(), shine)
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
        Gait::from_body(body)
    }

    fn top(mesh: &Mesh) -> f32 {
        mesh.bounds().unwrap().1[2]
    }

    #[test]
    fn a_planted_foot_stays_put_while_the_body_walks_over_it() {
        let parts = body_parts();
        for (name, hunt, low) in [("walk", 0.0, 0.0), ("low", 0.0, 1.0), ("hunt", 1.0, 0.0)] {
            for (foot, ahead) in [("foot_l", 0.0), ("foot_r", 0.5)] {
                let bone = parts.skin.near.bone(foot).unwrap();
                let world = |walked: f64| {
                    let mut body = standing(0.0).current;
                    body.stride(walked);
                    (body.hunt, body.low) = (hunt, low);
                    walked + f64::from(parts.skin.near.bone_at(&body.layers(), bone)[0])
                };
                let from = CYCLE_CM * (1.0 - ahead);
                let places: Vec<f64> = (1..12)
                    .map(|part| world(from + f64::from(part) / 12.0 * 0.4 * CYCLE_CM))
                    .collect();
                let slid = places.iter().map(|at| (at - places[0]).abs());
                assert!(slid.fold(0.0, f64::max) < 6.0, "{name} {foot} {places:?}");
            }
        }
    }

    #[test]
    fn it_walks_under_the_lintels_and_bends_further_under_a_sagging_roof() {
        let mut body = standing(0.0).current;
        let mut heights = [0.0f32; 3];
        for step in 0..16 {
            body.stride(CYCLE_CM * f64::from(step) / 16.0);
            for (height, (hunt, low)) in
                heights.iter_mut().zip([(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)])
            {
                (body.hunt, body.low) = (hunt, low);
                *height = height.max(top(&body_parts().skin.near.posed(&body.layers())));
            }
        }
        let [walk, hunt, low] = heights;
        assert!(
            walk < 193.0 && hunt < 193.0 && low < walk - 15.0,
            "{heights:?}"
        );
    }

    fn quickest(ticks: usize, script: impl Fn(usize, &mut Body)) -> (f32, usize) {
        let mut gait = standing(0.0);
        let mut truth = gait.current;
        let mut before = body_parts().skin.near.posed(&gait.current.layers());
        let mut quickest = (0.0, 0);
        for tick in 0..ticks {
            truth.time += 1.0;
            script(tick, &mut truth);
            gait.follow(truth, false, false);
            let after = body_parts().skin.near.posed(&gait.current.layers());
            let farthest = before
                .primitives
                .iter()
                .zip(&after.primitives)
                .flat_map(|(a, b)| a.positions.iter().zip(&b.positions))
                .map(|(a, b)| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt())
                .fold(0.0, f32::max);
            if farthest > quickest.0 {
                quickest = (farthest, tick);
            }
            before = after;
        }
        quickest
    }

    #[test]
    fn poses_change_little_from_one_tick_to_the_next() {
        let quickest = quickest(400, |tick, truth| {
            truth.listen = flag((100..200).contains(&tick));
            truth.hunt = flag(tick > 260);
            truth.low = flag((40..80).contains(&tick));
            if !(100..200).contains(&tick) {
                truth.at[0] += if tick > 260 { 4.0 } else { 2.0 };
            }
        });
        assert!(quickest.0 < 16.0, "{quickest:?}");
    }

    #[test]
    fn a_roof_bends_it_without_a_jump_whatever_it_was_doing() {
        let from = [("walk", 0.0, 0.0), ("hunt", 1.0, 0.0), ("listen", 0.0, 1.0)];
        let speeds = from.map(|(name, hunt, listen)| {
            let quickest = quickest(300, |tick, truth| {
                let burdened = (100..190).contains(&tick);
                let free = tick < 100;
                truth.hunt = flag(free && hunt > 0.0);
                truth.listen = flag(free && listen > 0.0 || tick >= 190);
                truth.burden = flag(burdened);
                truth.low = flag(burdened);
                truth.strain = flag((130..150).contains(&tick));
                if free && listen == 0.0 {
                    truth.at[0] += 2.0 + 2.0 * hunt;
                } else if (150..190).contains(&tick) {
                    truth.at[0] -= 4.0;
                }
            });
            (name, quickest)
        });
        assert!(speeds.iter().all(|(_, (cm, _))| *cm < 20.0), "{speeds:?}");
    }

    #[test]
    fn a_roof_bows_it_and_it_backs_out_without_turning_round() {
        let mut gait = standing(0.0);
        let mut truth = gait.current;
        (truth.burden, truth.low) = (1.0, 1.0);
        let tall = top(&body_parts().skin.near.posed(&gait.current.layers()));
        for _ in 0..60 {
            truth.time += 1.0;
            gait.follow(truth, false, false);
        }
        let bowed = top(&body_parts().skin.near.posed(&gait.current.layers()));
        assert!(bowed < tall - 5.0, "{bowed} under {tall}");
        let walked = gait.current.walked;
        for _ in 0..40 {
            truth.at[0] -= 4.0;
            gait.follow(truth, false, false);
        }
        assert_eq!(gait.current.heading, 0.0);
        assert!((gait.current.walked - (walked - 160.0)).abs() < 1e-6);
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
    fn the_monster_is_light_and_lighter_from_afar() {
        body_parts().skin.is_light_enough();
    }

    #[test]
    fn the_far_mesh_stands_as_the_near_one_does() {
        let Detailed { near, far, .. } = &body_parts().skin;
        let layers = standing(0.0).current.layers();
        let head = body_parts().head;
        assert_eq!(near.bone_at(&layers, head), far.bone_at(&layers, head));
        let [tall, short] = [near, far].map(|skin| top(&skin.posed(&layers)));
        assert!((tall - short).abs() < 3.0, "{tall} and {short}");
    }
}
