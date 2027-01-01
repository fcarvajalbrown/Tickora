use std::path::PathBuf;

use serde::Deserialize;
use serde_json::{Map, Value, json};
use tickora_audio::graph::LEVEL_STEPS;
use tickora_audio::{Capture, Levels};
use tickora_core::ecs::{Entity, FieldValue};
use tickora_render::{DEFAULT_SIZE, MAX_SIZE, MIN_SIZE, Viewport};

use crate::host::Host;
use crate::jsonrpc::RpcError;
use crate::registry::Registry;
use crate::session::Session;
use crate::{
    base64, creatures, debugging, editing, hearing, paths, saved, scenario, schemas, shot,
};

pub const MAX_STEP_TICKS: u64 = 100_000;
pub const DEFAULT_QUERY_LIMIT: u64 = 100;

const SCENARIO_FORMAT: &str = "optional inputs as [{at, inputs}] applied in the step from tick at to at + 1, run_to, and expect: a list of {at} plus one check, which is state_hash or replay_hash (decimal string), entities (count), component with count, query (component names) with count, or entity {index, generation} with field \"component.field\" and value, or audio [from, to] (ticks, to <= at) with one of hash (decimal string), channel \"left\" or \"right\" plus peak_dbfs or rms_dbfs as {min, max}, voices (count), clipped (count), loudness_lufs as {min, max} (integrated, null for a range too quiet or short to gate), onsets (count of transients) or sound (a sound name) with starts (count of its voice starts). Counts and int values take {eq} or {min, max}; bool and text take {eq}; fx takes {raw} (Q32.32 decimal string), {raw_min, raw_max} or {approx, tol}. A failed assertion returns passed false, not a tool error.";

const NEEDS_THE_GAME: [&str; 10] = [
    "tickora_step",
    "tickora_state_hash",
    "tickora_list_components",
    "tickora_query",
    "tickora_get_entity",
    "tickora_screenshot",
    "tickora_listen",
    "tickora_save_log",
    "tickora_save_game",
    "tickora_export_scenario",
];

pub type Args = Map<String, Value>;

pub fn definitions(session: &Session, output_schemas: bool) -> Value {
    let mut tools = described(session);
    if output_schemas {
        for tool in tools.as_array_mut().into_iter().flatten() {
            if let Some(schema) = tool["name"].as_str().and_then(schemas::output) {
                tool["outputSchema"] = schema;
            }
        }
    }
    tools
}

