use crate::animated_kind::animated_mesh;
use crate::area_kinds::{stick_area, zoom_area};
use crate::breaking_kind::breakable;
use crate::echo_kind::{MUSIC_FILES, echo_zone};
use crate::hiding_kinds::{hiding_spot, no_go_area, path_node, with_a_path};
use crate::kind::{
    Answers, COLLISION_PROFILES, COLLISIONS, Kind, Kinds, PHYSICAL_MATERIALS, Type, Unit, Value,
};
use crate::light_kind::light_box;
use crate::machine_kinds::{ladder, ledge, lever, lift, wheel};
use crate::number::Hundredths;
use crate::particle_kinds::{particles, presets};
use crate::rope_kinds::{cart, rail, rope, trolley};
use crate::text_file::MATERIAL_ENDING;
use crate::water_kind::water;
use tickora_core::limits::{
    LONGEST_MOVING_SIDE_CM, THINNEST_LOOSE_PART_CM, THINNEST_LOOSE_WALL_CM,
};

pub const MODELS: [&str; 2] = [".glb", ".gltf"];
pub const SOUNDS: [&str; 5] = [".wav", ".ogg", ".oga", ".mp3", ".flac"];
pub const MOST_CREATURES: usize = 8;
pub const TREE_ENDING: &str = ".tree";
pub const LONGEST_NOTE: usize = 4_000;
const SMALLEST_REAL: f64 = 0.001;
const BIGGEST_REAL: f64 = 1_000_000.0;

fn above_zero() -> Type {
    Type::Real {
        min: SMALLEST_REAL,
        max: BIGGEST_REAL,
    }
}

fn at_least_zero() -> Type {
    Type::Real {
        min: 0.0,
        max: BIGGEST_REAL,
    }
}

fn share(max: f64) -> Type {
    Type::Real { min: 0.0, max }
}

fn length() -> Type {
    Type::Fixed {
        min: Hundredths::SMALLEST,
        max: Hundredths::MAX,
    }
}

fn anywhere() -> Type {
    Type::Fixed {
        min: Hundredths::MIN,
        max: Hundredths::MAX,
    }
}

fn cm(value: i16) -> Value {
    Value::Fixed(Hundredths::whole(value))
}

fn world() -> Result<Kind, String> {
    let black = Value::Color([0.0; 3]);
    let white = Value::Color([1.0; 3]);
    Kind::new("world", "What holds everywhere in the level")
        .has(
            "ambient",
            Type::Color,
            Unit::None,
            black.clone(),
            "Light that reaches every surface",
        )?
        .has(
            "exposure",
            above_zero(),
            Unit::None,
            Value::Real(1.0),
            "How bright the picture is",
        )?
        .has(
            "white_point",
            above_zero(),
            Unit::None,
            Value::Real(11.2),
            "The light that is drawn as pure white",
        )?
        .has(
            "fog_color",
            Type::Color,
            Unit::None,
            black,
            "Colour of the fog",
        )?
        .has(
            "fog_density",
            share(1.0),
            Unit::None,
            Value::Real(0.0),
            "How much the fog hides at its end; 0 switches it off",
        )?
        .has(
            "fog_start",
            anywhere(),
            Unit::Centimetres,
            cm(0),
            "Distance at which the fog starts",
        )?
        .has(
            "fog_end",
            length(),
            Unit::Centimetres,
            cm(1_000),
            "Distance at which the fog is thickest",
        )?
        .has(
            "fog_falloff",
            above_zero(),
            Unit::None,
            Value::Real(1.0),
            "How the fog grows between start and end; 1 is even",
        )?
        .has(
            "bloom_strength",
            at_least_zero(),
            Unit::None,
            Value::Real(0.0),
            "Glow around bright places; 0 switches it off",
        )?
        .has(
            "bloom_threshold",
            at_least_zero(),
            Unit::None,
            Value::Real(11.2),
            "Light above which a place glows",
        )?
        .has(
            "bloom_width",
            Type::Real {
                min: 0.25,
                max: 8.0,
            },
            Unit::None,
            Value::Real(1.0),
            "How far the glow reaches",
        )?
        .has(
            "bloom_tint",
            Type::Color,
            Unit::None,
            white,
            "Colour of the glow",
        )?
        .has(
            "grain",
            share(1.0),
            Unit::None,
            Value::Real(0.0),
            "Film grain",
        )?
        .has(
            "vignette",
            share(1.0),
            Unit::None,
            Value::Real(0.0),
            "Darker corners",
        )?
        .has(
            "saturation",
            share(4.0),
            Unit::None,
            Value::Real(1.0),
            "Strength of the colours; 0 is grey",
        )?
        .has(
            "music",
            Type::asset_or_none(&MUSIC_FILES),
            Unit::None,
            nothing(),
            "Music in layers that follows the creatures of the level, a text file in assets/music",
        )?
        .has(
            "pushes_things",
            Type::Flag,
            Unit::None,
            Value::Flag(false),
            "Whether the player pushes loose things by walking into them, weighs on what he stands on and rides on it; on in new levels",
        )?
        .has(
            "water_puts_out_lamp",
            Type::Flag,
            Unit::None,
            Value::Flag(false),
            "Whether the lamp in the player's hand goes out when he goes under water",
        )?
        .event(
            "started",
            "The player is here for the first time; never after a load",
        )?
        .event("entered", "The player came in, at every visit")?
        .event("left", "The player goes to another level")?
        .action("win", "Ends the game: the player got out")?
        .action("lose", "Ends the game: the player was caught")
}

