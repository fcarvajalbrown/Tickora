use tickora_render::{Layer, Mesh, SkinnedMesh, import};

const STOOPER: &[u8] = include_bytes!("../../../assets/gen/creatures/stooper.glb");
const STILL: &[u8] = include_bytes!("../../../assets/gen/creatures/mare_stand.glb");

fn stooper() -> SkinnedMesh {
    SkinnedMesh::from_glb("stooper", STOOPER).unwrap()
}

fn layer(mesh: &SkinnedMesh, clip: &str, seconds: f32, weight: f32) -> Layer {
    Layer {
        clip: mesh.clip(clip).unwrap(),
        seconds,
        weight,
    }
}

fn farthest(a: &Mesh, b: &Mesh) -> f32 {
    a.primitives
        .iter()
        .zip(&b.primitives)
        .flat_map(|(a, b)| a.positions.iter().zip(&b.positions))
        .map(|(a, b)| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt())
        .fold(0.0, f32::max)
}

#[test]
fn with_no_clip_the_skin_stays_where_it_was_bound() {
    let skinned = stooper();
    assert!(farthest(&skinned.posed(&[]), &skinned.mesh) < 0.01);
}

#[test]
fn a_loop_ends_where_it_starts_and_moves_in_between() {
    let skinned = stooper();
    for clip in ["stand", "walk", "low", "hunt", "listen"] {
        let end = skinned.seconds(skinned.clip(clip).unwrap());
        let at = |seconds| skinned.posed(&[layer(&skinned, clip, seconds, 1.0)]);
        assert!(farthest(&at(0.0), &at(end)) < 0.05, "{clip}");
        assert!(farthest(&at(0.0), &at(end * 0.4)) > 1.0, "{clip}");
    }
}

#[test]
fn a_blend_lies_between_its_clips_and_counts_weights_against_each_other() {
    let skinned = stooper();
    let mix = |walk, stand| {
        skinned.posed(&[
            layer(&skinned, "walk", 0.3, walk),
            layer(&skinned, "stand", 0.3, stand),
        ])
    };
    let (walk, stand) = (mix(1.0, 0.0), mix(0.0, 1.0));
    let apart = farthest(&walk, &stand);
    let half = mix(0.5, 0.5);
    assert!(farthest(&half, &walk) < apart && farthest(&half, &stand) < apart);
    assert!(farthest(&half, &mix(3.0, 3.0)) < 0.01);
    assert!(farthest(&mix(0.98, 0.02), &walk) < 0.1 * apart);
}

#[test]
fn normals_keep_their_length_and_triangles_their_count() {
    let skinned = stooper();
    let posed = skinned.posed(&[layer(&skinned, "attack", 0.4, 1.0)]);
    assert_eq!(posed.triangle_count(), skinned.mesh.triangle_count());
    for normal in posed.primitives.iter().flat_map(|part| &part.normals) {
        let length = normal.iter().map(|v| v * v).sum::<f32>().sqrt();
        assert!((length - 1.0).abs() < 1e-3);
    }
}

#[test]
fn a_file_without_a_skin_is_refused_and_a_plain_mesh_still_refuses_one() {
    let error = SkinnedMesh::from_glb("still", STILL).unwrap_err();
    assert!(error.contains("no skinned mesh"), "{error}");
    let error = Mesh::from_glb("stooper", STOOPER).unwrap_err();
    assert!(error.contains("has a skeleton"), "{error}");
    assert!(SkinnedMesh::from_glb("cut", &STOOPER[..STOOPER.len() / 2]).is_err());
}

#[test]
fn a_placed_model_moves_as_one_that_the_game_reads_itself() {
    let own = stooper();
    let nothing = |_: &str| Err("nothing is linked".to_string());
    let placed = import("stooper", STOOPER, &nothing)
        .unwrap()
        .moving
        .unwrap();
    for clip in ["walk", "attack"] {
        let [one, other] = [&own, &placed].map(|mesh| mesh.posed(&[layer(mesh, clip, 0.3, 1.0)]));
        assert_eq!(one.triangle_count(), other.triangle_count());
        assert!(farthest(&one, &other) < 0.01, "{clip}");
    }
}
