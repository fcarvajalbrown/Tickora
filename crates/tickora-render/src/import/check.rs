use serde_json::Value;

const HEADER_BYTES: usize = 12;
const CHUNK_HEADER_BYTES: usize = 8;
const BYTE: u64 = 5121;
const SHORT: u64 = 5123;
const WORD: u64 = 5125;
const FLOAT: u64 = 5126;
const NORMALIZED: [u64; 3] = [BYTE, SHORT, FLOAT];
const INDICES: [u64; 3] = [BYTE, SHORT, WORD];
const JOINTS: [u64; 2] = [BYTE, SHORT];
const UNPACKED_BY_NOBODY: [&str; 5] = [
    "KHR_draco_mesh_compression",
    "EXT_meshopt_compression",
    "KHR_meshopt_compression",
    "KHR_mesh_quantization",
    "KHR_gaussian_splatting",
];

pub struct Parts<'a> {
    pub json: &'a [u8],
    pub blob: Option<&'a [u8]>,
}

pub fn split(bytes: &[u8]) -> Result<Parts<'_>, String> {
    if !bytes.starts_with(b"glTF") {
        let text = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
        let start = text.iter().find(|byte| !byte.is_ascii_whitespace());
        if start != Some(&b'{') {
            return Err("is not a GLB or glTF model".to_string());
        }
        return Ok(Parts {
            json: text,
            blob: None,
        });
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
        [] => None,
        _ => Some(chunk(rest, b"BIN\0")?.0),
    };
    Ok(Parts { json, blob })
}

pub fn document(json: &[u8]) -> Result<Value, String> {
    let document: Value =
        serde_json::from_slice(json).map_err(|e| format!("has broken JSON: {e}"))?;
    let version = document["asset"]["version"].as_str().unwrap_or("unknown");
    if !version.starts_with("2.") {
        return Err(format!("is glTF version {version}; only version 2 is read"));
    }
    let packed = items(&document, "extensionsRequired")
        .iter()
        .filter_map(Value::as_str)
        .find(|name| UNPACKED_BY_NOBODY.contains(name));
    match packed {
        Some(name) => Err(format!(
            "is compressed with {name}, which is not read; export it again without compression"
        )),
        None => Ok(document),
    }
}

pub fn check(document: &Value, buffers: &[Vec<u8>]) -> Result<(), String> {
    let model = Model { document, buffers };
    model.check_tree()?;
    model.check_primitives()?;
    model.check_skins()
}

pub fn view<'a>(
    document: &'a Value,
    buffers: &'a [Vec<u8>],
    index: &Value,
) -> Result<&'a [u8], String> {
    let model = Model { document, buffers };
    model.view(model.item("bufferViews", index)?)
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

struct Model<'a> {
    document: &'a Value,
    buffers: &'a [Vec<u8>],
}

impl<'a> Model<'a> {
    fn list(&self, key: &str) -> &'a [Value] {
        items(self.document, key)
    }

    fn item(&self, list: &str, index: &Value) -> Result<&'a Value, String> {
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
            let sets = (0..).map(|set| &attributes[format!("TEXCOORD_{set}")]);
            let coordinates = sets
                .take_while(|accessor| !accessor.is_null())
                .map(|accessor| (accessor, "VEC2", &NORMALIZED[..]));
            let named = [
                (&attributes["POSITION"], "VEC3", &[FLOAT][..]),
                (&attributes["NORMAL"], "VEC3", &[FLOAT][..]),
                (&attributes["JOINTS_0"], "VEC4", &JOINTS[..]),
                (&attributes["WEIGHTS_0"], "VEC4", &NORMALIZED[..]),
                (&primitive["indices"], "SCALAR", &INDICES[..]),
            ];
            for (accessor, shape, components) in named.into_iter().chain(coordinates) {
                if !accessor.is_null() {
                    self.check_accessor(accessor, shape, components)
                        .map_err(|e| format!("accessor {accessor} {e}"))?;
                }
            }
        }
        Ok(())
    }

    fn check_skins(&self) -> Result<(), String> {
        for skin in self.list("skins") {
            let matrices = &skin["inverseBindMatrices"];
            if !matrices.is_null() {
                self.check_accessor(matrices, "MAT4", &[FLOAT])
                    .map_err(|e| format!("accessor {matrices} {e}"))?;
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

    fn view(&self, view: &Value) -> Result<&'a [u8], String> {
        let start = optional(view, "byteOffset", 0)?;
        let length = optional(view, "byteLength", 0)?;
        start
            .checked_add(length)
            .and_then(|end| {
                self.buffers
                    .get(position(&view["buffer"])?)?
                    .get(start..end)
            })
            .ok_or_else(|| "has a buffer view past the end of the file".to_string())
    }
}

pub fn items<'a>(value: &'a Value, key: &str) -> &'a [Value] {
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
        "MAT4" => 16,
        "VEC4" => 4,
        "VEC3" => 3,
        "VEC2" => 2,
        _ => 1,
    }
}

fn component_bytes(component: u64) -> usize {
    match component {
        BYTE => 1,
        SHORT => 2,
        _ => 4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::Mesh;
    use tickora_core::rng::Rng;

    const CUBE: &[u8] = include_bytes!("../../../../assets/gen/render_fixtures/meshes/cube.glb");
    const NEEDLE: &[u8] = include_bytes!("../../../../assets/gen/mine/meshes/generator_needle.glb");

    fn read(name: &str, bytes: &[u8]) -> Result<Mesh, String> {
        Mesh::from_glb(name, bytes)
    }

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
    fn a_file_written_again_reads_the_same() {
        for bytes in [CUBE, NEEDLE] {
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
        let edits: [(&str, Edit); 10] = [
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
