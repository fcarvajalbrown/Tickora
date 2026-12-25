use tickora_core::ecs::{Component, FieldValue, Fields};
use tickora_core::hash::StateHasher;
use tickora_play::{Collapse, Tile};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gangway {
    pub link: usize,
    pub fall: Collapse,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bell {
    pub pillar: usize,
    pub rung: bool,
    pub since: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Gate {
    pub wound: u32,
    pub since: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sleep {
    pub clock: u32,
    pub deaths: u32,
    pub woken: bool,
    pub beast_fell: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Errand {
    #[default]
    Away,
    Idle,
    Bell,
    Crank,
    Listening,
    Fallen,
}

impl Errand {
    pub fn name(self) -> &'static str {
        match self {
            Errand::Away => "away",
            Errand::Idle => "idle",
            Errand::Bell => "bell",
            Errand::Crank => "crank",
            Errand::Listening => "listening",
            Errand::Fallen => "fallen",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StandIn {
    pub errand: Errand,
    pub to: Tile,
    pub timer: u32,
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

impl Component for StandIn {
    const NAME: &'static str = "stand_in";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_len_prefixed(self.errand.name().as_bytes());
        hasher.write_i32(self.to.row);
        hasher.write_i32(self.to.column);
        hasher.write_u32(self.timer);
    }

    fn fields(&self) -> Fields {
        vec![
            ("errand", FieldValue::Text(self.errand.name().to_string())),
            ("to_row", FieldValue::Int(i64::from(self.to.row))),
            ("to_column", FieldValue::Int(i64::from(self.to.column))),
            ("timer", FieldValue::Int(i64::from(self.timer))),
        ]
    }
}
