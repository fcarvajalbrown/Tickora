use std::f32::consts::{PI, TAU};
use std::sync::{Arc, LazyLock};

use tickora_assets::AssetSet;
use tickora_render::{
    Drawn, Mesh, MeshInstance, PerspectiveCamera, PointLight, Primitive, Rotator, Scene3,
};

const BEHIND: [u8; 4] = [62, 62, 66, 255];
const BAR_WIDE: f32 = 0.4;
const BAR_HIGH: f32 = 6.0;
const BARS_ASIDE: i32 = 2;
const BEFORE_A_MIRROR: f64 = 9.0;
const BESIDE_A_MIRROR: f64 = -7.5;
const BAR_COLOR: [f32; 4] = [0.5, 0.36, 0.2, 1.0];
const HALF_SIDE_CM: f32 = 50.0;
const AROUND: usize = 48;
const DOWN: usize = 24;
const SQUARES: usize = 12;
const REPEATS_AROUND: f32 = 2.0;
const PAINTS: [[u8; 4]; 3] = [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]];
pub const RADIUS_CM: f64 = 50.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Sample {
    #[default]
    Ball,
    Wall,
}

impl Sample {
    pub const ALL: [Sample; 2] = [Sample::Ball, Sample::Wall];

    pub fn name(self) -> &'static str {
        match self {
            Sample::Ball => "Ball",
            Sample::Wall => "Wall",
        }
    }

    pub fn wearing(self, set: &AssetSet, material: &str) -> Arc<Mesh> {
        static BALLS: LazyLock<[Arc<Mesh>; 2]> =
            LazyLock::new(|| [false, true].map(|painted| Arc::new(ball(painted))));
        static WALLS: LazyLock<[Arc<Mesh>; 2]> =
            LazyLock::new(|| [false, true].map(|painted| Arc::new(wall(painted))));
        let own = set.materials.get(material);
        let is_layered = own.is_some_and(|own| own.drawn == Drawn::Layers);
        let both = match self {
            Sample::Ball => &BALLS,
            Sample::Wall => &WALLS,
        };
        set.dressed(&both[usize::from(is_layered)], material)
    }
}

fn painted(share: f32) -> [u8; 4] {
    let last = PAINTS.len() - 1;
    let along = share.clamp(0.0, 1.0) * last as f32;
    let first = (along as usize).min(last - 1);
    let mix = along - first as f32;
    let (one, other) = (PAINTS[first], PAINTS[first + 1]);
    [0, 1, 2, 3].map(|at| {
        let (one, other) = (f32::from(one[at]), f32::from(other[at]));
        (one + (other - one) * mix).round() as u8
    })
}

fn sheet(
    name: &str,
    columns: usize,
    rows: usize,
    is_painted: bool,
    corner: impl Fn(f32, f32) -> ([f32; 3], [f32; 3], [f32; 2]),
) -> Mesh {
    let mut part = Primitive {
        material: name.to_string(),
        base_color: [1.0; 4],
        positions: Vec::new(),
        normals: Vec::new(),
        uvs: Vec::new(),
        colors: Vec::new(),
        indices: Vec::new(),
        normal_map: None,
    };
    for row in 0..=rows {
        for column in 0..=columns {
            let across = column as f32 / columns as f32;
            let down = row as f32 / rows as f32;
            let (position, normal, uv) = corner(across, down);
            part.positions.push(position);
            part.normals.push(normal);
            part.uvs.push(uv);
            if is_painted {
                part.colors.push(painted(down));
            }
        }
    }
    let side = columns as u32 + 1;
    for row in 0..rows as u32 {
        for column in 0..columns as u32 {
            let first = row * side + column;
            let below = first + side;
            part.indices
                .extend([first, below, first + 1, first + 1, below, below + 1]);
        }
    }
    Mesh {
        name: name.to_string(),
        primitives: vec![part],
    }
}

fn ball(is_painted: bool) -> Mesh {
    sheet("ball", AROUND, DOWN, is_painted, |across, down| {
        let (round, tilt) = (across * TAU, down * PI);
        let out = [
            tilt.sin() * round.cos(),
            tilt.sin() * round.sin(),
            tilt.cos(),
        ];
        let uv = [across * REPEATS_AROUND, down];
        (out.map(|part| part * HALF_SIDE_CM), out, uv)
    })
}