fn light(name: &str, help: &str) -> Result<Kind, String> {
    let by_hand = Type::choice(&["nobody", "light_it", "both"]);
    working(name, help)?
        .has(
            "color",
            Type::Color,
            Unit::None,
            Value::Color([1.0; 3]),
            "Colour of the light",
        )?
        .has(
            "intensity",
            at_least_zero(),
            Unit::None,
            Value::Real(1.0),
            "Strength of the light",
        )?
        .has(
            "attenuation_radius",
            length(),
            Unit::Centimetres,
            cm(500),
            "Distance at which the light ends",
        )?
        .has(
            "falloff_pow",
            above_zero(),
            Unit::None,
            Value::Real(1.0),
            "How the light weakens with distance; 1 is even",
        )?
        .has(
            "cast_specular",
            Type::Flag,
            Unit::None,
            Value::Flag(true),
            "Whether the light makes highlights",
        )?
        .has(
            "lit",
            Type::Flag,
            Unit::None,
            Value::Flag(true),
            "Whether it is lit at the start",
        )?
        .has(
            "fade",
            between(0.0, 60.0),
            Unit::Seconds,
            amount(0.0),
            "Time to come on or go out",
        )?
        .has(
            "flicker",
            percent(100.0),
            Unit::Percent,
            amount(0.0),
            "How much it wavers",
        )?
        .has(
            "model",
            model_or_none(),
            Unit::None,
            nothing(),
            "The lamp itself, its origin where the light is",
        )?
        .has(
            "glow",
            model_or_none(),
            Unit::None,
            nothing(),
            "Drawn bright, and only while the lamp is lit",
        )?
        .has(
            "hangs",
            Type::Flag,
            Unit::None,
            Value::Flag(false),
            "Whether it hangs on a wire; without a model of its own the game draws a bulb there",
        )?
        .has(
            "wire_length",
            Type::Fixed {
                min: Hundredths::whole(10),
                max: Hundredths::whole(1_000),
            },
            Unit::Centimetres,
            cm(84),
            "How far the wire goes up from the light, when it hangs",
        )?
        .has(
            "by_hand",
            by_hand,
            Unit::None,
            word("nobody"),
            "What the player may do: nobody, light it, or both light it and put it out",
        )?
        .has(
            "light_sound",
            sound_or_none(),
            Unit::None,
            nothing(),
            "Played when it is lit",
        )?
        .has(
            "out_sound",
            sound_or_none(),
            Unit::None,
            nothing(),
            "Played when it goes out",
        )?
        .has(
            "goes_out_in_water",
            Type::Flag,
            Unit::None,
            Value::Flag(false),
            "Whether it goes out when water rises over it, and cannot be lit there",
        )?
        .event("lit", "It was lit")?
        .event("put_out", "It was put out")?
        .action("light", "Lights it")?
        .action("put_out", "Puts it out")?
        .action("toggle", "Lights it, or puts it out when it is lit")?
        .reading("is_lit", Answers::YesOrNo, "Whether it is lit")
}

fn spot_light() -> Result<Kind, String> {
    let angle = Type::Fixed {
        min: Hundredths::whole(1),
        max: Hundredths::whole(179),
    };
    let sharpness = Type::choice(&["low", "medium", "high"]);
    light("spot_light", "A light that shines in a cone")?
        .has("fov", angle, Unit::Degrees, cm(60), "Width of the cone")?
        .has(
            "near_plane",
            length(),
            Unit::Centimetres,
            cm(10),
            "Distance at which the beam and its shadows start",
        )?
        .has(
            "spot_falloff_pow",
            above_zero(),
            Unit::None,
            Value::Real(1.0),
            "How the light weakens towards the edge of the cone",
        )?
        .has(
            "cast_shadows",
            Type::Flag,
            Unit::None,
            Value::Flag(false),
            "Whether objects block the light",
        )?
        .has(
            "shadow_resolution",
            sharpness,
            Unit::None,
            Value::Text("high".to_string()),
            "How sharp the shadows are",
        )?
        .has(
            "haze",
            at_least_zero(),
            Unit::None,
            Value::Real(0.0),
            "How much of the beam shows in the air",
        )
}

pub(crate) fn amount(value: f64) -> Value {
    Value::Fixed(hundredths(value))
}

fn hundredths(value: f64) -> Hundredths {
    Hundredths::nearest(value).expect("the engine's own numbers fit")
}

pub(crate) fn between(min: f64, max: f64) -> Type {
    Type::Fixed {
        min: hundredths(min),
        max: hundredths(max),
    }
}

pub(crate) fn percent(max: f64) -> Type {
    between(0.0, max)
}

pub(crate) fn word(text: &str) -> Value {
    Value::Text(text.to_string())
}

pub(crate) fn nothing() -> Value {
    word("")
}

pub(crate) fn model_or_none() -> Type {
    Type::asset_or_none(&MODELS)
}

pub(crate) fn sound_or_none() -> Type {
    Type::asset_or_none(&SOUNDS)
}

pub(crate) fn box_size() -> Type {
    Type::Vector {
        min: Hundredths::SMALLEST,
        max: Hundredths::MAX,
    }
}

pub(crate) fn in_hundredths(centimetres: i32) -> i64 {
    i64::from(centimetres) * Hundredths::whole(1).count()
}

pub(crate) fn solid_size(shortest_in_hundredths: i64, longest_cm: i32) -> Type {
    let [min, max] = [shortest_in_hundredths, in_hundredths(longest_cm)]
        .map(|count| Hundredths::new(count).expect("the engine's own numbers fit"));
    Type::Vector { min, max }
}

pub(crate) fn box_of(width: i16, depth: i16, height: i16) -> Value {
    Value::Vector([width, depth, height].map(Hundredths::whole))
}

