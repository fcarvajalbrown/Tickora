use std::cell::RefCell;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use tickora_render::surface::{glow_picture_name, surface_picture_name};
use tickora_render::{
    CollisionKind, Drawn, Image, Imported, Layer, MAX_SIZE, Material, Shading, import,
};

const CORNERS: [[f32; 3]; 4] = [
    [0.0, 0.0, 0.0],
    [1.0, 0.0, 0.0],
    [1.0, 1.0, 0.0],
    [0.0, 1.0, 0.0],
];
const RED: [u8; 4] = [255, 0, 0, 255];

struct Model {
    json: Value,
    data: Vec<u8>,
}

impl Model {
    fn new() -> Model {
        let mut model = Model {
            json: json!({
                "asset": {"version": "2.0"},
                "scenes": [{"nodes": [0]}],
                "nodes": [{"mesh": 0}],
                "materials": [{"name": "paint"}],
                "meshes": [{"primitives": [{"attributes": {}, "material": 0}]}],
                "accessors": [], "bufferViews": [],
            }),
            data: Vec::new(),
        };
        let uvs = CORNERS.map(|[x, y, _]| [x, y]);
        model.attribute("POSITION", "VEC3", &CORNERS);
        model.attribute("NORMAL", "VEC3", &[[0.0, 0.0, 1.0]; 4]);
        model.attribute("TEXCOORD_0", "VEC2", &uvs);
        let indices: Vec<u8> = [0u16, 1, 2, 0, 2, 3]
            .iter()
            .flat_map(|index| index.to_le_bytes())
            .collect();
        let at = model.accessor("SCALAR", 5123, 6, &indices);
        model.primitive()["indices"] = json!(at);
        model
    }

    fn primitive(&mut self) -> &mut Value {
        &mut self.json["meshes"][0]["primitives"][0]
    }

    fn material(&mut self) -> &mut Value {
        &mut self.json["materials"][0]
    }

    fn view(&mut self, bytes: &[u8]) -> usize {
        self.data.resize(self.data.len().next_multiple_of(4), 0);
        let views = self.json["bufferViews"].as_array_mut().unwrap();
        views.push(json!({
            "buffer": 0, "byteOffset": self.data.len(), "byteLength": bytes.len()
        }));
        self.data.extend_from_slice(bytes);
        views.len() - 1
    }

    fn accessor(&mut self, shape: &str, component: u32, count: usize, bytes: &[u8]) -> usize {
        let view = self.view(bytes);
        let mut accessor = json!({
            "bufferView": view, "componentType": component, "count": count, "type": shape
        });
        if shape == "VEC3" {
            accessor["min"] = json!([0, 0, 0]);
            accessor["max"] = json!([1, 1, 1]);
        }
        let accessors = self.json["accessors"].as_array_mut().unwrap();
        accessors.push(accessor);
        accessors.len() - 1
    }

    fn attribute<const N: usize>(&mut self, name: &str, shape: &str, values: &[[f32; N]]) {
        let bytes: Vec<u8> = values
            .iter()
            .flatten()
            .flat_map(|value| value.to_le_bytes())
            .collect();
        let at = self.accessor(shape, 5126, values.len(), &bytes);
        self.primitive()["attributes"][name] = json!(at);
    }

    fn paint(&mut self, image: Value) {
        self.json["images"] = json!([image]);
        self.json["textures"] = json!([{"source": 0}]);
        self.material()["pbrMetallicRoughness"] = json!({"baseColorTexture": {"index": 0}});
    }

    fn embedded(&mut self, bytes: &[u8], kind: &str) {
        let view = self.view(bytes);
        self.paint(json!({"bufferView": view, "mimeType": kind}));
    }

    fn glb(&self) -> Vec<u8> {
        let mut document = self.json.clone();
        document["buffers"] = json!([{"byteLength": self.data.len()}]);
        let mut text = serde_json::to_vec(&document).unwrap();
        text.resize(text.len().next_multiple_of(4), b' ');
        let mut data = self.data.clone();
        data.resize(data.len().next_multiple_of(4), 0);
        let length = 28 + text.len() + data.len();
        [
            &b"glTF\x02\0\0\0"[..],
            &(length as u32).to_le_bytes(),
            &(text.len() as u32).to_le_bytes(),
            b"JSON",
            &text,
            &(data.len() as u32).to_le_bytes(),
            b"BIN\0",
            &data,
        ]
        .concat()
    }