fn described(session: &Session) -> Value {
    let live = session.live().ok();
    let input = live.map_or_else(|| json!({ "type": "object" }), |host| host.input_schema());
    let viewport = live.map_or(Viewport::Perspective, |host| host.default_viewport());
    let run_scenario = format!(
        "Run a scenario on a fresh simulation, leaving the live one untouched, and report every assertion. Give exactly one of path (a JSON scenario file, relative and inside the server's working directory, like the golden folders it names) or scenario (the same object inline). A scenario has an optional host, one of {} (default \"{}\"), seed, {SCENARIO_FORMAT}",
        session.registry().describe(),
        session.registry().default_name().unwrap_or_default()
    );
    let entity_ref = json!({ "type": "integer", "minimum": 0, "maximum": u32::MAX });
    let seed = json!({
        "type": ["integer", "string"],
        "description": "Unsigned 64-bit seed, as an integer or a decimal string for values above 2^53.",
    });
    let mut tools = vec![
        tool(
            "tickora_step",
            "Advance the simulation. The inputs are applied on the first stepped tick only, then the remaining ticks run with no input. Returns the tick and the hashes after the last tick. It ends earlier, after the tick in which a mark is reached that tickora_debug set with game \"alone\"; stands_at is then only there and tells the line or box, its function and values, and who called. The next call goes on from there.",
            json!({
                "ticks": { "type": "integer", "minimum": 1, "maximum": MAX_STEP_TICKS, "default": 1 },
                "inputs": { "type": "array", "items": input, "default": [] },
            }),
            &[],
        ),
        tool(
            "tickora_state_hash",
            "Read the active host, current tick, seed, state hash and chained replay hash. Hashes and the seed are decimal strings of unsigned 64-bit values.",
            json!({}),
            &[],
        ),
        tool(
            "tickora_list_components",
            "List the registered component names in registration order, with how many entities hold each.",
            json!({}),
            &[],
        ),
        tool(
            "tickora_query",
            "List live entities that hold every named component, in deterministic store order. An empty list of names matches every live entity.",
            json!({
                "components": { "type": "array", "items": { "type": "string" } },
                "limit": { "type": "integer", "minimum": 0, "default": DEFAULT_QUERY_LIMIT },
            }),
            &["components"],
        ),
        tool(
            "tickora_get_entity",
            "Read every component of one live entity. Fixed-point fields are shown as approximate numbers for reading only.",
            json!({ "index": entity_ref, "generation": entity_ref }),
            &["index", "generation"],
        ),
        tool(
            "tickora_reset",
            "Restart the simulation at tick 0 with a seed, discarding all state and recorded inputs. Without a seed the current one is reused. A host with several starts takes the name of one in start: the mine has \"surface\", the default, and \"underground\", and a game made from the starter has its levels, such as \"small_room\" for levels/small_room.level.json as it is saved.",
            json!({ "seed": seed, "start": { "type": "string" } }),
            &[],
        ),
        tool(
            "tickora_run_scenario",
            &run_scenario,
            json!({
                "path": { "type": "string" },
                "scenario": { "type": "object" },
            }),
            &[],
        ),
        tool(
            "tickora_screenshot",
            "Render the live simulation offscreen and return it as a PNG image plus metadata, without stepping it. The camera follows Unreal's viewport model. Without viewport or camera the host's default viewport is used: perspective for a first-person 3D host such as the mine or the lighting room, top for the arena. viewport \"perspective\" is the first-person 3D view in Unreal axes and centimetres (X forward, Y right, Z up): location [x, y, z], rotation [pitch, yaw, roll] in degrees and fov, the horizontal field of view from 5 to 170; any part left out comes from the host's default camera, which for the arena stands at eye height 170 cm. viewport \"top\" is the orthographic debug view (+x right, +y up), with location [x, y] at the image centre and ortho_width in world units across the image. Every result carries a camera string such as \"perspective -2500 0 170 0 0 0 90\" or \"top 0 0 256\"; pass it back as camera to reproduce the view, the way Unreal's BugItGo does. view_mode \"lit\" (the default in perspective) lights meshes with the scene's point and spot lights, \"unlit\" (the default in top) shows base colour and texture, \"wireframe\" draws edges. off_screen counts entities, or in perspective mesh instances, fully outside the view. Perspective frames light in linear space, apply the scene exposure and Hable's curve up to its white point in lit, and encode with gamma (default 2.2); shadow_quality (\"low\", \"medium\" default, \"high\", perspective only) sets how many taps soften spot light shadow edges, 1, 16 or 32. exposure, white_point, gamma and shadow_quality come back in the result, with point_lights, spot_lights, gobo_frames, fog_areas and shadow_spots, the counts in the scene. pixel_hash is a hash of the raw RGBA pixels. The game's text for this moment, such as prompts, hints and endings, is drawn over the picture as the player sees it; overlay false gives the picture alone. The pause menu and settings belong to the game window and are never shown here. Text is sized for the picture, so ask for 1280 by 720 to read it. With path, the PNG is also written there. path must end in .png, be relative and stay inside the server's working directory.",
            json!({
                "viewport": { "type": "string", "enum": ["top", "perspective"], "default": viewport.name() },
                "location": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 3, "description": "[x, y] for top, [x, y, z] in centimetres for perspective." },
                "rotation": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3, "description": "[pitch, yaw, roll] in degrees, perspective only." },
                "fov": { "type": "number", "minimum": 5, "maximum": 170, "description": "Horizontal field of view in degrees, perspective only." },
                "ortho_width": { "type": "number", "exclusiveMinimum": 0, "default": 256 },
                "camera": { "type": "string", "description": "A camera string from an earlier result, instead of viewport, location, rotation, fov and ortho_width." },
                "width": { "type": "integer", "minimum": MIN_SIZE, "maximum": MAX_SIZE, "default": DEFAULT_SIZE },
                "height": { "type": "integer", "minimum": MIN_SIZE, "maximum": MAX_SIZE, "default": DEFAULT_SIZE },
                "view_mode": { "type": "string", "enum": ["lit", "unlit", "wireframe"] },
                "show_grid": { "type": "boolean", "description": "Top only, default true." },
                "gamma": { "type": "number", "exclusiveMinimum": 0, "default": 2.2, "description": "Display gamma for the final encode, perspective only." },
                "shadow_quality": { "enum": ["low", "medium", "high"], "default": "medium", "description": "Spot light shadow filter, perspective only: 1, 16 or 32 taps." },
                "overlay": { "type": "boolean", "default": true, "description": "Draw the game's text over the picture, perspective only." },
                "minds": { "type": "string", "description": "Lines over the picture, perspective only, of what creatures sense and plan: where each goes and by which way, where it last saw or heard the player, how far it sees, what it heard, and noises with how far they carry. \"all\", or the id or the name of one creature. legend tells the colours, and tickora_creatures says it in words." },
                "path": { "type": "string" },
            }),
            &[],
        ),
        tool(
            "tickora_listen",
            "Measure the audio the live simulation has rendered, without stepping it. The host renders one block per tick offline: stereo, 24-bit, 48000 Hz, 800 samples per tick; the block for tick t is the sound of the step from t to t + 1. from and to are a half-open tick range, default everything this run has sounded, up to the current tick; a loaded game has sound from its loaded tick on. Returns the audio hash of the range as a decimal string, per-channel peak and RMS in dBFS (null for silence), clipped samples, the most voices active in any tick of the range, voices active in the last block and dropped voice starts. With path, the range is also written as a WAV by replaying the recorded inputs. describe (default true) replays the range once to hear it, at most 36000 ticks: sounds lists every voice start (tick, sound, take, origin, gain, pitch, distance_cm, gain_db left and right after attenuation and pan, submix), end (finished, stopped, or playing at the end of the range) and drop at the voice cap; analysis carries listen.py's measures (integrated LUFS, true peak, short-term range, clipping, DC offset, band shares, centroid, stereo, voice likeness, tones, transients with tick, timeline, loop seam); reading says it in plain words; analysis is null and the reading says why when the range is under 3 ticks; an image block shows a log-frequency spectrogram with short-term loudness and centroid strips, cyan transient marks along the top and a dashed line per sound start in the colour sheet_colours gives its name. With sheet, that PNG is also written there. levels hears the range as a player would with the mixer sliders there: music, effects and voices, each from 0 to 10, 10 when left out; the hash, the peak and RMS, the analysis and the WAV are then of that mix, and the simulation is not touched. headphones true hears it as a player who has turned Headphones on: each placed sound comes from its direction, front, back, above and below too; gain_db stays that of the speakers. path must end in .wav and sheet in .png; both must be relative and stay inside the server's working directory.",
            json!({
                "from": { "type": "integer", "minimum": 0, "description": "Default: 0, or the loaded tick after tickora_load_game." },
                "to": { "type": "integer", "minimum": 0, "description": "Default: the current tick." },
                "path": { "type": "string" },
                "describe": { "type": "boolean", "default": true },
                "sheet": { "type": "string" },
                "levels": {
                    "type": "object",
                    "properties": {
                        "music": { "type": "integer", "minimum": 0, "maximum": LEVEL_STEPS },
                        "effects": { "type": "integer", "minimum": 0, "maximum": LEVEL_STEPS },
                        "voices": { "type": "integer", "minimum": 0, "maximum": LEVEL_STEPS },
                    },
                    "additionalProperties": false,
                },
                "headphones": { "type": "boolean", "default": false },
            }),
            &[],
        ),
        tool(
            "tickora_save_log",
            "Save the live run's recorded inputs as a session: the input log at path, which must end in .tkil, and beside it a .txt with the host, seed, ticks and hashes, the format the coal-mine game writes and replays. Without stepping. path must be relative and stay inside the server's working directory.",
            json!({ "path": { "type": "string" } }),
            &["path"],
        ),
        tool(
            "tickora_load_session",
            "Replace the live simulation with a saved session (the .tkil and its .txt, from tickora_save_log or the coal-mine game), replayed on the active host up to tick, default every recorded tick. matches_recorded says whether the replay reached the saved state and replay hashes, and is null for an earlier tick. A failed load leaves the live simulation as it was. path must be relative and stay inside the server's working directory.",
            json!({
                "path": { "type": "string" },
                "tick": { "type": "integer", "minimum": 0, "maximum": scenario::MAX_RUN_TICKS },
            }),
            &["path"],
        ),
        tool(
            "tickora_save_game",
            "Save the live run as a saved game, the way a player's save is made: the whole state at the current tick, so loading does not replay. Without stepping. An older save at path stays until the new one is written. path must end in .tksave, be relative and stay inside the server's working directory.",
            json!({ "path": { "type": "string" } }),
            &["path"],
        ),
        tool(
            "tickora_load_game",
            "Replace the live simulation with a saved game from tickora_save_game or from a game window. matches_saved says whether the loaded state has the hash it was saved with; loaded says how it came back: exactly; with_progress, when the level or the game has changed since, so the new level is open with the progress of the player laid over it, why gives the reason and left_out each thing that could not be kept; or differently, when the state is another one and the save holds no progress to go on from. A run that goes on with_progress cannot be saved as a session or exported as a scenario, because its inputs do not replay from the start. A save that is damaged, newer, from another game, or changed and without progress is refused with the reason, and the live simulation stays as it was. tickora_listen hears from the loaded tick on. path must end in .tksave, be relative and stay inside the server's working directory.",
            json!({ "path": { "type": "string" } }),
            &["path"],
        ),
        tool(
            "tickora_export_scenario",
            "Write the live run as a scenario file: host, seed, every recorded input, and assertions of the state, replay and audio hashes at the current tick. Prove it with tickora_run_scenario on the same path. path cannot name a project or level file, and must be relative and stay inside the server's working directory.",
            json!({ "path": { "type": "string" }, "name": { "type": "string" } }),
            &["path"],
        ),
    ];
    tools.push(creatures::definition());
    tools.extend(editing::definitions());
    Value::Array(tools)
}

