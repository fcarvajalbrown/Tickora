#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WorldId {
    pub index1: u16,
    pub generation: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct BodyId {
    pub index1: i32,
    pub world0: u16,
    pub generation: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct ShapeId {
    pub index1: i32,
    pub world0: u16,
    pub generation: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct JointId {
    pub index1: i32,
    pub world0: u16,
    pub generation: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct ContactId {
    pub index1: i32,
    pub world0: u16,
    pub padding: i16,
    pub generation: u32,
}

pub const NULL_WORLD_ID: WorldId = WorldId {
    index1: 0,
    generation: 0,
};

pub const NULL_BODY_ID: BodyId = BodyId {
    index1: 0,
    world0: 0,
    generation: 0,
};

pub const NULL_SHAPE_ID: ShapeId = ShapeId {
    index1: 0,
    world0: 0,
    generation: 0,
};

pub const NULL_JOINT_ID: JointId = JointId {
    index1: 0,
    world0: 0,
    generation: 0,
};

pub const NULL_CONTACT_ID: ContactId = ContactId {
    index1: 0,
    world0: 0,
    padding: 0,
    generation: 0,
};

impl WorldId {
    pub fn store(self) -> u32 {
        ((self.index1 as u32) << 16) | (self.generation as u32)
    }

    pub fn load(x: u32) -> WorldId {
        WorldId {
            index1: (x >> 16) as u16,
            generation: x as u16,
        }
    }

    pub fn is_null(self) -> bool {
        self.index1 == 0
    }

    pub fn is_non_null(self) -> bool {
        self.index1 != 0
    }
}

macro_rules! impl_u64_id {
    ($ty:ident) => {
        impl $ty {
            pub fn store(self) -> u64 {
                ((self.index1 as u64) << 32)
                    | ((self.world0 as u64) << 16)
                    | (self.generation as u64)
            }

            pub fn load(x: u64) -> $ty {
                $ty {
                    index1: (x >> 32) as i32,
                    world0: (x >> 16) as u16,
                    generation: x as u16,
                }
            }

            pub fn is_null(self) -> bool {
                self.index1 == 0
            }

            pub fn is_non_null(self) -> bool {
                self.index1 != 0
            }

            pub fn id_equals(self, other: Self) -> bool {
                self.index1 == other.index1
                    && self.world0 == other.world0
                    && self.generation == other.generation
            }
        }
    };
}

impl_u64_id!(BodyId);
impl_u64_id!(ShapeId);
impl_u64_id!(JointId);

impl ContactId {
    pub fn store(self) -> [u32; 3] {
        [self.index1 as u32, self.world0 as u32, self.generation]
    }

    pub fn load(values: [u32; 3]) -> ContactId {
        ContactId {
            index1: values[0] as i32,
            world0: values[1] as u16,
            padding: 0,
            generation: values[2],
        }
    }

    pub fn is_null(self) -> bool {
        self.index1 == 0
    }

    pub fn is_non_null(self) -> bool {
        self.index1 != 0
    }

    pub fn id_equals(self, other: Self) -> bool {
        self.index1 == other.index1
            && self.world0 == other.world0
            && self.generation == other.generation
    }
}
