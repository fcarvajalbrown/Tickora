use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, OnceLock};

use tickora_render::mesh::{NormalMap, vertex_tangents};
use tickora_render::{Image, Material, Mesh, MeshInstance, Primitive, Scene3};

use super::{Body, Joint, Vector, beam_on, flare, material, mix, rim};
use crate::shared;

pub const SWITCH: &str = "TICKORA_CREATURE";
const STEP_CM: f64 = 75.0;
const EYE_CATCHES_LIGHT: [f32; 4] = [0.95, 0.92, 0.80, 1.0];
const ASKED: u8 = 0;
const NONE: u8 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Idea {
    Stooper,
    Hide,
    Mare,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    Stand,
    Walk,
    Search,
    Attack,
    Shy,
}

static CHOSEN: AtomicU8 = AtomicU8::new(ASKED);

impl Idea {
    pub const ALL: [Idea; 3] = [Idea::Stooper, Idea::Hide, Idea::Mare];

    pub fn name(self) -> &'static str {
        match self {
            Idea::Stooper => "stooper",
            Idea::Hide => "hide",
            Idea::Mare => "mare",
        }
    }

    pub fn named(name: &str) -> Option<Idea> {
        Idea::ALL.into_iter().find(|idea| idea.name() == name)
    }

    fn face(self) -> Vector {
        match self {
            Idea::Stooper => [95.0, 0.0, 150.0],
            Idea::Hide => [10.0, 0.0, 145.0],
            Idea::Mare => [130.0, -10.0, 155.0],
        }
    }

    fn lunge_back_cm(self) -> f64 {
        match self {
            Idea::Stooper => 26.0,
            Idea::Hide => 0.0,
            Idea::Mare => 78.0,
        }
    }
}

pub fn choose(idea: Option<Idea>) {
    let code = match idea {
        None => NONE,
        Some(idea) => idea as u8 + 2,
    };
    CHOSEN.store(code, Ordering::Relaxed);
}

pub fn chosen() -> Option<Idea> {
    if CHOSEN.load(Ordering::Relaxed) == ASKED {
        choose(
            std::env::var(SWITCH)
                .ok()
                .and_then(|name| Idea::named(&name)),
        );
    }
    let code = CHOSEN.load(Ordering::Relaxed);
    Idea::ALL.into_iter().find(|idea| *idea as u8 + 2 == code)
}

pub fn pose_of(body: &Body) -> Pose {
    let still = (0..4).all(|paw| {
        let home = body.home(paw);
        (home[0] - body.paws[paw][0]).hypot(home[1] - body.paws[paw][1]) < 4.0
    });
    if body.lunge > 0.5 {
        Pose::Attack
    } else if !still {
        Pose::Walk
    } else if body.listen > 0.5 {
        Pose::Search
    } else {
        Pose::Stand
    }
}

pub fn appear(scene: &mut Scene3, body: &Body, idea: Idea) {
    show(scene, body, idea, pose_of(body));
}

pub fn show(scene: &mut Scene3, body: &Body, idea: Idea, pose: Pose) {
    let (shine, distance) = beam_on(scene, [body.at[0], body.at[1], 135.0]);
    let look = &looks()[idea as usize];
    for name in look.materials() {
        scene.textures.insert(name.0.clone(), look.skin.clone());
        scene.materials.insert(name.0, name.1);
    }
    let back = mix(0.0, idea.lunge_back_cm(), body.lunge);
    let root = Joint::ground(body.at, body.heading).child([-back, 0.0, 0.0]);
    let left = pose == Pose::Walk && (body.walked / STEP_CM).rem_euclid(2.0) >= 1.0;
    let mesh = &look.poses[pose as usize][usize::from(left)];
    let mut instance = MeshInstance::new(mesh.clone(), root.origin);
    instance.rotation = root.rotation();
    scene.instances.push(instance);
    rim(scene, body.at, shine, distance);
    if body.flare > 0.0 {
        flare(scene, root.child(idea.face()), body.flare);
    }
}

pub(super) fn owns(mesh: &Arc<Mesh>) -> bool {
    looks()
        .iter()
        .flat_map(|look| look.poses.iter().flatten())
        .any(|own| Arc::ptr_eq(own, mesh))
}

struct Look {
    idea: Idea,
    skin: Arc<Image>,
    poses: [[Arc<Mesh>; 2]; 5],
}

