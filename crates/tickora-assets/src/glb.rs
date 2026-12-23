use serde_json::Value;
use tickora_render::Mesh;

use crate::image;

const HEADER_BYTES: usize = 12;
const CHUNK_HEADER_BYTES: usize = 8;
const FLOAT: u64 = 5126;
const UV_COMPONENTS: [u64; 3] = [5121, 5123, FLOAT];
const INDEX_COMPONENTS: [u64; 3] = [5121, 5123, 5125];

pub fn read(name: &str, bytes: &[u8]) -> Result<Mesh, String> {
    check(bytes)?;
    let mesh = Mesh::from_glb(name, bytes)?;
    let finite = mesh.primitives.iter().all(|primitive| {
        let points = primitive.positions.iter().chain(&primitive.normals);
        points.flatten().all(|value| value.is_finite())
            && primitive
                .uvs
                .iter()
                .flatten()
                .all(|value| value.is_finite())
    });
    if !finite {
        return Err("holds a coordinate that is not a finite number".to_string());
    }
    Ok(mesh)
}

fn check(bytes: &[u8]) -> Result<(), String> {
    if !bytes.starts_with(b"glTF") {
        return Err("is not a GLB".to_string());
    }
    let declared = word(bytes, 8)?;
    if declared != bytes.len() {
        return Err(format!(
            "holds {} bytes where its header declares {declared}",
            bytes.len()
        ));
    }
    let (json, rest) = chunk(&bytes[HEADER_BYTES..], b"JSON")?;
    let blob = match rest {
        [] => &[][..],
        _ => chunk(rest, b"BIN\0")?.0,
    };
    let document: Value =
        serde_json::from_slice(json).map_err(|e| format!("has broken JSON: {e}"))?;
    let glb = Glb {
        document: &document,
        blob,
    };
    glb.check_tree()?;
    glb.check_primitives()?;
    glb.check_images()
}

fn word(bytes: &[u8], at: usize) -> Result<usize, String> {
    bytes
        .get(at..at + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
        .ok_or_else(|| format!("ends early, at byte {}", bytes.len()))
}

fn chunk<'a>(bytes: &'a [u8], kind: &[u8; 4]) -> Result<(&'a [u8], &'a [u8]), String> {
    let length = word(bytes, 0)?;
    if bytes.get(4..CHUNK_HEADER_BYTES) != Some(&kind[..]) {
        return Err(format!("has no {} chunk", kind.escape_ascii()));
    }
    bytes[CHUNK_HEADER_BYTES..]
        .split_at_checked(length)
        .ok_or_else(|| format!("ends inside its {} chunk", kind.escape_ascii()))
}

struct Glb<'a> {
    document: &'a Value,
    blob: &'a [u8],
}

