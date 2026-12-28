const ACROSS_CM: [i32; 4] = [500, 700, 900, 1_100];
const LENGTH_CM: std::ops::Range<i32> = 300..1_800;
const PIECE_CM: usize = 200;
const START: &str =
    r#"{"id": "start-a", "kind": "start", "at": [1100, 300, 0], "turn": [0, 90, 0]}"#;
const CREATURE: &str =
    r#"{"id": "creature-a", "kind": "creature", "at": [1100, 1680, 0], "turn": [0, -90, 0]}"#;

fn piece(id: &str, model: &str, [x, y]: [i32; 2], yaw: i32) -> String {
    format!(
        r#"{{"id": "mesh-{id}", "kind": "mesh", "at": [{x}, {y}, 0], "turn": [0, {yaw}, 0], "set": {{"mesh": "meshes/{model}.glb"}}}}"#
    )
}

pub fn hall(more: &[String]) -> Vec<String> {
    let mut objects = vec![START.to_string(), CREATURE.to_string()];
    for y in LENGTH_CM.step_by(PIECE_CM) {
        let floors = ACROSS_CM.map(|x| piece(&format!("floor{x}x{y}"), "floor", [x, y], 0));
        objects.extend(floors);
        objects.push(piece(&format!("near{y}"), "wall_a", [400, y], 0));
        objects.push(piece(&format!("far{y}"), "wall_a", [1_200, y], 180));
    }
    for x in ACROSS_CM {
        objects.push(piece(&format!("left{x}"), "wall_a", [x, 200], 90));
        objects.push(piece(&format!("right{x}"), "wall_a", [x, 1_800], -90));
    }
    objects.extend_from_slice(more);
    objects
}