pub fn call(session: &mut Session, params: &Map<String, Value>) -> Result<Value, RpcError> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| RpcError::invalid_params("tools/call needs a string name"))?;
    let empty = Map::new();
    let args = match params.get("arguments") {
        None | Some(Value::Null) => &empty,
        Some(Value::Object(args)) => args,
        Some(_) => return Err(RpcError::invalid_params("arguments must be an object")),
    };
    let plain = |structured: Value| (structured, None);
    let refused = session
        .live()
        .err()
        .filter(|_| NEEDS_THE_GAME.contains(&name));
    let outcome = match name {
        _ if refused.is_some() => Err(refused.unwrap_or_default().to_string()),
        "tickora_step" => step(session, args).map(plain),
        "tickora_state_hash" => only(args, &[]).map(|()| plain(hashes(session))),
        "tickora_list_components" => only(args, &[]).map(|()| plain(list_components(session))),
        "tickora_query" => query(session.host(), args).map(plain),
        "tickora_get_entity" => get_entity(session.host(), args).map(plain),
        "tickora_creatures" => creatures::read(session.host(), args).map(plain),
        "tickora_reset" => reset(session, args).map(plain),
        "tickora_run_scenario" => run_scenario(session.registry(), args).map(plain),
        "tickora_screenshot" => screenshot(session.host(), args),
        "tickora_listen" => listen(session.host(), args),
        "tickora_save_log" => save_log(session, args).map(plain),
        "tickora_load_session" => load_session(session, args).map(plain),
        "tickora_save_game" => save_game(session, args).map(plain),
        "tickora_load_game" => load_game(session, args).map(plain),
        "tickora_export_scenario" => export_scenario(session, args).map(plain),
        "tickora_debug" if debugging::is_alone(args) => debugging::alone(session, args).map(plain),
        _ => editing::call(session.desk_mut(), name, args)
            .ok_or_else(|| RpcError::invalid_params(format!("unknown tool {name}")))?,
    };
    Ok(match outcome {
        Ok((structured, image)) => {
            let mut content: Vec<Value> = image.into_iter().collect();
            content.push(json!({ "type": "text", "text": structured.to_string() }));
            json!({
                "content": content,
                "structuredContent": structured,
                "isError": false,
            })
        }
        Err(message) => json!({
            "content": [{ "type": "text", "text": message }],
            "isError": true,
        }),
    })
}

