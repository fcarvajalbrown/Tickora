use crate::words::Words;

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

    pub fn words(self) -> Words {
        match self {
            Line::RingTheBell => {
                Words::new("E  RING THE SHIFT BELL", "E  TOCA LA CAMPANA DEL TURNO")
            }
            Line::KnockThePropOut => Words::new(
                "E  KNOCK THE PROP OUT, THE GANGWAY FALLS",
                "E  BOTA EL PUNTAL, LA PASARELA CAE",
            ),
            Line::TurnTheCrank => Words::new(
                "HOLD E  CRANK THE GATE UP",
                "MANTÉN E  SUBE LA REJA CON LA MANIVELA",
            ),
            Line::GangwayGives => {
                Words::new("THE GANGWAY IS GIVING WAY", "LA PASARELA ESTÁ CEDIENDO")
            }
            Line::DoNotRun => Words::new(
                "IT RESTS ON PROPS, DO NOT RUN",
                "SE APOYA EN PUNTALES, NO CORRAS",
            ),
            Line::GoUp => Words::new("GO UP TO THE LIGHT", "SUBE HACIA LA LUZ"),
        }
    }
}
