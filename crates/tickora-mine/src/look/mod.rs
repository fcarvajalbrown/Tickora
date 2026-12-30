mod belongings;
mod boards;
pub mod bounce;
mod chalk;
pub mod dream;
mod dressing;
mod ending;
mod events;
mod gallery;
pub mod grading;
mod hung;
mod kit_wood;
mod laid;
mod marks;
mod mended;
pub(crate) mod near;
mod places;
mod real;
mod specks;
mod surface;
mod tools;

pub use bounce::Supply;
pub(crate) use gallery::sags;
pub use gallery::{Vault, roof_cm, vault};
pub use laid::SWITCH as KIT_SWITCH;
pub use places::mine_wide_again;
pub use real::{real_surface, real_surfaces};

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

use tickora_core::fx::Fx;
use tickora_render::light::{distance_falloff, glass_share, near_share, spot_cone};
use tickora_render::{
    Bloom, DrawnIn, Encode, Fog, GoboRef, Image, Material, Mesh, MeshInstance, PerspectiveCamera,
    PointLight, Post, Rotator, Sampling, Scene3, ShadowResolution, SpotLight, SpotShape, Ssao,
};

use crate::component::{FuelCan, Generator, Lamp, Player};
use crate::creature::{self, Poses};
use crate::gobo;
use crate::grid::{Grid, RUBBLE, SURFACE_CM, TILE_CM, Tile, VAULT};
use crate::hands;
use crate::objects::{self, Objects};
use crate::power::{self, Flicker};
use crate::shared;
use crate::sim::Mine;

pub const EYE_HEIGHT_CM: f64 = 170.0;
pub const FOV: f64 = 80.0;
pub const DRAW_DISTANCE_CM: f64 = 3_600.0;
pub const MAX_LIT_LAMPS: usize = 9;
pub const SHADOWED_LAMPS: usize = 5;
pub const SAMPLING: Sampling = Sampling::Trilinear { anisotropy: 8 };

const EXPOSURE: f32 = 0.75;
const WHITE_POINT: f32 = 1.137;
const AMBIENT: [f32; 3] = [0.0, 0.0, 0.0];
const FOG: Fog = Fog {
    start: 250.0,
    end: 2_200.0,
    density: 0.85,
    falloff_exp: 1.0,
    height_base: 40.0,
    height_falloff: 0.25,
    color: [0.006, 0.004, 0.0015],
};
pub const CONTACT_SHADOWS: Ssao = Ssao {
    strength: 3.0,
    radius: 150.0,
};
const POST: Post = Post {
    bloom: Bloom {
        strength: 2.0,
        threshold: 1.95,
        width: 1.5,
        tint: [1.0, 0.95, 0.86],
    },
    grain: 0.08,
    vignette: 0.5,
    saturation: 0.95,
    mirrors: tickora_render::Mirrors::SHOWN,
    haze: tickora_render::Haze::PLAIN,
    cool_shadows: 0.0,
    smooth_edges: false,
    encode: Encode::Srgb,
};
const TILE: f64 = TILE_CM as f64;
const SIGHT_STEP_CM: f64 = 20.0;
const NARROWEST_ASPECT: f64 = 1.25;
const FRAME_OVERHANG_CM: f64 = 30.0;
const YARD_OVERHANG_CM: f64 = 250.0;
const MONSTER_OVERHANG_CM: f64 = 260.0;
const ALCOVE_CM: f64 = 100.0;
const BELOW_FLOOR_CM: f64 = -30.0;
const GALLERY_TOP_CM: f64 = 280.0;
const YARD_TOP_CM: f64 = 1_060.0;
const YARD_FOOT_CM: f64 = 440.0;

const LAMP_DROP_CM: f64 = 27.0;
const LAMP_COLOUR: [f32; 3] = [1.0, 0.92, 0.72];
const LAMP_INTENSITY: f32 = 10.0;
const LAMP_RADIUS_CM: f64 = 500.0;
const LAMP_FALLOFF: f32 = 0.5;
const LAMP_FOV: f64 = 135.0;
const LAMP_CONE_FALLOFF: f32 = 0.5;
const LAMP_HAZE: f32 = 0.0018;
const LAMP_SHADOW_SLOPE: f32 = 4.0;
const LAMP_SHADOW_SIDES: [ShadowResolution; 3] = [
    ShadowResolution::High,
    ShadowResolution::Medium,
    ShadowResolution::Low,
];
const LAMP_SHADOW_REACH_CM: f64 = 1_800.0;
const LAMP_SHADOW_FADE_FROM_CM: f64 = 1_400.0;
const GLOW_DROP_CM: f64 = 31.0;
const GLOW_INTENSITY: f32 = 0.3;
const GLOW_RADIUS_CM: f64 = 400.0;
const GLOW_FALLOFF: f32 = 1.5;
const GLASS_IN_A_BEAM: f32 = 10.0;
const DEAD_GLASS: f32 = 0.25;
const DEAD_GLASS_GLINT: [f32; 3] = [5.0, 4.2, 3.0];
const GLINT_REACH_CM: f64 = 3_600.0;
const SHADED_BULB: f64 = 0.4;
const SHADED_BULB_DROP_CM: f64 = 12.0;
const NEAR_BULB: f32 = 0.4;
const HOUSING_DROP_CM: f64 = 19.0;
const HOUSING_INTENSITY: f32 = 3.0;
const HOUSING_FALLOFF: f32 = 2.6;
const WARM_ROUND_A_DISH: f32 = 8.0;
const WARM_ROUND_A_DISH_CM: f64 = 170.0;
const WARM_WITHIN_CM: f64 = 250.0;
const WARM_ENDS_CM: f64 = 420.0;
const HOUSING_RADIUS_CM: f64 = 22.0;
const FILL_OVER_FLOOR_CM: f64 = 110.0;
const FILL_INTENSITY: f32 = 0.8;
pub const FILL_RADIUS_CM: f64 = 330.0;
const FILL_FALLOFF: f32 = 1.7;
const FILLED_LAMPS: usize = 4;
const DUSTY_LAMPS: usize = 1;
pub const EYE_COLOUR: [f32; 3] = [0.8, 0.62, 0.42];
const EYE_INTENSITY: f32 = 0.09;
const EYE_RADIUS_CM: f64 = 550.0;
pub const NIGHT_COLOUR: [f32; 3] = [0.38, 0.6, 1.0];
const NIGHT_INTENSITY: f32 = 0.35;
const NIGHT_FALLOFF: f32 = 1.5;
const LAMPLIGHT_CM: f64 = 450.0;
const LAMPLIGHT_ENDS_CM: f64 = 600.0;
const OPENING_RADIUS_CM: f64 = 210.0;
const OPENING_HIGH_CM: f64 = 150.0;
const OPENING_FROM_CM: f64 = 200.0;
const OPENING_FULL_CM: f64 = 450.0;
const OPENING_FADES_CM: f64 = 1_800.0;
const OPENING_ENDS_CM: f64 = 2_400.0;

const LANTERN: Lantern = Lantern {
    shut_colour: [1.0, 0.73, 0.43],
    shut_intensity: 2.5,
    shut_radius_cm: 1_300.0,
    shut_round_intensity: 0.6,
    shut_round_radius_cm: 400.0,
    open_colour: [1.0, 0.68, 0.4],
    open_intensity: 52.0,
    open_radius_cm: 900.0,
    open_round_intensity: 1.9,
    open_round_radius_cm: 450.0,
    open_round_falloff: 1.0,
    open_round_shine: 0.0,
    falloff: 0.5,
    round_falloff: 2.0,
    open_falloff: 5.0,
    open_near_soft_cm: 105.0,
    open_fov: 150.0,
    open_cone_falloff: 2.4,
    open_dip: 20.0,
    open_shadow_slope: 4.0,
    open_at_the_flame: true,
    occluded: true,
};
const ARM_FROM_EYE_CM: [f64; 3] = [13.0, -6.0, -8.0];
const ARM_LIGHT: f32 = 4.5;
const ARM_LIGHT_OPEN: f32 = 0.5;
const ARM_LIGHT_MOST: f32 = 0.6;
const ARM_LEAK: f32 = 0.15;
const ARM_LEAK_OPEN: f32 = 0.8;
const ARM_LIGHT_AWAY_CM: [f64; 3] = [6.0, 6.0, 6.0];
const ARM_LIGHT_RADIUS_CM: f64 = 30.0;
const ARM_LIGHT_REACH_CM: f64 = 700.0;
const TORCH_AIM_CM: f64 = 700.0;
const TORCH_FOV: f64 = 53.0;
const TORCH_GOBO: &str = "torch";
const MUTED: [(&str, i32); 1] = [("timber", 100)];
const TORCH_HAZE: f64 = 0.0004;

struct Lantern {
    shut_colour: [f32; 3],
    shut_intensity: f64,
    shut_radius_cm: f64,
    shut_round_intensity: f64,
    shut_round_radius_cm: f64,
    open_colour: [f32; 3],
    open_intensity: f64,
    open_radius_cm: f64,
    open_round_intensity: f64,
    open_round_radius_cm: f64,
    open_round_falloff: f32,
    open_round_shine: f32,
    falloff: f32,
    round_falloff: f32,
    open_falloff: f32,
    open_near_soft_cm: f64,
    open_fov: f64,
    open_cone_falloff: f64,
    open_dip: f64,
    open_shadow_slope: f32,
    open_at_the_flame: bool,
    occluded: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub location: [f64; 3],
    pub yaw: f64,
    pub pitch: f64,
}

impl Eye {
    pub fn camera(self) -> PerspectiveCamera {
        PerspectiveCamera::new(self.location, Rotator::new(self.pitch, self.yaw, 0.0), FOV)
            .expect("the player's eye is a valid camera")
    }
}