pub(crate) fn tool(name: &str, description: &str, properties: Value, required: &[&str]) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": {
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false,
        },
    })
}

pub(crate) fn only(args: &Args, allowed: &[&str]) -> Result<(), String> {
    match args.keys().find(|key| !allowed.contains(&key.as_str())) {
        Some(key) => Err(format!("unexpected argument {key:?}")),
        None => Ok(()),
    }
}

pub(crate) fn typed<T: for<'de> Deserialize<'de>>(
    args: &Args,
    key: &str,
) -> Result<Option<T>, String> {
    args.get(key)
        .map(|value| T::deserialize(value).map_err(|e| format!("argument {key:?}: {e}")))
        .transpose()
}

pub(crate) fn required<T: for<'de> Deserialize<'de>>(args: &Args, key: &str) -> Result<T, String> {
    typed(args, key)?.ok_or_else(|| format!("missing argument {key:?}"))
}

fn hashes(session: &Session) -> Value {
    let host = session.host();
    json!({
        "host": session.name(),
        "tick": host.tick(),
        "seed": host.seed().to_string(),
        "state_hash": host.state_hash().to_string(),
        "replay_hash": host.replay_hash().to_string(),
    })
}

fn step(session: &mut Session, args: &Args) -> Result<Value, String> {
    only(args, &["ticks", "inputs"])?;
    let ticks: u64 = typed(args, "ticks")?.unwrap_or(1);
    if !(1..=MAX_STEP_TICKS).contains(&ticks) {
        return Err(format!("ticks must be from 1 to {MAX_STEP_TICKS}"));
    }
    let inputs: Vec<Value> = typed(args, "inputs")?.unwrap_or_default();
    session.host_mut().step(&inputs)?;
    for _ in 1..ticks {
        if session.debugger().borrow().stands() {
            break;
        }
        session.host_mut().step(&[])?;
    }
    let mut stepped = hashes(session);
    if let Some(stands_at) = debugging::stands_at(&session.debugger().borrow()) {
        stepped["stands_at"] = stands_at;
    }
    Ok(stepped)
}

