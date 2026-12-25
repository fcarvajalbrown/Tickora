use tickora_core::ecs::{Component, FieldValue, Fields};
use tickora_core::hash::StateHasher;
use tickora_play::Collapse;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Gangway {
    pub link: usize,
    pub fall: Collapse,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Bell {
    pub pillar: usize,
    pub rung: bool,
    pub since: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Gate {
    pub wound: u32,
    pub since: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Sleep {
    pub clock: u32,
    pub deaths: u32,
    pub woken: bool,
    pub beast_fell: bool,
}

impl Component for Gangway {
    const NAME: &'static str = "gangway";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_u32(self.link as u32);
        self.fall.hash_into(hasher);
    }

    fn fields(&self) -> Fields {
        let mut fields = vec![("link", FieldValue::Int(self.link as i64))];
        fields.extend(self.fall.fields());
        fields
    }
}

impl Component for Bell {
    const NAME: &'static str = "bell";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_u32(self.pillar as u32);
        hasher.write_bool(self.rung);
        hasher.write_u32(self.since);
    }

    fn fields(&self) -> Fields {
        vec![
            ("pillar", FieldValue::Int(self.pillar as i64)),
            ("rung", FieldValue::Bool(self.rung)),
            ("since", FieldValue::Int(i64::from(self.since))),
        ]
    }
}

impl Component for Gate {
    const NAME: &'static str = "gate";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_u32(self.wound);
        hasher.write_u32(self.since);
    }

    fn fields(&self) -> Fields {
        vec![
            ("wound", FieldValue::Int(i64::from(self.wound))),
            ("since", FieldValue::Int(i64::from(self.since))),
        ]
    }
}

impl Component for Sleep {
    const NAME: &'static str = "sleep";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_u32(self.clock);
        hasher.write_u32(self.deaths);
        hasher.write_bool(self.woken);
        hasher.write_bool(self.beast_fell);
    }

    fn fields(&self) -> Fields {
        vec![
            ("clock", FieldValue::Int(i64::from(self.clock))),
            ("deaths", FieldValue::Int(i64::from(self.deaths))),
            ("woken", FieldValue::Bool(self.woken)),
            ("beast_fell", FieldValue::Bool(self.beast_fell)),
        ]
    }
}
