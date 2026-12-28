use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use tickora_assets::AssetSet;
use tickora_project::{Hundredths, Kinds, Level, Object, Value, Warning};
use tickora_render::{Mesh, MeshInstance};

pub const HANGING_LAMP_FILE: &str = "meshes/things/hanging_lamp.glb";
const HANGING_LAMP: &str = "hanging_lamp";
const WIRE_BEGINS_CM: f32 = 10.0;
const MOST_MADE: usize = 100;
const STRAIGHT_DOWN: Hundredths = Hundredths::whole(-90);

type Wired = (Arc<Mesh>, Arc<Mesh>);
type Wanted = (usize, What, i32);

static MADE: LazyLock<Mutex<HashMap<Wanted, Wired>>> = LazyLock::new(Mutex::default);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum What {
    Bulb,
    LampOfTheGame,
    OtherModel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hanging {
    pub what: What,
    wire_cm: i32,
}

fn model<'a>(object: &'a Object, kinds: &'a Kinds) -> &'a str {
    match object.get(kinds, "model") {
        Some(Value::Text(file)) => file,
        _ => "",
    }
}

fn hangs(object: &Object, kinds: &Kinds) -> bool {
    object.get(kinds, "hangs") == Some(&Value::Flag(true))
}

impl Hanging {
    pub fn of(object: &Object, kinds: &Kinds) -> Option<Hanging> {
        let Some(Value::Fixed(length)) = object.get(kinds, "wire_length") else {
            return None;
        };
        hangs(object, kinds).then(|| Hanging {
            what: match model(object, kinds) {
                "" => What::Bulb,
                HANGING_LAMP_FILE => What::LampOfTheGame,
                _ => What::OtherModel,
            },
            wire_cm: length.to_f64().round() as i32,
        })
    }

    pub fn mesh(&self, assets: &AssetSet) -> Arc<Mesh> {
        let lamp = assets.mesh_or_placeholder(HANGING_LAMP);
        let wanted = (Arc::as_ptr(&lamp) as usize, self.what, self.wire_cm);
        let mut made = MADE.lock().unwrap_or_else(PoisonError::into_inner);
        if made.len() >= MOST_MADE && !made.contains_key(&wanted) {
            made.clear();
        }
        let (_, wired) = made.entry(wanted).or_insert_with(|| {
            let wired = with_a_wire(&lamp, self.wire_cm as f32, self.what);
            (lamp.clone(), wired.map_or_else(|| lamp.clone(), Arc::new))
        });
        wired.clone()
    }

    pub fn placed(&self, assets: &AssetSet, light: [f64; 3]) -> MeshInstance {
        MeshInstance::new(self.mesh(assets), light)
    }
}

fn with_a_wire(lamp: &Mesh, wire_cm: f32, what: What) -> Option<Mesh> {
    let corners = lamp.primitives.iter().flat_map(|part| &part.positions);
    let highest = corners.map(|corner| corner[2]).fold(0.0, f32::max);
    let is_whole = what != What::OtherModel;
    if is_whole && (highest - wire_cm).abs() < 0.5 {
        return None;
    }
    let longer = (wire_cm - WIRE_BEGINS_CM) / (highest - WIRE_BEGINS_CM).max(1.0);
    let mut mesh = lamp.clone();
    for part in &mut mesh.primitives {
        let positions = &part.positions;
        let is_of_the_wire = |corner: &u32| positions[*corner as usize][2] > WIRE_BEGINS_CM;
        if !is_whole {
            let triangles = part.indices.chunks_exact(3);
            let of_the_wire = triangles.filter(|corners| corners.iter().any(is_of_the_wire));
            part.indices = of_the_wire.flatten().copied().collect();
        }
        for [_, _, z] in &mut part.positions {
            if *z > WIRE_BEGINS_CM {
                *z = WIRE_BEGINS_CM + (*z - WIRE_BEGINS_CM) * longer;
            } else if !is_whole {
                *z = 0.0;
            }
        }
    }
    mesh.primitives.retain(|part| !part.indices.is_empty());
    Some(mesh)
}

pub fn about_lights_that_hung_by_themselves(level: &Level, kinds: &Kinds) -> Vec<Warning> {
    let lights = level.objects().filter(|object| {
        object.base_kind(kinds) == "spot_light"
            && object.turn[0] == STRAIGHT_DOWN
            && model(object, kinds).is_empty()
            && !hangs(object, kinds)
    });
    let told = lights.map(|light| Warning {
        object: Some(light.id().to_string()),
        reason: "shines straight down with no lamp to be seen: tick \"hangs\" for a bulb on a wire. Older versions hung one there without being told, and it wavered as with a \"flicker\" of 45".to_string(),
    });
    told.collect()
}

#[cfg(test)]
mod tests {
    use tickora_project::ObjectId;

    use super::*;
    use crate::assets::ASSETS;

    fn lamp(settings: &[(&str, Value)]) -> (Object, Kinds) {
        let kinds = Kinds::engine();
        let id = ObjectId::new("point_light-a").unwrap();
        let mut lamp = Object::new(id, "point_light", [Hundredths::ZERO; 3]);
        for (setting, value) in settings {
            lamp.set(&kinds, setting, value.clone()).unwrap();
        }
        (lamp, kinds)
    }

    fn hanging(wire_cm: i16, model: &str) -> Hanging {
        let (lamp, kinds) = lamp(&[
            ("hangs", Value::Flag(true)),
            ("wire_length", Value::Fixed(Hundredths::whole(wire_cm))),
            ("model", Value::Text(model.to_string())),
        ]);
        Hanging::of(&lamp, &kinds).unwrap()
    }

    fn heights(mesh: &Mesh) -> (f32, f32) {
        let used = mesh.primitives.iter().flat_map(|part| {
            let corners = part.indices.iter();
            corners.map(move |corner| part.positions[*corner as usize][2])
        });
        let used: Vec<f32> = used.collect();
        let low = used.iter().copied().fold(f32::MAX, f32::min);
        let high = used.iter().copied().fold(f32::MIN, f32::max);
        (low, high)
    }

    #[test]
    fn a_lamp_hangs_only_when_it_is_told_to() {
        let (plain, kinds) = lamp(&[]);
        assert_eq!(Hanging::of(&plain, &kinds), None);
        let (told, kinds) = lamp(&[("hangs", Value::Flag(true))]);
        let told = Hanging::of(&told, &kinds).unwrap();
        assert_eq!(told, hanging(84, ""));
        assert_eq!(told.what, What::Bulb);
        assert_eq!(hanging(84, HANGING_LAMP_FILE).what, What::LampOfTheGame);
        assert_eq!(hanging(84, "meshes/flask.glb").what, What::OtherModel);
    }

    #[test]
    fn the_wire_is_as_long_as_it_is_set_and_the_lamp_below_it_stays_as_it_is() {
        let as_made = &ASSETS.meshes[HANGING_LAMP];
        assert!(Arc::ptr_eq(&hanging(84, "").mesh(&ASSETS), as_made));
        let (lowest, _) = heights(as_made);
        for wire_cm in [10, 30, 200, 1_000] {
            let mesh = hanging(wire_cm, "").mesh(&ASSETS);
            let (low, high) = heights(&mesh);
            assert_eq!(low, lowest);
            assert!((high - f32::from(wire_cm)).abs() < 0.1, "{high}");
            assert_eq!(mesh.triangle_count(), as_made.triangle_count());
            assert!(Arc::ptr_eq(&mesh, &hanging(wire_cm, "").mesh(&ASSETS)));

            let wire = hanging(wire_cm, "meshes/flask.glb").mesh(&ASSETS);
            let (low, high) = heights(&wire);
            assert_eq!(low, 0.0);
            assert!((high - f32::from(wire_cm)).abs() < 0.1, "{high}");
            assert!(wire.triangle_count() < 50);
        }
        for wire_cm in 10..=300 {
            hanging(wire_cm, "").mesh(&ASSETS);
        }
        let made = MADE.lock().unwrap_or_else(PoisonError::into_inner);
        assert!(made.len() <= MOST_MADE);
    }
}
