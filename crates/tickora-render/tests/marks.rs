use std::collections::BTreeMap;
use std::sync::Arc;

use tickora_render::decal::DecalLook;
use tickora_render::marks::{Area, Faces, Layout, Place, Rules, Surface, Thing, lay, stick};
use tickora_render::math::Vec3;
use tickora_render::{DecalBox, Marks, Mesh, MeshInstance, Paints, Primitive, Rotator, Stain};

const TALL: f32 = 240.0;
const LONG: f32 = 300.0;

fn sheet(material: &str, across: Vec3, up: Vec3, normal: [f32; 3], steps: u32) -> Arc<Mesh> {
    let row = steps + 1;
    let share = |at: u32| f64::from(at) / f64::from(steps);
    let points = || (0..row * row).map(|at| [share(at % row), share(at / row)]);
    Arc::new(Mesh {
        name: material.to_string(),
        primitives: vec![Primitive {
            material: material.to_string(),
            base_color: [1.0; 4],
            positions: points()
                .map(|[a, b]| [0, 1, 2].map(|i| (across[i] * a + up[i] * b) as f32))
                .collect(),
            normals: vec![normal; (row * row) as usize],
            uvs: points().map(|[a, b]| [a as f32, b as f32]).collect(),
            colors: Vec::new(),
            indices: (0..steps * steps)
                .map(|at| at / steps * row + at % steps)
                .flat_map(|at| [at, at + 1, at + row, at + 1, at + row + 1, at + row])
                .collect(),
            normal_map: None,
        }],
    })
}

fn wall() -> Arc<Mesh> {
    let (long, tall) = (f64::from(LONG), f64::from(TALL));
    sheet(
        "shale",
        [long, 0.0, 0.0],
        [0.0, 0.0, tall],
        [0.0, 1.0, 0.0],
        8,
    )
}

fn floor(material: &str, down: bool) -> Arc<Mesh> {
    let long = f64::from(LONG);
    let up = [0.0, 0.0, if down { -1.0 } else { 1.0 }];
    sheet(material, [long, 0.0, 0.0], [0.0, long, 0.0], up, 8)
}

fn room() -> Vec<(String, MeshInstance)> {
    let mut room = Vec::new();
    for tile in 0..12 {
        let along = f64::from(tile) * f64::from(LONG);
        let mut put = |name: &str, mesh: Arc<Mesh>, at: Vec3, yaw: f64| {
            let mut instance = MeshInstance::new(mesh, at);
            instance.rotation = Rotator::new(0.0, yaw, 0.0);
            room.push((format!("{name}-{tile:02}"), instance));
        };
        put("wall-left", wall(), [along, 0.0, 0.0], 0.0);
        put(
            "wall-right",
            wall(),
            [along + f64::from(LONG), 300.0, 0.0],
            180.0,
        );
        put("floor", floor("rock", false), [along, 0.0, 0.0], 0.0);
        put(
            "roof",
            floor("rock", true),
            [along, 0.0, f64::from(TALL)],
            0.0,
        );
    }
    room
}

fn looks() -> BTreeMap<String, DecalLook> {
    let look = DecalLook {
        paints: Paints::Darkens,
        opacity: 0.8,
        cells: [4, 2],
        bumps: 1.0,
    };
    BTreeMap::from(["dirt", "soot", "rust"].map(|name| (name.to_string(), look)))
}

const ALL: Area = Area {
    bounds: DecalBox {
        centre: [1_800.0, 150.0, 120.0],
        rotation: Rotator {
            pitch: 0.0,
            yaw: 0.0,
            roll: 0.0,
        },
        size: [900.0, 4_000.0, 260.0],
    },
    seed: 5,
    amount: 1.0,
};

const LAMPS: [Thing<'static>; 2] = [
    Thing {
        id: "lamp-a",
        kind: "spot_light",
        at: [400.0, 150.0, 215.0],
    },
    Thing {
        id: "lamp-b",
        kind: "spot_light",
        at: [1_600.0, 120.0, 200.0],
    },
];

const RULES: &str = r#"{"format": "tickora-marks", "version": 0, "rules": [
    {"name": "dirt at the foot", "material": "dirt", "on": ["shale"], "faces": "side", "height": [20, 70], "each_square_metre": 3, "width": [80, 160], "ratio": 0.5, "turn": [-10, 10], "opacity": [0.5, 0.9]},
    {"name": "soot over lamps", "material": "soot", "faces": "down", "near": {"kind": "spot_light", "within": 90}, "one_for_each": true, "width": [90, 130], "order": 1},
    {"name": "soot round lamps", "material": "soot", "near": {"kind": "spot_light", "within": 120}, "each_square_metre": 6, "width": [20, 30], "order": 2},
    {"name": "spots on the floor", "material": "rust", "faces": "up", "each_square_metre": 4, "width": [10, 20], "rests": 0.6, "order": 3}
]}"#;