pub(crate) fn working(name: &str, help: &str) -> Result<Kind, String> {
    Kind::new(name, help)
        .has(
            "enabled",
            Type::Flag,
            Unit::None,
            Value::Flag(true),
            "An object that is off does nothing and cannot be used, but is still drawn",
        )?
        .action("switch_on", "Switches the object on")?
        .action(
            "switch_off",
            "Switches the object off, so it does nothing and cannot be used",
        )?
        .reading(
            "is_on",
            Answers::YesOrNo,
            "Whether the object is switched on",
        )
}

pub(crate) fn loudness(kind: Kind, default: f64, help: &str) -> Result<Kind, String> {
    kind.has(
        "loudness",
        percent(100.0),
        Unit::Percent,
        amount(default),
        help,
    )
}

fn exit() -> Result<Kind, String> {
    let leave_by = Type::choice(&["use", "walking_in"]);
    working(
        "exit",
        "A way out: it wins the game or leads to another level",
    )?
    .has(
        "size",
        box_size(),
        Unit::Centimetres,
        box_of(100, 100, 200),
        "Full size of the way out, around its place",
    )?
    .has(
        "leave_by",
        leave_by,
        Unit::None,
        word("use"),
        "How the player leaves",
    )?
    .has(
        "prompt",
        Type::Text,
        Unit::None,
        word("climb out"),
        "What the player reads when it can be used",
    )?
    .has(
        "locked",
        Type::Flag,
        Unit::None,
        Value::Flag(false),
        "A locked exit cannot be used until a function unlocks it",
    )?
    .has(
        "locked_text",
        Type::Text,
        Unit::None,
        word("It will not open."),
        "What the player reads when it is tried while locked",
    )?
    .has(
        "ending",
        Type::Text,
        Unit::None,
        word("You are out."),
        "What the end screen says",
    )?
    .has(
        "leads_to",
        Type::Level,
        Unit::None,
        nothing(),
        "The level behind this way out; without one it wins the game",
    )?
    .has(
        "arrives_at",
        Type::Text,
        Unit::None,
        nothing(),
        "The arrival in that level, by name or id; without one the player stands at its start",
    )?
    .has(
        "followed",
        Type::Flag,
        Unit::None,
        Value::Flag(true),
        "Whether a creature that comes along can follow the player this way",
    )?
    .has(
        "sound",
        sound_or_none(),
        Unit::None,
        nothing(),
        "Played on leaving",
    )?
    .event("used", "The player left through it")?
    .event("tried_locked", "The player tried it while it was locked")?
    .action("lock", "Locks it")?
    .action("unlock", "Unlocks it")?
    .action("leave", "Sends the player through it from wherever he is")?
    .reading("is_locked", Answers::YesOrNo, "Whether it is locked")
}

fn arrival() -> Result<Kind, String> {
    let arrival = Kind::new(
        "arrival",
        "Where the player stands when he comes from another level, looking along its arrow",
    );
    let arrival = arrival.has(
        "sound",
        sound_or_none(),
        Unit::None,
        nothing(),
        "Played there when somebody comes through",
    )?;
    Ok(arrival.upright())
}

fn door() -> Result<Kind, String> {
    let opening = || between(20.0, 400.0);
    let leaves = Type::choice(&["left", "right", "both"]);
    let opens_by = Type::choice(&["hand", "drag", "events"]);
    let creature = Type::choice(&["opens", "breaks", "stops"]);
    let door = working("door", "A door that can be opened, shut, locked and broken")?
        .needs("model", Type::asset(&MODELS), Unit::None, "One leaf, its origin at the hinge on the floor")?
        .has("frame", model_or_none(), Unit::None, nothing(), "The part that does not move, its origin in the middle of the doorway")?
        .has("leaves", leaves, Unit::None, word("left"), "Which side the hinge is on, seen from the front; both is a double door")?
        .has("width", opening(), Unit::Centimetres, amount(130.0), "Width of the opening")?
        .has("height", opening(), Unit::Centimetres, amount(245.0), "Height of the opening")?
        .has("opens_to", between(5.0, 170.0), Unit::Degrees, amount(96.0), "How far it swings")?
        .has("swing_time", between(0.05, 60.0), Unit::Seconds, amount(0.67), "Time from shut to open")?
        .has("starts_open", Type::Flag, Unit::None, Value::Flag(false), "Whether it is open at the start")?
        .has("opens_by", opens_by, Unit::None, word("hand"), "hand: one press opens or shuts it. drag: the player takes hold of it and moves it; for a door of one leaf. events: only a function or the creature moves it")?
        .has("locked", Type::Flag, Unit::None, Value::Flag(false), "Whether it is locked at the start")?
        .has("key", Type::object_or_none(&["key"]), Unit::None, nothing(), "The key of this level that unlocks it; without one only a function can")?
        .has("opens_with", Type::Text, Unit::None, nothing(), "The item in the player's pack that unlocks it, by the name of its file; it works in every level")?
        .has("takes_it", Type::Flag, Unit::None, Value::Flag(false), "Whether that item is gone from the pack after it")?
        .has("locked_text", Type::Text, Unit::None, word("It is locked."), "What the player reads when it is tried without the key")?
        .has("creature", creature, Unit::None, word("opens"), "What the creature does with it: opens it when it is not locked, breaks it even when it is, or stops at it")?
        .has("holds_for", between(0.5, 600.0), Unit::Seconds, amount(8.0), "How long it stands against a creature that breaks it")?
        .has("open_sound", sound_or_none(), Unit::None, nothing(), "Played when it opens")?
        .has("shut_sound", sound_or_none(), Unit::None, nothing(), "Played when it shuts")?
        .has("locked_sound", sound_or_none(), Unit::None, nothing(), "Played when it is tried while locked")?
        .has("unlock_sound", sound_or_none(), Unit::None, nothing(), "Played when it is unlocked")?
        .has("break_sound", sound_or_none(), Unit::None, nothing(), "Played when it breaks")?
        .event("opened", "It started to open")?
        .event("shut", "It is fully shut")?
        .event("unlocked", "It was unlocked")?
        .event("tried_locked", "The player tried it while it was locked")?
        .event("broken", "The creature broke it")?
        .action("open", "Opens it, unless it is locked")?
        .action("shut", "Shuts it")?
        .action("toggle", "Opens it, or shuts it when it is open")?
        .action("lock", "Locks it, once it is shut")?
        .action("unlock", "Unlocks it")?
        .reading("is_open", Answers::YesOrNo, "Whether it is not fully shut")?
        .reading("is_locked", Answers::YesOrNo, "Whether it is locked")?
        .reading("is_broken", Answers::YesOrNo, "Whether it is broken")?;
    loudness(
        door,
        80.0,
        "How loud opening and shutting is to the creature",
    )
    .map(Kind::upright)
}