fn list_components(session: &Session) -> Value {
    let host = session.host();
    let world = host.world();
    let components: Vec<Value> = world
        .component_names()
        .into_iter()
        .map(|name| json!({ "name": name, "count": world.component_count(name).unwrap_or(0) }))
        .collect();
    json!({
        "host": session.name(),
        "tick": host.tick(),
        "entities": world.entity_count(),
        "components": components,
    })
}

fn query(host: &dyn Host, args: &Args) -> Result<Value, String> {
    only(args, &["components", "limit"])?;
    let names: Vec<String> = required(args, "components")?;
    let limit: u64 = typed(args, "limit")?.unwrap_or(DEFAULT_QUERY_LIMIT);
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let matches = host
        .world()
        .query_names(&names)
        .map_err(|e| e.to_string())?;
    let entities: Vec<Value> = matches
        .iter()
        .take(usize::try_from(limit).unwrap_or(usize::MAX))
        .map(|&entity| entity_json(entity))
        .collect();
    Ok(json!({
        "tick": host.tick(),
        "total": matches.len(),
        "truncated": entities.len() < matches.len(),
        "entities": entities,
    }))
}

fn get_entity(host: &dyn Host, args: &Args) -> Result<Value, String> {
    only(args, &["index", "generation"])?;
    let entity = Entity::new(required(args, "index")?, required(args, "generation")?);
    let components = host.world().describe(entity).ok_or_else(|| {
        format!(
            "entity {}v{} is not alive",
            entity.index(),
            entity.generation()
        )
    })?;
    let components: Vec<Value> = components
        .into_iter()
        .map(|(name, fields)| {
            let fields: Map<String, Value> = fields
                .into_iter()
                .map(|(field, value)| (field.to_string(), field_json(value)))
                .collect();
            json!({ "name": name, "fields": fields })
        })
        .collect();
    Ok(json!({ "tick": host.tick(), "entity": entity_json(entity), "components": components }))
}

fn reset(session: &mut Session, args: &Args) -> Result<Value, String> {
    only(args, &["seed", "start"])?;
    let seed = match args.get("seed") {
        None => session.live().map_or(0, |host| host.seed()),
        Some(Value::String(text)) => text
            .parse()
            .map_err(|_| format!("seed {text:?} is not an unsigned 64-bit decimal"))?,
        Some(_) => required(args, "seed")?,
    };
    let start = match args.get("start") {
        None => None,
        Some(Value::String(start)) => Some(start.as_str()),
        Some(_) => return Err("argument \"start\" must be a string".to_string()),
    };
    let mut fresh = session.registry().create(session.name(), seed)?;
    if let Some(start) = start {
        fresh.start_at(start)?;
    }
    session.replace_host(fresh);
    Ok(hashes(session))
}

