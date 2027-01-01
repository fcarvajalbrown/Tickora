use serde_json::{Map, Value, json};
use tickora_audio::listen::analysis::band_names;

pub fn output(tool: &str) -> Option<Value> {
    Some(match tool {
        "tickora_step" => stepped(),
        "tickora_state_hash" | "tickora_reset" => hashes(),
        "tickora_list_components" => components(),
        "tickora_query" => query(),
        "tickora_get_entity" => entity_components(),
        "tickora_run_scenario" => scenario_report(),
        "tickora_screenshot" => screenshot(),
        "tickora_creatures" => creatures(),
        "tickora_listen" => listen(),
        "tickora_save_log" => saved_log(),
        "tickora_load_session" => loaded_session(),
        "tickora_save_game" => saved_game(),
        "tickora_load_game" => loaded_game(),
        "tickora_export_scenario" => exported_scenario(),
        "tickora_open_project" => linkable(opened_project()),
        "tickora_list_objects" => linkable(level_objects()),
        "tickora_describe_kind" => linkable(kinds()),
        "tickora_place_object"
        | "tickora_set_object"
        | "tickora_set_level"
        | "tickora_new_level"
        | "tickora_delete_object" => linkable(level_step()),
        "tickora_copy_objects" => linkable(copied_objects()),
        "tickora_set_event" => linkable(event_step()),
        "tickora_read_script" => linkable(script()),
        "tickora_write_script" => linkable(script_step()),
        "tickora_change_function" => linkable(changed_function()),
        "tickora_check" => linkable(checked()),
        "tickora_read_material" => linkable(material()),
        "tickora_set_material" => linkable(material_step()),
        "tickora_read_item" => linkable(carried("items")),
        "tickora_read_meter" => linkable(carried("meters")),
        "tickora_set_item" | "tickora_set_meter" => linkable(carried_step()),
        "tickora_rename" => linkable(renamed()),
        "tickora_read_backups" => linkable(backups()),
        "tickora_new_project" => linkable(new_project()),
        "tickora_delete_file" | "tickora_set_project" | "tickora_bring_back" => linkable(asked()),
        "tickora_play" => linkable(playing()),
        "tickora_debug" => linkable(debugged()),
        "tickora_package" => linkable(packing()),
        "tickora_undo" | "tickora_redo" => linkable(taken_step()),
        "tickora_save_project" => linkable(saved_project()),
        "tickora_level_picture" => linkable(level_picture()),
        _ => return None,
    })
}

fn object(properties: Value, optional: &[&str]) -> Value {
    let required: Vec<&String> = properties
        .as_object()
        .into_iter()
        .flat_map(Map::keys)
        .filter(|name| !optional.contains(&name.as_str()))
        .collect();
    json!({ "type": "object", "properties": properties, "required": required })
}

fn nullable(mut schema: Value) -> Value {
    schema["type"] = json!([schema["type"], "null"]);
    schema
}

fn list(items: Value) -> Value {
    json!({ "type": "array", "items": items })
}

fn count() -> Value {
    json!({ "type": "integer", "minimum": 0 })
}

fn text() -> Value {
    json!({ "type": "string" })
}

fn number() -> Value {
    json!({ "type": "number" })
}

fn flag() -> Value {
    json!({ "type": "boolean" })
}

fn decimal() -> Value {
    json!({ "type": "string", "description": "An unsigned 64-bit value in decimal." })
}

fn entity() -> Value {
    object(json!({ "index": count(), "generation": count() }), &[])
}

fn linkable(mut schema: Value) -> Value {
    let mut editor = object(json!({ "linked": flag(), "news": list(text()) }), &[]);
    editor["description"] = json!(
        "Only there while an editor holds the project, or when there is news about one: whether it is linked, and what happened in words."
    );
    schema["properties"]["editor"] = editor;
    schema
}

fn hashes() -> Value {
    object(
        json!({
            "host": text(),
            "tick": count(),
            "seed": decimal(),
            "state_hash": decimal(),
            "replay_hash": decimal(),
        }),
        &[],
    )
}

fn stepped() -> Value {
    let mut schema = hashes();
    schema["properties"]["stands_at"] = moment();
    schema
}

fn saved_game() -> Value {
    let mut schema = hashes();
    schema["properties"]["path"] = text();
    schema["properties"]["bytes"] = count();
    schema["required"] = json!([
        "host",
        "path",
        "seed",
        "tick",
        "bytes",
        "state_hash",
        "replay_hash"
    ]);
    schema
}