    fn read(&self) -> Imported {
        import("model", &self.glb(), &nothing).unwrap()
    }
}

fn nothing(file: &str) -> Result<Vec<u8>, String> {
    Err(format!("{file:?} does not exist"))
}

fn plain(width: u32, height: u32, color: [u8; 4]) -> Image {
    let pixels = color.repeat((width * height) as usize);
    Image::new(width, height, pixels).unwrap()
}

fn said(notes: &[String], words: &[&str]) {
    for word in words {
        assert!(
            notes.iter().any(|note| note.contains(word)),
            "{word}: {notes:?}"
        );
    }
}

#[test]
fn a_picture_inside_the_file_comes_with_the_mesh() {
    let mut model = Model::new();
    model.embedded(&plain(2, 2, RED).to_png().unwrap(), "image/png");
    let found = model.read();
    assert_eq!(found.pictures["paint"].pixels, RED.repeat(4));
    assert_eq!(found.mesh.primitives[0].material, "paint");
    assert!(
        found.faults.is_empty() && found.dropped.is_empty(),
        "{found:?}"
    );
}

#[test]
fn a_gltf_finds_its_data_and_pictures_beside_it_and_in_data_addresses() {
    let mut model = Model::new();
    let png = plain(2, 2, RED).to_png().unwrap();
    model.paint(json!({"uri": "my%20textures/red.png"}));
    let mut document = model.json.clone();
    document["buffers"] = json!([{"byteLength": model.data.len(), "uri": "./model.bin"}]);
    let asked = RefCell::new(Vec::new());
    let beside = |file: &str| {
        asked.borrow_mut().push(file.to_string());
        match file {
            "model.bin" => Ok(model.data.clone()),
            "my textures/red.png" => Ok(png.clone()),
            other => nothing(other),
        }
    };
    let found = import("model", document.to_string().as_bytes(), &beside).unwrap();
    assert_eq!(found, model_with(&png).read());
    assert_eq!(asked.into_inner(), ["model.bin", "my textures/red.png"]);

    let data = format!(
        "data:application/octet-stream;base64,{}",
        STANDARD.encode(&model.data)
    );
    let picture = format!("data:image/png;base64,{}", STANDARD.encode(&png));
    document["buffers"][0]["uri"] = json!(data);
    document["images"][0]["uri"] = json!(picture);
    let inside = import("model", document.to_string().as_bytes(), &nothing).unwrap();
    assert_eq!(inside, found);
}

fn model_with(png: &[u8]) -> Model {
    let mut model = Model::new();
    model.embedded(png, "image/png");
    model
}

#[test]
fn a_picture_that_cannot_be_read_leaves_a_checker_and_a_reason() {
    let mut missing = Model::new();
    missing.paint(json!({"uri": "gone.png"}));
    let mut webp = Model::new();
    webp.paint(json!({"uri": "unused.png"}));
    webp.json["textures"] = json!([{"extensions": {"EXT_texture_webp": {"source": 0}}}]);
    webp.json["extensionsUsed"] = json!(["EXT_texture_webp"]);
    webp.json["extensionsRequired"] = json!(["EXT_texture_webp"]);
    let broken = model_with(b"not a picture");
    for (model, reason) in [
        (missing, "gone.png"),
        (webp, "save it as PNG or JPEG"),
        (broken, "is not a PNG or JPEG"),
    ] {
        let found = model.read();
        assert_eq!(*found.pictures["paint"], tickora_render::import::checker());
        said(&found.faults, &[reason, "paint", "colour picture"]);
        assert_eq!(found.mesh.triangle_count(), 2);
    }
}

#[test]
fn a_large_picture_is_made_smaller_and_grey_ones_are_read() {
    let large = plain(MAX_SIZE * 2, 8, RED).to_png().unwrap();
    let found = model_with(&large).read();
    let picture = &found.pictures["paint"];
    assert_eq!((picture.width, picture.height), (MAX_SIZE, 4));
    assert_eq!(picture.pixel(7, 2), RED);
    said(&found.dropped, &["4096x8", "2048x4"]);

    let mut grey = Vec::new();
    let mut encoder = png::Encoder::new(&mut grey, 2, 1);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::Sixteen);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&[9, 0, 200, 0]).unwrap();
    writer.finish().unwrap();
    let read = Image::read(&grey).unwrap();
    assert_eq!(read.pixels, [9, 9, 9, 255, 200, 200, 200, 255]);
}