pub fn eye_at(grid: &Grid, (row, column): (f64, f64), yaw: f64, pitch: f64) -> Eye {
    let x = (f64::from(grid.origin_row()) + 0.5 - row) * f64::from(TILE_CM);
    let y = (column + 0.5) * f64::from(TILE_CM);
    let floor = grid.floor_height(Fx::from_int(x as i32), Fx::from_int(y as i32));
    Eye {
        location: [x, y, floor.to_f64() + EYE_HEIGHT_CM],
        yaw,
        pitch,
    }
}

pub fn eye(mine: &Mine) -> Eye {
    if let Some(asleep) = mine.dream() {
        return dream::eye(asleep);
    }
    let at = mine.location(mine.player());
    let player: &Player = mine.get(mine.player());
    Eye {
        location: [at.x.to_f64(), at.y.to_f64(), at.z.to_f64() + EYE_HEIGHT_CM],
        yaw: f64::from(player.yaw) / 100.0,
        pitch: f64::from(player.pitch) / 100.0,
    }
}

pub fn scene3(mine: &Mine, tick: u64, eye: Eye) -> Scene3 {
    let generator: &Generator = mine.get(mine.generator());
    scene3_supplied(mine, tick, eye, Supply::of(generator.running))
}

pub fn scene3_supplied(mine: &Mine, tick: u64, eye: Eye, supply: Supply) -> Scene3 {
    scene3_with(mine, tick, eye, supply, Poses::Drawn)
}

pub fn scene3_to_repose(mine: &Mine, tick: u64, eye: Eye, supply: Supply) -> Scene3 {
    scene3_with(mine, tick, eye, supply, Poses::LeftToTheCaller)
}

fn scene3_with(mine: &Mine, tick: u64, eye: Eye, supply: Supply, poses: Poses) -> Scene3 {
    if let Some(asleep) = mine.dream() {
        return dream::scene(asleep, tick, eye, poses);
    }
    let generator: &Generator = mine.get(mine.generator());
    let lamp: &Lamp = mine.get(mine.player());
    let eye = events::shaken(mine, tick, eye);
    staged_with(mine, tick, eye, *generator, lamp.on, supply, poses)
}

pub fn staged(mine: &Mine, tick: u64, eye: Eye, generator: Generator, lamp_on: bool) -> Scene3 {
    let supply = Supply::of(generator.running);
    staged_supplied(mine, tick, eye, generator, lamp_on, supply)
}

pub fn staged_supplied(
    mine: &Mine,
    tick: u64,
    eye: Eye,
    machine: Generator,
    lamp_on: bool,
    supply: Supply,
) -> Scene3 {
    staged_with(mine, tick, eye, machine, lamp_on, supply, Poses::Drawn)
}

fn staged_with(
    mine: &Mine,
    tick: u64,
    eye: Eye,
    machine: Generator,
    lamp_on: bool,
    supply: Supply,
    poses: Poses,
) -> Scene3 {
    let generator = Generator {
        running: supply.part() > 0.0,
        ..machine
    };
    let assets = assets();
    let lamp_on = lamp_on && mine.has_lamp();
    let seen = tiles_shown_from(mine.grid(), eye);
    let mut frame = Frame {
        assets,
        mine,
        eye,
        sight: Sight::of(eye),
        supply: supply.part(),
        instances: Vec::new(),
        lights: Vec::new(),
        spots: Vec::new(),
    };
    let lamps = lamps_by_distance(mine.grid(), &seen, eye);
    let casting = casting_lamps(mine.grid(), eye, &lamps, generator);
    let mut shown = Vec::new();
    for tile in mine.grid().tiles() {
        let in_view = seen.contains(&tile) && in_view(mine.grid(), &frame.sight, tile);
        if in_view {
            shown.push(tile);
        }
        let rubble = mine.grid().has_mark(tile, RUBBLE);
        if !rubble && (in_view || shades(mine.grid(), &casting, tile)) {
            frame.tunnel(tile);
            frame.dressing(tile, in_view);
        }
        if in_view {
            frame.belongings(tile);
        }
    }
    frame.surface(&shown);
    frame.roofs(&seen, &shown);
    frame.torch(tick, lamp_on);
    frame.ceiling_lamps(&lamps, generator, tick);
    frame.vault(&seen, &lamps, generator, tick);
    frame.goals(&seen);
    frame.generator(&seen, machine);
    frame.lift(&seen);
    frame.cans(&seen);
    frame.tools(&seen);
    if !lamp_on || lamp_brightness(mine.lamp_charge().0) <= 0.0 {
        frame.openings(&seen);
    }
    let sight = frame.sight;
    let indirect = bounce::baked(mine.grid()).map_or_else(Default::default, |bounce| {
        bounce.indirect(mine.grid(), &seen, eye, &frame.spots, &frame.lights)
    });
    bounce::keep_the_glass(&mut frame.instances, &indirect);
    let daylight = surface::daylight(eye);
    let here = places::look_at(mine.grid(), eye);
    let outside = seen.iter().any(|tile| mine.grid().on_surface(*tile));
    let mut scene = Scene3 {
        background: if outside {
            surface::SKY
        } else {
            [0, 0, 0, 255]
        },
        ambient: surface::ambient(here.ambient, daylight),
        exposure: here.exposure,
        white_point: WHITE_POINT,
        instances: frame.instances,
        lights: frame.lights,
        spots: frame.spots,
        textures: assets.textures.clone(),
        gobos: assets.gobos.clone(),
        materials: assets.materials.clone(),
        sampling: SAMPLING,
        fog: surface::fog(here.fog, daylight),
        fog_areas: events::dust(mine, &seen),
        indirect,
        post: here.post,
        effects: grading::effects(),
        ssao: CONTACT_SHADOWS,
        tick,
        ..Scene3::new(eye.camera())
    };
    laid::dress(&mut scene);
    let monster = mine.location(mine.monster());
    let lair = mine.grid().tile_at(monster.x, monster.y);
    let casting = casting_into_view(mine.grid(), casting, &shown);
    if seen.contains(&lair) && monster_shows(mine.grid(), &sight, &shown, &casting, lair) {
        let body = creature::Body::of(mine, tick, eye.location);
        match poses {
            Poses::Drawn => creature::appear(&mut scene, &body),
            Poses::LeftToTheCaller => creature::stand_in(&mut scene, &body),
        }
    }
    let hanging = creature::hide::Body::of(mine, tick, eye.location).filter(|_| {
        let at = mine.hide_location();
        seen.contains(&mine.grid().tile_at(at.x, at.y))
    });
    if let Some(body) = hanging {
        match poses {
            Poses::Drawn => creature::hide::appear(&mut scene, &body),
            Poses::LeftToTheCaller => creature::hide::stand_in(&mut scene),
        }
    }
    let passing = creature::passing::body_of(mine, tick);
    match poses {
        Poses::Drawn => creature::passing::join(&mut scene, passing),
        Poses::LeftToTheCaller => creature::passing::stand_in(&mut scene, passing),
    }
    hands::add(&mut scene, mine, tick, eye, lamp_on);
    let shut = hands::Bearer::lamp(mine).shut_part() as f32;
    if let Some(light) = arm_light(eye, &scene.spots, lamp_on, shut) {
        scene
            .lights
            .truncate(tickora_render::scene3::MAX_LIGHTS - 1);
        scene.lights.push(light);
    }
    scene
}

fn arm_light(eye: Eye, spots: &[SpotLight], lamp_on: bool, shut: f32) -> Option<PointLight> {
    let [forward, right, up] = Rotator::new(eye.pitch, eye.yaw, 0.0).axes();
    let arm: [f64; 3] = std::array::from_fn(|i| {
        eye.location[i]
            + forward[i] * ARM_FROM_EYE_CM[0]
            + right[i] * ARM_FROM_EYE_CM[1]
            + up[i] * ARM_FROM_EYE_CM[2]
    });
    let lamp = spots
        .iter()
        .filter(|spot| spot.shape == SpotShape::Square && spot.intensity > 0.0)
        .map(|spot| (apart(arm, spot.location), spot))
        .filter(|(away, spot)| *away < ARM_LIGHT_REACH_CM && share_of_its_box(spot, arm) > 0.0)
        .min_by(|(one, _), (other, _)| one.total_cmp(other));
    let (location, color, intensity) = match lamp {
        Some((away, spot)) => {
            let location = std::array::from_fn(|i| {
                arm[i]
                    + (spot.location[i] - arm[i]) / away * ARM_LIGHT_AWAY_CM[0]
                    + right[i] * ARM_LIGHT_AWAY_CM[1]
                    + up[i] * ARM_LIGHT_AWAY_CM[2]
            });
            let near = ((1.0 - away / ARM_LIGHT_REACH_CM) as f32).min(ARM_LIGHT_MOST);
            (
                location,
                spot.color,
                ARM_LIGHT
                    * near
                    * share_of_its_box(spot, arm) as f32
                    * (spot.intensity / LAMP_INTENSITY).min(1.0)
                    * (ARM_LIGHT_OPEN + (1.0 - ARM_LIGHT_OPEN) * shut),
            )
        }
        None if lamp_on => (
            std::array::from_fn(|i| {
                arm[i] + right[i] * ARM_LIGHT_AWAY_CM[1] + up[i] * ARM_LIGHT_AWAY_CM[2]
            }),
            LANTERN.shut_colour,
            ARM_LEAK_OPEN + (ARM_LEAK - ARM_LEAK_OPEN) * shut,
        ),
        None => return None,
    };
    Some(PointLight {
        location,
        color,
        intensity,
        attenuation_radius: ARM_LIGHT_RADIUS_CM,
        falloff_pow: 1.0,
        specular_color: None,
        cast_specular: false,
        affected_by_ssao: false,
        kept_in: None,
    })
}

