use std::collections::BTreeSet;

use crate::converting::{Around, Told};
use crate::json::Json;
use crate::kind::MAP_OF_LETTERS;

const TILE_CM: i64 = 200;
const MOST_TILES: usize = 10_000;
const ROCK: u8 = b'#';
const FLOOR: u8 = b'.';
const START: u8 = b'S';
const CREATURE: u8 = b'M';
const EXIT: u8 = b'E';
const SHUT_DOOR: u8 = b'D';
const OPEN_DOOR: u8 = b'd';
const OIL: u8 = b'o';
const STACK: u8 = b'x';
const LETTERS: [u8; 9] = [
    ROCK, FLOOR, START, CREATURE, EXIT, SHUT_DOOR, OPEN_DOOR, OIL, STACK,
];
const ONE_OF_EACH: [(&[u8], &str); 4] = [
    (&[START], "start, S"),
    (&[CREATURE], "creature, M"),
    (&[EXIT], "way out, E"),
    (&[SHUT_DOOR, OPEN_DOOR], "door, D"),
];
const PLAIN_WALL: &str = "meshes/wall_a.glb";
const WALLS: [&str; 5] = [
    PLAIN_WALL,
    "meshes/wall_c.glb",
    PLAIN_WALL,
    "meshes/wall_b.glb",
    PLAIN_WALL,
];
const FLOOR_MODEL: &str = "meshes/floor.glb";
const CEILING_MODEL: &str = "meshes/ceiling.glb";
const HATCH_MODEL: &str = "meshes/hatch.glb";
const LADDER_MODEL: &str = "meshes/ladder.glb";
const CRATES_MODEL: &str = "meshes/crates.glb";
const BARRELS_MODEL: &str = "meshes/barrels.glb";
const FRAME_MODEL: &str = "meshes/doorway.glb";
const LEAF_MODEL: &str = "meshes/door_leaf.glb";
const FLASK_MODEL: &str = "meshes/flask.glb";
const SKY_MODEL: &str = "meshes/hatch_sky.glb";
const SKY: [&str; 3] = ["0.5", "0.68", "1"];
const QUIET_AMONG_LETTERS: [&str; 7] = [
    "creature", "door", "exit", "key", "note", "sound", "trigger",
];

struct Map {
    rows: Vec<Vec<u8>>,
}

struct Builder<'a> {
    around: &'a Around<'a>,
    folder: String,
    taken: BTreeSet<String>,
    objects: Vec<Json>,
    missing: BTreeSet<&'static str>,
}

type Cell = (usize, usize);
type Members = Vec<(String, Json)>;

fn text(text: &str) -> Json {
    Json::Text(text.to_string())
}

fn number(number: impl ToString) -> Json {
    Json::Number(number.to_string())
}

fn vector(parts: [i64; 3]) -> Json {
    Json::List(parts.map(number).to_vec())
}

fn with(name: &str, value: Json) -> (String, Json) {
    (name.to_string(), value)
}

fn text_of<'a>(object: &'a Json, name: &str) -> &'a str {
    object.member(name).and_then(Json::text).unwrap_or_default()
}

fn setting<'a>(object: &'a Json, name: &str) -> Option<&'a Json> {
    object.member("set")?.member(name)
}

fn is_zero(json: Option<&Json>) -> bool {
    match json {
        None => true,
        Some(Json::List(parts)) => parts.iter().all(|part| part.number() == Some(0.0)),
        Some(_) => false,
    }
}

fn is_of_kind(object: &Json, kind: &str) -> bool {
    text_of(object, "kind") == kind
}

fn is_on_the_list(letter: u8) -> bool {
    LETTERS.contains(&letter)
}

impl Map {
    fn read(object: &Json) -> Result<Map, String> {
        if !is_zero(object.member("at")) || !is_zero(object.member("turn")) {
            return Err("it is moved or turned".to_string());
        }
        let width = setting(object, "tile").map_or(Some(TILE_CM as f64), Json::number);
        if width != Some(TILE_CM as f64) {
            return Err(format!("its tiles are not {TILE_CM} cm wide"));
        }
        let Some(Json::List(rows)) = setting(object, "rows") else {
            return Err("it has no rows".to_string());
        };
        let rows: Option<Vec<&str>> = rows.iter().map(Json::text).collect();
        let rows = rows.ok_or("its rows are not all text")?;
        let rows = rows.iter().flat_map(|row| row.lines());
        let rows = rows.filter(|row| !row.is_empty());
        let map = Map {
            rows: rows.map(|row| row.as_bytes().to_vec()).collect(),
        };
        map.check().map(|()| map)
    }