pub(crate) fn held(kind: Kind) -> Result<Kind, String> {
    kind.event("grabbed", "The player took hold of it")?
        .event(
            "let_go",
            "The player let go of it, or it was pulled out of his hand",
        )?
        .event("thrown", "The player threw it")?
        .reading("is_held", Answers::YesOrNo, "Whether the player holds it")
}

fn loose_thing() -> Result<Kind, String> {
    let thing = working(
        "loose_thing",
        "A thing that falls, tumbles, and can be picked up and thrown",
    )?
    .needs(
        "model",
        Type::asset(&MODELS),
        Unit::None,
        "How it looks, its origin in the middle of its underside",
    )?
    .has(
        "shape",
        Type::choice(&["box", "barrel", "ball"]),
        Unit::None,
        word("box"),
        "Its simple outline, which is what falls and rolls",
    )?
    .has(
        "size",
        solid_size(
            in_hundredths(THINNEST_LOOSE_PART_CM),
            LONGEST_MOVING_SIDE_CM,
        ),
        Unit::Centimetres,
        box_of(30, 30, 30),
        "Full size of that outline: depth, width, height. A barrel and a ball stand in it",
    )?
    .has(
        "weight",
        between(0.05, 1000.0),
        Unit::None,
        amount(5.0),
        "In kilograms. Up to 35 it is carried, above that it is dragged",
    )?
    .has(
        "physical_material",
        Type::choice(&PHYSICAL_MATERIALS),
        Unit::None,
        word(PHYSICAL_MATERIALS[0]),
        "What it is made of, for grip, bounce and how loud it lands",
    )?
    .has(
        "can_be_held",
        Type::Flag,
        Unit::None,
        Value::Flag(true),
        "Whether the player can take hold of it",
    )?
    .has(
        "hit_sound",
        sound_or_none(),
        Unit::None,
        nothing(),
        "Played when it strikes something, louder the harder it does",
    )?
    .has(
        "hard_hit_sound",
        sound_or_none(),
        Unit::None,
        nothing(),
        "Played in its place for a hard blow; none uses the same",
    )?;
    let thing = held(thing)?.event("hit_hard", "It struck something hard")?;
    let thing = loudness(
        thing,
        100.0,
        "How loud its blows are to the creature, beside what weight, speed and material give",
    )?;
    breakable(thing)
}

fn moving_part(kind: Kind, weight: f64, open: &str) -> Result<Kind, String> {
    let part = kind
        .has(
            "weight",
            between(0.05, 1000.0),
            Unit::None,
            amount(weight),
            "In kilograms",
        )?
        .has(
            "starts_open",
            Type::Flag,
            Unit::None,
            Value::Flag(false),
            "Whether it is open at the start",
        )?
        .has(
            "open_sound",
            sound_or_none(),
            Unit::None,
            nothing(),
            "Played when it opens",
        )?
        .has(
            "shut_sound",
            sound_or_none(),
            Unit::None,
            nothing(),
            "Played when it shuts",
        )?;
    let part = held(part)?
        .event("opened", open)?
        .event("shut", "It is fully shut")?
        .action("open", "Opens it")?
        .action("shut", "Shuts it")?
        .reading("is_open", Answers::YesOrNo, "Whether it is not fully shut")?;
    loudness(
        part,
        40.0,
        "How loud it is to the creature when it opens or shuts hard; gently is a fifth of it",
    )
}

fn drawer() -> Result<Kind, String> {
    let drawer = working(
        "drawer",
        "A drawer the player pulls out by hand; what lies in it moves along",
    )?
    .needs(
        "model",
        Type::asset(&MODELS),
        Unit::None,
        "The drawer, its origin in the middle of its underside, its front along the forward arrow",
    )?
    .has(
        "size",
        solid_size(
            in_hundredths(THINNEST_LOOSE_WALL_CM),
            LONGEST_MOVING_SIDE_CM,
        ),
        Unit::Centimetres,
        box_of(50, 45, 16),
        "Full size of the open box: depth, width, height",
    )?
    .has(
        "opens_to",
        between(1.0, 300.0),
        Unit::Centimetres,
        amount(35.0),
        "How far it slides out",
    )?;
    moving_part(drawer, 4.0, "It slid out")
}

