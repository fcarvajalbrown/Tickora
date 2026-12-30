use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command as Process;

use serde_json::{Value, json};
use tickora_mcp::demo::ArenaHost;
use tickora_mcp::lighting::LightingHost;
use tickora_mcp::{Host, Registry, Session, scenario, shot, tools};

fn arena() -> Session {
    Session::start(Registry::builtin(), "arena", 0).unwrap()
}

fn workspace(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tickora-shots-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn bucket() -> String {
    shot::renderer().unwrap().info().bucket()
}

fn write_scenario(dir: &Path, camera: &str) -> PathBuf {
    let file = dir.join("shots.json");
    let text = json!({
        "seed": 9,
        "inputs": [{ "at": 0, "inputs": [{"type": "spawn"}, {"type": "spawn"}, {"type": "spawn"}] }],
        "run_to": 30,
        "expect": [
            { "at": 30, "entities": { "eq": 4 } },
            { "at": 30, "screenshot": "goldens/arena-30", "camera": camera, "width": 64, "height": 48 },
        ],
    });
    fs::write(&file, text.to_string()).unwrap();
    file
}

fn cli(args: &[&str]) -> (i32, String) {
    let output = Process::new(env!("CARGO_BIN_EXE_tickora-mcp"))
        .arg("scenario")
        .args(args)
        .output()
        .unwrap();
    (
        output.status.code().unwrap(),
        String::from_utf8(output.stdout).unwrap()
            + String::from_utf8(output.stderr).unwrap().as_str(),
    )
}

#[test]
fn record_writes_the_bucket_golden_and_a_rerun_passes() {
    let dir = workspace("record");
    let file = write_scenario(&dir, "top 0 0 128");
    let file = file.to_str().unwrap();
    let golden = dir
        .join("goldens/arena-30")
        .join(format!("{}.png", bucket()));

    let (code, out) = cli(&[file]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("no golden for bucket"), "{out}");
    assert!(!golden.exists());

    let (code, out) = cli(&["--record", file]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("RECORDED"), "{out}");
    assert!(golden.is_file());

    let (code, out) = cli(&[file]);
    assert_eq!(code, 0, "{out}");

    write_scenario(&dir, "top 30 0 128");
    let (code, out) = cli(&[file]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("differs from"), "{out}");

    let (code, out) = cli(&["--record-alternative", file]);
    assert_eq!(code, 0, "{out}");
    assert!(
        dir.join("goldens/arena-30")
            .join(format!("{}.alt1.png", bucket()))
            .is_file()
    );
    let (code, out) = cli(&[file]);
    assert_eq!(code, 0, "{out}");

    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn record_flags_are_exclusive_and_unknown_options_are_malformed() {
    let dir = workspace("flags");
    let file = write_scenario(&dir, "top 0 0 128");
    let file = file.to_str().unwrap();
    assert_eq!(cli(&["--record", "--record-alternative", file]).0, 2);
    assert_eq!(cli(&["--recrod", file]).0, 2);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_json_report_carries_the_comparison() {
    let dir = workspace("json");
    let file = write_scenario(&dir, "top 0 0 128");
    let file = file.to_str().unwrap();
    assert_eq!(cli(&["--record", file]).0, 0);
    let (code, out) = cli(&["--json", file]);
    assert_eq!(code, 0, "{out}");
    let reports: Value = serde_json::from_str(&out).unwrap();
    let actual = &reports[0]["report"]["results"][1]["actual"];
    assert_eq!(actual["bucket"], bucket());
    assert_eq!(actual["differing_pixels"], 0);
    assert_eq!(actual["brightened"]["differing_pixels"], 0);
    assert!(actual["pixel_hash"].as_str().is_some());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn malformed_screenshot_assertions_are_rejected() {
    let base = |extra: Value| {
        let mut assertion = json!({ "at": 0, "screenshot": "goldens/x" });
        for (key, value) in extra.as_object().unwrap() {
            assertion[key] = value.clone();
        }
        json!({ "seed": 0, "run_to": 0, "expect": [assertion] })
    };
    for extra in [
        json!({ "tolerance": "loose" }),
        json!({ "tolerance": { "red": 300 } }),
        json!({ "tolerance": { "max_global_error": 2 } }),
        json!({ "tolerance": { "ignore_aa": 1 } }),
        json!({ "tolerance": { "sees_dark": 1 } }),
        json!({ "tolerance": { "blur": 1 } }),
        json!({ "viewport": "side" }),
        json!({ "zoom": 2 }),
        json!({ "screenshot": "" }),
        json!({ "camera": "top 0 0 1", "ortho_width": 2 }),
        json!({ "viewport": "perspective", "gamma": -1 }),
        json!({ "viewport": "perspective", "gamma": "2.2" }),
        json!({ "viewport": "perspective", "shadow_quality": "ultra" }),
        json!({ "viewport": "perspective", "shadow_quality": 1 }),
        json!({ "viewport": "perspective", "overlay": 1 }),
        json!({ "viewport": "top", "overlay": true }),
    ] {
        assert!(
            scenario::from_json(&base(extra.clone())).is_err(),
            "{extra} was accepted"
        );
    }
    let ok = scenario::from_json(&base(json!({
        "tolerance": { "red": 2, "max_local_error": 0.1, "ignore_aa": false, "sees_dark": false }
    })));
    assert!(ok.is_ok(), "{ok:?}");
    let gamma = scenario::from_json(&base(json!({ "viewport": "perspective", "gamma": 1.8 })));
    assert!(gamma.is_ok(), "{gamma:?}");
    for extra in [
        json!({ "view_mode": "lit" }),
        json!({ "gamma": 2.2 }),
        json!({ "shadow_quality": "low" }),
        json!({ "overlay": true }),
    ] {
        let parsed = scenario::from_json(&base(extra.clone())).unwrap();
        let error = scenario::run(&mut ArenaHost::new(0), &parsed).unwrap_err();
        assert!(error.starts_with("expect[0]:"), "{extra}: {error}");
        assert!(scenario::run(&mut LightingHost::new(0), &parsed).is_ok());
    }
    for quality in ["low", "medium", "high"] {
        let parsed = scenario::from_json(&base(
            json!({ "viewport": "perspective", "shadow_quality": quality }),
        ));
        assert!(parsed.is_ok(), "{quality}: {parsed:?}");
    }
}

#[test]
fn an_inline_scenario_over_mcp_reports_a_missing_golden_as_a_failed_assertion() {
    let mut session = arena();
    let params = json!({
        "name": "tickora_run_scenario",
        "arguments": { "scenario": {
            "seed": 1,
            "run_to": 0,
            "expect": [{ "at": 0, "screenshot": "target/no-such-golden-dir", "width": 32, "height": 32 }],
        } },
    });
    let reply = tools::call(&mut session, params.as_object().unwrap()).unwrap();
    assert_eq!(reply["isError"], false, "{reply}");
    let report = &reply["structuredContent"];
    assert_eq!(report["passed"], false);
    assert!(
        report["results"][0]["message"]
            .as_str()
            .unwrap()
            .contains("no golden for bucket")
    );
}

#[test]
fn many_pictures_of_one_run_are_each_the_same_as_a_picture_drawn_alone() {
    let dir = workspace("many");
    let sizes = [(0, 64, 48), (2, 64, 48), (4, 96, 54), (6, 64, 48)];
    let expect: Vec<Value> = sizes
        .iter()
        .map(|(at, width, height)| {
            json!({
                "at": at, "screenshot": format!("drawn/{at}"), "overlay": true,
                "width": width, "height": height,
            })
        })
        .collect();
    let mut parsed =
        scenario::from_json(&json!({ "seed": 3, "run_to": 6, "expect": expect })).unwrap();
    parsed.base_dir.clone_from(&dir);
    let mut host = LightingHost::new(3);
    let report = scenario::run_recording(&mut host, &parsed, scenario::Record::Replace).unwrap();
    assert!(report.passed);
    let mut alone = LightingHost::new(3);
    for (at, width, height) in sizes {
        while alone.tick() < at {
            alone.step(&[]).unwrap();
        }
        let args = json!({ "width": width, "height": height });
        let mut one = shot::from_args(args.as_object().unwrap(), alone.default_viewport()).unwrap();
        one.overlay = true;
        let drawn = shot::capture(&alone, &one).unwrap().image.pixel_hash();
        assert_eq!(
            report.outcomes[(at / 2) as usize].actual["pixel_hash"],
            drawn.to_string(),
            "tick {at}"
        );
    }
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn lighting_captures_report_their_light_counts() {
    let host = LightingHost::new(0);
    let shot = shot::from_args(
        json!({ "width": 64, "height": 48 }).as_object().unwrap(),
        host.default_viewport(),
    )
    .unwrap();
    let details = shot::capture(&host, &shot).unwrap().details.unwrap();
    assert_eq!(details["point_lights"], 3);
    assert_eq!(details["spot_lights"], 9);
    assert_eq!(details["gobo_frames"], 5);
    assert_eq!(details["shadow_spots"], 3);
    assert_eq!(details["shadow_quality"], "medium");
}

#[test]
fn the_host_key_runs_an_inline_scenario_on_the_lighting_host() {
    let mut session = arena();
    let scenario = |host_name: &str| {
        json!({
            "name": "tickora_run_scenario",
            "arguments": { "scenario": {
                "host": host_name,
                "seed": 1,
                "inputs": [{ "at": 0, "inputs": [{ "type": "spawn" }] }],
                "run_to": 2,
                "expect": [{ "at": 2, "entities": { "eq": 2 } }],
            } },
        })
    };
    let reply = tools::call(&mut session, scenario("arena").as_object().unwrap()).unwrap();
    assert_eq!(reply["structuredContent"]["passed"], true, "{reply}");
    let reply = tools::call(&mut session, scenario("lighting").as_object().unwrap()).unwrap();
    assert_eq!(reply["isError"], true, "{reply}");
    assert!(reply.to_string().contains("takes no inputs"), "{reply}");
    let bad = json!({
        "name": "tickora_run_scenario",
        "arguments": { "scenario": { "host": "cellar", "seed": 1, "run_to": 0, "expect": [{ "at": 0, "entities": { "eq": 0 } }] } },
    });
    let reply = tools::call(&mut session, bad.as_object().unwrap()).unwrap();
    assert_eq!(reply["isError"], true, "{reply}");
    assert_eq!(session.host().tick(), 0);
}
