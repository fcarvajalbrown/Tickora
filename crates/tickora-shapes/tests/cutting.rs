use std::collections::BTreeMap;
use std::f64::consts::TAU;
use std::sync::{Arc, LazyLock};

use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_core::rng::Rng;
use tickora_project::{Hundredths, Kinds, Level, Object, ObjectId, Value};
use tickora_shapes::{Form, Shape, Shapes, Solid};

static KINDS: LazyLock<Kinds> = LazyLock::new(Kinds::engine);

const KINDS_OF_SHAPES: [&str; 4] = ["box_shape", "wedge_shape", "stair_shape", "cylinder_shape"];

fn numbers(values: [f64; 3]) -> [Hundredths; 3] {
    values.map(|value| Hundredths::nearest(value).unwrap())
}

struct Room(Level);

impl Room {
    fn new() -> Room {
        Room(Level::new("Room"))
    }

    fn put(&mut self, id: &str, at: [f64; 3], size: [f64; 3]) -> &mut Object {
        let kind = id.split('-').next().unwrap();
        let id = ObjectId::new(id).unwrap();
        let mut object = Object::new(id.clone(), kind, numbers(at));
        let size = Value::Vector(numbers(size));
        object.set(&KINDS, "size", size).unwrap();
        self.0.insert(&KINDS, object).unwrap();
        self.0.object_mut(&id).unwrap()
    }

    fn hole(&mut self, id: &str, at: [f64; 3], size: [f64; 3]) -> &mut Object {
        let object = self.put(id, at, size);
        object.set(&KINDS, "hole", Value::Flag(true)).unwrap();
        object
    }

    fn shape(&self, id: &str) -> Shape {
        Shape::of(self.0.object(&ObjectId::new(id).unwrap()).unwrap(), &KINDS).unwrap()
    }

    fn solid(&self, id: &str) -> Arc<Solid> {
        let object = self.0.object(&ObjectId::new(id).unwrap()).unwrap();
        Shapes::read(&self.0, &KINDS).solid(object, &KINDS).unwrap()
    }
}

fn wide(at: Location) -> [f64; 3] {
    [at.x, at.y, at.z].map(Fx::to_f64)
}

fn minus(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|k| a[k] - b[k])
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn volume(solid: &Solid) -> f64 {
    let parts = solid.triangles().map(|corners| {
        let [a, b, c] = corners.map(wide);
        dot(a, cross(b, c)) / 6.0
    });
    parts.sum()
}

fn close_all_round(solid: &Solid) -> bool {
    let mut edges: BTreeMap<[[Fx; 3]; 2], i32> = BTreeMap::new();
    let key = |at: Location| [at.x, at.y, at.z];
    for face in &solid.faces {
        let next = face.corners.iter().cycle().skip(1);
        for (from, to) in face.corners.iter().zip(next) {
            let (from, to) = (key(*from), key(*to));
            if from < to {
                *edges.entry([from, to]).or_default() += 1;
            } else {
                *edges.entry([to, from]).or_default() -= 1;
            }
        }
    }
    edges.values().all(|count| *count == 0)
}

fn is_near(found: f64, wanted: f64) -> bool {
    (found - wanted).abs() <= wanted.abs() * 1e-6 + 1e-3
}

#[test]
fn whole_shapes_have_their_size_and_are_closed() {
    let mut room = Room::new();
    room.put("box_shape-a", [5.0, 7.0, 9.0], [400.0, 20.0, 250.0]);
    room.put("wedge_shape-a", [0.0; 3], [200.0, 100.0, 80.0]);
    room.put("stair_shape-a", [0.0; 3], [300.0, 120.0, 200.0]);
    room.put("cylinder_shape-a", [0.0; 3], [100.0, 100.0, 250.0]);
    for (id, wanted) in [
        ("box_shape-a", 2_000_000.0),
        ("wedge_shape-a", 800_000.0),
        ("stair_shape-a", 300.0 * 120.0 * 200.0 * 0.55),
    ] {
        let solid = room.solid(id);
        assert!(is_near(volume(&solid), wanted), "{id}: {}", volume(&solid));
        assert!(close_all_round(&solid), "{id}");
    }
    let round = room.solid("cylinder_shape-a");
    let wanted = 12.0 * (TAU / 24.0).sin() * 50.0 * 50.0 * 250.0;
    assert!((volume(&round) / wanted - 1.0).abs() < 1e-3);
    assert_eq!(round.faces.len(), 26);
    assert_eq!(room.solid("box_shape-a").triangles().count(), 12);
}