fn loaded_game() -> Value {
    let mut schema = hashes();
    schema["properties"]["path"] = text();
    schema["properties"]["matches_saved"] = flag();
    schema["properties"]["loaded"] = text();
    schema["properties"]["why"] = nullable(text());
    schema["properties"]["left_out"] = list(text());
    schema["required"] = json!([
        "host",
        "path",
        "seed",
        "tick",
        "state_hash",
        "replay_hash",
        "matches_saved",
        "loaded",
        "why",
        "left_out"
    ]);
    schema
}

fn components() -> Value {
    object(
        json!({
            "host": text(),
            "tick": count(),
            "entities": count(),
            "components": list(object(json!({ "name": text(), "count": count() }), &[])),
        }),
        &[],
    )
}

fn query() -> Value {
    object(
        json!({
            "tick": count(),
            "total": count(),
            "truncated": flag(),
            "entities": list(entity()),
        }),
        &[],
    )
}

fn entity_components() -> Value {
    let fields = json!({
        "type": "object",
        "additionalProperties": { "type": ["number", "boolean", "string"] },
    });
    object(
        json!({
            "tick": count(),
            "entity": entity(),
            "components": list(object(json!({ "name": text(), "fields": fields }), &[])),
        }),
        &[],
    )
}

fn scenario_report() -> Value {
    let result = object(
        json!({
            "index": count(),
            "at": count(),
            "passed": flag(),
            "check": { "type": "object", "description": "The assertion as the scenario gives it." },
            "actual": { "description": "What the run held, in a form that depends on the assertion; null when it could not be read." },
            "message": text(),
        }),
        &["message"],
    );
    object(
        json!({
            "name": nullable(text()),
            "passed": flag(),
            "ticks_run": count(),
            "state_hash": decimal(),
            "replay_hash": decimal(),
            "failed": count(),
            "results": list(result),
        }),
        &[],
    )
}

fn creatures() -> Value {
    let place = || list(json!({ "type": "integer" }));
    let noise = || {
        object(
            json!({
                "at": place(),
                "by": text(),
                "loudness_percent": count(),
                "carries_cm": count(),
                "ticks_ago": count(),
            }),
            &[],
        )
    };
    let sight = object(
        json!({
            "sees_the_player": flag(),
            "why_not": nullable(text()),
            "noticed_percent": count(),
            "away_cm": count(),
            "reach_cm": count(),
            "player_is_lit": flag(),
            "lit_by": list(text()),
        }),
        &[],
    );
    let known = object(
        json!({ "at": place(), "how": text(), "ticks_ago": count() }),
        &[],
    );
    let creature = object(
        json!({
            "id": text(),
            "name": text(),
            "at": place(),
            "asleep": flag(),
            "does": text(),
            "why": text(),
            "goes_to": nullable(place()),
            "way": list(place()),
            "way_cm": count(),
            "is_cut_off": flag(),
            "sight": sight,
            "heard_last": nullable(noise()),
            "player_last_known": nullable(known),
            "leaves_alone": list(text()),
            "text": text(),
        }),
        &[],
    );
    object(
        json!({
            "tick": count(),
            "state_hash": decimal(),
            "tells": flag(),
            "creatures": list(creature),
            "noises": list(noise()),
        }),
        &[],
    )
}

fn screenshot() -> Value {
    let adapter = object(
        json!({ "name": text(), "backend": text(), "device_type": text() }),
        &[],
    );
    object(
        json!({
            "tick": count(),
            "state_hash": decimal(),
            "width": count(),
            "height": count(),
            "pixel_hash": decimal(),
            "camera": text(),
            "view_mode": { "type": "string", "enum": ["lit", "unlit", "wireframe"] },
            "show_grid": flag(),
            "overlay": flag(),
            "off_screen": count(),
            "adapter": adapter,
            "bucket": text(),
            "exposure": number(),
            "white_point": number(),
            "gamma": number(),
            "point_lights": count(),
            "spot_lights": count(),
            "gobo_frames": count(),
            "fog_areas": count(),
            "shadow_quality": { "type": "string", "enum": ["low", "medium", "high"] },
            "shadow_spots": count(),
            "legend": list(object(json!({ "color": list(count()), "means": text() }), &[])),
            "path": text(),
        }),
        &[
            "overlay",
            "legend",
            "exposure",
            "white_point",
            "gamma",
            "point_lights",
            "spot_lights",
            "gobo_frames",
            "fog_areas",
            "shadow_quality",
            "shadow_spots",
            "path",
        ],
    )
}

