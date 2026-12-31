use std::collections::BTreeMap;

use tickora_render::import::MOST_OBJ_BYTES;
use tickora_render::{Image, Imported, Reading, Up, import_obj};

const HOUSE: &str = "
mtllib house.mtl
o Walls
v 0 0 0
v 1 0 0
v 1 2 0
v 0 2 0
vt 0 0
vt 1 0
vt 1 1
vt 0 1
vn 0 0 1
usemtl plaster
f 1/1/1 2/2/1 3/3/1 4/4/1
usemtl beam
f -4//-1 -3//-1 -2//-1
o UBX_Walls
v 0 0 -1
v 1 2 0
v 0 0 0
f 5 6 7
";
const LOOKS: &str = "
newmtl plaster
Kd 0 0 0
Pr 0.75
map_Kd .\\plaster.png
newmtl beam
Kd 0.5 0.25 0.125
d 0.5
";

fn picture() -> Vec<u8> {
    let image = Image {
        width: 1,
        height: 1,
        pixels: vec![10, 20, 30, 255],
    };
    image.to_png().unwrap()
}

fn read_as(text: &str, reading: Reading) -> Result<Imported, String> {
    let files = BTreeMap::from([
        ("house.mtl", LOOKS.as_bytes().to_vec()),
        ("plaster.png", picture()),
    ]);
    let fetch = |file: &str| {
        let found = files.get(file).cloned();
        found.ok_or_else(|| format!("{file} does not exist"))
    };
    import_obj("house", text.as_bytes(), &fetch, reading)
}

fn read(text: &str) -> Imported {
    read_as(text, Reading::default()).unwrap()
}

fn sides(model: &Imported) -> [f32; 3] {
    let (low, high) = model.mesh.bounds().unwrap();
    [0, 1, 2].map(|i| ((high[i] - low[i]) * 100.0).round() / 100.0)
}

fn faces_its_normals(model: &Imported) -> bool {
    model.mesh.primitives.iter().all(|part| {
        part.indices.chunks(3).all(|corners| {
            let [a, b, c] = [0, 1, 2].map(|i| part.positions[corners[i] as usize]);
            let u = [0, 1, 2].map(|i| b[i] - a[i]);
            let v = [0, 1, 2].map(|i| c[i] - a[i]);
            let across = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let normal = part.normals[corners[0] as usize];
            (0..3).map(|i| across[i] * normal[i]).sum::<f32>() > 0.0
        })
    })
}

#[test]
fn a_model_comes_in_with_its_parts_pictures_and_collision() {
    let house = read(HOUSE);
    assert_eq!((&house.faults, house.dropped.len()), (&Vec::new(), 1));
    assert!(house.dropped[0].contains("glass"), "{:?}", house.dropped);
    let [beam, plaster] = &house.mesh.primitives[..] else {
        panic!("{:?}", house.mesh);
    };
    assert_eq!(
        (beam.material.as_str(), plaster.material.as_str()),
        ("beam", "plaster")
    );
    assert_eq!((beam.indices.len(), plaster.indices.len()), (3, 6));
    assert_eq!(plaster.positions.len(), 4);
    assert_eq!(beam.base_color, [0.5, 0.25, 0.125, 1.0]);
    assert_eq!(plaster.base_color, [1.0; 4]);
    assert_eq!(house.pictures["plaster"].pixels, [10, 20, 30, 255]);
    assert_eq!(house.materials["plaster"].rough, 0.75);
    assert_eq!(sides(&house), [100.0, 0.0, 200.0]);
    assert_eq!(plaster.uvs[0], [0.0, 1.0]);
    assert_eq!(house.collision.len(), 1);
    assert_eq!(house.collision[0].name, "UBX_Walls");
}

#[test]
fn what_is_seen_from_the_front_in_the_file_is_seen_from_the_front_here() {
    assert!(faces_its_normals(&read(HOUSE)));
    let smooth = "v 0 0 0\nv 1 0 0\nv 0 1 0\nv 0 0 1\ns 1\nf 1 3 2\nf 1 4 3\ns off\nf 1 2 4\n";
    let model = read(smooth);
    assert!(faces_its_normals(&model));
    assert_eq!(model.mesh.primitives[0].positions.len(), 4 + 3);
    let z_up = Reading {
        up: Some(Up::Z),
        unit_cm: None,
    };
    assert!(faces_its_normals(&read_as(smooth, z_up).unwrap()));
}

