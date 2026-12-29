use tickora_project::{Hundredths, Kind, Kinds, Object, Settings, Value};
use tickora_render::math::Vec3;
use tickora_render::{
    Bloom, DecalBox, Encode, Fog, LampBox, PointLight, Post, Rotator, Scene3, ShadowResolution,
    SpotLight,
};

use crate::decals::Decal;

#[derive(Clone, Copy)]
pub(crate) struct Table<'a> {
    pub kind: &'a Kind,
    pub settings: &'a Settings,
}

impl<'a> Table<'a> {
    fn value(&self, name: &str) -> Option<&'a Value> {
        self.settings.get(self.kind, name)
    }

    fn real(&self, name: &str) -> Option<f32> {
        match self.value(name)? {
            Value::Real(number) => Some(*number as f32),
            _ => None,
        }
    }

    pub fn fixed(&self, name: &str) -> Option<f64> {
        match self.value(name)? {
            Value::Fixed(number) => Some(number.to_f64()),
            _ => None,
        }
    }

    fn color(&self, name: &str) -> Option<[f32; 3]> {
        match self.value(name)? {
            Value::Color(parts) => Some(parts.map(|part| part as f32)),
            _ => None,
        }
    }

    fn whole(&self, name: &str) -> Option<i64> {
        match self.value(name)? {
            Value::Whole(number) => Some(*number),
            _ => None,
        }
    }

    fn flag(&self, name: &str) -> Option<bool> {
        match self.value(name)? {
            Value::Flag(flag) => Some(*flag),
            _ => None,
        }
    }

    fn vector(&self, name: &str) -> Option<Vec3> {
        match self.value(name)? {
            Value::Vector(parts) => Some(parts.map(Hundredths::to_f64)),
            _ => None,
        }
    }

    pub fn text(&self, name: &str) -> Option<&'a str> {
        match self.value(name)? {
            Value::Text(text) => Some(text),
            _ => None,
        }
    }
}

pub(crate) fn place(object: &Object) -> Vec3 {
    object.at.map(Hundredths::to_f64)
}

pub(crate) fn turn(object: &Object) -> Rotator {
    let [pitch, yaw, roll] = object.turn.map(Hundredths::to_f64);
    Rotator::new(pitch, yaw, roll)
}

pub fn lamp_box(object: &Object, kinds: &Kinds) -> Option<LampBox> {
    let kind = kinds.get(object.kind())?;
    let settings = object.settings();
    kept_in(object, Table { kind, settings }).flatten()
}

fn kept_in(object: &Object, table: Table) -> Option<Option<LampBox>> {
    if !table.flag("in_box")? {
        return Some(None);
    }
    let (from, size) = (table.vector("box_offset")?, table.vector("box_size")?);
    let lamp = place(object);
    Some(Some(LampBox {
        middle: [0, 1, 2].map(|axis| lamp[axis] + from[axis]),
        size,
        yaw: table.fixed("box_turn")?,
        fade: table.fixed("box_fade")?,
    }))
}

pub(crate) fn point_light(object: &Object, table: Table) -> Option<PointLight> {
    Some(PointLight {
        affected_by_ssao: false,
        location: place(object),
        color: table.color("color")?,
        intensity: table.real("intensity")?,
        attenuation_radius: table.fixed("attenuation_radius")?,
        falloff_pow: table.real("falloff_pow")?,
        specular_color: None,
        cast_specular: table.flag("cast_specular")?,
        kept_in: kept_in(object, table)?,
    })
}

pub(crate) fn spot_light(object: &Object, table: Table) -> Option<SpotLight> {
    Some(SpotLight {
        color: table.color("color")?,
        intensity: table.real("intensity")?,
        attenuation_radius: table.fixed("attenuation_radius")?,
        falloff_pow: table.real("falloff_pow")?,
        fov: table.fixed("fov")?,
        near_plane: table.fixed("near_plane")?,
        spot_falloff_pow: table.real("spot_falloff_pow")?,
        cast_shadows: table.flag("cast_shadows")?,
        shadow_resolution: match table.text("shadow_resolution")? {
            "low" => ShadowResolution::Low,
            "medium" => ShadowResolution::Medium,
            "high" => ShadowResolution::High,
            _ => return None,
        },
        cast_specular: table.flag("cast_specular")?,
        haze: table.real("haze")?,
        kept_in: kept_in(object, table)?,
        ..SpotLight::new(place(object), turn(object))
    })
}

pub(crate) fn decal(object: &Object, table: Table) -> Option<Decal> {
    let Value::Vector([width, height, depth]) = table.value("size")? else {
        return None;
    };
    let Value::Lines(onto) = table.value("onto")? else {
        return None;
    };
    Some(Decal {
        material: table.text("material")?.to_string(),
        bounds: DecalBox {
            centre: place(object),
            rotation: turn(object),
            size: [width, height, depth].map(|side| side.to_f64()),
        },
        cell: u32::try_from(table.whole("cell")?).ok()?,
        order: i16::try_from(table.whole("order")?).ok()?,
        opacity: table.real("opacity")?,
        color: table.color("color")?,
        onto: onto.clone(),
    })
}

pub(crate) fn set_world(scene: &mut Scene3, table: Table) -> Option<()> {
    scene.ambient = table.color("ambient")?;
    scene.exposure = table.real("exposure")?;
    scene.white_point = table.real("white_point")?;
    scene.fog = Fog {
        start: table.fixed("fog_start")?,
        end: table.fixed("fog_end")?,
        density: table.real("fog_density")?,
        falloff_exp: table.real("fog_falloff")?,
        color: table.color("fog_color")?,
        ..Fog::default()
    };
    scene.post = Post {
        bloom: Bloom {
            strength: table.real("bloom_strength")?,
            threshold: table.real("bloom_threshold")?,
            width: table.real("bloom_width")?,
            tint: table.color("bloom_tint")?,
        },
        grain: table.real("grain")?,
        vignette: table.real("vignette")?,
        saturation: table.real("saturation")?,
        mirrors: tickora_render::Mirrors::SHOWN,
        haze: tickora_render::Haze::PLAIN,
        cool_shadows: 0.0,
        smooth_edges: false,
        encode: Encode::Power,
    };
    Some(())
}
