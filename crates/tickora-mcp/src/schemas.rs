use serde_json::{Map, Value, json};
use tickora_audio::listen::analysis::band_names;

pub fn output(tool: &str) -> Option<Value> {
    Some(match tool {
        "tickora_step" | "tickora_state_hash" | "tickora_reset" => hashes(),
        "tickora_list_components" => components(),
        "tickora_query" => query(),
        "tickora_get_entity" => entity_components(),
        "tickora_run_scenario" => scenario_report(),
        "tickora_screenshot" => screenshot(),
        "tickora_listen" => listen(),
        "tickora_save_log" => saved_log(),
        "tickora_load_session" => loaded_session(),
        "tickora_export_scenario" => exported_scenario(),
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
            "path": text(),
        }),
        &[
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
            "audio_hash": decimal(),
        }),
        &[],
    )
}
