use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

const NOT_CRATES: [&str; 4] = [
    "Inter, a typeface|OFL-1.1",
    "JetBrains Mono, a typeface|OFL-1.1",
    "Microsoft ConPTY, a console|MIT",
    "Phosphor, icons|MIT",
];
const TARGETS: [&str; 2] = ["x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu"];

fn found() -> String {
    let mut lines: BTreeSet<String> = NOT_CRATES.map(str::to_string).into();
    for target in TARGETS {
        let words = "tree --color never --locked -p tickora-editor -e normal --prefix none --format {p}|{l}";
        let output = Command::new(env!("CARGO"))
            .args(words.split(' ').chain(["--target", target]))
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let text = String::from_utf8(output.stdout).unwrap();
        lines.extend(text.lines().filter_map(|line| {
            let (package, licence) = line.trim_end_matches(" (*)").split_once('|')?;
            let mut words = package.split(' ');
            let (name, version) = (words.next()?, words.next()?.trim_start_matches('v'));
            assert!(!licence.is_empty(), "{package} names no licence");
            (!name.starts_with("tickora")).then(|| format!("{name} {version}|{licence}"))
        }));
    }
    lines.into_iter().map(|line| line + "\n").collect()
}

#[test]
fn the_about_window_lists_every_library_with_its_licence() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/libraries.txt");
    if std::env::var_os("TICKORA_WRITE_LIBRARIES").is_some() {
        std::fs::write(&file, found()).unwrap();
    }
    let known = std::fs::read_to_string(&file)
        .unwrap()
        .replace("\r\n", "\n");
    let help = "run this test once with TICKORA_WRITE_LIBRARIES=1";
    assert!(known == found(), "{help}");
}
