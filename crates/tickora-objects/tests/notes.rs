mod support;

use support::{Closures, Game, at, level_with};
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_objects::{Ending, Hands, Kept, NoteState, Prompt, Thing};
use tickora_project::{Hundredths, WhileReading};

const SAME_NOTES: [u64; 2] = [1_972_625_307_994_176_418, 2_663_644_647_229_190_892];
const STARTED: &str = r#", "on": [{"when": "started", "run": "begin"}]"#;
const LAMP: &str = r#"{"id": "lamp-a", "kind": "point_light", "name": "Lamp", "at": [0, 300, 0], "set": {"fade": 60, "lit": false}}"#;
const SONG: &str = r#"{"id": "sound-a", "kind": "sound", "at": [0, 300, 0], "set": {"sound": "5000_ticks.wav", "starts_playing": true}}"#;

fn note(id: &str, set: &str) -> String {
    format!(
        r#"{{"id": "{id}", "kind": "note", "name": "{id}", "at": [80, 0, 170],
        "set": {{"model": "page.glb", "text": ["Dear all,", "run."], "sound": "paper.wav", "voice": "voice.wav"{set}}},
        "on": [{{"when": "read", "run": "read"}}, {{"when": "closed", "run": "closed"}}]}}"#
    )
}

fn here() -> Location {
    at(0, 0, 0)
}

fn functions() -> Closures {
    Closures::default()
        .with("begin", |room, _, _| {
            let lamp = room.object("Lamp")?;
            room.act(&lamp, "light")?;
            room.after(Hundredths::whole(5), "late")
        })
        .with("read", |_, _, _| Ok(()))
        .with("closed", |_, _, _| Ok(()))
        .with("late", |room, _, _| room.set("late", Kept::Flag(true)))
}

fn game(reading: WhileReading, set: &str) -> Game<Closures> {
    let level = level_with(STARTED, &[&note("note-a", set), LAMP, SONG]);
    Game::reading(level, reading, functions())
}

fn state(game: &Game<Closures>) -> NoteState {
    *game.world.query::<NoteState>()[0].1
}

fn ran(game: &Game<Closures>, function: &str) -> Vec<u64> {
    let ran = game.ran().into_iter();
    ran.filter(|it| it.1 == function).map(|it| it.0).collect()
}

#[test]
fn a_note_is_read_and_closed_with_use_both_ways() {
    for reading in WhileReading::ALL {
        let mut game = game(reading, "");
        game.stay(here(), 10);
        let prompt = game.prompt(here()).map(|(_, prompt)| prompt);
        assert_eq!(prompt, Some(Prompt::offer("read the letter")));
        assert_eq!(game.press(here()).as_deref(), Some("note-a"));
        assert_eq!(game.objects.sounds(), ["paper.wav"]);
        let page = game.objects.page().unwrap();
        assert_eq!((page.id, page.title), ("note-a", "note-a"));
        assert_eq!(page.text, ["Dear all,", "run."]);
        assert_eq!(page.voice, "voice.wav");
        assert!(game.objects.is_reading() && state(&game).read);
        assert_eq!(game.prompt(here()), None);
        game.stay(here(), 20);
        game.gaze = at(-1, 0, 0);
        assert_eq!(game.press(here()).as_deref(), Some("note-a"));
        assert!(!game.objects.is_reading());
        game.stay(here(), 3);
        let read_at = match reading {
            WhileReading::Stops => 31,
            WhileReading::GoesOn => 11,
        };
        assert_eq!(ran(&game, "read"), [read_at]);
        assert_eq!(ran(&game, "closed"), [32]);
        game.gaze = at(1, 0, 0);
        assert!(game.prompt(here()).is_some(), "it stays");
        assert_eq!(game.mistakes(), [""; 0]);
    }
}