fn run_scenario(registry: &Registry, args: &Args) -> Result<Value, String> {
    only(args, &["path", "scenario"])?;
    let parsed = match (args.get("path"), args.get("scenario")) {
        (Some(Value::String(path)), None) => scenario::load(&paths::file(path)?),
        (Some(_), None) => Err("argument \"path\" must be a string".to_string()),
        (None, Some(inline)) => scenario::from_json(inline),
        _ => Err("give exactly one of \"path\" or \"scenario\"".to_string()),
    }?;
    for assertion in &parsed.expect {
        if let scenario::Check::Screenshot { golden, .. } = &assertion.check {
            paths::golden_folder(&parsed.base_dir, golden)?;
        }
    }
    let mut host = registry.create_for(parsed.host.as_deref(), parsed.seed)?;
    scenario::run(host.as_mut(), &parsed).map(|report| report.to_json())
}

fn screenshot(host: &dyn Host, args: &Args) -> Result<(Value, Option<Value>), String> {
    let mut allowed = shot::SHOT_KEYS.to_vec();
    allowed.extend(["overlay", "path", creatures::MINDS]);
    only(args, &allowed)?;
    let (path, target) = output_file(args, "path", "png")?;
    let mut shot = shot::from_args(args, host.default_viewport())?;
    let overlay: Option<bool> = typed(args, "overlay")?;
    let perspective = shot.view.viewport() == Viewport::Perspective;
    if overlay.is_some() && !perspective {
        return Err("argument \"overlay\" is only for the perspective viewport".to_string());
    }
    shot.overlay = perspective && overlay.unwrap_or(true);
    let whose: Option<String> = typed(args, creatures::MINDS)?;
    if whose.is_some() && !perspective {
        return Err("argument \"minds\" is only for the perspective viewport".to_string());
    }
    let minds = whose
        .map(|whose| creatures::drawn(host, &whose))
        .transpose()?;
    let capture = match &minds {
        Some(lines) => shot::capture_with_lines(host, &shot, lines)?,
        None => shot::capture(host, &shot)?,
    };
    let png = capture.image.to_png()?;
    if let Some(target) = &target {
        saved::write(target, &png)?;
    }
    let mut structured = capture.describe(&shot);
    structured["tick"] = json!(host.tick());
    structured["state_hash"] = json!(host.state_hash().to_string());
    structured["show_grid"] = json!(shot.show_grid);
    if perspective {
        structured["overlay"] = json!(shot.overlay);
    }
    if let Some(lines) = &minds {
        structured["legend"] = creatures::legend(lines);
    }
    if let Some(path) = path {
        structured["path"] = json!(path);
    }
    Ok((structured, Some(image_block(&png))))
}

pub(crate) fn image_block(png: &[u8]) -> Value {
    json!({ "type": "image", "data": base64::encode(png), "mimeType": "image/png" })
}

pub(crate) fn output_file(
    args: &Args,
    key: &str,
    extension: &str,
) -> Result<(Option<String>, Option<PathBuf>), String> {
    let path: Option<String> = typed(args, key)?;
    let target = path.as_deref().map(paths::file).transpose()?;
    if let (Some(path), Some(target)) = (&path, &target)
        && !target
            .extension()
            .is_some_and(|found| found.eq_ignore_ascii_case(extension))
    {
        return Err(format!("{key} {path:?} must end in .{extension}"));
    }
    Ok((path, target))
}

