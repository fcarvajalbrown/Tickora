use tickora_core::rng::Rng;
use tickora_project::{
    Effect, Going, Hundredths, Mark, Meter, Meters, Move, OnScreen, Show, Then, While,
};

const OXYGEN: &str = r#"{
  "format": "tickora-meter 0",
  "label": "Air",
  "from": 0,
  "to": 100,
  "starts_at": 100,
  "moves": [
    {
      "while": "creature_near",
      "within": 900,
      "by": -2.5
    }
  ],
  "marks": [
    {
      "at": 25,
      "going": "down",
      "run": "gasp"
    },
    {
      "at": 0,
      "going": "down",
      "ends": "You could not breathe."
    }
  ],
  "shows": [
    {
      "effect": "dark_edges",
      "from": 40,
      "to": 0,
      "strength": 80
    },
    {
      "effect": "sound",
      "file": "audio/breath.wav",
      "from": 40,
      "to": 0
    }
  ],
  "on_screen": "when_it_moves"
}
"#;

fn read(text: &str) -> Result<Meter, String> {
    Meter::read(text.as_bytes()).map_err(|error| error.to_string())
}

fn with(old: &str, new: &str) -> String {
    assert!(OXYGEN.contains(old), "{old}");
    OXYGEN.replacen(old, new, 1)
}

#[test]
fn the_meter_of_the_design_is_read_and_written_with_the_same_bytes() {
    let meter = read(OXYGEN).unwrap();
    assert_eq!(meter.write(), OXYGEN);
    let near = Move {
        when: While::CreatureNear,
        within: Hundredths::whole(900),
        by: Hundredths::new(-250).unwrap(),
    };
    assert_eq!(meter.moves, [near]);
    assert_eq!(meter.marks[0].then, Then::Run("gasp".to_string()));
    assert_eq!(meter.on_screen, OnScreen::WhenItMoves);
}

#[test]
fn a_thousand_random_meters_keep_their_bytes() {
    let mut rng = Rng::from_seed(12);
    let inside = |rng: &mut Rng| Hundredths::new(rng.below(10_001).into()).unwrap();
    for _ in 0..1_000 {
        let mut meter = Meter::new("Miedo");
        meter.starts_at = inside(&mut rng);
        meter.is_the_lamp = rng.chance(1, 4);
        for _ in 0..rng.below(3) {
            let is_near = rng.chance(1, 2);
            meter.moves.push(Move {
                when: if is_near {
                    While::CreatureNear
                } else {
                    While::Hunted
                },
                within: Hundredths::whole(if is_near { 300 } else { 0 }),
                by: inside(&mut rng),
            });
        }
        for _ in 0..rng.below(3) {
            meter.marks.push(Mark {
                at: inside(&mut rng),
                going: if rng.chance(1, 2) {
                    Going::Up
                } else {
                    Going::Down
                },
                then: if rng.chance(1, 2) {
                    Then::Run("shiver".to_string())
                } else {
                    Then::Ends("Fin.".to_string())
                },
                once: rng.chance(1, 2),
            });
        }
        if rng.chance(1, 2) {
            meter.shows.push(Show {
                effect: Effect::Grain,
                file: String::new(),
                from: Hundredths::ZERO,
                to: Hundredths::whole(100),
                strength: inside(&mut rng),
            });
        }
        let text = meter.write();
        let again = read(&text).unwrap();
        assert_eq!(again, meter);
        assert_eq!(again.write(), text);
    }
}

#[test]
fn every_mistake_names_the_member_and_what_is_accepted() {
    for (old, new, said) in [
        ("\"to\": 100", "\"to\": 0", "not below"),
        ("\"starts_at\": 100", "\"starts_at\": 101", "from 0 to 100"),
        ("creature_near", "creature_far", "hunted"),
        ("\"within\": 900,\n      ", "", "needs \"within\""),
        ("creature_near", "always", "goes only with"),
        ("\"at\": 25", "\"at\": 125", "outside the meter"),
        ("\"going\": \"down\"", "\"going\": \"left\"", "up, down"),
        (
            "\"run\": \"gasp\"",
            "\"once\": true",
            "either \"run\" or \"ends\"",
        ),
        ("\"strength\": 80", "\"strength\": 180", "from 0 to 100"),
        (
            "\"to\": 0,\n      \"strength\"",
            "\"to\": 40,\n      \"strength\"",
            "never grows",
        ),
        (
            "\"effect\": \"dark_edges\"",
            "\"effect\": \"sound\"",
            "needs \"file\"",
        ),
        ("when_it_moves", "sometimes", "never, when_it_moves, always"),
    ] {
        let reason = read(&with(old, new)).unwrap_err();
        assert!(reason.contains(said), "{old}: {reason}");
    }
}

#[test]
fn there_is_one_lamp() {
    let mut meters = Meters::default();
    let mut battery = Meter::new("Battery");
    battery.is_the_lamp = true;
    meters.add("battery", battery.clone()).unwrap();
    meters.add("battery", battery.clone()).unwrap();
    let second = meters.add("candle", battery).unwrap_err();
    assert!(second.contains("meters/battery.meter.json"), "{second}");
    assert!(meters.get("candle").is_none());
}