fn listen() -> Value {
    let format = object(
        json!({
            "sample_rate": count(),
            "tick_rate": count(),
            "samples_per_tick": count(),
            "channels": count(),
            "bits_per_sample": count(),
        }),
        &[],
    );
    let channel = || {
        object(
            json!({ "peak_dbfs": nullable(number()), "rms_dbfs": nullable(number()) }),
            &[],
        )
    };
    object(
        json!({
            "tick": count(),
            "format": format,
            "from": count(),
            "to": count(),
            "hash": decimal(),
            "left": channel(),
            "right": channel(),
            "clipped": count(),
            "voices_max": count(),
            "voices_now": count(),
            "dropped": count(),
            "path": text(),
            "sheet": text(),
            "sounds": list(sound_event()),
            "analysis": nullable(analysis()),
            "reading": text(),
            "sheet_colours": { "type": "object", "additionalProperties": text() },
        }),
        &[
            "path",
            "sheet",
            "sounds",
            "analysis",
            "reading",
            "sheet_colours",
        ],
    )
}

fn sound_event() -> Value {
    let triple = json!({ "type": "array", "items": number(), "minItems": 3, "maxItems": 3 });
    let pair =
        json!({ "type": "array", "items": nullable(number()), "minItems": 2, "maxItems": 2 });
    let origin = object(
        json!({ "location": triple, "emitter": entity() }),
        &["location", "emitter"],
    );
    let mut event = object(
        json!({
            "tick": count(),
            "event": { "type": "string", "enum": ["start", "end", "dropped"] },
            "sound": text(),
            "id": count(),
            "take": count(),
            "origin": origin,
            "gain": number(),
            "pitch": number(),
            "distance_cm": nullable(number()),
            "gain_db": pair,
            "submix": text(),
            "reason": { "type": "string", "enum": ["finished", "stopped", "playing"] },
        }),
        &[
            "id",
            "take",
            "origin",
            "gain",
            "pitch",
            "distance_cm",
            "gain_db",
            "submix",
            "reason",
        ],
    );
    event["description"] = json!(
        "A start carries take, origin, gain, pitch, distance_cm, gain_db and submix; an end carries reason; a drop carries origin."
    );
    event
}

fn bands() -> Value {
    let shares: Map<String, Value> = band_names()
        .iter()
        .map(|name| (name.to_string(), number()))
        .collect();
    object(Value::Object(shares), &[])
}

fn analysis() -> Value {
    let overall = object(
        json!({ "centroid_hz": number(), "bands_pct": bands(), "reads_as": text() }),
        &[],
    );
    let stereo = object(
        json!({
            "correlation": number(),
            "side_to_mid": number(),
            "mono_fold_loss_db": nullable(number()),
            "reads_as": text(),
        }),
        &[],
    );
    let tone = object(
        json!({ "hz": number(), "above_noise_db": number(), "reads_as": text() }),
        &[],
    );
    let onset = object(
        json!({
            "time_s": number(),
            "tick": count(),
            "rise_db": number(),
            "length_ms": number(),
            "band": text(),
            "reads_as": text(),
        }),
        &[],
    );
    let segment = object(
        json!({
            "from_s": number(),
            "to_s": number(),
            "from_tick": count(),
            "to_tick": count(),
            "loudness_lufs": number(),
            "swing_db": number(),
            "centroid_hz": number(),
            "bands_pct": bands(),
            "reads_as": text(),
        }),
        &[],
    );
    let seam = object(
        json!({ "level_jump_db": number(), "spectral_jump_db": number() }),
        &[],
    );
    let candidate = object(
        json!({
            "start_s": number(),
            "end_s": number(),
            "start_tick": count(),
            "end_tick": count(),
            "level_jump_db": number(),
            "spectral_jump_db": number(),
        }),
        &[],
    );
    object(
        json!({
            "duration_s": number(),
            "first_tick": count(),
            "ticks": count(),
            "rate": count(),
            "integrated_lufs": nullable(number()),
            "true_peak_dbtp": number(),
            "short_term_range_db": number(),
            "clipped_samples": count(),
            "dc_offset": number(),
            "overall": overall,
            "stereo": stereo,
            "voice_likeness": nullable(number()),
            "tones": list(tone),
            "events": list(onset),
            "event_count": count(),
            "event_rise_db": number(),
            "segments": list(segment),
            "whole_file_seam": nullable(seam),
            "loops": nullable(list(candidate)),
        }),
        &[],
    )
}