pub fn can_show_the_monster(grid: &Grid, eye: Eye, generator: Generator) -> bool {
    let seen = tiles_shown_from(grid, eye);
    let lamps = lamps_by_distance(grid, &seen, eye);
    let sight = Sight::of(eye);
    let mut shown = seen.clone();
    shown.retain(|tile| in_view(grid, &sight, *tile));
    let casting = casting_into_view(grid, casting_lamps(grid, eye, &lamps, generator), &shown);
    seen.iter()
        .any(|&lair| !grid.on_surface(lair) && monster_shows(grid, &sight, &shown, &casting, lair))
}

fn flame_shadow(camera: &PerspectiveCamera, slope: f32) -> SpotLight {
    let mut flame = SpotLight::new(camera.location, camera.rotation);
    flame.intensity = 0.0;
    flame.cast_shadows = true;
    flame.shadow_resolution = ShadowResolution::Low;
    flame.shadow_slope_bias_mul = slope;
    flame
}

fn half_open_flame(camera: &PerspectiveCamera) -> Scene3 {
    let mut scene = Scene3::new(*camera);
    let slopes = 2..LANTERN.open_shadow_slope as u8;
    let flames = slopes.map(|slope| flame_shadow(camera, slope.into()));
    scene.spots.extend(flames);
    scene
}

pub fn read_ahead() {
    let eye = Eye {
        location: [0.0, 0.0, EYE_HEIGHT_CM],
        yaw: 0.0,
        pitch: 0.0,
    };
    stock(&mut Scene3::new(eye.camera()));
}

pub(crate) fn keep_or_add(
    known: &mut BTreeMap<String, Material>,
    more: &BTreeMap<String, Material>,
) {
    for (name, material) in more {
        known.entry(name.clone()).or_insert(*material);
    }
}

pub fn stock(scene: &mut Scene3) {
    let assets = assets();
    scene.textures.extend(assets.textures.clone());
    keep_or_add(&mut scene.materials, &assets.materials);
    let casting = scene.spots.iter_mut().filter(|spot| spot.cast_shadows);
    for spot in casting.skip(SHADOWED_LAMPS) {
        spot.cast_shadows = false;
    }
    let open = flame_shadow(&scene.camera, LANTERN.open_shadow_slope);
    scene.spots.push(open);
    let half_open = half_open_flame(&scene.camera).needs();
    scene.levels_ahead.push(half_open);
    let objects = &assets.objects;
    let mine = assets
        .gallery
        .meshes()
        .chain(assets.surface.meshes())
        .chain(assets.dressing.meshes())
        .chain(assets.belongings.meshes())
        .chain(assets.events.meshes());
    let meshes = mine.chain([
        &objects.status_lamp,
        &objects.lift,
        &objects.lift_landing,
        &objects.lift_gate,
        &objects.crank,
        &objects.crank_handle,
        &objects.prop,
        &objects.prop_set,
    ]);
    let meshes = meshes.chain(near::near().meshes());
    scene
        .instances
        .extend(meshes.map(|mesh| MeshInstance::new(mesh.clone(), [0.0; 3])));
    laid::stock(scene);
    creature::stock(scene);
    creature::hide::stock(scene);
    creature::mare::stock(scene);
    dream::stock(scene);
    hands::stock(scene);
}

struct Frame<'a> {
    assets: &'static Assets,
    mine: &'a Mine,
    eye: Eye,
    sight: Sight,
    supply: f32,
    instances: Vec<MeshInstance>,
    lights: Vec<PointLight>,
    spots: Vec<SpotLight>,
}

impl Frame<'_> {
    fn grid(&self) -> &Grid {
        self.mine.grid()
    }

    fn place(&mut self, mesh: &Arc<Mesh>, location: [f64; 3], yaw: f64) {
        let mut instance = MeshInstance::new(mesh.clone(), location);
        instance.rotation = Rotator::new(0.0, yaw, 0.0);
        self.instances.push(instance);
    }

    fn place_with_shadow(
        &mut self,
        seen: &Arc<Mesh>,
        casting: Option<&Arc<Mesh>>,
        location: [f64; 3],
        yaw: f64,
    ) {
        self.place(seen, location, yaw);
        if casting.is_some_and(|casting| Arc::ptr_eq(seen, casting)) {
            return;
        }
        if let Some(instance) = self.instances.last_mut() {
            instance.drawn_in = DrawnIn::Picture;
        }
        if let Some(casting) = casting {
            self.place(casting, location, yaw);
            if let Some(instance) = self.instances.last_mut() {
                instance.drawn_in = DrawnIn::Shadows;
            }
        }
    }

    fn glowing(&mut self, mesh: &Arc<Mesh>, location: [f64; 3], yaw: f64, color: [f32; 4]) {
        self.place(mesh, location, yaw);
        if let Some(instance) = self.instances.last_mut() {
            instance.color = Some(color);
        }
    }

    fn point(&mut self, location: [f64; 3], color: [f32; 3], intensity: f32, radius: f64) {
        self.fading(location, color, intensity, radius, 1.0);
    }

    fn fading(
        &mut self,
        location: [f64; 3],
        color: [f32; 3],
        intensity: f32,
        radius: f64,
        falloff_pow: f32,
    ) {
        self.lights.push(PointLight {
            location,
            color,
            intensity,
            attenuation_radius: radius,
            falloff_pow,
            specular_color: None,
            cast_specular: true,
            affected_by_ssao: true,
            kept_in: None,
        });
    }

    fn dark_at(&self, [x, y]: [f64; 2]) -> f32 {
        let grid = self.grid();
        let nearest = grid
            .tiles()
            .filter(|tile| grid.cell(*tile) == b'o' || laid::lamp_cm(*tile).is_some())
            .map(|tile| {
                let [lamp_x, lamp_y] = centre(grid, tile);
                (x - lamp_x).hypot(y - lamp_y)
            })
            .fold(f64::INFINITY, f64::min);
        let lit = (LAMPLIGHT_ENDS_CM - nearest) / (LAMPLIGHT_ENDS_CM - LAMPLIGHT_CM);
        1.0 - self.supply * lit.clamp(0.0, 1.0) as f32
    }

    fn sight(&mut self, share: f32) {
        self.point(
            self.eye.location,
            EYE_COLOUR,
            EYE_INTENSITY * share,
            EYE_RADIUS_CM,
        );
        if let Some(sight) = self.lights.last_mut() {
            sight.cast_specular = false;
        }
    }

    fn sight_in_the_dark(&mut self) {
        let [x, y, _] = self.eye.location;
        let dark = self.dark_at([x, y]);
        if dark < 1.0 {
            self.sight(1.0 - dark);
        }
        if dark > 0.0 {
            self.lights.push(PointLight {
                falloff_pow: NIGHT_FALLOFF,
                ..cold_light(self.eye.location, dark, EYE_RADIUS_CM)
            });
        }
    }

    fn openings(&mut self, seen: &[Tile]) {
        let eye = self.eye.location;
        let mut openings: Vec<(f64, PointLight)> = seen
            .iter()
            .filter(|tile| !straight(self.grid(), **tile) && !self.grid().on_surface(**tile))
            .map(|&tile| {
                let [x, y] = centre(self.grid(), tile);
                let away = (x - eye[0]).hypot(y - eye[1]);
                let share = opening_share(away) * (1.0 - self.supply);
                let place = [x, y, OPENING_HIGH_CM];
                (away, cold_light(place, share, OPENING_RADIUS_CM))
            })
            .filter(|(_, light)| light.intensity > 0.0)
            .collect();
        openings.sort_by(|(one, _), (other, _)| one.total_cmp(other));
        let room = (tickora_render::scene3::MAX_LIGHTS - 1).saturating_sub(self.lights.len());
        let shown = openings.into_iter().take(room).map(|(_, light)| light);
        self.lights.extend(shown);
    }

    fn torch(&mut self, tick: u64, on: bool) {
        let eye = self.eye;
        let charge = lamp_brightness(self.mine.lamp_charge().0);
        if !on || charge <= 0.0 {
            self.sight_in_the_dark();
            return;
        }
        self.sight(1.0);
        let (beam, glow) = beam(self.mine, tick, eye, charge, &LANTERN);
        self.spots.push(beam);
        self.lights.push(glow);
    }

    fn ceiling_lamps(&mut self, lamps: &[Tile], generator: Generator, tick: u64) {
        let assets = self.assets;
        let lantern = self.spots.first().cloned();
        for (index, &tile) in lamps.iter().enumerate() {
            let [x, y] = centre(self.grid(), tile);
            let top = lamp_top(self.grid(), tile);
            let power = if index < MAX_LIT_LAMPS {
                lamp_power(generator, tile, tick) * self.supply
            } else {
                0.0
            };
            let air = places::air(tile);
            let shaded = air.shade > 0.0;
            if in_view(self.grid(), &self.sight, tile) {
                if !shaded {
                    self.place(&assets.gallery.lamp, [x, y, top], 0.0);
                }
                let bulb = if generator.running {
                    let away = apart([x, y, top - LAMP_DROP_CM], self.eye.location);
                    let seen = if shaded { 1.0 } else { glass_share(away) };
                    let held = lantern.as_ref().map_or(0.0, |beam| {
                        lit_by(beam, [x, y, top - LAMP_DROP_CM]) * GLASS_IN_A_BEAM
                    });
                    let shine = power.max(0.05) * seen * air.bulb / (1.0 + held);
                    [120.0 * shine, 96.0 * shine, 60.0 * shine, 1.0]
                } else {
                    let at = [x, y, top - LAMP_DROP_CM];
                    let glint = lantern.as_ref().map_or(0.0, |beam| glint(beam, at)) * air.glint;
                    let [red, green, blue] = DEAD_GLASS_GLINT.map(|part| DEAD_GLASS + part * glint);
                    [red, green, blue, 1.0]
                };
                let hung = &assets.gallery.hung;
                let away = apart([x, y, top], self.eye.location);
                if shaded && away < hung::ROUND_WITHIN_CM {
                    let at = [x, y, top - SHADED_BULB_DROP_CM];
                    self.place_with_shadow(&hung.bulb, None, at, 0.0);
                    if let Some(glass) = self.instances.last_mut() {
                        let [red, green, blue, whole] = bulb;
                        let [red, green, blue] = [red, green, blue].map(|part| part * NEAR_BULB);
                        glass.color = Some([red, green, blue, whole]);
                    }
                    self.place_with_shadow(&near::near().shade_lining, None, [x, y, top], 0.0);
                    self.place_with_shadow(&near::near().shade, None, [x, y, top], 0.0);
                } else {
                    self.glowing(&assets.gallery.lamp_bulb, [x, y, top], 0.0, bulb);
                    if let Some(glass) = self.instances.last_mut().filter(|_| shaded) {
                        glass.scale = SHADED_BULB;
                        glass.location[2] -= SHADED_BULB_DROP_CM;
                    }
                }
            }
            if power <= 0.0 {
                continue;
            }
            let (mut spot, mut glow) = hung_lamp(self.grid(), tile, power);
            if shaded {
                warm_what_hangs_near(&mut glow, power, apart([x, y, top], self.eye.location));
            }
            let near = lamp_shadow(self.grid(), self.eye, tile);
            spot.shadow_fade = near;
            spot.cast_shadows = index < SHADOWED_LAMPS && spot.shadow_fade > 0.0;
            spot.shadow_resolution = LAMP_SHADOW_SIDES[index.min(LAMP_SHADOW_SIDES.len() - 1)];
            spot.haze = air.haze * haze_from_here(&air, [x, y], self.eye);
            self.spots.push(spot);
            if glow.intensity > 0.0 {
                self.lights.push(glow);
            }
            if index < DUSTY_LAMPS && apart([x, y, top], self.eye.location) < specks::REACH_CM {
                self.instances
                    .extend(specks::under([x, y, 0.0], tick, self.eye.location));
            }
            if index < FILLED_LAMPS && near > 0.0 {
                self.lights.push(PointLight {
                    location: [x, y, FILL_OVER_FLOOR_CM],
                    color: air.lamp,
                    intensity: air.fill * power * near,
                    attenuation_radius: FILL_RADIUS_CM,
                    falloff_pow: FILL_FALLOFF,
                    specular_color: None,
                    cast_specular: false,
                    affected_by_ssao: true,
                    kept_in: None,
                });
            }
        }
    }

    fn vault(&mut self, seen: &[Tile], lamps: &[Tile], generator: Generator, tick: u64) {
        let Some(foot) = self.grid().way_down() else {
            return;
        };
        let tiles = self.grid().marked(VAULT);
        if !tiles.iter().any(|tile| seen.contains(tile))
            && !self
                .grid()
                .arch()
                .is_some_and(|arch| events::beside_seen(seen, arch))
        {
            return;
        }
        let mut run: Vec<[f64; 2]> = tiles
            .iter()
            .rev()
            .map(|&tile| centre(self.grid(), tile))
            .collect();
        let mouth = run.remove(0);
        let lit = if generator.running { lamps.len() } else { 0 };
        let power = lamp_power(generator, foot, tick) * self.supply;
        let vault = gallery::vault(mouth, &run, 0.0, power, lit);
        self.instances.extend(vault.instances);
        self.lights.extend(vault.lights);
    }

    fn generator(&mut self, seen: &[Tile], generator: Generator) {
        let at = self.mine.location(self.mine.generator());
        let tile = self.grid().tile_at(at.x, at.y);
        if !seen.contains(&tile) {
            return;
        }
        let [x, y] = [at.x.to_f64(), at.y.to_f64()];
        let yaw = opening_yaw(self.grid(), tile) + 90.0;
        let away = apart([x, y, 0.0], self.eye.location);
        let objects = &self.assets.objects;
        let (parts, panel) = objects.generator([x, y], yaw, away, generator);
        self.instances.extend(parts);
        self.lights.push(panel);
    }

    fn cans(&mut self, seen: &[Tile]) {
        let mine = self.mine;
        for (entity, can) in mine.world().query::<FuelCan>() {
            if can.ticks == 0 {
                continue;
            }
            let at = mine.location(entity);
            let tile = mine.grid().tile_at(at.x, at.y);
            if seen.contains(&tile) {
                let yaw = f64::from((hash(tile, 9) % 360) as u32);
                let at = [at.x.to_f64(), at.y.to_f64(), 0.0];
                let away = apart(at, self.eye.location);
                self.place(near::near().can.seen_from(away), at, yaw);
            }
        }
    }
}