fn lid() -> Result<Kind, String> {
    let lid = working("lid", "A lid the player lifts by hand; let go too early it falls shut")?
        .needs("model", Type::asset(&MODELS), Unit::None, "The lid, its origin in the middle of the edge with the hinge, lying along the forward arrow")?
        .has("size", solid_size(in_hundredths(THINNEST_LOOSE_PART_CM), LONGEST_MOVING_SIDE_CM), Unit::Centimetres, box_of(50, 80, 4), "Full size: depth from the hinge, width, thickness")?
        .has("opens_to", between(5.0, 170.0), Unit::Degrees, amount(100.0), "How far it turns; past 90 it stays open")?;
    moving_part(lid, 6.0, "It was lifted")
}

fn key() -> Result<Kind, String> {
    let key = working(
        "key",
        "A key that the player can take and that unlocks doors",
    )?
    .needs("model", Type::asset(&MODELS), Unit::None, "How it looks")?
    .has(
        "label",
        Type::Text,
        Unit::None,
        nothing(),
        "What the player reads, such as cellar key; empty uses the name of the object",
    )?
    .has(
        "used_up",
        Type::Flag,
        Unit::None,
        Value::Flag(false),
        "Gone after it has unlocked one door",
    )?
    .has(
        "sound",
        sound_or_none(),
        Unit::None,
        nothing(),
        "Played when it is taken",
    )?
    .event("taken", "The player took it")?
    .event("used", "It unlocked a door")?
    .action("take", "Gives it to the player from anywhere")?
    .reading(
        "is_carried",
        Answers::YesOrNo,
        "Whether the player carries it",
    )?
    .reading(
        "is_taken",
        Answers::YesOrNo,
        "Whether it was taken, carried or used up",
    )?;
    loudness(key, 5.0, "How loud taking it is to the creature")
}

fn note() -> Result<Kind, String> {
    let text = Type::Lines {
        most: Some(LONGEST_NOTE),
    };
    working("note", "A page that the player can read")?
        .needs("model", Type::asset(&MODELS), Unit::None, "How it looks")?
        .has(
            "title",
            Type::Text,
            Unit::None,
            nothing(),
            "Above the text; empty uses the name of the object",
        )?
        .needs(
            "text",
            text,
            Unit::None,
            "What it says, up to 4,000 letters",
        )?
        .has(
            "voice",
            sound_or_none(),
            Unit::None,
            nothing(),
            "Read aloud while it is open",
        )?
        .has("sound", sound_or_none(), Unit::None, nothing(), "The paper")?
        .has(
            "stays",
            Type::Flag,
            Unit::None,
            Value::Flag(true),
            "Whether it is still there after it was read",
        )?
        .event("read", "The player opened it")?
        .event("closed", "The player closed it")?
        .action("show", "Opens it for the player")?
        .reading("is_read", Answers::YesOrNo, "Whether it was read")
}

fn sound() -> Result<Kind, String> {
    let sound = working("sound", "A sound with a place, that the creature may hear")?
        .needs("sound", Type::asset(&SOUNDS), Unit::None, "What is played")?
        .has(
            "volume",
            percent(200.0),
            Unit::Percent,
            amount(100.0),
            "How loud it is to the player",
        )?
        .has(
            "reach",
            between(0.0, 100_000.0),
            Unit::Centimetres,
            amount(1_000.0),
            "Where it can no longer be heard; 0 is the same everywhere",
        )?
        .has(
            "loop",
            Type::Flag,
            Unit::None,
            Value::Flag(false),
            "Whether it starts again when it ends",
        )?
        .has(
            "starts_playing",
            Type::Flag,
            Unit::None,
            Value::Flag(false),
            "Whether it plays from the start",
        )?
        .has(
            "subtitle",
            Type::Text,
            Unit::None,
            nothing(),
            "The words the player reads while it plays",
        )?
        .has(
            "speech",
            Type::Flag,
            Unit::None,
            Value::Flag(true),
            "Whether somebody speaks; off is a sound, read only by players who ask for it",
        )?
        .event("started", "It began to play")?
        .event("finished", "It played to its end; never for a loop")?
        .action("play", "Plays it from its start")?
        .action("stop", "Stops it")?
        .reading("is_playing", Answers::YesOrNo, "Whether it is playing")?;
    loudness(sound, 0.0, "How loud it is to the creature; 0 is not heard")
}

fn trigger() -> Result<Kind, String> {
    let who = Type::choice(&["player", "creature", "anyone"]);
    working(
        "trigger",
        "A box nobody sees that notices who enters, looks at or uses it",
    )?
    .has(
        "size",
        box_size(),
        Unit::Centimetres,
        box_of(200, 200, 200),
        "Full size of the box, around its place",
    )?
    .has(
        "who",
        who,
        Unit::None,
        word("player"),
        "Who counts for entering and leaving",
    )?
    .has(
        "look_distance",
        between(0.0, 10_000.0),
        Unit::Centimetres,
        amount(0.0),
        "Above 0 it also notices being looked at from this near",
    )?
    .has(
        "look_time",
        between(0.0, 60.0),
        Unit::Seconds,
        amount(0.3),
        "How long the look has to last",
    )?
    .has(
        "prompt",
        Type::Text,
        Unit::None,
        nothing(),
        "Not empty: the player can use it and reads this",
    )?
    .has(
        "message",
        Type::Text,
        Unit::None,
        nothing(),
        "Shown for 4 seconds when the player enters or uses it",
    )?
    .event("entered", "Somebody came in while nobody was inside")?
    .event("left", "Nobody is inside any more")?
    .event("looked_at", "The player looked at it for long enough")?
    .event("used", "The player used it")?
    .reading(
        "is_occupied",
        Answers::YesOrNo,
        "Whether somebody who counts is inside",
    )
    .map(Kind::upright)
}