    fn check(&self) -> Result<(), String> {
        let columns = self.rows.first().map_or(0, Vec::len);
        if self.rows.iter().any(|row| row.len() != columns) {
            return Err("its rows are not equally long".to_string());
        }
        if columns * self.rows.len() > MOST_TILES {
            return Err(format!("it has more than {MOST_TILES} tiles"));
        }
        let letters = || self.rows.iter().flatten().copied();
        if let Some(letter) = letters().find(|letter| !is_on_the_list(*letter)) {
            let letter = char::from(letter);
            return Err(format!(
                "{letter:?} is not one of the letters of the starter, so only your game knows what it means"
            ));
        }
        for (wanted, what) in ONE_OF_EACH {
            let count = letters().filter(|letter| wanted.contains(letter)).count();
            if count != 1 {
                return Err(format!("it needs one {what}, and has {count}"));
            }
        }
        Ok(())
    }

    fn open_cells(&self) -> impl Iterator<Item = (Cell, u8)> {
        let rows = self.rows.iter().enumerate();
        let cells = rows.flat_map(|(row, letters)| {
            let letters = letters.iter().enumerate();
            letters.map(move |(column, letter)| ((row, column), *letter))
        });
        cells.filter(|(_, letter)| *letter != ROCK)
    }

    fn beside(&self, (row, column): Cell, side: usize) -> u8 {
        let beside = match side {
            0 => (row.checked_sub(1), Some(column)),
            1 => (Some(row), Some(column + 1)),
            2 => (Some(row + 1), Some(column)),
            _ => (Some(row), column.checked_sub(1)),
        };
        let (Some(row), Some(column)) = beside else {
            return ROCK;
        };
        let row = self.rows.get(row);
        row.and_then(|row| row.get(column)).copied().unwrap_or(ROCK)
    }

    fn middle(&self, (row, column): Cell) -> [i64; 3] {
        let along = |count: usize| count as i64 * TILE_CM + TILE_CM / 2;
        [along(self.rows.len() - 1 - row), along(column), 0]
    }

    fn toward_the_walls(&self, cell: Cell) -> i64 {
        let stops = |side| matches!(self.beside(cell, side), ROCK | SHUT_DOOR | STACK);
        let count = |side| i64::from(stops(side));
        match (count(0) - count(2), count(1) - count(3)) {
            (1, 1) => 45,
            (0, 1) => 90,
            (-1, 1) => 135,
            (-1, 0) => 180,
            (-1, -1) => -135,
            (0, -1) => -90,
            (1, -1) => -45,
            _ => 0,
        }
    }
}

