use tickora_core::ecs::World;
use tickora_core::hash::StateHasher;
use tickora_objects::{Emitting, Objects};
use tickora_project::{Hundredths, Object, Value};
use tickora_render::math::Vec3;
use tickora_render::{Emitter, ParticleLook, Timing};

use crate::objects::{Table, place, turn};
use crate::parts::Parts;

const FALLS_AS_A_STONE: f64 = 981.0;

fn vector(table: Table, name: &str) -> Option<Vec3> {
    match table.value(name)? {
        Value::Vector(parts) => Some(parts.map(Hundredths::to_f64)),
        _ => None,
    }
}

fn count(table: Table, name: &str) -> Option<u32> {
    u32::try_from(table.whole(name)?).ok()
}

fn share(table: Table, name: &str) -> Option<f64> {
    Some(table.fixed(name)? / 100.0)
}

fn seed_of(object: &Object, table: Table) -> Option<u64> {
    let mut hasher = StateHasher::new();
    hasher.write_len_prefixed(object.id().as_str().as_bytes());
    hasher.write_u32(count(table, "seed")?);
    Some(hasher.finish())
}

pub(crate) fn emitter(object: &Object, table: Table) -> Option<Emitter> {
    Some(Emitter {
        at: place(object),
        turn: turn(object),
        size: vector(table, "size")?,
        amount: count(table, "amount")?,
        burst: count(table, "burst")?,
        life: table.fixed("life")?,
        pause: table.fixed("pause")?,
        speed: table.fixed("speed")?,
        direction: vector(table, "direction")?,
        spread: table.fixed("spread")?,
        gravity: share(table, "gravity")? * FALLS_AS_A_STONE,
        drag: table.fixed("drag")?,
        wind: vector(table, "wind")?,
        sway: table.fixed("sway")?,
        spin: table.fixed("spin")?,
        stretch: table.fixed("stretch")?,
        width: [table.fixed("width")?, table.fixed("width_at_end")?],
        color: [table.color("color")?, table.color("color_at_end")?],
        glow: [table.real("glow")?, table.real("glow_at_end")?],
        opacity: share(table, "opacity")?,
        fades_in: share(table, "fades_in")?,
        fades_out: share(table, "fades_out")?,
        hides: share(table, "hides")?,
        soft: table.fixed("soft")?,
        catches_light: table.flag("catches_light")?,
        look: match table.text("look")? {
            "speck" => ParticleLook::Speck,
            "puff" => ParticleLook::Puff,
            _ => return None,
        },
        uneven: share(table, "uneven")?,
        seen_to: table.fixed("seen_to")?,
        seed: seed_of(object, table)?,
        timing: Timing::always(),
    })
}

impl Parts {
    pub fn emitters(&self, objects: &Objects, world: &World) -> Vec<Emitter> {
        let emitting = objects.emitting(world).into_iter();
        let shown = emitting.filter_map(|it| {
            let Emitting {
                id,
                now,
                runs,
                bursts,
            } = it;
            let mut placed = self.particles.iter();
            let (_, emitter) = placed.find(|(placed, _)| placed.as_str() == id)?;
            Some(Emitter {
                timing: Timing { now, runs, bursts },
                ..emitter.clone()
            })
        });
        shown.collect()
    }
}