fn creature() -> Result<Kind, String> {
    let speed = || between(0.0, 2_000.0);
    let far = || between(0.0, 100_000.0);
    let creature = working(
        "creature",
        "A hunter that hears, sees and catches the player",
    )?
    .has(
        "asleep",
        Type::Flag,
        Unit::None,
        Value::Flag(false),
        "Stands still, sees and hears nothing until it is woken",
    )?
    .has(
        "prowl_speed",
        speed(),
        Unit::CentimetresASecond,
        amount(132.0),
        "How fast it walks around",
    )?
    .has(
        "search_speed",
        speed(),
        Unit::CentimetresASecond,
        amount(240.0),
        "How fast it goes to look at a noise; the player walks at 240",
    )?
    .has(
        "hunt_speed",
        speed(),
        Unit::CentimetresASecond,
        amount(390.0),
        "How fast it hunts; the player runs at 480",
    )?
    .has(
        "hears_to",
        far(),
        Unit::Centimetres,
        amount(1_800.0),
        "How far it hears the loudest noise",
    )?
    .has(
        "sees_lit_to",
        far(),
        Unit::Centimetres,
        amount(1_400.0),
        "How far it sees a player in the light",
    )?
    .has(
        "sees_dark_to",
        far(),
        Unit::Centimetres,
        amount(220.0),
        "How far it sees a player in the dark",
    )?
    .has(
        "sees_wide",
        between(10.0, 180.0),
        Unit::Degrees,
        amount(120.0),
        "How wide it sees",
    )?
    .has(
        "gives_up_after",
        between(0.0, 600.0),
        Unit::Seconds,
        amount(4.0),
        "How long it searches before it walks around again",
    )?
    .has(
        "comes_along",
        Type::Text,
        Unit::None,
        nothing(),
        "A name: creatures with the same name in different levels are one, and it follows the player through the door while it hunts him",
    )?
    .has(
        "comes_after",
        between(0.5, 60.0),
        Unit::Seconds,
        amount(3.0),
        "The least time between the player's arrival and its own",
    )?
    .has(
        "catches_at",
        between(20.0, 500.0),
        Unit::Centimetres,
        amount(95.0),
        "How near it has to be to catch the player",
    )?
    .has(
        "catch_ends",
        Type::Flag,
        Unit::None,
        Value::Flag(true),
        "Whether the game is lost when it catches the player; if not, only \"caught\" happens",
    )?
    .has(
        "ending",
        Type::Text,
        Unit::None,
        word("It found you."),
        "What the end screen says when it caught the player",
    )?
    .has(
        "alert_sound",
        sound_or_none(),
        Unit::None,
        nothing(),
        "Played when it begins to hunt",
    )?
    .has(
        "breath_sound",
        sound_or_none(),
        Unit::None,
        nothing(),
        "Its breath",
    )?
    .has(
        "caught_sound",
        sound_or_none(),
        Unit::None,
        nothing(),
        "Played when it catches the player",
    )?
    .has(
        "step_sound",
        sound_or_none(),
        Unit::None,
        nothing(),
        "One of its steps",
    )?
    .has(
        "step_sound_2",
        sound_or_none(),
        Unit::None,
        nothing(),
        "Another of its steps",
    )?
    .has(
        "step_sound_3",
        sound_or_none(),
        Unit::None,
        nothing(),
        "A third of its steps",
    )?
    .has(
        "mind",
        Type::choice(&["simple", "hunter"]),
        Unit::None,
        word("simple"),
        "simple: it hunts what it sees and stands a while where it lost the player. hunter: it notices by degrees, combs where it lost him and moves on; the settings below are the hunter's",
    )?
    .has(
        "notices_after",
        between(0.0, 60.0),
        Unit::Seconds,
        amount(0.5),
        "How long the hunter has to see the player before it hunts him",
    )?
    .has(
        "notices_at_once_within",
        far(),
        Unit::Centimetres,
        amount(500.0),
        "Nearer than this the hunter needs no time to notice him",
    )?
    .has(
        "hunts_noise_within",
        far(),
        Unit::Centimetres,
        amount(0.0),
        "A noise nearer than this makes the hunter hunt at once; 0 is never",
    )?
    .has(
        "when_lost",
        Type::choice(&["combs", "looks_around", "leaves"]),
        Unit::None,
        word("combs"),
        "What the hunter does where it lost the player. combs: looks around, then searches places nearby. looks_around: only looks around. leaves: walks far away",
    )?
    .has(
        "combs_places",
        Type::Whole { min: 0, max: 20 },
        Unit::None,
        Value::Whole(3),
        "How many places nearby the hunter searches when it combs",
    )?
    .has(
        "combs_within",
        far(),
        Unit::Centimetres,
        amount(1_800.0),
        "How far from where it lost the player those places lie",
    )?
    .has(
        "listens_for",
        between(0.0, 60.0),
        Unit::Seconds,
        amount(1.5),
        "How long the hunter stands and listens at each of those places",
    )?
    .has(
        "moves_on_after",
        between(0.0, 3_600.0),
        Unit::Seconds,
        amount(30.0),
        "How long the hunter stays around one place before it walks far away; 0 is for ever",
    )?
    .has(
        "tree",
        Type::asset_or_none(&[TREE_ENDING]),
        Unit::None,
        nothing(),
        "The hunter's behaviour tree, a text file in the assets folder; empty is the ready-made one",
    )?
    .has(
        "model",
        model_or_none(),
        Unit::None,
        nothing(),
        "A model that moves, drawn where the creature is; empty leaves its look to the game",
    )?
    .has(
        "scale",
        Type::Fixed {
            min: Hundredths::SMALLEST,
            max: Hundredths::whole(1_000),
        },
        Unit::None,
        amount(1.0),
        "Size of the model compared with the model as it was made",
    )?
    .has(
        "still_animation",
        Type::Text,
        Unit::None,
        nothing(),
        "Name of the animation in the model while it stands; empty is none",
    )?
    .has(
        "prowl_animation",
        Type::Text,
        Unit::None,
        nothing(),
        "Name of the animation in the model while it walks around; empty is none",
    )?
    .has(
        "search_animation",
        Type::Text,
        Unit::None,
        nothing(),
        "Name of the animation in the model while it goes to look or searches; empty is none",
    )?
    .has(
        "hunt_animation",
        Type::Text,
        Unit::None,
        nothing(),
        "Name of the animation in the model while it hunts; empty is none",
    )?;
    with_a_path(creature)?
        .event("noticed", "It began to hunt")?
        .event("lost", "It gave up the hunt")?
        .event("caught", "It caught the player")?
        .event("woke", "It woke up")?
        .action("wake", "Wakes it")?
        .action("sleep", "Puts it to sleep")?
        .reading("is_awake", Answers::YesOrNo, "Whether it is awake")?
        .reading(
            "is_hunting",
            Answers::YesOrNo,
            "Whether it hunts the player",
        )
        .map(|kind| kind.at_most(MOST_CREATURES))
}

