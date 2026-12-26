use tickora_audio::{Echo, Mood};
use tickora_core::ecs::World;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_physics::Axes;
use tickora_project::{ECHO_ZONE, Hundredths};
use tickora_script::{Kept, Thing};

use crate::plan::Row;
use crate::stages::Objects;
use crate::volume::Volume;

const MUSIC: &str = "music";

fn milliseconds(seconds: Hundredths) -> u32 {
    u32::try_from(seconds.count() * 10).unwrap_or_default()
}

fn half_of(row: &Row) -> Location {
    let [x, y, z] = row.size().map(|side| side.to_fx() / Fx::from_int(2));
    Location::new(x, y, z)
}

fn is_inside(row: &Row, at: Location) -> bool {
    let [pitch, yaw, roll] = row.turn;
    let axes = Axes::from_degrees(pitch, yaw, roll);
    Volume::around(row.at, axes, half_of(row)).contains(at)
}

fn before_the_others(row: &Row) -> (u32, i128) {
    let sides = row.size().map(|side| i128::from(side.count()));
    (row.count("priority"), -sides.into_iter().product::<i128>())
}

fn echo_of(row: &Row) -> Echo {
    Echo {
        ring_ms: milliseconds(row.number("ring")),
        dullness: row.share("dullness"),
        amount: row.share("amount"),
        delay_ms: milliseconds(row.number("delay")),
        fade_ms: milliseconds(row.number("fade")),
    }
}

impl Objects {
    pub fn echo_at(&self, world: &World, ears: Location) -> Option<Echo> {
        let plan = self.plan();
        let zones = plan.rows.iter().filter(|row| row.kind.base() == ECHO_ZONE);
        zones
            .filter(|row| row.is_on(world) && is_inside(row, ears))
            .max_by_key(|row| before_the_others(row))
            .map(echo_of)
    }

    pub fn mood(&self, world: &World) -> Mood {
        if self.is_hunted(world) {
            Mood::Hunted
        } else if self.creatures(world).any(|it| it.is_searching) {
            Mood::Searched
        } else {
            Mood::Calm
        }
    }

    pub fn music(&self) -> Option<String> {
        match self.plan().setting(&Thing::Level, MUSIC) {
            Ok(Kept::Text(file)) if !file.is_empty() => Some(file),
            _ => None,
        }
    }
}