fn opening_share(away: f64) -> f32 {
    let near = (away - OPENING_FROM_CM) / (OPENING_FULL_CM - OPENING_FROM_CM);
    let far = (OPENING_ENDS_CM - away) / (OPENING_ENDS_CM - OPENING_FADES_CM);
    near.min(far).clamp(0.0, 1.0) as f32
}

fn cold_light(location: [f64; 3], share: f32, attenuation_radius: f64) -> PointLight {
    PointLight {
        location,
        color: NIGHT_COLOUR,
        intensity: NIGHT_INTENSITY * share,
        attenuation_radius,
        falloff_pow: 1.0,
        specular_color: None,
        cast_specular: false,
        affected_by_ssao: true,
        kept_in: None,
    }
}

fn apart(from: [f64; 3], to: [f64; 3]) -> f64 {
    (to[0] - from[0])
        .hypot(to[1] - from[1])
        .hypot(to[2] - from[2])
}

fn share_of_its_box(lamp: &SpotLight, at: [f64; 3]) -> f64 {
    lamp.kept_in.map_or(1.0, |lamp_box| lamp_box.share(at))
}

pub(crate) fn lit_by(beam: &SpotLight, at: [f64; 3]) -> f32 {
    let to = [0, 1, 2].map(|i| at[i] - beam.location[i]);
    let away = apart(beam.location, at).max(1.0);
    let [forward, _, _] = beam.rotation.axes();
    let cone = spot_cone(
        dot(to, forward) / away,
        beam.fov,
        f64::from(beam.spot_falloff_pow),
    );
    let reach = distance_falloff(away, beam.attenuation_radius, f64::from(beam.falloff_pow))
        * near_share(away, f64::from(beam.near_soft));
    let kept = share_of_its_box(beam, at);
    beam.intensity * (cone * reach * kept) as f32
}

fn haze_from_here(air: &places::Air, lamp: [f64; 2], eye: Eye) -> f32 {
    let away = (lamp[0] - eye.location[0]).hypot(lamp[1] - eye.location[1]);
    let curve = air.haze_by_distance;
    let Some(next) = curve.iter().position(|(at, _)| away < *at) else {
        return curve[curve.len() - 1].1;
    };
    if next == 0 {
        return curve[0].1;
    }
    let ((from, low), (to, high)) = (curve[next - 1], curve[next]);
    let part = ((away - from) / (to - from)) as f32;
    low + (high - low) * part * part * (3.0 - 2.0 * part)
}

fn glint(beam: &SpotLight, at: [f64; 3]) -> f32 {
    let to = [0, 1, 2].map(|i| at[i] - beam.location[i]);
    let away = apart(beam.location, at).max(1.0);
    let [forward, _, _] = beam.rotation.axes();
    let cone = spot_cone(
        dot(to, forward) / away,
        beam.fov,
        f64::from(beam.spot_falloff_pow),
    );
    let reach = distance_falloff(away, GLINT_REACH_CM, 1.0);
    (cone * reach) as f32 * glass_share(away)
}

fn lamp_lights([x, y, top]: [f64; 3], power: f32) -> (SpotLight, PointLight) {
    let mut spot = SpotLight::new([x, y, top - LAMP_DROP_CM], Rotator::new(-90.0, 0.0, 0.0));
    spot.color = LAMP_COLOUR;
    spot.intensity = LAMP_INTENSITY * power;
    spot.attenuation_radius = LAMP_RADIUS_CM;
    spot.falloff_pow = LAMP_FALLOFF;
    spot.fov = LAMP_FOV;
    spot.spot_falloff_pow = LAMP_CONE_FALLOFF;
    spot.shape = SpotShape::Square;
    spot.affected_by_ssao = true;
    let glow = PointLight {
        location: [x, y, top - GLOW_DROP_CM],
        color: LAMP_COLOUR,
        intensity: GLOW_INTENSITY * power,
        attenuation_radius: GLOW_RADIUS_CM,
        falloff_pow: GLOW_FALLOFF,
        specular_color: None,
        cast_specular: true,
        affected_by_ssao: true,
        kept_in: None,
    };
    (spot, glow)
}

fn warm_what_hangs_near(glow: &mut PointLight, power: f32, away: f64) {
    let near = ((WARM_ENDS_CM - away) / (WARM_ENDS_CM - WARM_WITHIN_CM)).clamp(0.0, 1.0);
    glow.attenuation_radius += (WARM_ROUND_A_DISH_CM - glow.attenuation_radius) * near;
    glow.intensity += (WARM_ROUND_A_DISH * power - glow.intensity) * near as f32;
}

fn lamp_top(grid: &Grid, tile: Tile) -> f64 {
    laid::lamp_cm(tile).unwrap_or_else(|| roof_cm(grid, tile))
}

fn hung_lamp(grid: &Grid, tile: Tile, power: f32) -> (SpotLight, PointLight) {
    let [x, y] = centre(grid, tile);
    let top = lamp_top(grid, tile);
    let air = places::air(tile);
    let (mut spot, mut glow) = lamp_lights([x, y, top], power);
    spot.fov = air.fov;
    spot.shade = air.shade;
    spot.shadow_slope_bias_mul = LAMP_SHADOW_SLOPE;
    spot.spot_falloff_pow = air.cone_falloff;
    spot.shade_keeps = air.shade_keeps;
    spot.falloff_pow = air.falloff;
    spot.attenuation_radius = air.reach;
    spot.intensity *= air.power;
    spot.color = air.lamp;
    glow.color = air.lamp;
    glow.intensity = air.glow * power;
    if air.shade > 0.0 {
        glow.location[2] = top - HOUSING_DROP_CM;
        glow.affected_by_ssao = false;
        glow.intensity = air.housing * power;
        glow.attenuation_radius = air.housing_reach;
        glow.falloff_pow = HOUSING_FALLOFF;
    }
    (spot, glow)
}