fn saved_log() -> Value {
    object(
        json!({
            "host": text(),
            "path": text(),
            "seed": decimal(),
            "tick": count(),
            "state_hash": decimal(),
            "replay_hash": decimal(),
        }),
        &[],
    )
}

fn loaded_session() -> Value {
    object(
        json!({
            "host": text(),
            "seed": decimal(),
            "tick": count(),
            "state_hash": decimal(),
            "replay_hash": decimal(),
            "recorded_ticks": count(),
            "matches_recorded": nullable(flag()),
        }),
        &[],
    )
}

fn exported_scenario() -> Value {
    object(
        json!({
            "host": text(),
            "path": text(),
            "run_to": count(),
            "input_ticks": count(),
            "state_hash": decimal(),
            "replay_hash": decimal(),
            "audio_hash": nullable(decimal()),
        }),
        &[],
    )
}

fn three() -> Value {
    json!({ "type": "array", "items": number(), "minItems": 3, "maxItems": 3 })
}

fn settings() -> Value {
    json!({ "type": "object", "description": "Settings by name; one that is not shown has its default." })
}

fn level_object() -> Value {
    let mut schema = object(
        json!({
            "id": text(),
            "kind": text(),
            "name": text(),
            "folder": text(),
            "at": three(),
            "turn": three(),
            "set": settings(),
            "on": list(line()),
        }),
        &["name", "folder", "turn", "set", "on"],
    );
    schema["additionalProperties"] = json!({ "description": "A part this version does not know." });
    schema
}

fn line() -> Value {
    let mut line = object(
        json!({ "when": text(), "run": text(), "once": flag() }),
        &["once"],
    );
    line["additionalProperties"] = json!({ "description": "A part this version does not know." });
    line
}

fn opened_project() -> Value {
    let level = object(
        json!({ "file": text(), "name": text(), "objects": count() }),
        &[],
    );
    object(
        json!({
            "path": text(),
            "name": text(),
            "settings": { "type": "object" },
            "first_level": nullable(text()),
            "many_deletes": object(
                json!({ "rule": { "type": "string", "enum": ["allow", "ask", "deny"] }, "above": count() }),
                &[],
            ),
            "levels": list(level),
            "warnings": list(text()),
            "unsaved": list(text()),
            "converted": object(
                json!({
                    "backup": text(),
                    "files": list(text()),
                    "changes": list(text()),
                    "left": list(text()),
                }),
                &[],
            ),
        }),
        &["converted"],
    )
}

fn level_objects() -> Value {
    object(
        json!({
            "level": text(),
            "name": text(),
            "world": settings(),
            "on": list(line()),
            "total": count(),
            "truncated": flag(),
            "objects": list(level_object()),
            "warnings": list(text()),
            "levels": list(text()),
            "unsaved": list(text()),
        }),
        &[],
    )
}

fn kinds() -> Value {
    let setting = object(
        json!({
            "name": text(),
            "takes": text(),
            "help": text(),
            "needed": flag(),
            "default": { "description": "What it is when nothing is set." },
            "min": number(),
            "max": number(),
            "unit": { "type": "string", "enum": ["centimetres", "centimetres a second", "degrees", "seconds", "percent"] },
            "choices": list(text()),
            "endings": list(text()),
            "kinds": list(text()),
            "most_letters": count(),
        }),
        &[
            "default",
            "min",
            "max",
            "unit",
            "choices",
            "endings",
            "kinds",
            "most_letters",
        ],
    );
    let word = object(json!({ "name": text(), "help": text() }), &[]);
    let reading = object(
        json!({ "name": text(), "answers": text(), "help": text() }),
        &[],
    );
    let kind = object(
        json!({
            "name": text(),
            "help": text(),
            "from": text(),
            "on": list(line()),
            "settings": list(setting),
            "events": list(word.clone()),
            "actions": list(word),
            "readings": list(reading),
        }),
        &["from", "on", "settings", "events", "actions", "readings"],
    );
    object(json!({ "kinds": list(kind) }), &[])
}

fn level_step() -> Value {
    let mut changed = nullable(level_object());
    changed["description"] = json!("The object as it is now; null after a delete and for several.");
    let mut objects = list(level_object());
    objects["description"] = json!("The first 100 of several, as they are now.");
    let mut step = nullable(text());
    step["description"] = json!("The name of the step; null when nothing changed.");
    object(
        json!({
            "step": step,
            "level": text(),
            "object": changed,
            "objects": objects,
            "total": count(),
            "truncated": flag(),
            "answer": answer(),
            "question": nullable(count()),
            "mistakes": list(text()),
            "unsaved": list(text()),
        }),
        &[
            "objects",
            "total",
            "truncated",
            "answer",
            "question",
            "mistakes",
        ],
    )
}