#[test]
fn whatever_is_left_out_is_named() {
    let mut model = Model::new();
    *model.material() = json!({
        "name": "leaf", "alphaMode": "BLEND",
    });
    model.json["nodes"] = json!([{"mesh": 0}, {"name": "bone"}]);
    model.json["cameras"] = json!([
        {"type": "perspective", "perspective": {"yfov": 1.0, "znear": 0.1}}
    ]);
    model.json["extensionsUsed"] = json!(["KHR_lights_punctual", "KHR_materials_clearcoat"]);
    model.json["extensionsRequired"] = json!(["KHR_materials_clearcoat"]);
    model.attribute("COLOR_0", "VEC3", &[[1.0, 0.0, 0.0]; 4]);
    model.attribute("COLOR_1", "VEC3", &[[1.0, 0.0, 0.0]; 4]);
    let position = model.primitive()["attributes"]["POSITION"].clone();
    model.primitive()["targets"] = json!([{"POSITION": position}]);
    let found = model.read();
    said(
        &found.dropped,
        &[
            "camera",
            "lights",
            "KHR_materials_clearcoat",
            "more than one set of colours",
            "morph targets",
        ],
    );
    assert_eq!(found.mesh.triangle_count(), 2);
    assert!(found.faults.is_empty());
}

const PAINT: [[u8; 4]; 4] = [[255, 0, 0, 255], [0, 128, 0, 64], [10, 20, 30, 0], [255; 4]];

fn painted_with(shape: &str, component: u32, normalized: bool, bytes: &[u8]) -> Imported {
    let mut model = Model::new();
    let at = model.accessor(shape, component, 4, bytes);
    if normalized {
        model.json["accessors"][at]["normalized"] = json!(true);
    }
    for limit in ["min", "max"] {
        let accessor = model.json["accessors"][at].as_object_mut().unwrap();
        accessor.remove(limit);
    }
    model.primitive()["attributes"]["COLOR_0"] = json!(at);
    model.read()
}

#[test]
fn colours_painted_on_corners_come_in_every_form_the_format_has() {
    let floats = |parts: usize| -> Vec<u8> {
        PAINT
            .iter()
            .flat_map(|paint| paint[..parts].iter())
            .flat_map(|part| (f32::from(*part) / 255.0).to_le_bytes())
            .collect()
    };
    let shorts: Vec<u8> = PAINT
        .iter()
        .flatten()
        .flat_map(|part| (u16::from(*part) * 257).to_le_bytes())
        .collect();
    let opaque = PAINT.map(|[red, green, blue, _]| [red, green, blue, 255]);
    for (found, wanted) in [
        (painted_with("VEC4", 5126, false, &floats(4)), PAINT),
        (painted_with("VEC3", 5126, false, &floats(3)), opaque),
        (painted_with("VEC4", 5121, true, &PAINT.concat()), PAINT),
        (painted_with("VEC4", 5123, true, &shorts), PAINT),
    ] {
        assert_eq!(found.mesh.primitives[0].colors, wanted);
        assert!(found.dropped.is_empty() && found.faults.is_empty());
    }
    assert!(!Model::new().read().mesh.primitives[0].is_painted());
}

#[test]
fn a_painted_mesh_without_normals_keeps_the_colour_of_each_corner() {
    let mut model = Model::new();
    let at = model.accessor("VEC4", 5121, 4, &PAINT.concat());
    model.json["accessors"][at]["normalized"] = json!(true);
    let attributes = model.primitive()["attributes"].as_object_mut().unwrap();
    attributes.insert("COLOR_0".to_string(), json!(at));
    attributes.remove("NORMAL");
    let found = model.read();
    let part = &found.mesh.primitives[0];
    assert_eq!(part.colors.len(), part.positions.len());
    for (position, color) in part.positions.iter().zip(&part.colors) {
        let corner = CORNERS.iter().position(|corner| {
            let [x, y, z] = *corner;
            [x * 100.0, z * 100.0, y * 100.0] == *position
        });
        assert_eq!(*color, PAINT[corner.unwrap()]);
    }
}

#[test]
fn numbers_of_metal_and_roughness_count_unless_our_own_kit_filled_them_in() {
    let mut model = Model::new();
    model.material()["pbrMetallicRoughness"] =
        json!({"metallicFactor": 0.0, "roughnessFactor": 0.5});
    assert_eq!(model.read().materials["paint"], Material::surface(0.0, 0.5));
    model.json["asset"]["generator"] = json!("meshkit");
    assert!(model.read().materials.is_empty());
}