fn blend(from: [f32; 3], to: [f32; 3], part: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| from[i] + (to[i] - from[i]) * part)
}

fn beam(
    bearer: &impl hands::Bearer,
    tick: u64,
    eye: Eye,
    charge: f32,
    lantern: &Lantern,
) -> (SpotLight, PointLight) {
    let shut = bearer.lamp().shut_part();
    let shut = shut * shut * (3.0 - 2.0 * shut);
    let between = |open: f64, closed: f64| open + (closed - open) * shut;
    let lens = hands::beam_origin(bearer, tick, eye);
    let location = if lantern.open_at_the_flame {
        let flame = hands::flame_place(bearer, tick, eye);
        [0, 1, 2].map(|i| between(flame[i], lens[i]))
    } else {
        lens
    };
    let [forward, _, _] = Rotator::new(eye.pitch, eye.yaw, 0.0).axes();
    let to = [0, 1, 2].map(|i| eye.location[i] + forward[i] * TORCH_AIM_CM - location[i]);
    let aim = Rotator::new(
        to[2].atan2(to[0].hypot(to[1])).to_degrees() - between(lantern.open_dip, 0.0),
        to[1].atan2(to[0]).to_degrees(),
        0.0,
    );
    let colour = blend(lantern.open_colour, lantern.shut_colour, shut as f32);
    let mut beam = SpotLight::new(location, aim);
    beam.color = colour;
    beam.intensity = between(lantern.open_intensity, lantern.shut_intensity) as f32 * charge;
    beam.attenuation_radius = between(lantern.open_radius_cm, lantern.shut_radius_cm);
    beam.falloff_pow = between(f64::from(lantern.open_falloff), f64::from(lantern.falloff)) as f32;
    beam.near_soft = between(lantern.open_near_soft_cm, 0.0) as f32;
    beam.fov = between(lantern.open_fov, TORCH_FOV);
    beam.spot_falloff_pow = between(lantern.open_cone_falloff, 1.0) as f32;
    beam.gobo = (shut > 0.5).then(|| GoboRef::still(TORCH_GOBO));
    beam.cast_shadows = true;
    beam.affected_by_ssao = lantern.occluded;
    beam.near_plane = hands::BEAM_NEAR_CM;
    beam.shadow_resolution = ShadowResolution::Medium;
    beam.haze = between(0.0, TORCH_HAZE) as f32;
    beam.shadow_slope_bias_mul = between(lantern.open_shadow_slope.into(), 1.0).round() as f32;
    let glow = PointLight {
        location,
        color: colour,
        intensity: between(lantern.open_round_intensity, lantern.shut_round_intensity) as f32
            * charge,
        attenuation_radius: between(lantern.open_round_radius_cm, lantern.shut_round_radius_cm),
        falloff_pow: between(
            f64::from(lantern.open_round_falloff),
            f64::from(lantern.round_falloff),
        ) as f32,
        specular_color: Some(
            colour.map(|part| part * between(f64::from(lantern.open_round_shine), 1.0) as f32),
        ),
        cast_specular: true,
        affected_by_ssao: true,
        kept_in: None,
    };
    (beam, glow)
}

struct Sight {
    from: [f64; 3],
    inward: Vec<[f64; 3]>,
}

impl Sight {
    fn of(eye: Eye) -> Sight {
        let [forward, right, up] = Rotator::new(eye.pitch, eye.yaw, 0.0).axes();
        let across = (FOV / 2.0).to_radians().tan();
        let upright = across / NARROWEST_ASPECT;
        let corners = [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)].map(|(x, y)| {
            [0, 1, 2].map(|i| forward[i] + right[i] * across * x + up[i] * upright * y)
        });
        let sides = [0, 1, 2, 3].map(|corner| cross(corners[corner], corners[(corner + 1) % 4]));
        let world = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let edges = corners
            .into_iter()
            .flat_map(|corner| world.map(|axis| cross(corner, axis)));
        let inward = sides
            .into_iter()
            .chain(world)
            .chain(edges)
            .flat_map(|axis| [axis, axis.map(|v| -v)])
            .filter(|axis| corners.iter().all(|corner| dot(*axis, *corner) > -1e-9))
            .collect();
        Sight {
            from: eye.location,
            inward,
        }
    }

    fn meets(&self, middle: [f64; 3], half: [f64; 3]) -> bool {
        let away = [0, 1, 2].map(|i| middle[i] - self.from[i]);
        self.inward
            .iter()
            .all(|inward| dot(*inward, away) + dot(inward.map(f64::abs), half) >= 0.0)
    }
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn in_view(grid: &Grid, sight: &Sight, tile: Tile) -> bool {
    let overhang = if above_the_galleries(grid, tile) {
        YARD_OVERHANG_CM
    } else {
        FRAME_OVERHANG_CM
    };
    in_view_with(grid, sight, tile, overhang)
}

fn above_the_galleries(grid: &Grid, tile: Tile) -> bool {
    let at = grid.centre(tile);
    grid.on_surface(tile) && grid.floor_height(at.x, at.y) > Fx::ZERO
}

fn height_span(grid: &Grid, tile: Tile) -> (f64, f64) {
    if !above_the_galleries(grid, tile) {
        return (BELOW_FLOOR_CM, GALLERY_TOP_CM);
    }
    let at = grid.centre(tile);
    let level = grid.floor_height(at.x, at.y) == Fx::from_int(SURFACE_CM);
    let foot = if level { YARD_FOOT_CM } else { BELOW_FLOOR_CM };
    (foot, YARD_TOP_CM)
}

fn in_view_with(grid: &Grid, sight: &Sight, tile: Tile, overhang: f64) -> bool {
    let [x, y] = centre(grid, tile);
    let (foot, top) = height_span(grid, tile);
    let half = [
        TILE / 2.0 + overhang,
        TILE / 2.0 + overhang,
        (top - foot) / 2.0,
    ];
    sight.meets([x, y, (top + foot) / 2.0], half)
}

fn monster_shows(grid: &Grid, sight: &Sight, shown: &[Tile], casting: &[Tile], lair: Tile) -> bool {
    shown
        .iter()
        .any(|tile| reaches_into_view(grid, sight, lair, *tile))
        || shades(grid, casting, lair)
}

fn reaches_into_view(grid: &Grid, sight: &Sight, lair: Tile, tile: Tile) -> bool {
    let (from, to) = (centre(grid, lair), centre(grid, tile));
    let (foot, top) = height_span(grid, lair);
    let mut middle = [0.0, 0.0, (top + foot) / 2.0];
    let mut half = [0.0, 0.0, (top - foot) / 2.0];
    for i in [0, 1] {
        let low = (from[i] - MONSTER_OVERHANG_CM).max(to[i] - ALCOVE_CM) - TILE / 2.0;
        let high = (from[i] + MONSTER_OVERHANG_CM).min(to[i] + ALCOVE_CM) + TILE / 2.0;
        if low >= high {
            return false;
        }
        middle[i] = (low + high) / 2.0;
        half[i] = (high - low) / 2.0;
    }
    sight.meets(middle, half)
}

fn casting_into_view(grid: &Grid, mut casting: Vec<Tile>, shown: &[Tile]) -> Vec<Tile> {
    casting.retain(|lamp| shown.iter().any(|tile| lamp_reaches(grid, *lamp, *tile)));
    casting
}

fn casting_lamps(grid: &Grid, eye: Eye, lamps: &[Tile], generator: Generator) -> Vec<Tile> {
    if !generator.running {
        return Vec::new();
    }
    let near = lamps.iter().take(SHADOWED_LAMPS).copied();
    near.filter(|lamp| lamp_shadow(grid, eye, *lamp) > 0.0)
        .collect()
}

fn lamp_shadow(grid: &Grid, eye: Eye, lamp: Tile) -> f32 {
    let [x, y] = centre(grid, lamp);
    let away = (x - eye.location[0]).hypot(y - eye.location[1]);
    let left = (LAMP_SHADOW_REACH_CM - away) / (LAMP_SHADOW_REACH_CM - LAMP_SHADOW_FADE_FROM_CM);
    left.clamp(0.0, 1.0) as f32
}

fn lamps_by_distance(grid: &Grid, seen: &[Tile], eye: Eye) -> Vec<Tile> {
    let mut lamps: Vec<(f64, Tile)> = seen
        .iter()
        .filter(|tile| grid.cell(**tile) == b'o' || laid::lamp_cm(**tile).is_some())
        .map(|&tile| {
            let [x, y] = centre(grid, tile);
            let distance = (x - eye.location[0]).hypot(y - eye.location[1]);
            (distance, tile)
        })
        .collect();
    lamps.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    lamps.into_iter().map(|(_, tile)| tile).collect()
}

fn shades(grid: &Grid, casting: &[Tile], tile: Tile) -> bool {
    if grid.is_rock(tile) || grid.on_surface(tile) {
        return false;
    }
    casting.iter().any(|lamp| lamp_reaches(grid, *lamp, tile))
}

fn lamp_reaches(grid: &Grid, lamp: Tile, tile: Tile) -> bool {
    let [x, y] = centre(grid, tile);
    let [from_x, from_y] = centre(grid, lamp);
    let beyond = |along: f64| (along.abs() - TILE / 2.0).max(0.0);
    beyond(x - from_x).hypot(beyond(y - from_y)) < LAMP_RADIUS_CM
}

fn lamp_power(generator: Generator, tile: Tile, tick: u64) -> f32 {
    if !generator.running {
        return 0.0;
    }
    match power::flicker(generator) {
        Flicker::Steady => 1.0,
        Flicker::Rare if hash(tile, tick / 5).is_multiple_of(48) => 0.35,
        Flicker::Rare => 1.0,
        Flicker::Heavy => [0.0, 0.12, 0.55, 1.0][(hash(tile, tick / 5) % 4) as usize],
    }
}