fn copied_objects() -> Value {
    object(
        json!({
            "step": text(),
            "level": text(),
            "objects": list(json!({ "type": "object" })),
            "mistakes": list(text()),
            "unsaved": list(text()),
        }),
        &[],
    )
}

fn event_step() -> Value {
    let plain = || {
        json!({
            "object": text(),
            "action": text(),
            "say": text(),
            "wait": number(),
            "then": text(),
            "remember": text(),
        })
    };
    let asked = object(
        json!({ "object": text(), "reads": text(), "remembered": text(), "has": text(), "least": count(), "not": flag() }),
        &["object", "reads", "remembered", "has", "least", "not"],
    );
    let can_be_left_out = ["object", "action", "say", "wait", "then", "remember"];
    let inside = object(plain(), &can_be_left_out);
    let mut step = plain();
    step["only_if"] = asked;
    step["otherwise"] = list(inside);
    let conditions = ["only_if", "otherwise"];
    let step = object(step, &[&can_be_left_out[..], &conditions].concat());
    let mut steps = list(step);
    steps["description"] = json!("Left out for a function that is more than a list of steps.");
    let event = object(
        json!({ "when": text(), "once": flag(), "function": text(), "do": steps }),
        &["do"],
    );
    object(
        json!({
            "step": nullable(text()),
            "level": text(),
            "events": list(event),
            "mistakes": list(text()),
            "unsaved": list(text()),
        }),
        &[],
    )
}

fn script() -> Value {
    let shown =
        json!({ "level": text(), "file": text(), "text": nullable(text()), "files": list(text()) });
    object(shown, &[])
}

fn script_step() -> Value {
    object(
        json!({
            "step": nullable(text()),
            "level": text(),
            "file": text(),
            "mistakes": list(text()),
            "unsaved": list(text()),
        }),
        &[],
    )
}

fn changed_function() -> Value {
    object(
        json!({
            "step": nullable(text()),
            "level": text(),
            "file": text(),
            "function": text(),
            "run_box": nullable(text()),
            "by_hand": list(text()),
            "mistakes": list(text()),
            "unsaved": list(text()),
        }),
        &[],
    )
}

fn material() -> Value {
    let properties = json!({
        "materials": list(text()),
        "values": { "type": "object" },
        "file": text(),
        "text": text(),
        "mistakes": list(text()),
        "notes": list(text()),
    });
    let optional = ["materials", "values", "file", "text", "mistakes", "notes"];
    object(properties, &optional)
}

fn material_step() -> Value {
    object(
        json!({
            "step": nullable(text()),
            "file": text(),
            "text": text(),
            "mistakes": list(text()),
            "notes": list(text()),
            "unsaved": list(text()),
        }),
        &[],
    )
}

fn carried(names: &str) -> Value {
    let properties = json!({
        names: list(text()),
        "values": { "type": "object" },
        "file": text(),
        "text": text(),
        "warnings": list(text()),
    });
    object(properties, &[names, "values", "file", "text", "warnings"])
}

fn carried_step() -> Value {
    object(
        json!({
            "step": nullable(text()),
            "file": text(),
            "text": text(),
            "warnings": list(text()),
            "unsaved": list(text()),
        }),
        &[],
    )
}

fn renamed() -> Value {
    object(
        json!({
            "step": nullable(text()),
            "changed": list(text()),
            "by_hand": list(text()),
            "not_looked_at": text(),
            "unsaved": list(text()),
        }),
        &[],
    )
}

fn backups() -> Value {
    let backup = object(
        json!({
            "backup": text(),
            "made": text(),
            "by": text(),
            "seconds_ago": count(),
            "files": count(),
        }),
        &[],
    );
    let file = object(
        json!({
            "file": text(),
            "now": { "type": "string", "enum": ["same", "different", "missing"] },
            "objects": count(),
            "objects_now": count(),
        }),
        &["objects", "objects_now"],
    );
    object(
        json!({
            "backups": list(backup),
            "total": count(),
            "files": list(file),
            "text": text(),
        }),
        &["total", "files", "text"],
    )
}

