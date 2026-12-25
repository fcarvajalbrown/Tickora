#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    RingTheBell,
    KnockThePropOut,
    TurnTheCrank,
    GangwayGives,
    DoNotRun,
    GoUp,
}

impl Line {
    pub const ALL: [Line; 6] = [
        Line::RingTheBell,
        Line::KnockThePropOut,
        Line::TurnTheCrank,
        Line::GangwayGives,
        Line::DoNotRun,
        Line::GoUp,
    ];

    pub fn english(self) -> &'static str {
        match self {
            Line::RingTheBell => "E  RING THE SHIFT BELL",
            Line::KnockThePropOut => "E  KNOCK THE PROP OUT, THE GANGWAY FALLS",
            Line::TurnTheCrank => "HOLD E  CRANK THE GATE UP",
            Line::GangwayGives => "THE GANGWAY IS GIVING WAY",
            Line::DoNotRun => "IT RESTS ON PROPS, DO NOT RUN",
            Line::GoUp => "GO UP TO THE LIGHT",
        }
    }

    pub fn spanish(self) -> &'static str {
        match self {
            Line::RingTheBell => "E  TOCA LA CAMPANA DEL TURNO",
            Line::KnockThePropOut => "E  BOTA EL PUNTAL, LA PASARELA CAE",
            Line::TurnTheCrank => "MANTÉN E  SUBE LA REJA CON LA MANIVELA",
            Line::GangwayGives => "LA PASARELA ESTÁ CEDIENDO",
            Line::DoNotRun => "SE APOYA EN PUNTALES, NO CORRAS",
            Line::GoUp => "SUBE HACIA LA LUZ",
        }
    }
}