fn laid_in(room: &[(String, MeshInstance)], rules: &str, area: &Area, threads: usize) -> Layout {
    let surfaces: Vec<Surface<'_>> = room
        .iter()
        .map(|(id, instance)| Surface { id, instance })
        .collect();
    let place = Place {
        surfaces: &surfaces,
        things: &LAMPS,
        looks: &looks(),
        known: &|name| ["shale", "rock", "wood"].contains(&name),
    };
    let rules = Rules::parse("room.marks.json", rules).unwrap();
    lay(&rules, area, &place, threads)
}

fn cut(
    room: &[(String, MeshInstance)],
    stains: &[Stain],
    threads: usize,
) -> Vec<Option<Arc<Marks>>> {
    let placed: Vec<_> = room
        .iter()
        .map(|(_, one)| (one, vec![one.mesh.clone()]))
        .collect();
    stick(&placed, stains, threads).0
}

#[test]
fn one_seed_gives_the_same_bytes_on_one_and_on_twelve_threads_in_any_order() {
    let room = room();
    let first = laid_in(&room, RULES, &ALL, 1);
    assert!(first.laid.len() > 200, "{}", first.laid.len());
    assert_eq!(first.said, Vec::<String>::new());
    let marks = cut(&room, &first.stains(), 1);
    let bytes = format!("{first:?} {marks:?}");
    for threads in [1, 2, 5, 12] {
        let again = laid_in(&room, RULES, &ALL, threads);
        let marks = cut(&room, &again.stains(), threads);
        assert!(bytes == format!("{again:?} {marks:?}"), "{threads}");
    }
    let mut turned = room;
    turned.reverse();
    assert_eq!(first, laid_in(&turned, RULES, &ALL, 12));
    let other = laid_in(&turned, RULES, &Area { seed: 6, ..ALL }, 12);
    assert_ne!(first, other);
}

#[test]
fn a_new_crate_moves_no_stain_on_anything_else() {
    let mut room = room();
    let before = laid_in(&room, RULES, &ALL, 4);
    let marks_before = cut(&room, &before.stains(), 4);
    let crate_ = sheet(
        "wood",
        [80.0, 0.0, 0.0],
        [0.0, 0.0, 80.0],
        [0.0, 1.0, 0.0],
        4,
    );
    let lid = sheet(
        "wood",
        [80.0, 0.0, 0.0],
        [0.0, 80.0, 0.0],
        [0.0, 0.0, 1.0],
        4,
    );
    for (name, mesh, at) in [
        ("a-crate", crate_, [700.0, 100.0, 0.0]),
        ("lid", lid, [700.0, 20.0, 80.0]),
    ] {
        room.push((name.to_string(), MeshInstance::new(mesh, at)));
    }
    let after = laid_in(&room, RULES, &ALL, 4);
    let on_the_crate = |on: &str| on == "a-crate" || on == "lid";
    let (new, kept): (Vec<_>, Vec<_>) = after
        .laid
        .iter()
        .cloned()
        .partition(|one| on_the_crate(&one.on));
    assert!(!new.is_empty());
    assert_eq!(kept, before.laid);
    let marks_after = cut(
        &room[..room.len() - 2],
        &kept.into_iter().map(|one| one.stain).collect::<Vec<_>>(),
        4,
    );
    assert_eq!(marks_before, marks_after);
}

#[test]
fn every_stain_obeys_height_face_material_and_distance() {
    let layout = laid_in(&room(), RULES, &ALL, 4);
    let rules = Rules::parse("room.marks.json", RULES).unwrap().rules;
    let floor = ALL.bounds.centre[2] - ALL.bounds.size[2] / 2.0;
    let mut counts = vec![0; rules.len()];
    for one in &layout.laid {
        let rule = &rules[one.rule];
        counts[one.rule] += 1;
        let [x, y, z] = one.stain.bounds.centre;
        if let Some([low, high]) = rule.height {
            assert!((low..=high).contains(&(z - floor)), "{}: {z}", rule.name);
        }
        match rule.faces {
            Faces::Up => assert!(one.normal[2] > 0.7),
            Faces::Down => assert!(one.normal[2] < -0.7),
            Faces::Side => assert!(one.normal[2].abs() < 0.71),
            Faces::Any => {}
        }
        if rule.name == "dirt at the foot" {
            assert!(one.on.starts_with("wall"));
        }
        if let Some(near) = &rule.near {
            let away = |lamp: &Thing<'_>| {
                let [a, b, c] = lamp.at;
                ((x - a).powi(2) + (y - b).powi(2) + (z - c).powi(2)).sqrt()
            };
            assert!(LAMPS.iter().any(|lamp| away(lamp) <= near.within + 1e-6));
        }
        let up_axis = one.stain.bounds.across_up_off()[2];
        let square: f64 = (0..3).map(|i| up_axis[i] * one.normal[i]).sum();
        assert!(square > 0.999, "{square}");
        let [wide, high, deep] = one.stain.bounds.size;
        assert!((rule.width[0]..=rule.width[1]).contains(&wide));
        assert!((high - wide * rule.ratio).abs() < 1e-9 && deep <= 30.0);
        assert!(one.stain.check().is_ok());
    }
    for (number, rule) in rules.iter().enumerate() {
        assert!(counts[number] > 0, "{}", rule.name);
        let of_rule: Vec<_> = layout
            .laid
            .iter()
            .filter(|one| one.rule == number)
            .collect();
        for (at, one) in of_rule.iter().enumerate() {
            for other in of_rule[at + 1..].iter().filter(|other| other.on == one.on) {
                let (a, b) = (one.stain.bounds.centre, other.stain.bounds.centre);
                let away = (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt();
                assert!(away >= rule.apart, "{}: {away}", rule.name);
            }
        }
    }
    assert_eq!(counts[1], LAMPS.len());
}