#[test]
fn a_doorway_goes_through_a_wall_also_when_its_faces_lie_in_the_faces_of_the_wall() {
    for (thick, sunk) in [
        (60.0, 0.0),
        (20.0, 0.0),
        (19.95, 0.0),
        (20.05, 0.0),
        (60.0, 0.05),
        (60.0, -0.05),
        (60.0, 30.0),
    ] {
        let mut room = Room::new();
        room.put("box_shape-wall", [0.0; 3], [20.0, 400.0, 250.0]);
        let at = [0.0, 40.0, -sunk];
        room.hole("box_shape-door", at, [thick, 90.0, 210.0]);
        let solid = room.solid("box_shape-wall");
        let high = 210.0 - sunk;
        let wanted = 20.0 * (400.0 * 250.0 - 90.0 * high);
        assert!(is_near(volume(&solid), wanted), "{thick} {sunk}");
        assert!(close_all_round(&solid), "{thick} {sunk}");
        let has_a_sill = solid
            .faces
            .iter()
            .any(|face| face.by.is_some() && face.normal[2] > 0.5);
        assert!(!has_a_sill, "a sill is left: {thick} {sunk}");
        let lintel = solid.faces.iter().filter(|face| face.by.is_some());
        assert_eq!(lintel.count(), 3, "{thick} {sunk}");
    }
}

#[test]
fn a_hole_that_only_touches_cuts_nothing_and_shares_no_edge() {
    let whole = {
        let mut room = Room::new();
        room.put("box_shape-floor", [0.0, 0.0, -20.0], [400.0, 400.0, 20.0]);
        room.solid("box_shape-floor")
    };
    for at in [
        [0.0, 0.0, 0.0],
        [0.0, 0.0, -0.05],
        [250.0, 0.0, -20.0],
        [250.0, 250.0, -20.0],
        [249.95, 0.0, -20.0],
        [0.0, 0.0, -120.0],
    ] {
        let mut room = Room::new();
        room.put("box_shape-floor", [0.0, 0.0, -20.0], [400.0, 400.0, 20.0]);
        room.hole("box_shape-door", at, [100.0, 100.0, 100.0]);
        assert_eq!(*room.solid("box_shape-floor"), *whole, "{at:?}");
    }
}

#[test]
fn holes_that_meet_or_lie_in_each_other_are_one_hole() {
    let wanted = 20.0 * (400.0 * 250.0 - 100.0 * 200.0);
    let holes: [&[([f64; 2], [f64; 2])]; 5] = [
        &[([0.0, 0.0], [100.0, 200.0])],
        &[([-25.0, 0.0], [50.0, 200.0]), ([25.0, 0.0], [50.0, 200.0])],
        &[([0.0, 0.0], [100.0, 200.0]), ([10.0, 0.0], [50.0, 200.0])],
        &[([0.0, 0.0], [100.0, 200.0]), ([0.0, 0.0], [100.0, 200.0])],
        &[([-20.0, 0.0], [60.0, 200.0]), ([20.0, 0.0], [60.0, 200.0])],
    ];
    for (at, holes) in holes.into_iter().enumerate() {
        let mut room = Room::new();
        room.put("box_shape-wall", [0.0; 3], [20.0, 400.0, 250.0]);
        for (number, ([y, z], [wide, high])) in holes.iter().enumerate() {
            let id = format!("box_shape-h{number}");
            room.hole(&id, [0.0, *y, *z], [60.0, *wide, *high]);
        }
        let solid = room.solid("box_shape-wall");
        assert!(is_near(volume(&solid), wanted), "{at}: {}", volume(&solid));
        assert!(close_all_round(&solid), "{at}");
    }
}

