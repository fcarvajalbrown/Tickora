use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;

const PER_WHOLE: i64 = 100;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PhysicalMaterial {
    pub name: String,
    pub friction: Fx,
    pub restitution: Fx,
    pub density: Fx,
    pub surface: String,
}

const KNOWN: [(&str, i64, i64, i64); 5] = [
    ("default", 60, 0, 1_000),
    ("wood", 60, 10, 650),
    ("stone", 65, 5, 2_500),
    ("metal", 45, 10, 7_820),
    ("flesh", 90, 0, 1_070),
];

impl PhysicalMaterial {
    pub fn names() -> impl Iterator<Item = &'static str> {
        KNOWN.iter().map(|(name, ..)| *name)
    }

    pub fn known(name: &str) -> Option<PhysicalMaterial> {
        let (name, friction, restitution, density) =
            KNOWN.iter().find(|(known, ..)| *known == name)?;
        Some(PhysicalMaterial {
            name: name.to_string(),
            friction: Fx::from_ratio(*friction, PER_WHOLE),
            restitution: Fx::from_ratio(*restitution, PER_WHOLE),
            density: Fx::from_int(*density as i32),
            surface: name.to_string(),
        })
    }

    pub(crate) fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_len_prefixed(self.name.as_bytes());
        hasher.write_len_prefixed(self.surface.as_bytes());
        for value in [self.friction, self.restitution, self.density] {
            value.hash_into(hasher);
        }
    }

    pub(crate) fn fault(&self) -> Option<&'static str> {
        let above = Fx::from_int(10);
        if self.friction < Fx::ZERO || self.friction > above {
            Some("has a friction that is not from 0 to 10")
        } else if self.restitution < Fx::ZERO || self.restitution > Fx::ONE {
            Some("has a bounce that is not from 0 to 1")
        } else if self.density <= Fx::ZERO {
            Some("has a density that is not above 0")
        } else {
            None
        }
    }
}

impl Default for PhysicalMaterial {
    fn default() -> PhysicalMaterial {
        PhysicalMaterial::known(KNOWN[0].0).expect("the first material is in its own list")
    }
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub struct CollisionProfile {
    pub bodies: bool,
    pub characters: bool,
    pub sight: bool,
    pub sound: bool,
}

const PROFILES: [(&str, CollisionProfile); 3] = [
    ("block_all", CollisionProfile::BLOCK_ALL),
    ("characters_only", CollisionProfile::CHARACTERS_ONLY),
    ("see_through", CollisionProfile::SEE_THROUGH),
];

impl CollisionProfile {
    pub const BLOCK_ALL: CollisionProfile = CollisionProfile {
        bodies: true,
        characters: true,
        sight: true,
        sound: true,
    };
    pub const CHARACTERS_ONLY: CollisionProfile = CollisionProfile {
        bodies: false,
        characters: true,
        sight: false,
        sound: false,
    };
    pub const SEE_THROUGH: CollisionProfile = CollisionProfile {
        bodies: true,
        characters: true,
        sight: false,
        sound: false,
    };

    pub fn names() -> impl Iterator<Item = &'static str> {
        PROFILES.iter().map(|(name, _)| *name)
    }

    pub fn known(name: &str) -> Option<CollisionProfile> {
        let (_, profile) = PROFILES.iter().find(|(known, _)| *known == name)?;
        Some(*profile)
    }

    pub(crate) fn bits(&self) -> u8 {
        [self.bodies, self.characters, self.sight, self.sound]
            .iter()
            .enumerate()
            .map(|(at, stops)| u8::from(*stops) << at)
            .sum()
    }

    pub(crate) fn from_bits(bits: u8) -> Option<CollisionProfile> {
        let stops = |at: u8| bits >> at & 1 == 1;
        (bits < 16).then(|| CollisionProfile {
            bodies: stops(0),
            characters: stops(1),
            sight: stops(2),
            sound: stops(3),
        })
    }
}

impl Default for CollisionProfile {
    fn default() -> CollisionProfile {
        CollisionProfile::BLOCK_ALL
    }
}
