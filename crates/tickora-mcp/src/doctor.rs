use std::collections::BTreeSet;
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;
use std::process::ExitCode;
use std::{env, fs};

use serde_json::{Map, Value, json};

use crate::host::Host;
use crate::registry::Registry;
use crate::server::{LEGACY_VERSIONS, MODERN_VERSIONS};
use crate::shot;

const FRAME_WIDTH: u32 = 160;
const FRAME_HEIGHT: u32 = 90;
const TEST_SEED: u64 = 1;
const PACKAGE: &str = "package.json";
const NOT_PACKAGED: &str = "not a packaged game";
const PARTS: [&str; 3] = ["assets", "frame", "sound"];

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
    let program = env::current_exe().unwrap_or_default();
    let list = program.with_file_name(PACKAGE);
    let list = fs::read_to_string(&list).ok();
    examine_as(registry, &program, list.as_deref())
}

fn examine_as(registry: &Registry, program: &Path, list: Option<&str>) -> Value {
    let list = list.map(|text| {
        serde_json::from_str::<Value>(text).map_err(|e| format!("cannot read {PACKAGE}: {e}"))
    });
    let host_to_play = match &list {
        Some(Ok(list)) => list["host"].as_str(),
        _ => None,
    };
    let register = json!({
        "type": "stdio",
        "command": program.display().to_string().replace('\\', "/"),
        "args": host_to_play.map_or(Vec::new(), |name| vec!["--host", name]),
    });
    let package =
        outcome(list.map_or(Ok(json!({ "about": NOT_PACKAGED })), |list| package(&list?)));
    let adapter = outcome(adapter());
    let hosts: Vec<Value> = registry
        .descriptions()
        .map(|(name, about)| host(registry, name, about))
        .collect();
    let passed = adapter["passed"] == true
        && !hosts.is_empty()
        && package["passed"] == true
        && hosts
            .iter()
            .all(|host| PARTS.iter().all(|part| host[part]["passed"] == true));
    let versions = [&MODERN_VERSIONS[..], &LEGACY_VERSIONS[..]].concat();
    json!({
        "passed": passed,
        "version": env!("CARGO_PKG_VERSION"),
        "protocol_versions": versions,
        "default_host": registry.default_name(),
        "package": package,
        "adapter": adapter,
        "hosts": hosts,
        "register": register,
    })
}

fn package(list: &Value) -> Result<Value, String> {
    let text = |key: &str| {
        list[key]
            .as_str()
            .ok_or_else(|| format!("{PACKAGE} does not say its {key}"))
    };
    let (game, version, engine) = (text("game")?, text("version")?, text("engine")?);
    let own = env!("CARGO_PKG_VERSION");
    if engine != own {
        return Err(format!(
            "this server is Tickora {own}, but {game} beside it was packaged with {engine}"
        ));
    }
    Ok(json!({ "about": format!("{game} {version}, revision {}", text("revision")?) }))
}

fn caught<T>(work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    let print = panic::take_hook();
    panic::set_hook(Box::new(|_| {}));
    let done = panic::catch_unwind(AssertUnwindSafe(work));
    panic::set_hook(print);
    done.unwrap_or_else(|panic| {
        Err(panic
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| panic.downcast_ref::<&str>().map(|text| text.to_string()))
            .unwrap_or_else(|| "it stopped without saying why".to_string()))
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
    let started = caught(|| {
        let mut host = registry.create(name, TEST_SEED)?;
        host.step(&[])?;
        Ok(host)
    });
    let starts = started.is_ok();
    let mut notes = Vec::new();
    let (assets, frame, sound) = match started {
        Ok(host) => {
            notes = host.asset_notes();
            (
                caught(|| assets(host.as_ref())),
                caught(|| frame(host.as_ref())),
                caught(|| sound(host.as_ref())),
            )
        }
        Err(error) => {
            let skipped = || Err("not tried, because the game did not start".to_string());
            (Err(error), skipped(), skipped())
        }
    };
    json!({
        "name": name,
        "about": about,
        "starts": starts,
        "notes": notes,
        "assets": outcome(assets),
        "frame": outcome(frame),
        "sound": outcome(sound),
    })
}

fn assets(host: &dyn Host) -> Result<Value, String> {
    let faults = host.asset_faults();
    if !faults.is_empty() {
        return Err(faults.join("; "));
    }
    let scene = host.scene3();
    let meshes: BTreeSet<&str> = scene
        .instances
        .iter()
        .map(|instance| instance.mesh.name.as_str())
        .collect();
    if meshes.is_empty() {
        return Err("the first scene has no meshes in it".to_string());
    }
    Ok(json!({ "meshes": meshes.len(), "textures": scene.textures.len() }))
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
        "version  {}\npackage  {}: {}\nprotocol {}\nadapter  {}: {}\n",
        plain(&report["version"]),
        word(&report["package"]),
        detail(&report["package"], &["about"]),
        versions.join(", "),
        word(adapter),
        detail(adapter, &["name", "backend", "device_type"]),
    );
    for host in report["hosts"].as_array().into_iter().flatten() {
        let [assets, frame, sound] = PARTS.map(|part| &host[part]);
        text += &format!(
            "host     {}: {}\n  assets {}: {}\n  frame  {}: {}\n  sound  {}: {}\n",
            plain(&host["name"]),
            plain(&host["about"]),
            word(assets),
            detail(assets, &["meshes", "textures"]),
            word(frame),
            detail(frame, &["camera", "pixel_hash"]),
            word(sound),
            detail(sound, &["samples", "sample_rate", "hash"]),
        );
    }
    for note in hosts(report).iter().flat_map(|host| texts(&host["notes"])) {
        text += &format!("note     {note}\n");
    }
    if report["register"].is_object() {
        text += &format!("register {}\n", report["register"]);
    }
    for advice in advice(report) {
        text += &format!("to do    {advice}\n");
    }
    text += &format!("result   {}\n", word(report));
    text
}