impl Look {
    fn materials(&self) -> Vec<(String, Material)> {
        let of = |part: &str, specular, power| {
            material(&format!("{}_{part}", self.idea.name()), specular, power)
        };
        match self.idea {
            Idea::Stooper => vec![of("skin", 0.10, 0.42), of("wet", 0.65, 0.78)],
            Idea::Hide => vec![
                of("skin", 0.34, 0.62),
                of("belly", 0.20, 0.60),
                of("wet", 0.75, 0.80),
            ],
            Idea::Mare => vec![
                of("skin", 0.12, 0.48),
                of("wet", 0.60, 0.76),
                of("eye", 0.90, 0.85),
            ],
        }
    }
}

macro_rules! file {
    ($name:literal, $part:literal) => {
        include_bytes!(concat!("../../../../assets/gen/creatures/", $name, $part))
    };
}

macro_rules! look {
    ($idea:expr, $name:literal) => {
        Look::load(
            $idea,
            file!($name, "_skin.png"),
            file!($name, "_normal.png"),
            [
                file!($name, "_stand.glb"),
                file!($name, "_walk.glb"),
                file!($name, "_search.glb"),
                file!($name, "_attack.glb"),
                file!($name, "_shy.glb"),
            ],
        )
    };
}

impl Look {
    fn load(idea: Idea, skin: &[u8], normal: &[u8], poses: [&[u8]; 5]) -> Look {
        let relief = shared::png("creature normal", normal);
        Look {
            idea,
            skin: shared::png("creature skin", skin),
            poses: poses.map(|bytes| {
                let mesh = Mesh::from_glb(idea.name(), bytes)
                    .unwrap_or_else(|e| panic!("embedded {}: {e}", idea.name()));
                [false, true].map(|mirrored| Arc::new(dressed(&mesh, &relief, mirrored)))
            }),
        }
    }
}

fn dressed(mesh: &Mesh, relief: &Arc<Image>, mirrored: bool) -> Mesh {
    let mut mesh = mesh.clone();
    for primitive in &mut mesh.primitives {
        if mirrored {
            mirror(primitive);
        }
        if primitive.material.ends_with("_eye") {
            primitive.base_color = EYE_CATCHES_LIGHT;
        }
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
    mesh
}

fn mirror(primitive: &mut Primitive) {
    for point in primitive.positions.iter_mut().chain(&mut primitive.normals) {
        point[1] = -point[1];
    }
    for triangle in primitive.indices.chunks_mut(3) {
        triangle.swap(1, 2);
    }
}

fn looks() -> &'static [Look; 3] {
    static LOOKS: OnceLock<[Look; 3]> = OnceLock::new();
    LOOKS.get_or_init(|| {
        [
            look!(Idea::Stooper, "stooper"),
            look!(Idea::Hide, "hide"),
            look!(Idea::Mare, "mare"),
        ]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOF_CM: f32 = 215.0;
    const HALF_GALLERY_CM: f32 = 125.0;

    #[test]
    fn every_pose_fits_the_gallery_and_the_triangle_budget() {
        for look in looks() {
            for (pose, [mesh, _]) in look.poses.iter().enumerate() {
                let name = look.idea.name();
                assert!(mesh.triangle_count() <= 6_000, "{name} {pose}");
                let (low, high) = mesh.bounds().unwrap();
                assert!(
                    low[2] > -3.0 && high[2] < ROOF_CM,
                    "{name} {pose}: {low:?} {high:?}"
                );
                assert!(
                    low[1] > -HALF_GALLERY_CM && high[1] < HALF_GALLERY_CM,
                    "{name} {pose}: {low:?} {high:?}"
                );
            }
        }
    }

    #[test]
    fn every_part_of_a_creature_has_its_material() {
        for look in looks() {
            let known: Vec<String> = look.materials().into_iter().map(|(name, _)| name).collect();
            for primitive in look
                .poses
                .iter()
                .flatten()
                .flat_map(|mesh| &mesh.primitives)
            {
                assert!(
                    known.contains(&primitive.material),
                    "{}",
                    primitive.material
                );
            }
        }
    }

    #[test]
    fn names_find_their_idea_and_nothing_else_does() {
        for idea in Idea::ALL {
            assert_eq!(Idea::named(idea.name()), Some(idea));
        }
        assert_eq!(Idea::named("rocks"), None);
    }
}