fn item() -> Result<Kind, String> {
    let count = Type::Whole { min: 1, max: 99 };
    working("item", "A thing the player takes into his pack")?
        .has(
            "item",
            Type::Text,
            Unit::None,
            nothing(),
            "Which item it is, by the name of its file in items/",
        )?
        .has(
            "count",
            count,
            Unit::None,
            Value::Whole(1),
            "How many lie here",
        )?
        .has(
            "model",
            model_or_none(),
            Unit::None,
            nothing(),
            "How it looks here",
        )?
        .event("taken", "The player took it")?
        .event("not_taken", "The player had no room for it")?
        .action("take", "Puts it in the player's pack")?
        .action(
            "give",
            "Gives the player one more like it, and leaves it where it is",
        )?
        .action("take_away", "Takes one like it out of the player's pack")?
        .reading("is_taken", Answers::YesOrNo, "Whether all of it was taken")
}

fn lamp_oil() -> Result<Kind, String> {
    let oil = working("lamp_oil", "Oil that fills the player's lamp")?
        .needs("model", Type::asset(&MODELS), Unit::None, "How it looks")?
        .has(
            "seconds",
            between(1.0, 36_000.0),
            Unit::Seconds,
            amount(60.0),
            "How long it gives light",
        )?
        .has(
            "sound",
            sound_or_none(),
            Unit::None,
            nothing(),
            "Played when it is taken",
        )?
        .event("taken", "The player took it")?
        .reading("is_taken", Answers::YesOrNo, "Whether it was taken")?;
    loudness(oil, 15.0, "How loud taking it is to the creature")
}

fn save_place() -> Result<Kind, String> {
    let times = Type::Whole { min: 0, max: 999 };
    working("save_place", "Where the player can save the game")?
        .has(
            "model",
            model_or_none(),
            Unit::None,
            nothing(),
            "How it looks",
        )?
        .has(
            "times",
            times,
            Unit::None,
            Value::Whole(0),
            "How often it can be used; 0 is no limit",
        )?
        .has(
            "sound",
            sound_or_none(),
            Unit::None,
            nothing(),
            "Played on saving",
        )?
        .event("saved", "The player saved here")?
        .reading("times_used", Answers::Number, "How often it was used")
}

fn checkpoint() -> Result<Kind, String> {
    working(
        "checkpoint",
        "A box that saves the game by itself when the player walks in",
    )?
    .has(
        "size",
        box_size(),
        Unit::Centimetres,
        box_of(300, 300, 300),
        "Full size of the box, around its place",
    )?
    .has(
        "once",
        Type::Flag,
        Unit::None,
        Value::Flag(true),
        "Only at the first visit, or else at every one",
    )?
    .event("reached", "The player walked in and the game was saved")?
    .action("save_now", "Saves the game now")?
    .reading(
        "is_reached",
        Answers::YesOrNo,
        "Whether the player was here",
    )
}

fn decal() -> Result<Kind, String> {
    Kind::new("decal", "A stain on whatever its box touches")
        .has(
            "material",
            Type::Text,
            Unit::None,
            Value::Text(String::new()),
            "The stain, as the name of a material that is drawn as a decal, such as marks/soot",
        )?
        .has(
            "size",
            box_size(),
            Unit::Centimetres,
            box_of(100, 100, 30),
            "Width, height and depth of its box, around its place",
        )?
        .has(
            "cell",
            Type::Whole { min: 0, max: 4_095 },
            Unit::None,
            Value::Whole(0),
            "Which stain of the sheet, counted from 0 at the top left, along the rows",
        )?
        .has(
            "order",
            Type::Whole {
                min: -1_000,
                max: 1_000,
            },
            Unit::None,
            Value::Whole(0),
            "Which stain lies on top where two meet: the higher one",
        )?
        .has(
            "opacity",
            share(1.0),
            Unit::None,
            Value::Real(1.0),
            "How much of the wall it hides",
        )?
        .has(
            "color",
            Type::Color,
            Unit::None,
            Value::Color([1.0; 3]),
            "Colour laid over its picture",
        )?
        .has(
            "onto",
            Type::Lines { most: None },
            Unit::None,
            Value::Lines(Vec::new()),
            "Names of the materials it sticks to; empty means all",
        )
}