#[test]
fn the_number_follows_the_area_and_the_amount_and_a_rest_stays_empty() {
    let thin = r#"{"format": "tickora-marks", "version": 0, "rules": [{"name": "spots", "material": "rust", "faces": "up", "each_square_metre": 4, "width": [2, 2], "apart": 0, "rests": REST}]}"#;
    let count = |rest: &str, amount: f64| {
        let rules = thin.replace("REST", rest);
        let area = Area { amount, ..ALL };
        laid_in(&room(), &rules, &area, 4).laid.len() as f64
    };
    let whole = 12.0 * 9.0 * 4.0;
    assert!((count("0", 1.0) / whole - 1.0).abs() < 0.03);
    assert!((count("0", 2.0) / whole - 2.0).abs() < 0.06);
    assert_eq!(count("0", 0.0), 0.0);
    let half = count("0.5", 1.0) / whole;
    assert!((0.35..0.65).contains(&half), "{half}");
    assert_eq!(count("1", 1.0), 0.0);
}

#[test]
fn a_stain_that_hangs_begins_at_its_thing_and_runs_down() {
    let rules = r#"{"format": "tickora-marks", "version": 0, "rules": [{"name": "run", "material": "rust", "faces": "side", "near": {"kind": "spot_light", "within": 400}, "one_for_each": true, "hangs": true, "width": [10, 20], "ratio": 3, "turn": [0, 0]}]}"#;
    let layout = laid_in(&room(), rules, &ALL, 4);
    assert_eq!(layout.laid.len(), LAMPS.len());
    for (one, lamp) in layout.laid.iter().zip(&LAMPS) {
        let bounds = &one.stain.bounds;
        let [_, up, _] = bounds.across_up_off();
        assert!(up[2] > 0.999, "{up:?}");
        assert!((bounds.centre[2] + bounds.size[1] / 2.0 - lamp.at[2]).abs() < 1e-6);
        assert!((bounds.centre[0] - lamp.at[0]).abs() < 1e-6);
    }
}

#[test]
fn what_is_wrong_is_said_with_the_file_and_the_rule() {
    let one = |members: &str| {
        format!(
            r#"{{"format": "tickora-marks", "version": 0, "rules": [{{"name": "bad", "material": "dirt", "width": [5, 9], {members}}}]}}"#
        )
    };
    for (members, expected) in [
        (r#""each_square_metre": 21"#, "from 0 to 20"),
        (
            r#""each_square_metre": 1, "faces": "north""#,
            "up, side, down or any",
        ),
        (
            r#""each_square_metre": 1, "colour": 1"#,
            "not a known member",
        ),
        (
            r#""each_square_metre": 1, "height": [9, 3]"#,
            "the smaller one first",
        ),
        (r#""one_for_each": true"#, "needs \"near\""),
        (r#""order": 1"#, "each_square_metre"),
    ] {
        let said = Rules::parse("a.marks.json", &one(members)).unwrap_err();
        assert!(said.starts_with("a.marks.json: rule \"bad\""), "{said}");
        assert!(said.contains(expected), "{said}");
    }
    for (members, expected) in [
        (
            r#""each_square_metre": 1, "on": ["shal"]"#,
            "no material is called \"shal\"",
        ),
        (
            r#""each_square_metre": 1, "on": ["wood"]"#,
            "no surface fits",
        ),
        (
            r#""one_for_each": true, "faces": "up", "near": {"kind": "spot_light", "within": 9}"#,
            "within 9 cm of a spot_light",
        ),
    ] {
        let said = laid_in(&room(), &one(members), &ALL, 2).said;
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(
            said[0].starts_with("room.marks.json, rule \"bad\""),
            "{said:?}"
        );
        assert!(said[0].contains(expected), "{said:?}");
    }
}