fn hosts(report: &Value) -> &[Value] {
    report["hosts"].as_array().map_or(&[], Vec::as_slice)
}

fn texts(list: &Value) -> impl Iterator<Item = &str> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

fn advice(report: &Value) -> Vec<&'static str> {
    let failed = |part: &Value| part["passed"] == false;
    let hosts = hosts(report);
    let packaged = report["package"]["about"] != NOT_PACKAGED;
    let stopped = hosts.iter().any(|host| host["starts"] == false);
    let any = |part: &str| hosts.iter().any(|host| failed(&host[part]));
    let adapter = failed(&report["adapter"]);
    [
        (
            failed(&report["package"]),
            "Two versions are mixed in this folder. Unpack the whole archive again into an empty one.",
        ),
        (
            adapter,
            "Pictures need a graphics driver: DirectX 12 on Windows, Vulkan on Linux. Install the \
             newest one for the card. TICKORA_ADAPTER can be auto, hardware or software; software \
             draws without a card, slowly.",
        ),
        (
            any("assets") && packaged,
            "Files of the game are missing or damaged. Unpack the whole archive again.",
        ),
        (
            stopped && !packaged,
            "The game does not start. The assets line says why; repair or bring back what it names.",
        ),
        (
            any("assets") && !stopped && !packaged,
            "The assets line names each file that cannot be used and why. Save it again in a kind \
             the engine reads (GLB, glTF or OBJ, PNG or JPEG, WAV, OGG, MP3 or FLAC), or remove it. \
             Until then a chequered cube, a chequered picture or silence takes its place.",
        ),
        (
            any("frame") && !adapter && !any("assets"),
            "The driver works but the picture is wrong. Update the driver, then try \
             TICKORA_ADAPTER=software to see whether the card is the cause.",
        ),
        (
            any("sound") && !any("assets"),
            "The sound was calculated wrongly. No device is needed for this, so it is a mistake in \
             the game or the engine.",
        ),
    ]
    .into_iter()
    .filter_map(|(wrong, what)| wrong.then_some(what))
    .collect()
}

fn plain(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lighting::LightingHost;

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
            "to do    Pictures need a graphics driver",
        ] {
            assert!(text.contains(line), "{line}: {text}");
        }
        assert!(!text.contains("Update the driver, then"), "{text}");
    }

    #[test]
    fn a_game_that_cannot_load_its_files_says_so_and_what_to_do() {
        let registry =
            Registry::new().with("broken", "a game without files", |_| -> LightingHost {
                panic!("the folder \"assets\" is missing")
            });
        let report = examine(&registry);
        let host = &report["hosts"][0];
        assert_eq!(host["assets"]["error"], "the folder \"assets\" is missing");
        assert_eq!(host["frame"]["passed"], false);
        let text = describe(&report);
        assert!(text.contains("to do    The game does not start"), "{text}");
        assert!(!text.contains("Unpack"), "{text}");
        assert!(!text.contains("calculated wrongly"), "{text}");
    }

    fn with_a_bad_file(package: &str) -> String {
        describe(&json!({
            "passed": false,
            "package": outcome(Ok(json!({ "about": package }))),
            "adapter": outcome(Ok(json!({}))),
            "hosts": [{
                "name": "room",
                "about": "a room",
                "starts": true,
                "notes": ["meshes/lamp.glb: has a skeleton, which is not used"],
                "assets": outcome(Err("meshes/chair.glb: is not a GLB".to_string())),
                "frame": outcome(Ok(json!({}))),
                "sound": outcome(Ok(json!({}))),
            }],
        }))
    }

    #[test]
    fn a_file_of_your_own_that_cannot_be_used_is_named_with_advice_that_fits() {
        let own = with_a_bad_file(NOT_PACKAGED);
        for line in [
            "assets FAILED: meshes/chair.glb: is not a GLB",
            "note     meshes/lamp.glb: has a skeleton",
            "to do    The assets line names each file",
        ] {
            assert!(own.contains(line), "{line}: {own}");
        }
        assert!(
            !own.contains("Unpack") && !own.contains("does not start"),
            "{own}"
        );
        let packaged = with_a_bad_file("well 1.2.3, revision abc");
        assert!(
            packaged.contains("Unpack the whole archive again"),
            "{packaged}"
        );
        assert!(!packaged.contains("The assets line names"), "{packaged}");
    }

    #[test]
    fn a_package_registers_its_own_program_and_must_match_the_server() {
        let list = |engine: &str| {
            let list = json!({
                "game": "well", "version": "1.2.3", "engine": engine,
                "revision": "abc", "host": "deep",
            });
            examine_as(
                &Registry::new(),
                Path::new("games/well-mcp"),
                Some(&list.to_string()),
            )
        };
        let same = list(env!("CARGO_PKG_VERSION"));
        assert_eq!(same["package"]["about"], "well 1.2.3, revision abc");
        assert_eq!(same["register"]["command"], "games/well-mcp");
        assert_eq!(same["register"]["args"], json!(["--host", "deep"]));
        let other = list("0.0.1");
        assert_eq!(other["package"]["passed"], false);
        assert!(describe(&other).contains("to do    Two versions are mixed"));
        let damaged = examine_as(&Registry::new(), Path::new("well-mcp"), Some("{"));
        assert_eq!(damaged["package"]["passed"], false);
        assert_eq!(damaged["register"]["args"], json!([]));
    }
}