impl Builder<'_> {
    fn needs(&mut self, model: &'static str) -> Json {
        if !self.around.has_asset(model) {
            self.missing.insert(model);
        }
        text(model)
    }

    fn sounds(&self, sounds: &[(&str, &str)]) -> Members {
        let sounds = sounds
            .iter()
            .filter(|(_, file)| self.around.has_asset(file));
        sounds.map(|(name, file)| with(name, text(file))).collect()
    }

    fn fresh_id(&mut self, kind: &str, part: &str, (row, column): Cell) -> String {
        let mut id = format!("{kind}-{part}-{row}-{column}");
        while !self.taken.insert(id.clone()) {
            id.push_str("-b");
        }
        id
    }

    fn put(
        &mut self,
        (kind, part, name): (&str, &str, &str),
        cell: Cell,
        (at, turn): ([i64; 3], [i64; 3]),
        set: Members,
    ) {
        let id = self.fresh_id(kind, part, cell);
        let folder = match part {
            "floor" => format!("{}/Floor", self.folder),
            "ceiling" => format!("{}/Ceiling", self.folder),
            "wall" => format!("{}/Walls", self.folder),
            _ => self.folder.clone(),
        };
        let mut object = vec![
            with("id", text(&id)),
            with("kind", text(kind)),
            with("name", text(name)),
            with("folder", text(&folder)),
            with("at", vector(at)),
        ];
        if turn != [0; 3] {
            object.push(with("turn", vector(turn)));
        }
        if !set.is_empty() {
            object.push(with("set", Json::Object(set)));
        }
        self.objects.push(Json::Object(object));
    }

    fn model(
        &mut self,
        (part, name): (&str, &str),
        cell: Cell,
        (at, yaw): ([i64; 3], i64),
        model: &'static str,
        more: &[(&str, &str)],
    ) {
        let mut set = vec![with("mesh", self.needs(model))];
        set.extend(more.iter().map(|(name, value)| with(name, text(value))));
        self.put(("mesh", part, name), cell, (at, [0, yaw, 0]), set);
    }

    fn room(&mut self, map: &Map, cell: Cell, letter: u8) {
        const BOX: [(&str, &str); 1] = [("collision", "box")];
        let at = map.middle(cell);
        let scatter = cell.0 * 7 + cell.1 * 13;
        let quarter = [0, 90, 180, -90][scatter % 4];
        self.model(("floor", "Floor"), cell, (at, quarter), FLOOR_MODEL, &BOX);
        if letter == EXIT {
            self.model(("hatch", "Hatch"), cell, (at, 0), HATCH_MODEL, &[]);
        } else {
            self.model(("ceiling", "Ceiling"), cell, (at, 0), CEILING_MODEL, &BOX);
        }
        for side in 0..4 {
            if map.beside(cell, side) != ROCK {
                continue;
            }
            let half = TILE_CM / 2;
            let (aside, yaw) = [
                ([half, 0], 180),
                ([0, half], -90),
                ([-half, 0], 0),
                ([0, -half], 90),
            ][side];
            let foot = [at[0] + aside[0], at[1] + aside[1], 0];
            let wall = if matches!(letter, SHUT_DOOR | OPEN_DOOR) {
                PLAIN_WALL
            } else {
                WALLS[(scatter + side * 3) % WALLS.len()]
            };
            let solid: &[(&str, &str)] = if wall == PLAIN_WALL { &BOX } else { &[] };
            self.model(("wall", "Wall"), cell, (foot, yaw), wall, solid);
        }
        self.thing(map, cell, letter, (at, scatter, quarter));
    }

    fn thing(
        &mut self,
        map: &Map,
        cell: Cell,
        letter: u8,
        (at, scatter, quarter): ([i64; 3], usize, i64),
    ) {
        const SEEN_OVER: [(&str, &str); 2] =
            [("collision", "box"), ("collision_profile", "see_through")];
        match letter {
            STACK => {
                let (name, model) = if scatter.is_multiple_of(2) {
                    ("Crates", CRATES_MODEL)
                } else {
                    ("Barrels", BARRELS_MODEL)
                };
                self.model(("stack", name), cell, (at, quarter), model, &SEEN_OVER);
            }
            START => {
                let place = (at, [0, 150, 0]);
                self.put(("start", "letters", "Start"), cell, place, Vec::new());
            }
            CREATURE => {
                let set = self.sounds(&[
                    ("alert_sound", "audio/creature_alert.wav"),
                    ("breath_sound", "audio/creature_breath.wav"),
                    ("step_sound", "audio/creature_step_1.wav"),
                    ("step_sound_2", "audio/creature_step_2.wav"),
                    ("step_sound_3", "audio/creature_step_3.wav"),
                ]);
                let place = (at, [0; 3]);
                self.put(("creature", "letters", "Creature"), cell, place, set);
            }
            OIL => {
                let mut set = self.sounds(&[("sound", "audio/lamp.wav")]);
                set.push(with("model", self.needs(FLASK_MODEL)));
                let place = (at, [0, 30, 0]);
                self.put(("lamp_oil", "letters", "Lamp oil"), cell, place, set);
            }
            SHUT_DOOR | OPEN_DOOR => self.door(map, cell, at, letter == OPEN_DOOR),
            EXIT => self.way_out(map, cell, at),
            _ => {}
        }
    }

    fn door(&mut self, map: &Map, cell: Cell, at: [i64; 3], is_open: bool) {
        let yaw = if map.beside(cell, 1) == ROCK { 0 } else { 90 };
        self.model(("frame", "Door frame"), cell, (at, yaw), FRAME_MODEL, &[]);
        let mut set = self.sounds(&[
            ("open_sound", "audio/door_open.wav"),
            ("shut_sound", "audio/door_close.wav"),
        ]);
        set.extend([
            with("creature", text("stops")),
            with("height", number(212)),
            with("leaves", text("both")),
            with("model", self.needs(LEAF_MODEL)),
            with("starts_open", Json::Flag(is_open)),
            with("width", number(172)),
        ]);
        let place = (at, [0, yaw, 0]);
        self.put(("door", "letters", "Door"), cell, place, set);
    }

    fn way_out(&mut self, map: &Map, cell: Cell, at: [i64; 3]) {
        let [x, y, _] = at;
        let yaw = map.toward_the_walls(cell);
        let solid = [("collision", "box"), ("collision_profile", "see_through")];
        self.model(("ladder", "Ladder"), cell, (at, yaw), LADDER_MODEL, &solid);
        let middle = ([x, y, 100], [0; 3]);
        self.put(("exit", "letters", "Way out"), cell, middle, Vec::new());
        let sky = || with("color", Json::List(SKY.map(number).to_vec()));
        if self.around.has_asset(SKY_MODEL) {
            let set = vec![
                sky(),
                with("glow", text(SKY_MODEL)),
                with("intensity", number(0)),
            ];
            let part = ("point_light", "sky", "Sky behind the bars");
            self.put(part, cell, (at, [0; 3]), set);
        }
        let set = vec![
            sky(),
            with("attenuation_radius", number(620)),
            with("cast_shadows", Json::Flag(true)),
            with("falloff_pow", number("1.2")),
            with("fov", number(66)),
            with("haze", number("0.035")),
            with("intensity", number(8)),
            with("shadow_resolution", text("medium")),
        ];
        let place = ([x, y, 347], [-88, 40, 0]);
        self.put(("spot_light", "day", "Daylight"), cell, place, set);
    }
}