#[test]
fn a_wall_and_its_door_turned_together_stay_as_clean_as_straight_ones() {
    for yaw in [0.0, 90.0, 30.0, 45.0, 271.37] {
        let mut room = Room::new();
        let turn = numbers([0.0, yaw, 0.0]);
        let (sin, cos) = f64::to_radians(yaw).sin_cos();
        room.put("box_shape-wall", [300.0, 100.0, 0.0], [400.0, 20.0, 250.0])
            .turn = turn;
        let at = [300.0 + 50.0 * cos, 100.0 + 50.0 * sin, 0.0];
        room.hole("box_shape-door", at, [90.0, 20.0, 210.0]).turn = turn;
        let solid = room.solid("box_shape-wall");
        let wanted = 20.0 * (400.0 * 250.0 - 90.0 * 210.0);
        assert!(
            (volume(&solid) - wanted).abs() < 50.0,
            "{yaw}: {}",
            volume(&solid)
        );
        assert_eq!(
            solid.faces.iter().filter(|face| face.by.is_some()).count(),
            3
        );
        assert!(close_all_round(&solid), "{yaw}");
    }
}

#[test]
fn a_shape_that_a_hole_swallows_is_gone_and_a_hole_is_never_solid() {
    let mut room = Room::new();
    room.put("box_shape-crate", [0.0; 3], [50.0, 50.0, 50.0]);
    room.hole("box_shape-hole", [0.0, 0.0, -10.0], [80.0, 80.0, 80.0]);
    assert!(room.solid("box_shape-crate").is_cut_away());
    let hole = ObjectId::new("box_shape-hole").unwrap();
    let shapes = Shapes::read(&room.0, &KINDS);
    assert!(
        shapes
            .solid(room.0.object(&hole).unwrap(), &KINDS)
            .is_none()
    );
}

fn depth(shape: &Shape, at: [f64; 3]) -> f64 {
    let axes = [shape.axes.forward, shape.axes.right, shape.axes.up].map(wide);
    let away = minus(at, shape.at.map(Hundredths::to_f64));
    let [x, y, z] = axes.map(|axis| dot(axis, away));
    let [long, wide, high] = shape.size.map(Hundredths::to_f64);
    let within = (long / 2.0 - x.abs())
        .min(wide / 2.0 - y.abs())
        .min(z)
        .min(high - z);
    match shape.form {
        Form::Box => within,
        Form::Wedge => {
            let below = (x + long / 2.0) * high - z * long;
            within.min(below / high.hypot(long))
        }
        Form::Stairs { steps } => {
            let steps = f64::from(steps);
            let run = long / steps;
            let share = (x + long / 2.0) / run;
            let top = |step: f64| (step + 1.0) * high / steps;
            let own = top(share.floor()) - z;
            let to_the_edge = (share - share.round()).abs() * run;
            within.min(if to_the_edge < 0.5 { 0.0 } else { own })
        }
        Form::Cylinder { sides } => {
            let step = TAU / f64::from(sides);
            let corner = |side: u32| {
                let turn = step * f64::from(side);
                [long / 2.0 * turn.cos(), wide / 2.0 * turn.sin()]
            };
            (0..sides).fold(within, |least, side| {
                let ([ax, ay], [bx, by]) = (corner(side), corner(side + 1));
                let left = (bx - ax) * (y - ay) - (by - ay) * (x - ax);
                least.min(left / (bx - ax).hypot(by - ay))
            })
        }
    }
}

fn times_around(solid: &Solid, at: [f64; 3]) -> f64 {
    let angles = solid.triangles().map(|corners| {
        let [a, b, c] = corners.map(|corner| minus(wide(corner), at));
        let [la, lb, lc] = [a, b, c].map(|side| dot(side, side).sqrt());
        let under = la * lb * lc + dot(a, b) * lc + dot(b, c) * la + dot(c, a) * lb;
        2.0 * dot(a, cross(b, c)).atan2(under)
    });
    angles.sum::<f64>() / (2.0 * TAU)
}

fn pick(rng: &mut Rng, low: i32, high: i32, step: f64) -> f64 {
    f64::from(low + rng.below((high - low) as u32 + 1) as i32) * step
}

