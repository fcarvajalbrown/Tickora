use std::fs;
use std::path::PathBuf;

use tickora_assets::reading::{READINGS_FILE, read_readings};
use tickora_assets::set::Kept;
use tickora_assets::{AssetError, AssetPath, AssetSet, Folder};
use tickora_render::{Image, Up};

const PLANK: &str = "mtllib plank.mtl\nv 0 0 0\nv 1 0 0\nv 0 0 3\nvt 0 0\nvt 1 0\nvt 0 1\nusemtl wood\nf 1/1 2/2 3/3\n";
const WOOD: &str = "newmtl wood\nKd 1 1 1\nmap_Kd wood.png\n";

struct Own(PathBuf);

impl Own {
    fn new(name: &str) -> Own {
        let root = std::env::temp_dir().join(format!("tickora-own-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("meshes")).unwrap();
        let own = Own(root);
        own.write("meshes/plank.obj", PLANK.as_bytes());
        own.write("meshes/plank.mtl", WOOD.as_bytes());
        own.write("meshes/wood.png", &picture(90));
        own
    }

    fn write(&self, file: &str, bytes: &[u8]) {
        fs::write(self.0.join(file), bytes).unwrap();
    }

    fn folder(&self) -> Folder {
        Folder::open(&self.0).unwrap()
    }

    fn set(&self) -> AssetSet {
        AssetSet::load_what_works(&self.folder())
    }
}

impl Drop for Own {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn picture(gray: u8) -> Vec<u8> {
    let image = Image {
        width: 1,
        height: 1,
        pixels: vec![gray, gray, gray, 255],
    };
    image.to_png().unwrap()
}

fn path(text: &str) -> AssetPath {
    AssetPath::new(text).unwrap()
}

fn height(set: &AssetSet) -> f32 {
    let mesh = set.mesh_in(&path("meshes/plank.obj")).unwrap();
    let (low, high) = mesh.bounds().unwrap();
    high[2] - low[2]
}

fn told(notes: &[AssetError]) -> String {
    let notes: Vec<String> = notes.iter().map(ToString::to_string).collect();
    notes.join("\n")
}

#[test]
fn an_obj_beside_its_materials_is_found_with_its_picture() {
    let own = Own::new("found");
    let set = own.set();
    assert_eq!(set.warnings().collect::<Vec<_>>(), Vec::<String>::new());
    let mesh = set.mesh_in(&path("meshes/plank.obj")).unwrap();
    let material = &mesh.primitives[0].material;
    assert_eq!(material, "meshes/plank.obj/wood");
    assert_eq!(set.texture(material).unwrap().image.pixels[0], 90);
}

#[test]
fn what_was_said_of_a_model_is_kept_and_a_mistake_in_it_is_told() {
    let own = Own::new("said");
    assert_eq!(height(&own.set()), 0.0);
    own.write(
        READINGS_FILE,
        br#"{"meshes/plank.obj": {"up": "z", "unit_cm": 10}}"#,
    );
    let readings = read_readings(&own.folder()).unwrap();
    assert_eq!(readings["meshes/plank.obj"].up, Some(Up::Z));
    assert!((height(&own.set()) - 30.0).abs() < 1e-3);
    for (bad, wanted) in [
        (r#"{"meshes/plank.obj": {"up": "x"}}"#, "\"y\" or \"z\""),
        (r#"{"meshes/plank.obj": {"unit_cm": 0}}"#, "should be from"),
        (r#"{"meshes/plank.obj": {"unit": 1}}"#, "not known"),
        ("[", "JSON"),
    ] {
        own.write(READINGS_FILE, bad.as_bytes());
        let faults = told(&own.set().faults);
        assert!(
            faults.contains(READINGS_FILE) && faults.contains(wanted),
            "{faults}"
        );
    }
}

#[test]
fn a_change_beside_a_model_reaches_it() {
    let own = Own::new("beside");
    let mut kept = Kept::default();
    AssetSet::load_again(&own.folder(), &mut kept);
    own.write("meshes/wood.png", &picture(200));
    kept.has_changed(&path("meshes/wood.png"));
    let set = AssetSet::load_again(&own.folder(), &mut kept);
    let texture = set.texture("meshes/plank.obj/wood").unwrap();
    assert_eq!(texture.image.pixels[0], 200);
    own.write(READINGS_FILE, br#"{"meshes/plank.obj": {"up": "z"}}"#);
    kept.has_changed(&path(READINGS_FILE));
    assert!((height(&AssetSet::load_again(&own.folder(), &mut kept)) - 300.0).abs() < 1e-3);
    own.write("meshes/plank.obj", b"v 0 0 0\nf 1 2 3\n");
    kept.has_changed(&path("meshes/plank.obj"));
    let set = AssetSet::load_again(&own.folder(), &mut kept);
    assert!(
        told(&set.faults).contains("line 2"),
        "{}",
        told(&set.faults)
    );
    assert!((height(&set) - 300.0).abs() < 1e-3);
}

#[test]
fn a_blender_file_says_what_to_do_until_its_glb_is_there() {
    let own = Own::new("blender");
    own.write("meshes/barrel.blend", b"BLENDER-v300");
    assert!(told(&own.set().dropped).contains("installed"));
    let cube = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/gen/render_fixtures/meshes/cube.glb");
    own.write("meshes/barrel.blend.glb", &fs::read(cube).unwrap());
    let set = own.set();
    assert_eq!(told(&set.dropped), "");
    assert!(set.mesh_in(&path("meshes/barrel.blend.glb")).is_ok());
}