pub(crate) fn lamp_brightness(charge: u32) -> f32 {
    if charge == 0 {
        return 0.0;
    }
    (charge as f32 / power::LAMP_DIM_TICKS as f32).clamp(0.25, 1.0)
}

fn hash(tile: Tile, salt: u64) -> u64 {
    let mut value = (tile.row as u64)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add((tile.column as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F))
        .wrapping_add(salt.wrapping_mul(0x1656_67B1_9E37_79F9));
    value ^= value >> 31;
    value = value.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value ^ (value >> 29)
}

fn quarter(value: u64) -> f64 {
    f64::from((value % 4) as u32) * 90.0
}

fn centre(grid: &Grid, tile: Tile) -> [f64; 2] {
    let at = grid.centre(tile);
    [at.x.to_f64(), at.y.to_f64()]
}

fn open_sides(grid: &Grid, tile: Tile) -> [bool; 4] {
    tile.neighbours().map(|next| !grid.is_rock(next))
}

fn tunnel_yaw(grid: &Grid, tile: Tile) -> Option<f64> {
    let [up, right, down, left] = open_sides(grid, tile);
    if up && down {
        Some(0.0)
    } else if left && right {
        Some(90.0)
    } else {
        None
    }
}

fn straight(grid: &Grid, tile: Tile) -> bool {
    matches!(
        open_sides(grid, tile),
        [true, false, true, false] | [false, true, false, true]
    )
}

pub(crate) fn crank_grip(mine: &Mine) -> objects::Grip {
    let at = mine.location(mine.lift());
    let yaw = opening_yaw(mine.grid(), mine.grid().tile_at(at.x, at.y));
    let place = [at.x.to_f64(), at.y.to_f64()];
    objects::crank_grip(place, yaw, *mine.crank())
}

fn opening_yaw(grid: &Grid, tile: Tile) -> f64 {
    let [x, y] = centre(grid, tile);
    tile.neighbours()
        .into_iter()
        .find(|next| !grid.blocks_walking(*next))
        .map_or(0.0, |next| {
            let [nx, ny] = centre(grid, next);
            (ny - y).atan2(nx - x).to_degrees()
        })
}

fn tile_under(grid: &Grid, x: f64, y: f64) -> Tile {
    let whole = |value: f64| Fx::from_int(value.floor() as i32);
    grid.tile_at(whole(x), whole(y))
}

fn tiles_shown_from(grid: &Grid, eye: Eye) -> Vec<Tile> {
    let door = surface::shed_door(grid);
    let mut seen = tiles_in_sight(grid, eye);
    seen.retain(|tile| !surface::hidden(grid, door, eye, *tile));
    seen
}

fn tiles_in_sight(grid: &Grid, eye: Eye) -> Vec<Tile> {
    let from = [eye.location[0], eye.location[1]];
    let start = tile_under(grid, from[0], from[1]);
    let near = |tile: Tile| {
        let [x, y] = centre(grid, tile);
        (x - from[0]).hypot(y - from[1]) <= DRAW_DISTANCE_CM
    };
    let mut reached = BTreeSet::from([start]);
    let mut queue = vec![start];
    let mut seen = Vec::new();
    while let Some(tile) = queue.pop() {
        if tile == start || visible(grid, from, tile) {
            seen.push(tile);
        }
        for next in tile.neighbours() {
            if !grid.blocks_sight(next) && near(next) && reached.insert(next) {
                queue.push(next);
            }
        }
    }
    seen.sort();
    seen
}

fn visible(grid: &Grid, from: [f64; 2], tile: Tile) -> bool {
    let [x, y] = centre(grid, tile);
    let reach = TILE / 2.0 - 5.0;
    [0.0, -reach, reach].into_iter().any(|dx| {
        [0.0, -reach, reach]
            .into_iter()
            .any(|dy| clear(grid, from, [x + dx, y + dy]))
    })
}

fn clear(grid: &Grid, from: [f64; 2], to: [f64; 2]) -> bool {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let steps = (dx.hypot(dy) / SIGHT_STEP_CM).ceil() as u32;
    (1..steps).all(|step| {
        let along = f64::from(step) / f64::from(steps);
        !grid.blocks_sight(tile_under(grid, from[0] + dx * along, from[1] + dy * along))
    })
}

struct Assets {
    belongings: belongings::Belongings,
    gallery: gallery::Gallery,
    dressing: dressing::Dressing,
    surface: surface::Surface,
    events: events::Events,
    objects: Objects,
    textures: BTreeMap<String, Arc<Image>>,
    materials: BTreeMap<String, Material>,
    gobos: BTreeMap<String, Vec<Arc<Image>>>,
}

macro_rules! texture {
    ($name:literal) => {
        (
            $name.to_string(),
            load_texture(
                $name,
                include_bytes!(concat!(
                    "../../../../assets/gen/mine/textures/",
                    $name,
                    ".png"
                )),
            ),
        )
    };
}

pub(crate) fn load_mesh(name: &str, bytes: &[u8]) -> Arc<Mesh> {
    let mut mesh =
        Mesh::from_glb(name, bytes).unwrap_or_else(|e| panic!("embedded {name}.glb: {e}"));
    share_maps(&mut mesh);
    Arc::new(mesh)
}

fn share_maps(mesh: &mut Mesh) {
    for primitive in &mut mesh.primitives {
        shared::normal_map(primitive);
    }
}

pub(crate) fn load_texture(name: &str, bytes: &[u8]) -> Arc<Image> {
    let mut image = Image::from_png(bytes).unwrap_or_else(|e| panic!("embedded {name}.png: {e}"));
    if let Some(&(_, kept)) = MUTED.iter().find(|(muted, _)| *muted == name) {
        mute(&mut image, kept);
    }
    shared::image(image)
}

fn mute(image: &mut Image, kept: i32) {
    for pixel in image.pixels.chunks_exact_mut(4) {
        let luma =
            (54 * i32::from(pixel[0]) + 183 * i32::from(pixel[1]) + 19 * i32::from(pixel[2])) / 256;
        for channel in &mut pixel[..3] {
            *channel = (luma + (i32::from(*channel) - luma) * kept / 256).clamp(0, 255) as u8;
        }
    }
}

pub(crate) fn material(name: &str, specular: f32, power: f32) -> (String, Material) {
    let shine = Material {
        specular: [specular; 3],
        specular_power: power,
        ..Material::MATTE
    };
    (name.to_string(), shine)
}

fn assets() -> &'static Assets {
    static ASSETS: OnceLock<Assets> = OnceLock::new();
    ASSETS.get_or_init(load_assets)
}

