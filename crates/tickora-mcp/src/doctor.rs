use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::host::Host;
use crate::registry::Registry;
use crate::server::{LEGACY_VERSIONS, MODERN_VERSIONS};
use crate::shot;

const FRAME_WIDTH: u32 = 160;
const FRAME_HEIGHT: u32 = 90;
const TEST_SEED: u64 = 1;

pub fn run(registry: &Registry, as_json: bool) -> ExitCode {
    let report = examine(registry);
    if as_json {
        println!("{report}");
    } else {
        print!("{}", describe(&report));
    }
    if report["passed"] == true {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

pub fn examine(registry: &Registry) -> Value {
    let adapter = outcome(adapter());
    let hosts: Vec<Value> = registry
        .descriptions()
        .map(|(name, about)| host(registry, name, about))
        .collect();
    let passed = adapter["passed"] == true
        && !hosts.is_empty()
        && hosts
            .iter()
            .all(|host| host["frame"]["passed"] == true && host["sound"]["passed"] == true);
    let versions = [&MODERN_VERSIONS[..], &LEGACY_VERSIONS[..]].concat();
    json!({
        "passed": passed,
        "version": env!("CARGO_PKG_VERSION"),
        "protocol_versions": versions,
        "default_host": registry.default_name(),
        "adapter": adapter,
        "hosts": hosts,
    })
}

fn outcome(result: Result<Value, String>) -> Value {
    let (passed, mut fields) = match result {
        Ok(Value::Object(fields)) => (true, fields),
        Ok(other) => (true, Map::from_iter([("value".to_string(), other)])),
        Err(error) => (false, Map::from_iter([("error".to_string(), json!(error))])),
    };
    fields.insert("passed".to_string(), json!(passed));
    Value::Object(fields)
}

fn adapter() -> Result<Value, String> {
    let info = shot::renderer()?.info();
    Ok(json!({
        "name": info.name,
        "backend": info.backend,
        "device_type": info.device_type,
        "bucket": info.bucket(),
    }))
}

fn host(registry: &Registry, name: &str, about: &str) -> Value {
    let started = registry.create(name, TEST_SEED).and_then(|mut host| {
        host.step(&[])?;
        Ok(host)
    });
    let (frame, sound) = match started {
        Ok(host) => (frame(host.as_ref()), sound(host.as_ref())),
        Err(error) => (Err(error.clone()), Err(error)),
    };
    json!({
        "name": name,
        "about": about,
        "frame": outcome(frame),
        "sound": outcome(sound),
    })
}

fn frame(host: &dyn Host) -> Result<Value, String> {
    let size = Map::from_iter([
        ("width".to_string(), json!(FRAME_WIDTH)),
        ("height".to_string(), json!(FRAME_HEIGHT)),
    ]);
    let shot = shot::from_args(&size, host.default_viewport())?;
    let capture = shot::capture(host, &shot)?;
    let mut pixels = capture.image.pixels.chunks_exact(4);
    let first = pixels.next();
    if pixels.all(|pixel| Some(pixel) == first) {
        return Err("the test frame is one flat colour".to_string());
    }
    Ok(json!({
        "width": capture.image.width,
        "height": capture.image.height,
        "camera": capture.camera.to_string(),
        "pixel_hash": capture.image.pixel_hash().to_string(),
    }))
}

fn sound(host: &dyn Host) -> Result<Value, String> {
    let ticks = host.tick();
    let format = host.audio().format();
    let meters = host.audio().meters(0, ticks)?;
    let mut replayed = Vec::new();
    let mut frames = 0;
    host.replay_audio(ticks, &mut |_, block, _| {
        frames += block.frames.len();
        replayed.push(block.summary);
        Ok(())
    })?;
    let expected =
        usize::try_from(ticks * u64::from(format.samples_per_tick())).map_err(|e| e.to_string())?;
    if frames != expected {
        return Err(format!(
            "the test block holds {frames} sample frames, not {expected}"
        ));
    }
    if replayed != host.audio().range(0, ticks)? {
        return Err("replaying the test block gave different samples".to_string());
    }
    Ok(json!({
        "sample_rate": format.sample_rate(),
        "samples": frames,
        "hash": meters.hash.to_string(),
        "peak_dbfs": meters.peak_dbfs,
    }))
}

fn describe(report: &Value) -> String {
    let word = |part: &Value| {
        if part["passed"] == true {
            "ok"
        } else {
            "FAILED"
        }
    };
    let detail = |part: &Value, keys: &[&str]| match part["error"].as_str() {
        Some(error) => error.to_string(),
        None => keys
            .iter()
            .map(|key| plain(&part[key]))
            .collect::<Vec<_>>()
            .join(", "),
    };
    let adapter = &report["adapter"];
    let versions: Vec<String> = report["protocol_versions"]
        .as_array()
        .into_iter()
        .flatten()
        .map(plain)
        .collect();
    let mut text = format!(
        "version  {}\nprotocol {}\nadapter  {}: {}\n",
        plain(&report["version"]),
        versions.join(", "),
        word(adapter),
        detail(adapter, &["name", "backend", "device_type"]),
    );
    for host in report["hosts"].as_array().into_iter().flatten() {
        let (frame, sound) = (&host["frame"], &host["sound"]);
        text += &format!(
            "host     {}: {}\n  frame  {}: {}\n  sound  {}: {}\n",
            plain(&host["name"]),
            plain(&host["about"]),
            word(frame),
            detail(frame, &["camera", "pixel_hash"]),
            word(sound),
            detail(sound, &["samples", "sample_rate", "hash"]),
        );
    }
    text += &format!("result   {}\n", word(report));
    text
}

fn plain(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_registry_without_hosts_fails() {
        let report = examine(&Registry::new());
        assert_eq!(report["passed"], false);
        assert_eq!(report["hosts"], json!([]));
    }

    #[test]
    fn a_failed_part_names_its_error_in_the_text() {
        let text = describe(&json!({
            "passed": false,
            "version": "1",
            "protocol_versions": ["a"],
            "adapter": outcome(Err("no adapter".to_string())),
            "hosts": [{
                "name": "room",
                "about": "a room",
                "frame": outcome(Err("no frame".to_string())),
                "sound": outcome(Ok(json!({ "samples": 800, "sample_rate": 48000, "hash": "7" }))),
            }],
        }));
        for line in [
            "adapter  FAILED: no adapter",
            "frame  FAILED: no frame",
            "sound  ok: 800, 48000, 7",
            "result   FAILED",
        ] {
            assert!(text.contains(line), "{line}: {text}");
        }
    }
}