fn listen(host: &dyn Host, args: &Args) -> Result<(Value, Option<Value>), String> {
    let known = [
        "from",
        "to",
        "path",
        "describe",
        "sheet",
        "levels",
        "headphones",
    ];
    only(args, &known)?;
    let levels = Levels {
        headphones: typed(args, "headphones")?.unwrap_or_default(),
        ..typed(args, "levels")?.unwrap_or_default()
    };
    let steps = [levels.music, levels.effects, levels.voices];
    if steps.iter().any(|step| *step > LEVEL_STEPS) {
        return Err(format!("levels go from 0 to {LEVEL_STEPS}"));
    }
    let from: u64 = typed(args, "from")?.unwrap_or(host.audio().first());
    let to: u64 = typed(args, "to")?.unwrap_or(host.tick());
    let (path, target) = output_file(args, "path", "wav")?;
    let describe: bool = typed(args, "describe")?.unwrap_or(true);
    let (sheet, sheet_target) = output_file(args, "sheet", "png")?;
    if sheet.is_some() && !describe {
        return Err("sheet needs describe".to_string());
    }
    let capture = host.audio();
    let mut meters = capture.meters(from, to)?;
    if levels != Levels::FULL {
        let mut mixed = Capture::starting_at(capture.format(), capture.first());
        host.replay_mixed(levels, to, &mut |_, block, _| {
            mixed.push(block.summary);
            Ok(())
        })?;
        meters = mixed.meters(from, to)?;
    }
    let mut wav = match &target {
        Some(target) => Some(std::io::BufWriter::new(saved::create(target)?)),
        None => None,
    };
    let heard = if describe {
        let label = format!("seed {}", host.seed());
        let out = wav.as_mut().map(|out| out as &mut dyn std::io::Write);
        Some(hearing::hear_at(host, levels, (from, to), &label, out)?)
    } else {
        if let Some(out) = wav.as_mut() {
            crate::host::write_wav_at(host, levels, from, to, out)?;
        }
        None
    };
    if let (Some(out), Some(path)) = (wav.as_mut(), &path) {
        std::io::Write::flush(out).map_err(|e| format!("cannot write {path}: {e}"))?;
    }
    let format = capture.format();
    let channel =
        |c: usize| json!({ "peak_dbfs": meters.peak_dbfs[c], "rms_dbfs": meters.rms_dbfs[c] });
    let mut structured = json!({
        "tick": host.tick(),
        "format": {
            "sample_rate": format.sample_rate(),
            "tick_rate": format.tick_rate(),
            "samples_per_tick": format.samples_per_tick(),
            "channels": 2,
            "bits_per_sample": 24,
        },
        "from": from,
        "to": to,
        "hash": meters.hash.to_string(),
        "left": channel(0),
        "right": channel(1),
        "clipped": meters.clipped,
        "voices_max": meters.voices,
        "voices_now": capture.last().map_or(0, |block| block.voices),
        "dropped": meters.dropped,
    });
    if let Some(path) = path {
        structured["path"] = json!(path);
    }
    let Some(heard) = heard else {
        return Ok((structured, None));
    };
    let png = match &heard.sheet {
        Some(image) => Some(image.to_png()?),
        None => None,
    };
    if let (Some(target), Some(png)) = (&sheet_target, &png) {
        saved::write(target, png)?;
        structured["sheet"] = json!(sheet);
    }
    if let (Value::Object(into), Value::Object(described)) = (&mut structured, heard.to_json()) {
        into.extend(described);
    }
    Ok((structured, png.map(|png| image_block(&png))))
}

fn save_log(session: &Session, args: &Args) -> Result<Value, String> {
    only(args, &["path"])?;
    let path: String = required(args, "path")?;
    saved::save_log(session, &path)
}

fn load_session(session: &mut Session, args: &Args) -> Result<Value, String> {
    only(args, &["path", "tick"])?;
    let path: String = required(args, "path")?;
    saved::load_session(session, &path, typed(args, "tick")?)
}

fn save_game(session: &Session, args: &Args) -> Result<Value, String> {
    only(args, &["path"])?;
    let path: String = required(args, "path")?;
    saved::save_game(session, &path)
}

fn load_game(session: &mut Session, args: &Args) -> Result<Value, String> {
    only(args, &["path"])?;
    let path: String = required(args, "path")?;
    saved::load_game(session, &path)
}

fn export_scenario(session: &Session, args: &Args) -> Result<Value, String> {
    only(args, &["path", "name"])?;
    let path: String = required(args, "path")?;
    let name: Option<String> = typed(args, "name")?;
    saved::export_scenario(session, &path, name.as_deref())
}

fn entity_json(entity: Entity) -> Value {
    json!({ "index": entity.index(), "generation": entity.generation() })
}

fn field_json(value: FieldValue) -> Value {
    match value {
        FieldValue::Int(number) => json!(number),
        FieldValue::Bool(flag) => json!(flag),
        FieldValue::Fx(fixed) => json!(fixed.to_f64()),
        FieldValue::Text(text) => json!(text),
    }
}