#[test]
fn the_unit_and_the_way_up_can_be_told() {
    let tall = "v 0 0 0\nv 1 0 0\nv 0 0 3\nf 1 2 3\n";
    assert_eq!(sides(&read(tall)), [100.0, 300.0, 0.0]);
    let told = Reading {
        up: Some(Up::Z),
        unit_cm: Some(2.54),
    };
    let told = read_as(tall, told).unwrap();
    assert_eq!(sides(&told), [2.54, 0.0, 7.62]);
    let (low, high) = told.mesh.bounds().unwrap();
    assert!(
        low[2] == 0.0 && high[2] > 7.6,
        "it stands: {low:?} {high:?}"
    );
    let inches = format!("# File units = inches\n{tall}");
    assert_eq!(sides(&read(&inches)), [2.54, 7.62, 0.0]);
    let centimetres = Reading {
        up: None,
        unit_cm: Some(1.0),
    };
    let answered = read_as(&inches, centimetres).unwrap();
    assert_eq!(sides(&answered), [1.0, 3.0, 0.0]);
}

#[test]
fn a_size_nobody_wants_is_told_until_the_unit_is_chosen() {
    let large = "v 0 0 0\nv 2500 0 0\nv 0 900 0\nf 1 2 3\n";
    let model = read(large);
    assert!(
        model.dropped[0].contains("2500.00 m"),
        "{:?}",
        model.dropped
    );
    let millimetres = Reading {
        up: None,
        unit_cm: Some(0.1),
    };
    assert!(read_as(large, millimetres).unwrap().dropped.is_empty());
}

#[test]
fn colours_long_lines_and_missing_files_are_read_or_told() {
    let text = "mtllib gone.mtl\nv 0 0 0 1 0 0\nv 1 0 0 0 1 0\nv 1 1 0 0 0 1\nv 0 1 0\nl 1 2\nf 1 2 \\\n3 4\n";
    let model = read(text);
    let part = &model.mesh.primitives[0];
    assert_eq!(part.material, "unnamed");
    assert_eq!(part.indices.len(), 6);
    assert!(part.colors.contains(&[255, 0, 0, 255]));
    assert!(model.faults[0].contains("gone.mtl"), "{:?}", model.faults);
    assert!(model.dropped[0].contains("lines"), "{:?}", model.dropped);
}

#[test]
fn a_broken_file_is_told_by_its_line() {
    for (text, wanted) in [
        ("v 0 0\n", "line 1"),
        ("v 0 0 zero\n", "zero"),
        ("v 0 0 0\nv 1 0 0\nv 0 1 0\n\nf 1 2 4\n", "line 5"),
        ("v 0 0 0\nf 0 1 1\n", "line 2"),
        ("v 0 0 0\nf -2 1 1\n", "line 2"),
        ("v 0 0 0\nf 1 1 99999999999999999999\n", "line 2"),
        ("v 0 0 0\n", "no surfaces"),
        ("", "no surfaces"),
        ("v 0 0 0\0\n", "not a text file"),
        ("v 0 0 0\nv 1e38 0 0\nv 0 1e38 0\nf 1 2 3\n", "too large"),
    ] {
        let reason = read_as(text, Reading::default()).unwrap_err();
        assert!(reason.contains(wanted), "{text:?}: {reason}");
    }
    let large = vec![b'#'; MOST_OBJ_BYTES + 1];
    let nowhere = |_: &str| Err(String::new());
    assert!(import_obj("large", &large, &nowhere, Reading::default()).is_err());
}

#[test]
fn cut_and_scrambled_files_never_stop_the_program() {
    for end in 0..HOUSE.len() {
        let _ = read_as(&HOUSE[..end], Reading::default());
    }
    let mut state = 7_u32;
    let mut next = |below: usize| {
        state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (state >> 16) as usize % below
    };
    let letters: Vec<char> = "0123456789-/. \n\\vfntgosu#eE+".chars().collect();
    for _ in 0..3_000 {
        let mut text: Vec<char> = HOUSE.chars().collect();
        for _ in 0..1 + next(12) {
            let at = next(text.len());
            text[at] = letters[next(letters.len())];
        }
        let text: String = text.into_iter().collect();
        let _ = read_as(&text, Reading::default());
    }
}
