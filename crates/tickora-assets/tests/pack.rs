use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tickora_assets::pack::{self, HEADER_BYTES};
use tickora_assets::{AssetPath, AssetSet, Folder, Pack, Problem};

const FOLDERS: [&str; 4] = ["audio", "lighting", "mine", "render_fixtures"];

fn folder(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/gen")
        .join(name)
}

fn built(name: &str) -> pack::Built {
    pack::build(&Folder::open(folder(name)).unwrap()).unwrap()
}

#[test]
fn a_pack_of_every_generated_folder_gives_the_same_set_and_the_same_bytes_twice() {
    for name in FOLDERS {
        let first = built(name);
        assert!(first.bytes == built(name).bytes, "{name}");
        let pack = Pack::parse(first.bytes).unwrap();
        let from_pack = AssetSet::load(&pack).unwrap();
        assert!(
            from_pack == AssetSet::from_folder(folder(name)).unwrap(),
            "{name}"
        );
        assert!(from_pack == first.set, "{name}");
        for (path, bytes) in pack.files() {
            let on_disk = fs::read(folder(name).join(path.as_str())).unwrap();
            assert!(on_disk == bytes, "{name}/{path}");
        }
    }
}

#[test]
fn the_byte_layout_is_the_documented_one() {
    let files = BTreeMap::from([
        (AssetPath::new("b.txt").unwrap(), b"two".to_vec()),
        (AssetPath::new("a/x").unwrap(), b"1".to_vec()),
    ]);
    let bytes = pack::write(&files).unwrap();
    let body = [
        &3u16.to_le_bytes()[..],
        b"a/x",
        &1u64.to_le_bytes(),
        &5u16.to_le_bytes(),
        b"b.txt",
        &3u64.to_le_bytes(),
        b"1two",
    ]
    .concat();
    assert_eq!(&bytes[..8], b"TICKPACK");
    assert_eq!(bytes[8..12], 1u32.to_le_bytes());
    assert_eq!(bytes[12..16], 2u32.to_le_bytes());
    assert_eq!(bytes[16..24], (bytes.len() as u64).to_le_bytes());
    assert_eq!(bytes[24..32], 0xcbfe_afe4_6d79_44d5u64.to_le_bytes());
    assert_eq!(bytes[HEADER_BYTES..], body);
}

#[test]
fn every_cut_and_every_changed_byte_is_refused() {
    let whole = built("lighting").bytes;
    for length in (0..whole.len()).step_by(7) {
        let error = Pack::parse(whole[..length].to_vec()).unwrap_err();
        assert_eq!(error.problem, Problem::Malformed, "{length}");
    }
    let small = pack::write(&BTreeMap::from([(
        AssetPath::new("manifest.json").unwrap(),
        b"{}".to_vec(),
    )]))
    .unwrap();
    for at in 0..small.len() {
        for bit in 0..8 {
            let mut changed = small.clone();
            changed[at] ^= 1 << bit;
            assert!(Pack::parse(changed).is_err(), "byte {at} bit {bit}");
        }
    }
    let longer = [&small[..], b"x"].concat();
    assert!(Pack::parse(longer).is_err());
}

fn resealed(mut bytes: Vec<u8>) -> Vec<u8> {
    let length = bytes.len() as u64;
    bytes[16..24].copy_from_slice(&length.to_le_bytes());
    let mut hasher = tickora_core::hash::StateHasher::new();
    hasher.write_bytes(&bytes[..24]);
    hasher.write_bytes(&bytes[HEADER_BYTES..]);
    bytes[24..32].copy_from_slice(&hasher.finish().to_le_bytes());
    bytes
}

fn index_entry(name: &str, size: u64) -> Vec<u8> {
    let length = (name.len() as u16).to_le_bytes();
    [&length[..], name.as_bytes(), &size.to_le_bytes()].concat()
}

fn forged(entries: &[(&str, u64)], contents: &[u8]) -> Vec<u8> {
    let mut bytes = b"TICKPACK\x01\0\0\0".to_vec();
    bytes.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&[0; 16]);
    for (name, size) in entries {
        bytes.extend_from_slice(&index_entry(name, *size));
    }
    bytes.extend_from_slice(contents);
    resealed(bytes)
}

#[test]
fn a_well_sealed_pack_with_a_wrong_index_is_refused() {
    assert!(Pack::parse(forged(&[("a", 1), ("b", 2)], b"xyz")).is_ok());
    for (entries, contents, reason) in [
        (&[("../a", 1)][..], &b"x"[..], "leaves the asset folder"),
        (&[("b", 1), ("a", 1)], b"xy", "out of order"),
        (&[("a", 1), ("a", 1)], b"xy", "out of order"),
        (&[("a", 9)], b"x", "ends early"),
        (&[("a", u64::MAX)], b"x", "ends early"),
        (&[("a", 1)], b"xy", "after its last file"),
    ] {
        let error = Pack::parse(forged(entries, contents)).unwrap_err();
        assert!(error.to_string().contains(reason), "{error}");
    }
    let mut newer = forged(&[], b"");
    newer[8] = 2;
    let error = Pack::parse(resealed(newer)).unwrap_err();
    assert!(error.to_string().contains("version 2"), "{error}");
}

fn run(args: &[&Path]) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_tickora-pack"))
        .args(args)
        .output()
        .unwrap();
    let text = [output.stdout, output.stderr].concat();
    (output.status.success(), String::from_utf8(text).unwrap())
}

#[test]
fn the_command_writes_a_pack_checks_it_and_reports_a_bad_one() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("pack-command");
    let file = dir.join("lighting.pack");
    let _ = fs::remove_dir_all(&dir);
    let (ok, text) = run(&[&folder("lighting"), &file]);
    assert!(ok && text.contains("4 meshes"), "{text}");
    assert!(fs::read(&file).unwrap() == built("lighting").bytes);
    let (ok, text) = run(&[Path::new("--check"), &file]);
    assert!(ok && text.contains("3 gobos"), "{text}");
    fs::write(&file, b"TICKPACK").unwrap();
    let (ok, text) = run(&[Path::new("--check"), &file]);
    assert!(!ok && text.contains("ends early"), "{text}");
    let (ok, text) = run(&[&dir, &file]);
    assert!(!ok && text.contains("manifest.json"), "{text}");
    assert!(!run(&[]).0);
    fs::remove_dir_all(&dir).unwrap();
}