impl Glb<'_> {
    fn list(&self, key: &str) -> &[Value] {
        items(self.document, key)
    }

    fn item(&self, list: &str, index: &Value) -> Result<&Value, String> {
        position(index)
            .and_then(|index| self.list(list).get(index))
            .ok_or_else(|| format!("points at entry {index} of {list}, which does not exist"))
    }

    fn check_tree(&self) -> Result<(), String> {
        let mut has_parent = vec![false; self.list("nodes").len()];
        for child in self
            .list("nodes")
            .iter()
            .flat_map(|node| items(node, "children"))
        {
            let known = position(child).and_then(|child| has_parent.get_mut(child));
            let taken = known.ok_or_else(|| format!("has a node with no such child {child}"))?;
            if std::mem::replace(taken, true) {
                return Err(format!("has two parents for node {child}"));
            }
        }
        for root in self
            .list("scenes")
            .iter()
            .flat_map(|scene| items(scene, "nodes"))
        {
            if position(root).and_then(|root| has_parent.get(root)) != Some(&false) {
                return Err(format!("has a scene root {root} that is not a root node"));
            }
        }
        Ok(())
    }

    fn check_primitives(&self) -> Result<(), String> {
        for primitive in self
            .list("meshes")
            .iter()
            .flat_map(|mesh| items(mesh, "primitives"))
        {
            let attributes = &primitive["attributes"];
            for (accessor, shape, components) in [
                (&attributes["POSITION"], "VEC3", &[FLOAT][..]),
                (&attributes["NORMAL"], "VEC3", &[FLOAT][..]),
                (&attributes["TEXCOORD_0"], "VEC2", &UV_COMPONENTS[..]),
                (&primitive["indices"], "SCALAR", &INDEX_COMPONENTS[..]),
            ] {
                if !accessor.is_null() {
                    self.check_accessor(accessor, shape, components)
                        .map_err(|e| format!("accessor {accessor} {e}"))?;
                }
            }
        }
        Ok(())
    }

    fn check_accessor(&self, index: &Value, shape: &str, components: &[u64]) -> Result<(), String> {
        let accessor = self.item("accessors", index)?;
        if !accessor["sparse"].is_null() {
            return Err("is sparse, which is not supported".to_string());
        }
        let component = accessor["componentType"].as_u64().unwrap_or_default();
        if accessor["type"] != shape || !components.contains(&component) {
            return Err(format!(
                "holds {} of component type {component}, expected {shape} of {components:?}",
                accessor["type"]
            ));
        }
        let size = shape_length(shape) * component_bytes(component);
        let view = self.item("bufferViews", &accessor["bufferView"])?;
        let stride = optional(view, "byteStride", size)?;
        let offset = optional(accessor, "byteOffset", 0)?;
        let count = optional(accessor, "count", 0)?;
        if count == 0 || stride < size {
            return Err(format!(
                "has {count} elements of {size} bytes every {stride}"
            ));
        }
        let end = (count - 1)
            .checked_mul(stride)
            .and_then(|last| last.checked_add(offset)?.checked_add(size));
        let length = self.view(view)?.len();
        match end {
            Some(end) if end <= length => Ok(()),
            _ => Err(format!("runs past the end of its {length} byte view")),
        }
    }

    fn view(&self, view: &Value) -> Result<&[u8], String> {
        let start = optional(view, "byteOffset", 0)?;
        let length = optional(view, "byteLength", 0)?;
        start
            .checked_add(length)
            .and_then(|end| self.blob.get(start..end))
            .ok_or_else(|| "has a buffer view past the end of the file".to_string())
    }

    fn check_images(&self) -> Result<(), String> {
        for texture in self.list("textures") {
            self.item("images", &texture["source"])?;
        }
        for (index, picture) in self.list("images").iter().enumerate() {
            let embedded = picture["bufferView"].is_u64() && picture["mimeType"].is_string();
            if !embedded {
                return Err(format!("image {index} is not embedded"));
            }
            let view = self.item("bufferViews", &picture["bufferView"])?;
            image::check(self.view(view)?).map_err(|e| format!("image {index} {e}"))?;
        }
        Ok(())
    }
}

fn items<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value[key].as_array().map_or(&[], Vec::as_slice)
}

fn position(value: &Value) -> Option<usize> {
    value.as_u64().and_then(|index| usize::try_from(index).ok())
}

fn optional(value: &Value, key: &str, default: usize) -> Result<usize, String> {
    match &value[key] {
        Value::Null => Ok(default),
        given => position(given).ok_or_else(|| format!("has {given} for {key}")),
    }
}

fn shape_length(shape: &str) -> usize {
    match shape {
        "VEC3" => 3,
        "VEC2" => 2,
        _ => 1,
    }
}