#[test]
fn a_leaf_that_glows_and_has_holes_stays_matte() {
    let mut model = Model::new();
    *model.material() = json!({
        "name": "leaf", "alphaMode": "MASK", "alphaCutoff": 0.25, "emissiveFactor": [1, 0, 0],
    });
    let found = model.read();
    let leaf = found.materials["leaf"];
    assert_eq!((leaf.shading, leaf.metal), (Shading::Old, 0.0));
    assert_eq!((leaf.drawn, leaf.cut_at), (Drawn::CutOut, 0.25));
    assert_eq!(leaf.glow, [1.0, 0.0, 0.0]);
    assert!(found.dropped.is_empty() && found.faults.is_empty());
}

#[test]
fn what_a_model_calls_blended_is_glass_only_where_something_shows_through() {
    let mut model = Model::new();
    let blended = |factor: f64| {
        json!({
            "name": "pane", "alphaMode": "BLEND",
            "pbrMetallicRoughness": {
                "baseColorFactor": [0.5, 1.0, 0.5, factor], "metallicFactor": 0.0, "roughnessFactor": 0.25
            },
        })
    };
    *model.material() = blended(0.25);
    let found = model.read();
    let pane = found.materials["pane"];
    assert_eq!((pane.drawn, pane.clear), (Drawn::Glass, 0.75));
    assert_eq!((pane.shading, pane.rough), (Shading::New, 0.25));
    assert!(found.dropped.is_empty() && found.faults.is_empty());
    *model.material() = blended(1.0);
    assert_eq!(model.read().materials["pane"].drawn, Drawn::Solid);
    let png = plain(2, 2, [90, 80, 60, 128]).to_png().unwrap();
    let view = model.view(&png);
    model.json["images"] = json!([{"bufferView": view, "mimeType": "image/png"}]);
    model.json["textures"] = json!([{"source": 0}]);
    model.material()["pbrMetallicRoughness"] = json!({"baseColorTexture": {"index": 0}});
    let dirty = model.read().materials["pane"];
    assert_eq!((dirty.drawn, dirty.clear), (Drawn::Glass, 0.0));
    assert_eq!(dirty.rough, 0.1);
}

#[test]
fn pictures_of_corners_and_metal_are_joined_and_a_lost_glow_picture_gives_no_glow() {
    let mut model = Model::new();
    let png = plain(2, 2, [40, 120, 200, 255]).to_png().unwrap();
    let view = model.view(&png);
    model.json["images"] = json!([
        {"bufferView": view, "mimeType": "image/png"}, {"uri": "gone.png"}
    ]);
    model.json["textures"] = json!([{"source": 0}, {"source": 1}]);
    *model.material() = json!({
        "name": "lamp",
        "pbrMetallicRoughness": {"metallicRoughnessTexture": {"index": 0}},
        "occlusionTexture": {"index": 0, "strength": 0.5},
        "emissiveTexture": {"index": 1}, "emissiveFactor": [1, 1, 1],
    });
    let found = model.read();
    let lamp = found.materials["lamp"];
    assert_eq!(lamp.shading, Shading::New);
    assert_eq!((lamp.metal, lamp.rough, lamp.corners), (1.0, 1.0, 0.5));
    assert_eq!(lamp.glow, [0.0; 3]);
    let joined = &found.pictures[&surface_picture_name("lamp")];
    assert_eq!(joined.pixel(0, 0), [40, 120, 200, 255]);
    assert!(!found.pictures.contains_key(&glow_picture_name("lamp")));
    said(&found.faults, &["gone.png", "picture of glow"]);
}

#[test]
fn a_model_with_a_skeleton_stands_still_in_its_saved_pose() {
    let mut model = Model::new();
    let joints = model.accessor("VEC4", 5121, 4, &[0u8; 16]);
    model.primitive()["attributes"]["JOINTS_0"] = json!(joints);
    model.attribute("WEIGHTS_0", "VEC4", &[[1.0, 0.0, 0.0, 0.0]; 4]);
    model.json["scenes"] = json!([{"nodes": [0, 1]}]);
    model.json["nodes"] = json!([
        {"mesh": 0, "skin": 0, "scale": [100, 100, 100]},
        {"children": [2], "scale": [0.5, 0.5, 0.5]},
        {"translation": [0, 6, 0]},
    ]);
    model.json["skins"] = json!([{"joints": [2]}]);
    let found = model.read();
    assert_eq!(
        found.mesh.bounds().unwrap(),
        ([0.0, 0.0, 300.0], [50.0, 0.0, 350.0])
    );
    said(&found.dropped, &["skeleton"]);
}

