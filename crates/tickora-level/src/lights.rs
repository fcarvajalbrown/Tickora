use tickora_render::math::Vec3;
use tickora_render::scene3::{MAX_LIGHTS, MAX_SPOTS};

use crate::view::SHADOWED_SPOTS;
use tickora_render::{LampBox, PointLight, SpotLight};

use crate::lens::Lens;
use crate::ray::{dot, minus};

pub(crate) struct Chosen<T> {
    pub lights: Vec<T>,
    pub left_out: usize,
}

struct Reach {
    centre: Vec3,
    radius: f64,
    kept_in: Option<LampBox>,
}

fn nearest<T>(
    lights: Vec<T>,
    lens: &Lens,
    most: usize,
    reach: impl Fn(&T) -> Reach,
) -> Chosen<(usize, T)> {
    let mut seen: Vec<(f64, f64, usize, T)> = lights
        .into_iter()
        .enumerate()
        .filter_map(|(order, light)| {
            let Reach {
                centre,
                radius,
                kept_in,
            } = reach(&light);
            let away = minus(centre, lens.camera.location);
            let distance = dot(away, away).sqrt();
            let is_seen = lens.may_see_ball(centre, radius)
                && kept_in.is_none_or(|it| lens.may_see_corners(&it.corners()));
            is_seen.then(|| ((distance - radius).max(0.0), distance, order, light))
        })
        .collect();
    seen.sort_by(|a, b| {
        a.0.total_cmp(&b.0)
            .then(a.1.total_cmp(&b.1))
            .then(a.2.cmp(&b.2))
    });
    let left_out = seen.len().saturating_sub(most);
    let mut lights: Vec<(usize, T)> = Vec::new();
    lights.extend(seen.into_iter().take(most).map(|light| (light.2, light.3)));
    Chosen { lights, left_out }
}

fn in_level_order<T>(mut lights: Vec<(usize, T)>) -> Vec<T> {
    lights.sort_by_key(|(order, _)| *order);
    lights.into_iter().map(|(_, light)| light).collect()
}

pub(crate) fn points(lights: Vec<PointLight>, lens: &Lens) -> Chosen<PointLight> {
    let chosen = nearest(lights, lens, MAX_LIGHTS, |light| Reach {
        centre: light.location,
        radius: light.attenuation_radius,
        kept_in: light.kept_in,
    });
    Chosen {
        lights: in_level_order(chosen.lights),
        left_out: chosen.left_out,
    }
}

pub(crate) fn spots(lights: Vec<SpotLight>, lens: &Lens) -> (Chosen<SpotLight>, usize) {
    let mut chosen = nearest(lights, lens, MAX_SPOTS, |light| Reach {
        centre: light.location,
        radius: light.attenuation_radius,
        kept_in: light.kept_in,
    });
    let mut without_shadows = 0;
    for (_, light) in chosen
        .lights
        .iter_mut()
        .filter(|(_, light)| light.cast_shadows)
        .skip(SHADOWED_SPOTS)
    {
        light.cast_shadows = false;
        without_shadows += 1;
    }
    let chosen = Chosen {
        lights: in_level_order(chosen.lights),
        left_out: chosen.left_out,
    };
    (chosen, without_shadows)
}