fn component_bytes(component: u64) -> usize {
    match component {
        5121 => 1,
        5123 => 2,
        _ => 4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tickora_core::rng::Rng;

    const CUBE: &[u8] = include_bytes!("../../../assets/gen/render_fixtures/meshes/cube.glb");
    const NEEDLE: &[u8] = include_bytes!("../../../assets/gen/mine/meshes/generator_needle.glb");

    fn edited(bytes: &[u8], edit: impl FnOnce(&mut Value)) -> Vec<u8> {
        let (json, rest) = chunk(&bytes[HEADER_BYTES..], b"JSON").unwrap();
        let mut document = serde_json::from_slice(json).unwrap();
        edit(&mut document);
        let mut json = serde_json::to_vec(&document).unwrap();
        json.resize(json.len().next_multiple_of(4), b' ');
        let length = HEADER_BYTES + CHUNK_HEADER_BYTES + json.len() + rest.len();
        let mut out = b"glTF\x02\0\0\0".to_vec();
        out.extend_from_slice(&(length as u32).to_le_bytes());
        out.extend_from_slice(&(json.len() as u32).to_le_bytes());
        out.extend_from_slice(b"JSON");
        out.extend_from_slice(&json);
        out.extend_from_slice(rest);
        out
    }

    #[test]
    fn a_whole_file_reads_the_same_as_through_the_renderer() {
        for bytes in [CUBE, NEEDLE] {
            assert_eq!(read("x", bytes), Mesh::from_glb("x", bytes));
            assert_eq!(read("x", &edited(bytes, |_| {})), read("x", bytes));
        }
        let needle = read("needle", NEEDLE).unwrap();
        assert!(needle.primitives.iter().any(|p| p.normal_map.is_some()));
    }

    #[test]
    fn every_cut_of_a_file_is_refused() {
        for length in 0..CUBE.len() {
            assert!(read("cube", &CUBE[..length]).is_err(), "{length}");
        }
    }

    #[test]
    fn documents_that_would_loop_or_crash_the_reader_are_refused() {
        type Edit = fn(&mut Value);
        let edits: [(&str, Edit); 12] = [
            ("cycle", |d| d["nodes"][0]["children"] = [0].into()),
            ("two parents", |d| {
                d["nodes"] = serde_json::json!([{"children": [1, 1]}, {}]);
            }),
            ("no child", |d| d["nodes"][0]["children"] = [99].into()),
            ("stride", |d| d["bufferViews"][0]["byteStride"] = 4.into()),
            ("count", |d| d["accessors"][0]["count"] = 0.into()),
            ("many", |d| d["accessors"][0]["count"] = u64::MAX.into()),
            ("shape", |d| d["accessors"][0]["type"] = "VEC2".into()),
            ("float indices", |d| {
                let at = d["meshes"][0]["primitives"][0]["indices"].as_u64().unwrap();
                d["accessors"][at as usize]["componentType"] = FLOAT.into();
            }),
            ("offset", |d| {
                d["accessors"][0]["byteOffset"] = u64::MAX.into();
            }),
            ("view", |d| {
                d["bufferViews"][0]["byteLength"] = u64::MAX.into();
            }),
            ("bare image", |d| {
                d["images"] = serde_json::json!([{"bufferView": 0}]);
            }),
            ("loose image", |d| {
                d["images"] = serde_json::json!([{"uri": "../../secret.png"}]);
            }),
        ];
        for (name, edit) in edits {
            let error = read("cube", &edited(CUBE, edit));
            assert!(error.is_err(), "{name}");
        }
    }

    #[test]
    fn random_damage_never_panics() {
        let mut rng = Rng::from_seed(11);
        for bytes in [CUBE, NEEDLE] {
            let json = word(bytes, HEADER_BYTES).unwrap() as u32 + 20;
            for round in 0..6_000 {
                let mut damaged = bytes.to_vec();
                for _ in 0..=round % 4 {
                    let at = (rng.next_u32() % json) as usize;
                    damaged[at] = match round % 3 {
                        0 => b'0' + (rng.next_u32() % 10) as u8,
                        1 => bytes[(rng.next_u32() % json) as usize],
                        _ => rng.next_u32() as u8,
                    };
                }
                let _ = read("damaged", &damaged);
            }
        }
    }
}