#[test]
fn a_mirrored_part_keeps_its_faces_outward_and_missing_normals_are_made() {
    for (scale, has_normals) in [([-1, 1, 1], true), ([1, 1, 1], false), ([-1, 1, 1], false)] {
        let mut model = Model::new();
        model.json["nodes"] = json!([{"mesh": 0, "scale": scale}]);
        if !has_normals {
            let attributes = model.primitive()["attributes"].as_object_mut().unwrap();
            attributes.remove("NORMAL");
        }
        let found = model.read();
        let part = &found.mesh.primitives[0];
        for corners in part.indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|i| part.positions[corners[i] as usize]);
            let up = (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]);
            let normal = part.normals[corners[0] as usize];
            assert_eq!(normal, [0.0, 1.0, 0.0], "{scale:?}");
            assert!(up > 0.0, "{scale:?} {has_normals}: {up}");
        }
    }
}

#[test]
fn strips_and_fans_become_triangles_and_lines_are_left_out() {
    for (mode, triangles) in [(5, 4), (6, 4), (1, 0)] {
        let mut model = Model::new();
        model.primitive()["mode"] = json!(mode);
        let found = model.read();
        assert_eq!(found.mesh.triangle_count(), triangles, "{mode}");
        assert_eq!(found.dropped.is_empty(), triangles > 0, "{mode}");
    }
}

#[test]
fn a_moved_and_scaled_picture_lies_where_the_file_says() {
    let mut model = model_with(&plain(2, 2, RED).to_png().unwrap());
    model.material()["pbrMetallicRoughness"]["baseColorTexture"]["extensions"] =
        json!({"KHR_texture_transform": {"offset": [0.5, 0.25], "scale": [2, 4]}});
    model.json["extensionsUsed"] = json!(["KHR_texture_transform"]);
    let found = model.read();
    assert_eq!(found.mesh.primitives[0].uvs[2], [2.5, 4.25]);
    assert!(found.dropped.is_empty());
}

#[test]
fn two_materials_of_one_name_keep_their_own_pictures() {
    let mut model = model_with(&plain(1, 1, RED).to_png().unwrap());
    let blue = plain(1, 1, [0, 0, 255, 255]).to_png().unwrap();
    let view = model.view(&blue);
    let images = model.json["images"].as_array_mut().unwrap();
    images.push(json!({"bufferView": view, "mimeType": "image/png"}));
    model.json["textures"] = json!([{"source": 0}, {"source": 1}]);
    let mut second = model.material().clone();
    second["pbrMetallicRoughness"]["baseColorTexture"]["index"] = json!(1);
    model.json["materials"].as_array_mut().unwrap().push(second);
    let mut other = model.primitive().clone();
    other["material"] = json!(1);
    let primitives = &mut model.json["meshes"][0]["primitives"];
    primitives.as_array_mut().unwrap().push(other);
    let found = model.read();
    assert_eq!(found.pictures["paint"].pixels, RED);
    assert_eq!(found.pictures["paint 2"].pixels, [0, 0, 255, 255]);
}

#[test]
fn compressed_and_old_files_are_refused_with_what_to_do() {
    let mut packed = Model::new();
    packed.json["extensionsRequired"] = json!(["KHR_draco_mesh_compression"]);
    let mut old = Model::new();
    old.json["asset"]["version"] = json!("1.0");
    for (model, words) in [(packed, "without compression"), (old, "version 1.0")] {
        let error = import("model", &model.glb(), &nothing).unwrap_err();
        assert!(error.contains(words), "{error}");
    }
}