fn shape(name: &str, help: &str, size: [i16; 3]) -> Result<Kind, String> {
    let [length, width, height] = size;
    let side = Type::Vector {
        min: Hundredths::whole(1),
        max: Hundredths::whole(10_000),
    };
    let picture = Type::Fixed {
        min: Hundredths::whole(1),
        max: Hundredths::whole(10_000),
    };
    Kind::new(name, help)
        .has(
            "size",
            side,
            Unit::Centimetres,
            box_of(length, width, height),
            "Length, width and height; its place is the middle of its underside",
        )?
        .has(
            "hole",
            Type::Flag,
            Unit::None,
            Value::Flag(false),
            "Whether it is a hole: not solid, and cut out of every other shape it reaches into",
        )?
        .has(
            "material",
            Type::asset_or_none(&[MATERIAL_ENDING]),
            Unit::None,
            nothing(),
            "What its surface is made of; a hole without one shows the material of what it cuts",
        )?
        .has(
            "picture_size",
            picture,
            Unit::Centimetres,
            cm(200),
            "How wide the picture of its material is on the surface, however large the shape is",
        )?
        .has(
            "collision_profile",
            Type::choice(&COLLISION_PROFILES),
            Unit::None,
            word(COLLISION_PROFILES[0]),
            "What it stops: everything, characters only, or everything but sight and sound",
        )?
        .has(
            "physical_material",
            Type::choice(&PHYSICAL_MATERIALS),
            Unit::None,
            word(PHYSICAL_MATERIALS[0]),
            "What it is made of, for grip, bounce and sound",
        )
}

fn stair_shape() -> Result<Kind, String> {
    let steps = Type::Whole { min: 1, max: 100 };
    shape(
        "stair_shape",
        "Stairs that rise the way the object faces",
        [300, 120, 200],
    )?
    .has(
        "steps",
        steps,
        Unit::None,
        Value::Whole(10),
        "How many steps share its length and height",
    )
}

fn cylinder_shape() -> Result<Kind, String> {
    let sides = Type::Whole { min: 3, max: 64 };
    shape(
        "cylinder_shape",
        "A round pillar, or a round hole",
        [100, 100, 250],
    )?
    .has(
        "sides",
        sides,
        Unit::None,
        Value::Whole(24),
        "How many flat sides it has",
    )
}

pub(crate) fn all() -> Result<Kinds, String> {
    let mut kinds = Kinds::new(world()?);
    let scale = Type::Fixed {
        min: Hundredths::SMALLEST,
        max: Hundredths::whole(1_000),
    };
    for kind in [
        Kind::new("mesh", "A 3D model")
            .needs(
                "mesh",
                Type::asset(&MODELS),
                Unit::None,
                "The model, as a path inside the assets folder",
            )?
            .has(
                "scale",
                scale,
                Unit::None,
                cm(1),
                "Size compared with the model as it was made",
            )?
            .has(
                "material",
                Type::asset_or_none(&[MATERIAL_ENDING]),
                Unit::None,
                nothing(),
                "What its whole surface is made of, in place of the materials of the model",
            )?
            .has(
                "collision",
                Type::choice(&COLLISIONS),
                Unit::None,
                Value::Text(COLLISIONS[0].to_string()),
                "What makes it solid: auto uses the shapes named UBX_, USP_, UCP_ or UCX_ in the model, or else its triangles",
            )?
            .has(
                "collision_profile",
                Type::choice(&COLLISION_PROFILES),
                Unit::None,
                Value::Text(COLLISION_PROFILES[0].to_string()),
                "What it stops: everything, characters only, or everything but sight and sound",
            )?
            .has(
                "physical_material",
                Type::choice(&PHYSICAL_MATERIALS),
                Unit::None,
                Value::Text(PHYSICAL_MATERIALS[0].to_string()),
                "What it is made of, for grip, bounce and sound",
            )?,
        animated_mesh()?,
        light("point_light", "A light that shines in every direction")?,
        spot_light()?,
        shape(
            "box_shape",
            "A box, for walls, floors and doorways",
            [200, 200, 200],
        )?,
        shape(
            "wedge_shape",
            "A slope that rises the way the object faces",
            [200, 100, 100],
        )?,
        stair_shape()?,
        cylinder_shape()?,
        decal()?,
        Kind::new("area", "A named box for the Rust code of a game; it does nothing by itself, a trigger does").has(
            "size",
            box_size(),
            Unit::Centimetres,
            box_of(100, 100, 100),
            "Full size of the box, around its place",
        )?,
        Kind::new("start", "Where the player starts"),
        save_place()?,
        checkpoint()?,
        exit()?,
        arrival()?,
        door()?,
        key()?,
        note()?,
        sound()?,
        trigger()?,
        echo_zone()?,
        hiding_spot()?,
        no_go_area()?,
        path_node()?,
        creature()?,
        lamp_oil()?,
        item()?,
        light_box()?,
        loose_thing()?,
        drawer()?,
        lid()?,
        ladder()?,
        ledge()?,
        lift()?,
        lever()?,
        wheel()?,
        water()?,
        rope()?,
        rail()?,
        cart()?,
        trolley()?,
        stick_area()?,
        zoom_area()?,
        Kind::new("prefab", "A ready-made group of objects; no game draws or plays it yet").needs(
            "file",
            Type::asset(&[".prefab.json"]),
            Unit::None,
            "The group, as a path inside the prefabs folder",
        )?,
    ] {
        kinds.add(kind)?;
    }
    for kind in [particles()?].into_iter().chain(presets()?) {
        kinds.add(kind)?;
    }
    Ok(kinds)
}