fn new_project() -> Value {
    let mut schema = opened_project();
    schema["properties"]["next"] = list(text());
    schema
}

fn answer() -> Value {
    json!({ "type": "string", "enum": ["yes", "no", "waiting"] })
}

fn asked() -> Value {
    object(
        json!({
            "answer": answer(),
            "done": nullable(text()),
            "question": nullable(count()),
            "settings": { "type": "object" },
            "unsaved": list(text()),
        }),
        &[],
    )
}

fn playing() -> Value {
    object(
        json!({
            "playing": flag(),
            "in": nullable(text()),
            "answer": answer(),
            "question": nullable(count()),
            "level": nullable(text()),
            "ticks": count(),
            "kept": nullable(text()),
            "broke": nullable(text()),
        }),
        &["answer", "question"],
    )
}

fn named_texts() -> Value {
    json!({ "type": "object", "additionalProperties": text() })
}

fn place_of_a_line_or_box() -> Value {
    json!({
        "file": text(),
        "line": nullable(count()),
        "function": nullable(text()),
        "box": nullable(text()),
    })
}

fn moment() -> Value {
    let mut now = place_of_a_line_or_box();
    now["tick"] = count();
    now["object"] = text();
    now["event"] = nullable(text());
    now["who"] = nullable(text());
    now["called_by"] = list(object(place_of_a_line_or_box(), &[]));
    now["locals"] = named_texts();
    now["kept"] = named_texts();
    object(now, &[])
}

fn debugged() -> Value {
    let named = named_texts;
    let ran = object(
        json!({
            "tick": count(),
            "object": text(),
            "event": nullable(text()),
            "function": nullable(text()),
            "what": text(),
            "mistake": flag(),
            "times": count(),
        }),
        &[],
    );
    let values = object(
        json!({ "kept": named(), "readings": named(), "items": named(), "meters": named() }),
        &[],
    );
    object(
        json!({
            "playing": flag(),
            "stands": flag(),
            "on_its_way": flag(),
            "ticks": count(),
            "now": nullable(moment()),
            "ran": list(ran),
            "marks": list(object(place_of_a_line_or_box(), &[])),
            "values": nullable(values),
            "said": nullable(text()),
            "refused": nullable(text()),
        }),
        &[],
    )
}

fn packing() -> Value {
    object(
        json!({
            "state": { "type": "string", "enum": ["building", "done"] },
            "archive": nullable(text()),
            "told": nullable(text()),
        }),
        &[],
    )
}

fn checked() -> Value {
    let function = object(
        json!({
            "name": text(),
            "file": text(),
            "line": nullable(count()),
            "run_by": list(text()),
            "takes": list(object(json!({ "name": text(), "kind": text() }), &[])),
            "gives": text(),
        }),
        &["takes", "gives"],
    );
    object(
        json!({ "level": text(), "mistakes": list(text()), "functions": list(function) }),
        &[],
    )
}

fn taken_step() -> Value {
    object(
        json!({
            "step": text(),
            "levels": list(text()),
            "scripts": list(text()),
            "materials": list(text()),
            "items": list(text()),
            "meters": list(text()),
            "steps_to_undo": count(),
            "steps_to_redo": count(),
            "unsaved": list(text()),
        }),
        &[],
    )
}

fn saved_project() -> Value {
    object(
        json!({ "path": text(), "written": list(text()), "warnings": list(text()) }),
        &[],
    )
}

fn level_picture() -> Value {
    let mut schema = screenshot();
    let host_parts = ["tick", "state_hash", "show_grid", "overlay"];
    if let Some(properties) = schema["properties"].as_object_mut() {
        properties.retain(|name, _| !host_parts.contains(&name.as_str()));
        let mark = object(
            json!({
                "id": text(),
                "kind": text(),
                "pixel": { "type": "array", "items": number(), "minItems": 2, "maxItems": 2 },
            }),
            &[],
        );
        let sign = object(
            json!({
                "color": { "type": "array", "items": count(), "minItems": 3, "maxItems": 3 },
                "means": text(),
            }),
            &[],
        );
        properties.insert("view_mode".to_string(), text());
        properties.insert("legend".to_string(), list(sign));
        properties.insert(
            "milliseconds".to_string(),
            json!({ "type": ["object", "null"], "additionalProperties": number() }),
        );
        properties.insert("level".to_string(), text());
        properties.insert("marks".to_string(), list(mark));
        properties.insert("warnings".to_string(), list(text()));
    }
    object(schema["properties"].take(), &["path", "milliseconds"])
}