fn wall(is_painted: bool) -> Mesh {
    sheet("wall", SQUARES, SQUARES, is_painted, |across, down| {
        let at = |share: f32| (share * 2.0 - 1.0) * HALF_SIDE_CM;
        let position = [0.0, at(across), -at(down)];
        (position, [-1.0, 0.0, 0.0], [across, down])
    })
}

pub(crate) fn lit_scene(camera: PerspectiveCamera, turn: Rotator, radius: f64) -> Scene3 {
    let [forward, right, up] = turn.axes();
    let mut scene = Scene3::new(camera);
    scene.background = BEHIND;
    scene.ambient = [0.7; 3];
    for (beside, above, intensity) in [(-1.6, 2.2, 5.0), (2.4, 0.6, 2.0)] {
        let location = [0, 1, 2]
            .map(|axis| radius * (right[axis] * beside + up[axis] * above - forward[axis] * 2.4));
        scene.lights.push(PointLight {
            affected_by_ssao: false,
            location,
            color: [1.0; 3],
            intensity,
            attenuation_radius: radius * 12.0,
            falloff_pow: 1.0,
            specular_color: None,
            cast_specular: true,
        });
    }
    scene
}

fn bar() -> Mesh {
    sheet("bar", 1, 1, false, |across, down| {
        let position = [0.0, (across - 0.5) * BAR_WIDE, (0.5 - down) * BAR_HIGH];
        (position, [-1.0, 0.0, 0.0], [across, down])
    })
}

pub(crate) fn stand_bars_for_glass(scene: &mut Scene3, turn: Rotator, radius: f64) {
    static BAR: LazyLock<Arc<Mesh>> = LazyLock::new(|| Arc::new(bar()));
    let parts = scene.instances.iter().flat_map(|it| &it.mesh.primitives);
    let mut drawn = parts.map(|part| scene.material(&part.material).drawn);
    let Some((ahead, beside)) = drawn.find_map(|drawn| match drawn {
        Drawn::Glass => Some((2.0, 0.0)),
        Drawn::Mirror => Some((-BEFORE_A_MIRROR, BESIDE_A_MIRROR)),
        Drawn::Solid | Drawn::CutOut | Drawn::Layers => None,
    }) else {
        return;
    };
    let [forward, right, _] = turn.axes();
    for place in -BARS_ASIDE..=BARS_ASIDE {
        let aside = (f64::from(place) * 2.0 * f64::from(BAR_WIDE) + beside) * radius;
        let at = [0, 1, 2].map(|axis| forward[axis] * radius * ahead + right[axis] * aside);
        let mut bar = MeshInstance::new(BAR.clone(), at);
        bar.rotation = turn;
        bar.scale = radius * ahead.signum();
        bar.color = Some(BAR_COLOR);
        scene.instances.push(bar);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tickora_render::Material;

    #[test]
    fn bars_stand_behind_glass_and_before_a_mirror_and_nowhere_else() {
        let turn = Rotator::default();
        let camera = PerspectiveCamera::new([-300.0, 0.0, 0.0], turn, 40.0).unwrap();
        let count = |material: Material| {
            let mut scene = lit_scene(camera, turn, RADIUS_CM);
            let ball = Sample::Ball.wearing(&AssetSet::default(), "thing");
            scene.instances = vec![MeshInstance::new(ball, [0.0; 3])];
            scene.materials.insert("thing".to_string(), material);
            stand_bars_for_glass(&mut scene, turn, RADIUS_CM);
            scene.instances.len()
        };
        assert_eq!(count(Material::MATTE), 1);
        assert_eq!(count(Material::glass(0.9)), 6);
        assert_eq!(count(Material::mirror(0.9)), 6);
    }

    #[test]
    fn the_ball_and_the_wall_face_outward_and_fill_a_metre() {
        for sample in Sample::ALL {
            let mesh = sample.wearing(&AssetSet::default(), "rock");
            let (low, high) = mesh.bounds().unwrap();
            assert!((high[1] - low[1] - 100.0).abs() < 0.1, "{sample:?}");
            assert!((high[2] - low[2] - 100.0).abs() < 0.1, "{sample:?}");
            assert_eq!(mesh.primitives[0].material, "rock");
            assert!(!mesh.primitives[0].is_painted());
        }
        assert_eq!(painted(0.0), PAINTS[0]);
        assert_eq!(painted(0.5), PAINTS[1]);
        assert_eq!(painted(1.0), PAINTS[2]);
    }
}
