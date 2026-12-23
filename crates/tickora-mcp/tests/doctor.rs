use std::process::{Command, Output};

use serde_json::{Value, json};

fn doctor(args: &[&str], adapter: Option<&str>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_tickora-mcp"));
    command.arg("doctor").args(args);
    if let Some(adapter) = adapter {
        command.env("TICKORA_ADAPTER", adapter);
    }
    command.output().unwrap()
}

#[test]
fn a_healthy_build_reports_every_part_and_exits_zero() {
    let output = doctor(&["--json"], None);
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(0), "{report}");
    assert_eq!(report["passed"], true);
    assert_eq!(report["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(report["default_host"], "arena");
    assert!(report["adapter"]["name"].is_string());
    let names: Vec<&Value> = report["hosts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|host| &host["name"])
        .collect();
    assert_eq!(names, [&json!("arena"), &json!("lighting")]);
    for host in report["hosts"].as_array().unwrap() {
        assert_eq!(host["frame"]["width"], 160);
        assert_eq!(host["sound"]["samples"], 800);
    }

    let output = doctor(&[], None);
    let text = String::from_utf8(output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(0), "{text}");
    assert!(text.ends_with("result   ok\n"), "{text}");
}

#[test]
fn an_unusable_adapter_exits_one_and_says_why() {
    let output = doctor(&["--json"], Some("teapot"));
    assert_eq!(output.status.code(), Some(1));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["passed"], false);
    assert!(
        report["adapter"]["error"]
            .as_str()
            .unwrap()
            .contains("teapot")
    );
    assert_eq!(report["hosts"][0]["frame"]["passed"], false);
    assert_eq!(report["hosts"][0]["sound"]["passed"], true);
}

#[test]
fn an_unknown_option_is_a_usage_error() {
    assert_eq!(doctor(&["--loud"], None).status.code(), Some(2));
}