#[test]
fn six_hundred_ticks_of_an_open_note_change_nothing_when_the_world_stops() {
    for reading in WhileReading::ALL {
        let mut game = game(reading, "");
        game.stay(here(), 10);
        game.step(here(), Some("note-a"));
        let left = game.objects.waiting()[0].ticks_left;
        let (hash, physics) = (game.hash(), game.physics.state_hash());
        game.stay(at(0, 300, 0), 600);
        let stops = reading == WhileReading::Stops;
        assert_eq!(game.objects.stands_still(), stops);
        assert_eq!(game.hash() == hash, stops);
        assert_eq!(game.physics.state_hash(), physics);
        assert_eq!(game.tick, 611);
        if stops {
            assert_eq!(game.objects.waiting()[0].ticks_left, left);
            game.step(here(), Some("note-a"));
            assert_eq!(game.objects.waiting()[0].ticks_left, left - 1);
        } else {
            assert_eq!(game.objects.waiting().len(), 0);
            assert_eq!(ran(&game, "late"), [300]);
        }
    }
}

#[test]
fn a_note_that_does_not_stay_is_gone_but_a_function_can_show_it() {
    for reading in WhileReading::ALL {
        let mut game = game(reading, r#", "stays": false, "title": "A letter""#);
        game.step(here(), Some("note-a"));
        assert_eq!(game.objects.page().unwrap().title, "A letter");
        game.step(here(), Some("note-a"));
        assert!(state(&game).gone);
        assert_eq!(game.prompt(here()), None);
        game.step(here(), Some("note-a"));
        assert!(!game.objects.is_reading());
        game.functions = functions().with("late", |room, _, _| {
            let note = room.object("note-a")?;
            room.act(&note, "show")
        });
        game.stay(here(), 300);
        assert!(game.objects.is_reading());
    }
}

#[test]
fn notes_shown_one_after_the_other_wait_when_the_world_stops() {
    for reading in WhileReading::ALL {
        let on =
            r#", "on": [{"when": "started", "run": "one"}, {"when": "started", "run": "two"}]"#;
        let level = level_with(on, &[&note("note-a", ""), &note("note-b", "")]);
        let show = |name: &'static str| {
            move |room: &mut tickora_objects::Room, _: &Thing, _: Option<&Thing>| {
                let note = room.object(name)?;
                room.act(&note, "show")
            }
        };
        let functions = functions()
            .with("one", show("note-a"))
            .with("two", show("note-b"));
        let mut game = Game::reading(level, reading, functions);
        let open = |game: &Game<Closures>| game.objects.page().map(|page| page.id.to_string());
        game.step(here(), None);
        if reading == WhileReading::Stops {
            assert_eq!(open(&game).as_deref(), Some("note-a"));
            game.stay(here(), 5);
            game.load(game.save()).unwrap();
            assert_eq!(open(&game).as_deref(), Some("note-a"));
            game.step(here(), Some("note-a"));
        }
        assert_eq!(open(&game).as_deref(), Some("note-b"));
        game.step(here(), Some("note-b"));
        assert_eq!(open(&game), None);
        assert_eq!(game.mistakes(), [""; 0]);
    }
}

#[test]
fn an_ending_closes_the_note_and_none_opens_after_it() {
    let functions = functions().with("read", |room, me, _| {
        room.act(&Thing::Level, "lose")?;
        room.act(me, "show")
    });
    let level = level_with("", &[&note("note-a", "")]);
    let mut game = Game::reading(level, WhileReading::GoesOn, functions);
    game.step(here(), Some("note-a"));
    game.step(here(), None);
    let lost = Ending {
        won: false,
        text: String::new(),
    };
    assert_eq!(game.objects.ending(), Some(&lost));
    assert!(!game.objects.is_reading());
}

#[test]
fn saving_and_loading_on_every_tick_changes_nothing_both_ways() {
    let both = WhileReading::ALL.map(|reading| {
        let play = |with_loads: bool| {
            let mut game = game(reading, "");
            let mut hashes = StateHasher::new();
            for tick in 0..400 {
                game.step(here(), (tick % 37 == 5).then_some("note-a"));
                hashes.write_u64(game.hash());
                if with_loads {
                    game.load(game.save()).unwrap();
                }
            }
            hashes.finish()
        };
        assert_eq!(play(true), play(false));
        play(false)
    });
    assert_eq!(both, SAME_NOTES);
}