fn hung_by_itself(object: &Json) -> bool {
    let down = match object.member("turn") {
        Some(Json::List(parts)) => parts.first().and_then(Json::number) == Some(-90.0),
        _ => false,
    };
    down && is_of_kind(object, "spot_light")
        && setting(object, "model").is_none()
        && setting(object, "hangs").is_none()
}

fn hang(object: &mut Json) {
    let mut set = object
        .member("set")
        .cloned()
        .unwrap_or(Json::Object(Vec::new()));
    set.set_member("hangs", Json::Flag(true));
    if set.member("flicker").is_none() {
        set.set_member("flicker", number(45));
    }
    object.set_member("set", set);
}

pub(crate) fn rooms_from_letters(
    level: &mut Json,
    around: &Around,
    told: &mut Told,
) -> Result<(), String> {
    let Some(Json::List(objects)) = level.member("objects") else {
        return Ok(());
    };
    if around.has_own_kind(MAP_OF_LETTERS) {
        return Ok(());
    }
    let mut objects = objects.clone();
    let maps = objects.iter().enumerate();
    let maps: Vec<usize> = maps
        .filter(|(_, object)| is_of_kind(object, MAP_OF_LETTERS))
        .map(|(index, _)| index)
        .collect();
    let [index] = maps[..] else {
        if let Some(first) = maps.first() {
            let id = text_of(&objects[*first], "id").to_string();
            told.left(Some(&id), "is one of several maps of letters; build these rooms from placed pieces, or keep one map and look again");
        }
        return Ok(());
    };
    let letters = objects.remove(index);
    let id = text_of(&letters, "id").to_string();
    let stays = |why: &str| {
        format!(
            "is a map of letters that stays as it is: {why}. Build its rooms from placed pieces"
        )
    };
    let map = match Map::read(&letters) {
        Ok(map) => map,
        Err(reason) => {
            told.left(Some(&id), stays(&reason));
            return Ok(());
        }
    };
    if objects.iter().any(|object| is_of_kind(object, "start")) {
        told.left(Some(&id), stays("the level has a start of its own too"));
        return Ok(());
    }
    let name = text_of(&letters, "name");
    let mut builder = Builder {
        around,
        folder: if name.is_empty() { "Rooms" } else { name }.to_string(),
        taken: objects
            .iter()
            .map(|it| text_of(it, "id").to_string())
            .collect(),
        objects: Vec::new(),
        missing: BTreeSet::new(),
    };
    for (cell, letter) in map.open_cells() {
        builder.room(&map, cell, letter);
    }
    if !builder.missing.is_empty() {
        let missing: Vec<&str> = builder.missing.into_iter().collect();
        let why = format!("the project has no {} in its assets", missing.join(", "));
        told.left(Some(&id), stays(&why));
        return Ok(());
    }
    let built = builder.objects;
    told.changed(
        Some(&id),
        format!(
            "this map of letters becomes {} placed objects with the same models in the same places",
            built.len()
        ),
    );
    for object in objects.iter_mut().filter(|object| hung_by_itself(object)) {
        hang(object);
        let lamp = text_of(object, "id").to_string();
        told.changed(
            Some(&lamp),
            "\"hangs\" is ticked and \"flicker\" is 45, as this lamp was shown without being told",
        );
    }
    for object in &objects {
        let kind = text_of(object, "kind");
        if QUIET_AMONG_LETTERS.contains(&kind) {
            let what =
                format!("is not changed, but this {kind} did nothing beside letters and works now");
            told.left(Some(text_of(object, "id")), what);
        }
    }
    let has_functions =
        level.member("on").is_some() || objects.iter().any(|object| object.member("on").is_some());
    if has_functions {
        told.left(
            None,
            "what is under \"on\" is not changed, but did not run beside letters and runs now",
        );
    }
    objects.extend(built);
    level.set_member("objects", Json::List(objects));
    Ok(())
}