fn load_assets() -> Assets {
    let normals = gallery::Normals::load();
    let gallery = gallery::load(&normals);
    let mut assets = Assets {
        belongings: belongings::load(),
        dressing: dressing::load(&normals, &gallery),
        gallery,
        surface: surface::load(&normals),
        events: events::Events::load(&normals),
        objects: objects::load(),
        textures: BTreeMap::from([texture!("paint"), texture!("rust")]),
        materials: BTreeMap::from([material("rust", 0.08, 0.55), material("paint", 0.1, 0.55)]),
        gobos: BTreeMap::from([
            (TORCH_GOBO.to_string(), vec![gobo::image()]),
            dream::gate_gobo(),
        ]),
    };
    assets.textures.extend(gallery::textures());
    assets.materials.extend(gallery::materials());
    assets.textures.extend(dressing::textures());
    assets.materials.extend(dressing::materials());
    assets.textures.extend(assets.surface.textures());
    assets.materials.extend(assets.surface.materials());
    assets.textures.extend(objects::textures());
    assets.materials.extend(objects::materials());
    assets.textures.extend(near::near().textures.clone());
    assets.materials.extend(near::near().materials.clone());
    assets
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::Start;
    use tickora_render::{LampBox, ShadowQuality};
    const FRAME_WITH_THE_FIRST_CAN: usize = 46_300;
    const THE_FIRST_CAN: usize = 768;
    const PLACE_AND_ARM: usize = FRAME_WITH_THE_FIRST_CAN - THE_FIRST_CAN;
    const NEAR_THINGS: usize = 14_000;

    #[test]
    fn a_player_who_counts_as_lit_stands_in_light_that_is_drawn() {
        let reach = f64::from(crate::power::LAMP_REACH_CM);
        let to_the_feet = reach.hypot(gallery::ROOF_CM - LAMP_DROP_CM);
        assert!(to_the_feet < LAMP_RADIUS_CM, "{to_the_feet}");
    }

    fn upright(grid: &Grid, tile: Tile, yaw: f64) -> Eye {
        eye_at(grid, (tile.row.into(), tile.column.into()), yaw, 0.0)
    }

    #[test]
    fn every_tile_and_heading_stays_inside_the_renderer_limits_and_is_cheap() {
        stays_cheap(&Mine::starting(7, Start::Underground));
    }

    #[test]
    fn a_mine_with_every_roof_down_and_the_cage_landed_is_as_cheap() {
        let whole = Mine::starting(7, Start::Underground);
        let tiles: Vec<Tile> = whole.roofs().map(|roof| roof.tile).collect();
        let fallen = tiles
            .into_iter()
            .fold(whole, |mine, tile| mine.with_fallen_roof(tile, 60))
            .with_cage_after(power::HOIST_TUNING.travel_ticks);
        stays_cheap(&fallen);
    }

    fn stays_cheap(mine: &Mine) {
        let generator = Generator {
            running: true,
            fuel: 1_000,
        };
        let mut most = 0;
        let mut most_outside = 0;
        let mut most_with_the_monster = 0;
        let mut most_with_the_hide = 0;
        let grid = mine.grid();
        let hangs = crate::hide::where_it_may_hang(grid, &power::lit_tiles(grid));
        let mut most_near = 0;
        let is_near = |instance: &&MeshInstance| instance.mesh.name.starts_with("near_");
        let count = |instances: &[MeshInstance]| -> usize {
            instances
                .iter()
                .filter(|instance| !is_near(instance))
                .map(|instance| instance.mesh.triangle_count())
                .sum()
        };
        let [arm, can] = hands::carried_can();
        let burden = arm.triangle_count();
        let near_with_the_can = NEAR_THINGS + can.triangle_count();
        assert!(burden > 0);
        for tile in grid.tiles().filter(|tile| !grid.blocks_walking(*tile)) {
            for (heading, pitch) in
                (0..8).flat_map(|h| [-80.0, -40.0, 0.0, 40.0, 80.0].map(|p| (h, p)))
            {
                let view = Eye {
                    pitch,
                    ..upright(grid, tile, f64::from(heading) * 45.0)
                };
                let mut scene = staged(mine, 0, view, generator, true);
                scene
                    .instances
                    .retain(|instance| !instance.mesh.name.starts_with("monster"));
                let near = scene.instances.iter().filter(is_near);
                let near: usize = near.map(|instance| instance.mesh.triangle_count()).sum();
                most_near = most_near.max(near + can.triangle_count());
                let triangles = count(&scene.instances) + burden;
                most = most.max(triangles);
                if can_show_the_monster(grid, view, generator) {
                    creature::appear(&mut scene, &creature::Body::of(mine, 0, view.location));
                    let crowded = count(&scene.instances) + burden;
                    assert!(crowded > triangles);
                    most_with_the_monster = most_with_the_monster.max(crowded);
                }
                if tiles_shown_from(grid, view)
                    .iter()
                    .any(|t| hangs.contains(t))
                {
                    let crowded = triangles + creature::hide::triangle_count();
                    most_with_the_hide = most_with_the_hide.max(crowded);
                }
                scene
                    .light_bytes(&scene.camera, ShadowQuality::default())
                    .unwrap();
                if grid.on_surface(tile) {
                    most_outside = most_outside.max(triangles);
                }
            }
        }
        println!(
            "without the near things, the heaviest frame has {most} triangles, {most_outside} above ground, {most_with_the_monster} with the monster in view, {most_with_the_hide} with the hide"
        );
        assert!(most < PLACE_AND_ARM, "{most} triangles");
        assert!(
            most_near < near_with_the_can,
            "{most_near} triangles of near things"
        );
        assert!(
            most_with_the_monster < PLACE_AND_ARM + creature::MOST_TRIANGLES_NEAR,
            "{most_with_the_monster} triangles with the monster"
        );
        assert!(
            (1..PLACE_AND_ARM + creature::MOST_TRIANGLES_NEAR).contains(&most_with_the_hide),
            "{most_with_the_hide} triangles with the hide"
        );
    }

    #[test]
    fn the_arm_takes_no_light_from_a_lamp_whose_box_ends_before_it() {
        let eye = Eye {
            location: [0.0, 0.0, 170.0],
            yaw: 0.0,
            pitch: 0.0,
        };
        let mut lamp = SpotLight::new([200.0, 0.0, 230.0], Rotator::new(-90.0, 0.0, 0.0));
        lamp.shape = SpotShape::Square;
        lamp.intensity = LAMP_INTENSITY;
        let lit = |lamp: &SpotLight| arm_light(eye, std::slice::from_ref(lamp), false, 1.0);
        let free = lit(&lamp);
        assert!(free.is_some());
        lamp.kept_in = Some(LampBox::between([-300.0; 3], [500.0; 3]));
        assert_eq!(lit(&lamp), free);
        lamp.kept_in = Some(LampBox::between([100.0, -300.0, 0.0], [500.0; 3]));
        assert_eq!(lit(&lamp), None);
    }

    #[test]
    fn a_cold_light_of_an_opening_reaches_no_tile_across_a_corner() {
        let half = TILE / 2.0;
        assert!(OPENING_RADIUS_CM < half.hypot(half));
    }

    #[test]
    fn walking_a_road_in_the_dark_no_cold_light_jumps() {
        type Cold = (f32, BTreeMap<Tile, f32>, Vec<Tile>);
        const STEPS: u32 = 15;
        const MOST: f32 = 0.15 * NIGHT_INTENSITY;
        let mine = Mine::starting(7, Start::Underground);
        let grid = mine.grid();
        let walkable = |tile: Tile| !grid.blocks_walking(tile) && !grid.on_surface(tile);
        let mut most_openings = 0;
        for running in [false, true] {
            let generator = Generator {
                running,
                fuel: 1_000,
            };
            let cold = |view: Eye| -> Cold {
                let lights = staged(&mine, 0, view, generator, false).lights;
                let cold = lights.into_iter().filter(|it| it.color == NIGHT_COLOUR);
                let (at_the_eye, openings): (Vec<_>, Vec<_>) =
                    cold.partition(|it| it.location == view.location);
                let at_the_eye: f32 = at_the_eye.iter().map(|it| it.intensity).sum();
                let openings: BTreeMap<Tile, f32> = openings
                    .iter()
                    .map(|it| {
                        let tile = tile_under(grid, it.location[0], it.location[1]);
                        (tile, it.intensity)
                    })
                    .collect();
                (at_the_eye, openings, tiles_shown_from(grid, view))
            };
            for from in grid.tiles().filter(|tile| walkable(*tile)) {
                let [_, right, down, _] = from.neighbours();
                for to in [right, down].into_iter().filter(|tile| walkable(*tile)) {
                    let mut last: Option<Cold> = None;
                    for step in 0..=STEPS {
                        let part = f64::from(step) / f64::from(STEPS);
                        let row = f64::from(from.row) + f64::from(to.row - from.row) * part;
                        let column =
                            f64::from(from.column) + f64::from(to.column - from.column) * part;
                        let now = cold(eye_at(grid, (row, column), 0.0, 0.0));
                        most_openings = most_openings.max(now.1.len());
                        if let Some((eye, openings, seen)) = &last {
                            let (eye_now, openings_now, seen_now) = &now;
                            let jump = eye_now - eye;
                            assert!(jump.abs() <= MOST, "at the eye, {row} {column}: {jump}");
                            for tile in seen.iter().filter(|tile| seen_now.contains(tile)) {
                                let of = |all: &BTreeMap<Tile, f32>| {
                                    all.get(tile).copied().unwrap_or(0.0)
                                };
                                let jump = of(openings_now) - of(openings);
                                assert!(
                                    jump.abs() <= MOST,
                                    "{tile:?} from {row} {column}, running {running}: {jump}"
                                );
                            }
                        }
                        last = Some(now);
                    }
                }
            }
        }
        println!("at most {most_openings} openings shine at once");
        assert!(most_openings > 1);
    }

    #[test]
    fn a_bulb_is_lit_by_the_lantern_only_inside_its_beam_and_less_far_off() {
        let mut beam = SpotLight::new([0.0, 0.0, 150.0], Rotator::new(0.0, 0.0, 0.0));
        beam.intensity = LANTERN.shut_intensity as f32;
        beam.attenuation_radius = LANTERN.shut_radius_cm;
        beam.falloff_pow = LANTERN.falloff;
        beam.fov = TORCH_FOV;
        let [forward, _, _] = beam.rotation.axes();
        let ahead = |cm: f64| [0, 1, 2].map(|i| beam.location[i] + forward[i] * cm);
        assert!(lit_by(&beam, ahead(300.0)) > lit_by(&beam, ahead(900.0)));
        assert!(lit_by(&beam, ahead(900.0)) > 0.0);
        assert_eq!(lit_by(&beam, ahead(-300.0)), 0.0);
        assert_eq!(lit_by(&beam, ahead(2_000.0)), 0.0);
    }

    #[test]
    fn lamps_die_with_the_generator_and_flicker_near_the_end() {
        let tile = Tile::new(3, 3);
        let off = Generator {
            running: false,
            fuel: 1_000,
        };
        let full = Generator {
            running: true,
            fuel: power::FLICKER_RARE_TICKS + 1,
        };
        let low = Generator {
            running: true,
            fuel: 100,
        };
        assert_eq!(lamp_power(off, tile, 0), 0.0);
        assert_eq!(lamp_power(full, tile, 0), 1.0);
        let flicker: BTreeSet<u32> = (0..300)
            .map(|tick| lamp_power(low, tile, tick).to_bits())
            .collect();
        assert!(flicker.len() > 1);
        assert_eq!(lamp_power(low, tile, 40), lamp_power(low, tile, 40));
    }

    #[test]
    fn what_is_loaded_ahead_keeps_the_real_surfaces_of_the_first_scene() {
        let mine = Mine::starting(7, Start::Underground);
        let mut scene = scene3(&mine, 0, eye(&mine));
        real_surfaces(&mut scene.materials);
        let mut everything = scene.clone();
        stock(&mut everything);
        for name in assets().materials.keys() {
            let ahead = everything.materials[name];
            assert_eq!(ahead, scene.materials[name], "{name}");
        }
    }

    #[test]
    fn surfaces_filter_and_share_one_normal_map_per_material() {
        let assets = assets();
        let mut maps: BTreeMap<&str, &Arc<Image>> = BTreeMap::new();
        let gallery = &assets.gallery;
        let near = &gallery.near;
        let meshes = near.walls.iter().chain(&near.roofs).chain([
            &near.floors[0],
            &near.banks[0],
            &near.frames[0],
            &gallery.rail,
            &gallery.vault_shell,
            &gallery.vault_fittings,
            &assets.objects.lift,
        ]);
        for primitive in meshes.flat_map(|mesh| &mesh.primitives) {
            let name = primitive.material.as_str();
            let mapped = [
                "rock", "gravel", "timber", "rust", "paint", "iron", "brass", "enamel", "yellow",
                "tread", "coal", "culm", "pale", "olive", "ochre", "slate", "brick",
            ]
            .contains(&name);
            assert_eq!(primitive.normal_map.is_some(), mapped, "{name}");
            if let Some(map) = &primitive.normal_map {
                let first = maps.entry(name).or_insert(&map.image);
                assert!(Arc::ptr_eq(first, &map.image), "{name}");
            }
        }
        let distinct: BTreeSet<*const Image> = maps.values().map(|map| Arc::as_ptr(map)).collect();
        assert_eq!(distinct.len(), 6);
        let mut surface_maps: BTreeMap<&str, &Arc<Image>> = BTreeMap::new();
        for primitive in assets.surface.meshes().flat_map(|mesh| &mesh.primitives) {
            if let Some(map) = &primitive.normal_map {
                let name = primitive.material.as_str();
                let known = maps.get(name).copied().unwrap_or(&map.image);
                let first = surface_maps.entry(name).or_insert(known);
                assert!(Arc::ptr_eq(first, &map.image), "{name}");
            }
        }
        assert!(surface_maps.contains_key("cutting_brick"));
        let mine = Mine::starting(7, Start::Underground);
        let scene = staged(&mine, 0, eye(&mine), *mine.get(mine.generator()), true);
        assert_eq!(scene.sampling, SAMPLING);
    }

    #[test]
    fn an_open_lantern_throws_shadows_from_where_the_flame_is_seen_and_spares_what_is_near() {
        let mine = Mine::starting(7, Start::Underground);
        let grid = mine.grid();
        let view = eye_at(grid, (1.0, 8.9), 60.0, -8.0);
        let open = Mine::starting(7, Start::Underground).with_the_shutter(false);
        let (flame, round) = beam(&open, 0, view, 1.0, &LANTERN);
        let mine = mine.with_the_shutter(true);
        let (torch, _) = beam(&mine, 0, view, 1.0, &LANTERN);
        assert!(flame.cast_shadows);
        let ahead = apart(flame.location, view.location);
        assert!((60.0..90.0).contains(&ahead), "{ahead}");
        assert_eq!(round.location, flame.location);
        let aside = spot_cone(
            60_f64.to_radians().cos(),
            flame.fov,
            f64::from(flame.spot_falloff_pow),
        ) as f32;
        assert!(aside * flame.intensity < round.intensity);
        assert!(flame.spot_falloff_pow > torch.spot_falloff_pow);
        let lit = |spot: &SpotLight, away: f64| {
            let [red, green, blue] = spot.color.map(f64::from);
            f64::from(spot.intensity)
                * (0.2126 * red + 0.7152 * green + 0.0722 * blue)
                * tickora_render::light::distance_falloff(
                    away,
                    spot.attenuation_radius,
                    f64::from(spot.falloff_pow),
                )
                * near_share(away, f64::from(spot.near_soft))
        };
        assert!(lit(&flame, 55.0) < 0.7 * lit(&flame, 110.0));
        assert!(lit(&flame, 110.0) > 5.0 * lit(&flame, 400.0));
        for (away, before) in [(200.0, 4.5), (300.0, 2.2), (400.0, 0.9)] {
            assert!(lit(&flame, away) > before, "{away}");
        }
        assert!(lit(&flame, 600.0) > 0.005 * lit(&flame, 110.0));
        assert!(lit(&flame, 110.0) > 2.5 * lit(&torch, 110.0));
        assert!(flame.color[0] > 2.0 * flame.color[2]);
        assert_eq!(torch.location, hands::beam_origin(&mine, 0, view));
        assert_eq!(torch.falloff_pow, LANTERN.falloff);
    }

    #[test]
    fn every_shadow_bias_of_a_closing_shutter_is_loaded_ahead_and_none_is_far_from_the_last() {
        let mine = Mine::starting(7, Start::Underground);
        let view = eye_at(mine.grid(), (1.0, 8.9), 60.0, -8.0);
        let mut scene = scene3(&mine, 0, view);
        let shown = half_open_flame(&scene.camera).spots;
        let mut slopes: Vec<f32> = shown.iter().map(|it| it.shadow_slope_bias_mul).collect();
        slopes.extend([1.0, LANTERN.open_shadow_slope]);
        slopes.sort_by(f32::total_cmp);
        assert!(slopes.windows(2).all(|pair| pair[1] - pair[0] == 1.0));
        stock(&mut scene);
        assert!(!scene.levels_ahead.is_empty());
        for is_shut in [true, false] {
            let mine = Mine::starting(7, Start::Underground).with_the_shutter(is_shut);
            let (beam, _) = beam(&mine, 0, view, 1.0, &LANTERN);
            assert!(slopes.contains(&beam.shadow_slope_bias_mul));
        }
    }

    #[test]
    fn the_flame_s_light_never_stands_in_a_wall() {
        let mine = Mine::starting(7, Start::Underground).with_the_shutter(false);
        let grid = mine.grid();
        for tile in grid.tiles().filter(|tile| !grid.blocks_walking(*tile)) {
            for (row, column) in [
                (0.0, 0.0),
                (-0.38, 0.0),
                (0.38, 0.0),
                (0.0, -0.38),
                (0.0, 0.38),
            ] {
                for heading in 0..8 {
                    let place = (f64::from(tile.row) + row, f64::from(tile.column) + column);
                    let view = eye_at(grid, place, f64::from(heading) * 45.0, 0.0);
                    let at = hands::flame_place(&mine, 0, view);
                    let inside = grid.tile_at(
                        tickora_core::fx::Fx::from_int(at[0].floor() as i32),
                        tickora_core::fx::Fx::from_int(at[1].floor() as i32),
                    );
                    assert!(!grid.is_rock(inside), "{tile:?} {place:?} {heading}");
                }
            }
        }
    }

    #[test]
    fn turning_in_place_keeps_the_shadowed_lamp_and_everything_that_shades_it() {
        let mine = Mine::starting(7, Start::Underground);
        let generator = Generator {
            running: true,
            fuel: 1_000,
        };
        let grid = mine.grid();
        for tile in grid.tiles().filter(|tile| !grid.blocks_walking(*tile)) {
            let mut first = None;
            for heading in 0..8 {
                let view = upright(grid, tile, f64::from(heading) * 45.0);
                let scene = staged(&mine, 0, view, generator, false);
                let casting: Vec<[f64; 3]> = scene
                    .spots
                    .iter()
                    .filter(|spot| spot.cast_shadows)
                    .map(|spot| spot.location)
                    .collect();
                let near = |at: [f64; 3]| {
                    casting
                        .iter()
                        .any(|lamp| (at[0] - lamp[0]).hypot(at[1] - lamp[1]) < LAMP_RADIUS_CM)
                };
                let gallery = &assets().gallery;
                let walls: Vec<&Arc<Mesh>> = gallery
                    .near
                    .walls
                    .iter()
                    .chain(&gallery.far.walls)
                    .collect();
                let mut shading: Vec<[i64; 2]> = scene
                    .instances
                    .iter()
                    .filter(|instance| walls.iter().any(|w| Arc::ptr_eq(w, &instance.mesh)))
                    .filter(|instance| near(instance.location))
                    .map(|instance| [instance.location[0] as i64, instance.location[1] as i64])
                    .collect();
                shading.sort();
                let seen = (casting, shading);
                let kept = first.get_or_insert_with(|| seen.clone());
                assert_eq!(*kept, seen, "{tile:?} at heading {heading}");
            }
        }
    }

    #[test]
    fn a_box_is_in_sight_when_a_ray_through_the_picture_meets_it_and_not_behind_the_eye() {
        let grid = Grid::mine();
        let tiles: Vec<Tile> = grid.tiles().filter(|tile| !grid.is_rock(*tile)).collect();
        for (yaw, pitch) in (0..24).flat_map(|h| [-60.0, -10.0, 30.0].map(|p| (h, p))) {
            let eye = Eye {
                pitch,
                ..upright(&grid, Tile::new(8, 7), f64::from(yaw) * 15.0)
            };
            let sight = Sight::of(eye);
            let [forward, right, up] = Rotator::new(eye.pitch, eye.yaw, 0.0).axes();
            let across = (FOV / 2.0).to_radians().tan();
            for (x, y) in [-1.0, -0.5, 0.0, 0.5, 1.0]
                .map(|x| [-1.0, 0.0, 1.0].map(|y| (x, y)))
                .concat()
            {
                let ray = [0, 1, 2]
                    .map(|i| forward[i] + across * (right[i] * x + up[i] * y / NARROWEST_ASPECT));
                for along in [50.0, 300.0, 900.0, 1_500.0] {
                    let at = [0, 1, 2].map(|i| eye.location[i] + ray[i] * along);
                    assert!(sight.meets(at, [1.0; 3]), "{eye:?} {at:?}");
                    let behind = [0, 1, 2].map(|i| eye.location[i] - ray[i] * along);
                    assert!(!sight.meets(behind, [1.0; 3]), "{eye:?} {behind:?}");
                }
            }
            assert!(tiles.iter().any(|tile| !in_view(&grid, &sight, *tile)));
        }
    }

    #[test]
    fn the_monster_is_left_out_when_nothing_in_the_picture_can_show_it() {
        let grid = Grid::mine();
        let generator = Generator {
            running: true,
            fuel: 1_000,
        };
        let shows = |row: f64, yaw: f64| {
            can_show_the_monster(&grid, eye_at(&grid, (row, 3.0), yaw, 0.0), generator)
        };
        assert!(!shows(22.0, 180.0));
        assert!(shows(22.0, 0.0));
        assert!(shows(20.0, 180.0));
    }

    #[test]
    fn rock_hides_what_is_behind_it() {
        let grid = Grid::parse("#####\n#S#M#\n#.#.#\n#G#L#\n#####\n").unwrap();
        let [x, y] = centre(&grid, Tile::new(1, 1));
        assert!(visible(&grid, [x, y], Tile::new(2, 1)));
        assert!(!visible(&grid, [x, y], Tile::new(1, 3)));
    }
}