fn put_by_chance(room: &mut Room, rng: &mut Rng, id: &str, is_hole: bool) {
    let step = if rng.chance(3, 4) { 10.0 } else { 0.37 };
    let at = [0; 3].map(|_| pick(rng, -8, 8, step));
    let size = [0; 3].map(|_| pick(rng, 1, 20, step) + 1.0);
    let size = if step == 10.0 {
        size.map(|side| side - 1.0)
    } else {
        size
    };
    let turn = match rng.below(4) {
        0 | 1 => [0.0, f64::from(rng.below(4)) * 90.0, 0.0],
        2 => [0.0, 30.0, 0.0],
        _ => [0; 3].map(|_| pick(rng, -18_000, 18_000, 0.01)),
    };
    let object = room.put(id, at, size);
    object.turn = numbers(turn);
    object.set(&KINDS, "hole", Value::Flag(is_hole)).unwrap();
    if object.kind() == "stair_shape" {
        let steps = Value::Whole(i64::from(rng.below(7)) + 1);
        object.set(&KINDS, "steps", steps).unwrap();
    }
    if object.kind() == "cylinder_shape" {
        let sides = Value::Whole(i64::from(rng.below(22)) + 3);
        object.set(&KINDS, "sides", sides).unwrap();
    }
}

#[test]
fn shapes_cut_by_chance_are_closed_and_hold_what_they_should() {
    let mut rng = Rng::from_seed(109);
    let mut asked = 0;
    for round in 0..600 {
        let mut room = Room::new();
        let kind = KINDS_OF_SHAPES[rng.below(4) as usize];
        let own = format!("{kind}-own");
        put_by_chance(&mut room, &mut rng, &own, false);
        let holes = rng.below(4);
        let ids: Vec<String> = (0..holes)
            .map(|number| format!("{}-h{number}", KINDS_OF_SHAPES[rng.below(4) as usize]))
            .collect();
        for id in &ids {
            put_by_chance(&mut room, &mut rng, id, true);
        }
        let solid = room.solid(&own);
        assert!(close_all_round(&solid), "round {round}\n{}", room.0.write());
        let shape = room.shape(&own);
        let holes: Vec<Shape> = ids.iter().map(|id| room.shape(id)).collect();
        for _ in 0..40 {
            let inside = [0; 3].map(|_| f64::from(rng.below(20_001)) / 10_000.0 - 1.0);
            let half = shape.size.map(|side| side.to_f64() / 2.0);
            let parts = [
                inside[0] * half[0] * 1.2,
                inside[1] * half[1] * 1.2,
                (inside[2] * 1.2 + 1.0) * half[2],
            ];
            let [x, y, z] = parts.map(|part| Fx::from_ratio((part * 1_000.0) as i64, 1_000));
            let local = Location::new(x, y, z);
            let at = wide(shape.placed(local));
            let depths = holes.iter().map(|hole| depth(hole, at));
            let in_a_hole = depths.fold(f64::NEG_INFINITY, f64::max);
            let own_depth = depth(&shape, at);
            if own_depth.abs() < 0.3 || in_a_hole.abs() < 0.3 {
                continue;
            }
            let wanted = own_depth > 0.0 && in_a_hole < 0.0;
            let found = times_around(&solid, wide(local));
            let is_right = (found - f64::from(u8::from(wanted))).abs() < 0.01;
            assert!(
                is_right,
                "round {round}: {found} at {at:?}\n{}",
                room.0.write()
            );
            asked += 1;
        }
    }
    assert!(asked > 8_000, "only {asked} places were asked about");
}

#[test]
fn a_picture_lies_straight_on_every_side_and_runs_round_a_pillar() {
    let mut room = Room::new();
    room.put("box_shape-a", [0.0; 3], [400.0, 20.0, 250.0]);
    room.put("cylinder_shape-a", [0.0; 3], [100.0, 100.0, 250.0]);
    let right = |solid: &Solid| {
        for face in &solid.faces {
            assert!(dot(face.normal, face.along).abs() < 1e-9);
            assert!((dot(face.down, face.down) - 1.0).abs() < 1e-9);
            let out = cross(face.along, face.down);
            assert!((dot(out, face.normal) - 1.0).abs() < 1e-9);
        }
    };
    right(&room.solid("box_shape-a"));
    let round = room.solid("cylinder_shape-a");
    right(&round);
    let sides: Vec<_> = round.faces.iter().filter(|face| face.is_rolled).collect();
    let across = |face: &tickora_shapes::Face| {
        let along = face
            .corners
            .iter()
            .map(|at| dot(wide(*at), face.along) + face.start);
        along.fold([f64::MAX, f64::MIN], |[low, high], at| {
            [low.min(at), high.max(at)]
        })
    };
    for pair in sides.windows(2) {
        assert!((across(pair[0])[0] - across(pair[1])[1]).abs() < 1e-6);
    }
}