#[test]
fn nodes_named_like_unreals_shapes_are_kept_as_shapes_and_not_drawn() {
    let mut model = Model::new();
    let quarter = std::f32::consts::FRAC_1_SQRT_2;
    model.json["scenes"][0]["nodes"] = json!([0, 1, 2, 3, 4]);
    model.json["nodes"] = json!([
        {"mesh": 0, "name": "wall"},
        {"mesh": 0, "name": "UCX_wall_01"},
        {"mesh": 0, "name": "UBX_wall", "translation": [1, 2, 3], "scale": [2, 4, 1],
         "rotation": [0, quarter, 0, quarter]},
        {"mesh": 0, "name": "USP_wall"},
        {"mesh": 0, "name": "UCP_wall"},
    ]);
    let read = model.read();
    assert_eq!(read.mesh.triangle_count(), 2);
    assert_eq!(read.dropped, Vec::<String>::new());
    let kinds: Vec<(&str, CollisionKind)> = read
        .collision
        .iter()
        .map(|piece| (piece.name.as_str(), piece.kind))
        .collect();
    assert_eq!(
        kinds,
        [
            ("UBX_wall", CollisionKind::Box),
            ("UCP_wall", CollisionKind::Capsule),
            ("UCX_wall_01", CollisionKind::Convex),
            ("USP_wall", CollisionKind::Sphere),
        ]
    );
    let near = |found: [f32; 3], wanted: [f32; 3]| {
        let far = found.iter().zip(wanted).any(|(a, b)| (a - b).abs() > 0.01);
        assert!(!far, "{found:?} should be {wanted:?}");
    };
    let turned = &read.collision[0];
    near(turned.center, [100.0, 200.0, 400.0]);
    near(turned.half_edges[0], [0.0, -100.0, 0.0]);
    near(turned.half_edges[1], [0.0, 0.0, 0.0]);
    near(turned.half_edges[2], [0.0, 0.0, 200.0]);
    let wrapped = &read.collision[2];
    assert_eq!(wrapped.points.len(), 4);
    near(wrapped.points[2], [100.0, 0.0, 100.0]);
}

#[test]
fn a_collision_shape_without_corners_is_named() {
    let mut model = Model::new();
    model.json["nodes"] = json!([{"mesh": 0, "name": "UBX_wall"}]);
    let attributes = model.primitive()["attributes"].as_object_mut().unwrap();
    attributes.remove("POSITION");
    let error = import("model", &model.glb(), &nothing).unwrap_err();
    assert!(
        error.contains("UBX_wall") || error.contains("POSITION"),
        "{error}"
    );
}

fn sliding(interpolation: &str, keys: &[[f32; 3]]) -> Imported {
    let mut model = Model::new();
    let times: Vec<u8> = [0.0f32, 1.0]
        .iter()
        .flat_map(|it| it.to_le_bytes())
        .collect();
    let times = model.accessor("SCALAR", 5126, 2, &times);
    let bytes: Vec<u8> = keys
        .iter()
        .flatten()
        .flat_map(|it| it.to_le_bytes())
        .collect();
    let places = model.accessor("VEC3", 5126, keys.len(), &bytes);
    model.json["animations"] = json!([{
        "name": "open",
        "channels": [{"sampler": 0, "target": {"node": 0, "path": "translation"}}],
        "samplers": [{"input": times, "output": places, "interpolation": interpolation}],
    }]);
    model.read()
}

#[test]
fn a_model_without_bones_moves_with_its_animation_between_every_kind_of_key() {
    let still = [0.0; 3];
    let up = [0.0, 2.0, 0.0];
    let slope = [9.0; 3];
    for (interpolation, keys, height) in [
        ("LINEAR", vec![still, up], 100.0),
        ("STEP", vec![still, up], 0.0),
        (
            "CUBICSPLINE",
            vec![slope, still, slope, slope, up, slope],
            100.0,
        ),
    ] {
        let found = sliding(interpolation, &keys);
        assert_eq!(found.dropped, [""; 0], "{interpolation}");
        let moving = found.moving.unwrap();
        assert_eq!(moving.clip_names().collect::<Vec<_>>(), ["open"]);
        assert_eq!(moving.clip_or_first(""), moving.clip("open"));
        assert_eq!(moving.clip_or_first("shut"), None);
        let half = Layer {
            clip: 0,
            seconds: 0.5,
            weight: 1.0,
        };
        let (low, high) = moving.posed(&[half]).bounds().unwrap();
        assert_eq!(low, [0.0, 0.0, height], "{interpolation}");
        assert_eq!(high, [100.0, 0.0, height + 100.0], "{interpolation}");
    }
}

#[test]
fn animations_that_cannot_be_read_leave_the_model_standing_still() {
    let found = sliding("LINEAR", &[[0.0; 3]; 3]);
    assert!(found.moving.is_none());
    assert_eq!(found.mesh.triangle_count(), 2);
    let told = found.dropped.iter().any(|it| it.contains("not played"));
    assert!(told, "{:?}", found.dropped);
}
