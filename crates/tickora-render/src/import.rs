mod check;
mod collision;
mod moving;

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

use base64::Engine;
use base64::alphabet::STANDARD;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use gltf::material::AlphaMode;
use gltf::mesh::Mode;
use gltf::texture::{Texture, TextureTransform};
use gltf::{Document, Material, Node, Semantic};
use percent_encoding::percent_decode_str;
use serde_json::Value;

pub use collision::{CollisionKind, CollisionPiece};

use crate::image::Image;
use crate::mesh::{
    Mesh, NormalMap, Primitive, gltf_direction_to_unreal, gltf_to_unreal, vertex_tangents,
};
use crate::skin::SkinnedMesh;
use crate::surface::{self, Material as Surface};
use crate::texture::Content;

const OWN_KIT: &str = "meshkit";

pub(crate) type Matrix = [[f32; 4]; 4];

pub type Fetch<'a> = &'a dyn Fn(&str) -> Result<Vec<u8>, String>;

const DATA_URI: GeneralPurpose = GeneralPurpose::new(
    &STANDARD,
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
);
const UNNAMED: &str = "unnamed";
const USED_EXTENSIONS: [&str; 2] = [
    "KHR_materials_pbrSpecularGlossiness",
    "KHR_texture_transform",
];
const SMALLEST_DIFFERENCE: f32 = 1e-4;
pub(crate) const IDENTITY: Matrix = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

#[derive(Clone, Debug, PartialEq)]
pub struct Imported {
    pub mesh: Mesh,
    pub pictures: BTreeMap<String, Arc<Image>>,
    pub materials: BTreeMap<String, Surface>,
    pub faults: Vec<String>,
    pub dropped: Vec<String>,
    pub collision: Vec<CollisionPiece>,
    pub both_sides: bool,
    pub moving: Option<SkinnedMesh>,
}

pub fn import(name: &str, bytes: &[u8], fetch: Fetch) -> Result<Imported, String> {
    let parts = check::split(bytes)?;
    let json = check::document(parts.json)?;
    let buffers = check::items(&json, "buffers")
        .iter()
        .map(|buffer| buffer_data(buffer, parts.blob, fetch))
        .collect::<Result<Vec<_>, String>>()?;
    check::check(&json, &buffers)?;
    let unreadable = |e: &dyn std::fmt::Display| format!("is not a readable glTF: {e}");
    let mut root = gltf::json::Root::from_slice(parts.json).map_err(|e| unreadable(&e))?;
    root.extensions_required.clear();
    let document = Document::from_json(root).map_err(|e| unreadable(&e))?;
    let mut reader = Reader {
        json: &json,
        buffers: &buffers,
        fetch,
        labels: BTreeMap::new(),
        images: BTreeMap::new(),
        pictures: BTreeMap::new(),
        materials: BTreeMap::new(),
        faults: Vec::new(),
        dropped: Vec::new(),
        collision: Vec::new(),
        both_sides: false,
    };
    let primitives = reader.scene(&document)?;
    let moving = reader.moving(name, &document);
    reader.look_for_the_rest(&document, moving.is_some());
    let finite = primitives.iter().all(|primitive| {
        let points = primitive.positions.iter().chain(&primitive.normals);
        points.flatten().all(|value| value.is_finite())
            && primitive
                .uvs
                .iter()
                .flatten()
                .all(|value| value.is_finite())
    }) && reader.collision.iter().all(CollisionPiece::is_finite);
    if !finite {
        return Err("holds a coordinate that is not a finite number".to_string());
    }
    Ok(Imported {
        mesh: Mesh {
            name: name.to_string(),
            primitives,
        },
        pictures: reader.pictures,
        materials: reader.materials,
        faults: reader.faults,
        dropped: reader.dropped,
        collision: reader.collision,
        both_sides: reader.both_sides,
        moving,
    })
}

fn buffer_data(buffer: &Value, blob: Option<&[u8]>, fetch: Fetch) -> Result<Vec<u8>, String> {
    let mut bytes = match buffer["uri"].as_str() {
        Some(uri) => linked(uri, fetch).map_err(|e| format!("needs its data: {e}"))?,
        None => blob
            .map(<[u8]>::to_vec)
            .ok_or("has no data beside its description")?,
    };
    let declared = buffer["byteLength"].as_u64().unwrap_or_default();
    if (bytes.len() as u64) < declared {
        return Err(format!(
            "has {} bytes of data where it declares {declared}",
            bytes.len()
        ));
    }
    bytes.truncate(declared as usize);
    Ok(bytes)
}

pub fn checker() -> Image {
    const SIDE: u32 = 16;
    const LOUD: [u8; 4] = [255, 0, 255, 255];
    const DARK: [u8; 4] = [16, 0, 16, 255];
    let pixels = (0..SIDE * SIDE).flat_map(|at| {
        let square = (at % SIDE) / 4 + (at / SIDE) / 4;
        if square.is_multiple_of(2) { LOUD } else { DARK }
    });
    Image {
        width: SIDE,
        height: SIDE,
        pixels: pixels.collect(),
    }
}

fn linked(uri: &str, fetch: Fetch) -> Result<Vec<u8>, String> {
    if let Some(data) = uri.strip_prefix("data:") {
        let (_, text) = data
            .split_once(";base64,")
            .ok_or("a data address in it is not base64")?;
        return DATA_URI
            .decode(text)
            .map_err(|e| format!("a data address in it is broken: {e}"));
    }
    let file = percent_decode_str(uri)
        .decode_utf8()
        .map_err(|_| format!("{uri:?} is not UTF-8"))?;
    let file = file.replace('\\', "/");
    fetch(file.strip_prefix("./").unwrap_or(&file))
}

pub(crate) fn multiply(a: &Matrix, b: &Matrix) -> Matrix {
    let mut out = [[0.0; 4]; 4];
    for (column, out_column) in out.iter_mut().enumerate() {
        for (row, cell) in out_column.iter_mut().enumerate() {
            *cell = (0..4).map(|k| a[k][row] * b[column][k]).sum();
        }
    }
    out
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(v: [f32; 3]) -> [f32; 3] {
    let length = v.iter().map(|v| v * v).sum::<f32>().sqrt();
    if length > 0.0 {
        v.map(|v| v / length)
    } else {
        v
    }
}

struct Motion {
    points: Matrix,
    normals: [[f32; 3]; 3],
    mirrored: bool,
}

impl Motion {
    fn new(m: Matrix) -> Motion {
        let axes = [0, 1, 2].map(|column| [m[column][0], m[column][1], m[column][2]]);
        let sizes = axes.map(|axis| dot(axis, axis));
        let largest = sizes[0].max(sizes[1]).max(sizes[2]);
        let slack = largest * SMALLEST_DIFFERENCE;
        let even = sizes.iter().all(|size| largest - size <= slack)
            && [(0, 1), (1, 2), (2, 0)]
                .iter()
                .all(|(a, b)| dot(axes[*a], axes[*b]).abs() <= slack);
        let upright = [
            cross(axes[1], axes[2]),
            cross(axes[2], axes[0]),
            cross(axes[0], axes[1]),
        ];
        let mirrored = dot(axes[0], upright[0]) < 0.0;
        let side = if mirrored { -1.0 } else { 1.0 };
        Motion {
            points: m,
            normals: if even {
                axes
            } else {
                upright.map(|axis| axis.map(|v| v * side))
            },
            mirrored,
        }
    }

    fn point(&self, p: [f32; 3]) -> [f32; 3] {
        let m = &self.points;
        [0, 1, 2].map(|row| m[0][row] * p[0] + m[1][row] * p[1] + m[2][row] * p[2] + m[3][row])
    }

    fn normal(&self, n: [f32; 3]) -> [f32; 3] {
        let m = &self.normals;
        unit([0, 1, 2].map(|row| m[0][row] * n[0] + m[1][row] * n[1] + m[2][row] * n[2]))
    }
}

struct Shape {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    sets: Vec<Vec<[f32; 2]>>,
    colors: Vec<[u8; 4]>,
    indices: Vec<u32>,
}

impl Shape {
    fn flat(self) -> Shape {
        let corner = |from: &[[f32; 3]]| -> Vec<[f32; 3]> {
            self.indices.iter().map(|at| from[*at as usize]).collect()
        };
        let positions = corner(&self.positions);
        let normals = positions
            .chunks_exact(3)
            .flat_map(|corners| {
                let [a, b, c] = [corners[0], corners[1], corners[2]];
                let edge = |to: [f32; 3]| [0, 1, 2].map(|i| to[i] - a[i]);
                [unit(cross(edge(b), edge(c))); 3]
            })
            .collect();
        let sets = self
            .sets
            .iter()
            .map(|set| self.indices.iter().map(|at| set[*at as usize]).collect())
            .collect();
        let colors = match self.colors.is_empty() {
            true => Vec::new(),
            false => (self.indices.iter())
                .map(|at| self.colors[*at as usize])
                .collect(),
        };
        Shape {
            normals,
            sets,
            colors,
            indices: (0..positions.len() as u32).collect(),
            positions,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Mapping {
    set: usize,
    offset: [f32; 2],
    rotation: f32,
    scale: [f32; 2],
}

impl Mapping {
    fn new(set: u32, transform: Option<TextureTransform>) -> Mapping {
        Mapping {
            set: transform
                .as_ref()
                .and_then(|t| t.tex_coord())
                .unwrap_or(set) as usize,
            offset: transform.as_ref().map_or([0.0; 2], |t| t.offset()),
            rotation: transform.as_ref().map_or(0.0, |t| t.rotation()),
            scale: transform.as_ref().map_or([1.0; 2], |t| t.scale()),
        }
    }

    fn is_plain(&self) -> bool {
        *self == Mapping::new(self.set as u32, None)
    }

    fn apply(&self, [u, v]: [f32; 2]) -> [f32; 2] {
        let (u, v) = (u * self.scale[0], v * self.scale[1]);
        let (sin, cos) = self.rotation.sin_cos();
        [
            cos * u + sin * v + self.offset[0],
            cos * v - sin * u + self.offset[1],
        ]
    }
}

struct Reader<'a> {
    json: &'a Value,
    buffers: &'a [Vec<u8>],
    fetch: Fetch<'a>,
    labels: BTreeMap<Option<usize>, String>,
    images: BTreeMap<(usize, u8), Result<Arc<Image>, String>>,
    pictures: BTreeMap<String, Arc<Image>>,
    materials: BTreeMap<String, Surface>,
    faults: Vec<String>,
    dropped: Vec<String>,
    collision: Vec<CollisionPiece>,
    both_sides: bool,
}

fn note(notes: &mut Vec<String>, text: impl Into<String>) {
    let text = text.into();
    if !notes.contains(&text) {
        notes.push(text);
    }
}

impl<'a> Reader<'a> {
    fn data(&self, buffer: &gltf::Buffer) -> Option<&'a [u8]> {
        self.buffers.get(buffer.index()).map(Vec::as_slice)
    }

    fn scene(&mut self, document: &Document) -> Result<Vec<Primitive>, String> {
        let scene = document
            .default_scene()
            .or_else(|| document.scenes().next())
            .ok_or("the file has no scene")?;
        let mut places: Vec<Matrix> = vec![IDENTITY; document.nodes().len()];
        let mut found: Vec<Node> = Vec::new();
        let mut stack: Vec<(Node, Matrix)> = scene.nodes().map(|node| (node, IDENTITY)).collect();
        while let Some((node, parent)) = stack.pop() {
            let place = multiply(&parent, &node.transform().matrix());
            places[node.index()] = place;
            stack.extend(node.children().map(|child| (child, place)));
            found.push(node);
        }
        let mut primitives = Vec::new();
        for node in found {
            let Some(mesh) = node.mesh() else { continue };
            if let Some(kind) = node.name().and_then(CollisionKind::of) {
                let piece = self.collision_piece(kind, &node, &mesh, &places[node.index()])?;
                self.collision.push(piece);
                continue;
            }
            let bones = node.skin().map(|skin| self.bones(&skin, &places));
            for primitive in mesh.primitives() {
                let place = &places[node.index()];
                primitives.extend(self.primitive(&primitive, place, bones.as_deref())?);
            }
        }
        primitives.sort_by(|a, b| a.material.cmp(&b.material));
        self.collision.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(primitives)
    }

    fn collision_piece(
        &self,
        kind: CollisionKind,
        node: &Node,
        mesh: &gltf::Mesh,
        place: &Matrix,
    ) -> Result<CollisionPiece, String> {
        let name = node.name().unwrap_or(UNNAMED);
        let mut points: Vec<[f32; 3]> = Vec::new();
        for primitive in mesh.primitives() {
            let reader = primitive.reader(|buffer| self.data(&buffer));
            points.extend(reader.read_positions().into_iter().flatten());
        }
        CollisionPiece::new(name, kind, &points, &Motion::new(*place))
            .ok_or_else(|| format!("the collision shape {name:?} has no corners"))
    }

    fn bones(&self, skin: &gltf::Skin, places: &[Matrix]) -> Vec<Matrix> {
        let reader = skin.reader(|buffer| self.data(&buffer));
        let mut undo = reader
            .read_inverse_bind_matrices()
            .into_iter()
            .flatten()
            .collect::<Vec<Matrix>>()
            .into_iter();
        skin.joints()
            .map(|joint| {
                let undone = undo.next().unwrap_or(IDENTITY);
                multiply(&places[joint.index()], &undone)
            })
            .collect()
    }

    fn look_for_the_rest(&mut self, document: &Document, moves: bool) {
        let dropped = &mut self.dropped;
        if !moves && document.skins().len() > 0 {
            note(
                dropped,
                "has a skeleton, which is not used; the model stands still in the pose it was saved in",
            );
        }
        match document.animations().len() {
            _ if moves => {}
            0 => {}
            1 => note(dropped, "has an animation, which is not played"),
            count => note(
                dropped,
                format!("has {count} animations, which are not played"),
            ),
        }
        if document.cameras().len() > 0 {
            note(dropped, "has a camera, which is not used");
        }
        for name in document.extensions_used() {
            match name {
                "KHR_lights_punctual" => note(dropped, "has lights, which are not used"),
                _ if USED_EXTENSIONS.contains(&name) => {}
                _ => note(dropped, format!("uses {name}, which is not shown")),
            }
        }
    }

    fn label(&mut self, material: &Material) -> String {
        if let Some(known) = self.labels.get(&material.index()) {
            return known.clone();
        }
        let name = material.name().unwrap_or(UNNAMED);
        let taken = |label: &String| self.labels.values().any(|known| known == label);
        let label = std::iter::once(name.to_string())
            .chain((2..).map(|number| format!("{name} {number}")))
            .find(|label| !taken(label))
            .unwrap_or_default();
        self.labels.insert(material.index(), label.clone());
        label
    }

    fn primitive(
        &mut self,
        primitive: &gltf::Primitive,
        place: &Matrix,
        bones: Option<&[Matrix]>,
    ) -> Result<Option<Primitive>, String> {
        let material = primitive.material();
        let label = self.label(&material);
        if primitive.morph_targets().next().is_some() {
            note(
                &mut self.dropped,
                "has morph targets, which are not used; the model keeps its first shape",
            );
        }
        if primitive
            .attributes()
            .any(|(meaning, _)| matches!(meaning, Semantic::Colors(1..)))
        {
            note(
                &mut self.dropped,
                "has more than one set of colours painted on its corners; only the first is shown",
            );
        }
        let Some(shape) = self.shape(primitive, place, bones, &label)? else {
            return Ok(None);
        };
        self.both_sides |= material.double_sided();
        self.look_for_what_is_not_drawn(&material, &label);
        let gloss = material.pbr_specular_glossiness();
        let metal = material.pbr_metallic_roughness();
        let (color, factor) = match &gloss {
            Some(gloss) => (gloss.diffuse_texture(), gloss.diffuse_factor()),
            None => (metal.base_color_texture(), metal.base_color_factor()),
        };
        let color_mapping = color
            .as_ref()
            .map(|info| Mapping::new(info.tex_coord(), info.texture_transform()));
        if let Some(info) = &color
            && !self.pictures.contains_key(&label)
        {
            let picture = self
                .picture(&info.texture(), Content::Colour)
                .unwrap_or_else(|reason| {
                    note(
                        &mut self.faults,
                        format!("material {label:?}: its colour picture {reason}"),
                    );
                    Arc::new(checker())
                });
            self.pictures.insert(label.clone(), picture);
        }
        let bump = material.normal_texture();
        let bump_mapping = bump
            .as_ref()
            .map(|bump| Mapping::new(bump.tex_coord(), None));
        let mapping = color_mapping.or(bump_mapping);
        let uvs = match mapping {
            Some(mapping) => match shape.sets.get(mapping.set) {
                Some(set) if mapping.is_plain() => set.clone(),
                Some(set) => set.iter().map(|uv| mapping.apply(*uv)).collect(),
                None => vec![[0.0, 0.0]; shape.positions.len()],
            },
            None => match shape.sets.first() {
                Some(set) => set.clone(),
                None => vec![[0.0, 0.0]; shape.positions.len()],
            },
        };
        self.surface_of(&material, &label, mapping.map(|mapping| mapping.set));
        let mut normal_map = None;
        if let Some(bump) = bump {
            if bump_mapping.map(|own| own.set) != mapping.map(|shared| shared.set) {
                note(
                    &mut self.dropped,
                    format!(
                        "material {label:?} lays its normal map out in another way than its colour; the normal map is not used"
                    ),
                );
            } else {
                match self.picture(&bump.texture(), Content::Normal) {
                    Ok(image) => {
                        normal_map = Some(NormalMap {
                            image,
                            scale: bump.scale(),
                            tangents: vertex_tangents(
                                &shape.positions,
                                &shape.normals,
                                &uvs,
                                &shape.indices,
                            ),
                        });
                    }
                    Err(reason) => note(
                        &mut self.faults,
                        format!("material {label:?}: its normal map {reason}"),
                    ),
                }
            }
        }
        Ok(Some(Primitive {
            material: label,
            base_color: factor,
            positions: shape.positions,
            normals: shape.normals,
            uvs,
            colors: shape.colors,
            indices: shape.indices,
            normal_map,
        }))
    }

    fn look_for_what_is_not_drawn(&mut self, material: &Material, label: &str) {
        let mut missing = Vec::new();
        let gloss = material.pbr_specular_glossiness();
        if gloss.is_some_and(|gloss| gloss.specular_glossiness_texture().is_some()) {
            missing.push("its picture of shine and gloss");
        }
        if !missing.is_empty() {
            note(
                &mut self.dropped,
                format!("material {label:?} is drawn without {}", missing.join(", ")),
            );
        }
    }

    fn surface_of(&mut self, material: &Material, label: &str, set: Option<usize>) {
        let Some(index) = material.index() else {
            return;
        };
        if self.materials.contains_key(label) {
            return;
        }
        let numbers = &self.json["materials"][index]["pbrMetallicRoughness"];
        let has_numbers = self.json["asset"]["generator"] != OWN_KIT
            && (numbers.get("metallicFactor").is_some()
                || numbers.get("roughnessFactor").is_some());
        let metal = material.pbr_metallic_roughness();
        let gloss = material.pbr_specular_glossiness();
        let laid_out = |reader: &mut Self, own: u32, what: &str| {
            let same = set.is_none_or(|set| set == own as usize);
            if !same {
                note(
                    &mut reader.dropped,
                    format!(
                        "material {label:?} lays {what} out in another way than its colour; it is not used"
                    ),
                );
            }
            same
        };
        let read = |reader: &mut Self, texture: &Texture, content: Content, what: &str| match reader
            .picture(texture, content)
        {
            Ok(image) => Some(image),
            Err(reason) => {
                note(
                    &mut reader.faults,
                    format!("material {label:?}: {what} {reason}"),
                );
                None
            }
        };
        let rough_picture = metal
            .metallic_roughness_texture()
            .filter(|_| gloss.is_none())
            .filter(|info| laid_out(self, info.tex_coord(), "its picture of metal and roughness"))
            .and_then(|info| {
                read(
                    self,
                    &info.texture(),
                    Content::Data,
                    "its picture of metal and roughness",
                )
            });
        let told = gloss.is_some() || has_numbers || rough_picture.is_some();
        let mut found = match &gloss {
            Some(gloss) => {
                let strongest = gloss.specular_factor().into_iter().fold(0.0f32, f32::max);
                Surface::surface(0.0, 1.0 - gloss.glossiness_factor().clamp(0.0, 1.0))
                    .shining((strongest / 0.16).sqrt().min(1.0))
            }
            None if told => Surface::surface(
                metal.metallic_factor().clamp(0.0, 1.0),
                metal.roughness_factor().clamp(0.0, 1.0),
            ),
            None => Surface::MATTE,
        };
        let corners_picture = material
            .occlusion_texture()
            .filter(|info| laid_out(self, info.tex_coord(), "its picture of shaded corners"))
            .and_then(|info| {
                found.corners = info.strength().clamp(0.0, 1.0);
                read(
                    self,
                    &info.texture(),
                    Content::Data,
                    "its picture of shaded corners",
                )
            });
        let joined =
            surface::join_surface_pictures(corners_picture.as_deref(), rough_picture.as_deref());
        let mut says = told;
        if let Some(joined) = joined {
            says = true;
            found.shading = surface::Shading::New;
            self.pictures
                .insert(surface::surface_picture_name(label), Arc::new(joined));
        }
        let glow = material.emissive_factor();
        if glow != [0.0; 3] {
            says = true;
            let named = material.emissive_texture();
            let has_picture = named.is_some();
            let picture = named
                .filter(|info| laid_out(self, info.tex_coord(), "its picture of glow"))
                .and_then(|info| {
                    read(
                        self,
                        &info.texture(),
                        Content::Colour,
                        "its picture of glow",
                    )
                });
            if picture.is_some() || !has_picture {
                found.glow = glow.map(|channel| channel.max(0.0));
            }
            if let Some(picture) = picture {
                self.pictures
                    .insert(surface::glow_picture_name(label), picture);
            }
        }
        if material.alpha_mode() == AlphaMode::Mask {
            says = true;
            found = found.cut_out(material.alpha_cutoff().unwrap_or(0.5).clamp(0.0, 1.0));
        }
        if material.alpha_mode() == AlphaMode::Blend {
            let hides = match &gloss {
                Some(gloss) => gloss.diffuse_factor()[3],
                None => metal.base_color_factor()[3],
            };
            let has_clear_parts = self.pictures.get(label).is_some_and(|picture| {
                let mut texels = picture.pixels.chunks_exact(4);
                texels.any(|texel| texel[3] < u8::MAX)
            });
            if hides < 1.0 || has_clear_parts {
                says = true;
                found = Surface {
                    drawn: surface::Drawn::Glass,
                    shading: surface::Shading::New,
                    clear: 1.0 - hides.clamp(0.0, 1.0),
                    rough: if told {
                        found.rough
                    } else {
                        surface::GLASS_ROUGH as f32
                    },
                    ..found
                };
            }
        }
        if says {
            self.materials.insert(label.to_string(), found);
        }
    }

    fn shape(
        &mut self,
        primitive: &gltf::Primitive,
        place: &Matrix,
        bones: Option<&[Matrix]>,
        label: &str,
    ) -> Result<Option<Shape>, String> {
        let reader = primitive.reader(|buffer| self.data(&buffer));
        let points: Vec<[f32; 3]> = reader
            .read_positions()
            .ok_or_else(|| format!("primitive {label:?} has no POSITION"))?
            .collect();
        let normals: Option<Vec<[f32; 3]>> = reader.read_normals().map(Iterator::collect);
        let sets: Vec<Vec<[f32; 2]>> = (0..)
            .map_while(|set| reader.read_tex_coords(set))
            .map(|set| set.into_f32().collect())
            .collect();
        let colors: Vec<[u8; 4]> = reader
            .read_colors(0)
            .map(|colors| colors.into_rgba_u8().collect())
            .unwrap_or_default();
        let listed: Vec<u32> = match reader.read_indices() {
            Some(indices) => indices.into_u32().collect(),
            None => (0..points.len() as u32).collect(),
        };
        let same = |count: usize| count == points.len();
        if !normals.as_ref().is_none_or(|normals| same(normals.len()))
            || !sets.iter().all(|set| same(set.len()))
            || !(colors.is_empty() || same(colors.len()))
        {
            return Err(format!("primitive {label:?}: attribute counts differ"));
        }
        if listed.iter().any(|&index| index as usize >= points.len()) {
            return Err(format!(
                "primitive {label:?}: its triangles name corners it does not have"
            ));
        }
        let Some(mut indices) = triangles(primitive.mode(), listed) else {
            note(
                &mut self.dropped,
                "has points or lines, which are not drawn; only triangles are",
            );
            return Ok(None);
        };
        let motions = self.motions(primitive, bones, points.len());
        let still = Motion::new(*place);
        let motion = |at: usize| motions.as_ref().map_or(&still, |motions| &motions[at]);
        let positions = points
            .iter()
            .enumerate()
            .map(|(at, point)| gltf_to_unreal(motion(at).point(*point)))
            .collect();
        for triangle in indices.chunks_exact_mut(3) {
            if !motion(triangle[0] as usize).mirrored {
                triangle.swap(1, 2);
            }
        }
        let shape = Shape {
            positions,
            normals: normals
                .iter()
                .flatten()
                .enumerate()
                .map(|(at, normal)| gltf_direction_to_unreal(motion(at).normal(*normal)))
                .collect(),
            sets,
            colors,
            indices,
        };
        Ok(Some(if normals.is_some() {
            shape
        } else {
            shape.flat()
        }))
    }

    fn motions(
        &self,
        primitive: &gltf::Primitive,
        bones: Option<&[Matrix]>,
        count: usize,
    ) -> Option<Vec<Motion>> {
        let bones = bones?;
        let reader = primitive.reader(|buffer| self.data(&buffer));
        let joints = reader.read_joints(0)?.into_u16();
        let weights = reader.read_weights(0)?.into_f32();
        let motions: Vec<Motion> = joints
            .zip(weights)
            .map(|(joints, weights)| {
                let held: f32 = weights.iter().sum();
                let mut blend = [[0.0; 4]; 4];
                for (joint, weight) in joints.into_iter().zip(weights) {
                    let bone = bones.get(usize::from(joint)).unwrap_or(&IDENTITY);
                    for (into, from) in blend.iter_mut().flatten().zip(bone.iter().flatten()) {
                        *into += from * weight / held;
                    }
                }
                Motion::new(if held > 0.0 { blend } else { IDENTITY })
            })
            .collect();
        (motions.len() == count).then_some(motions)
    }

    fn picture(&mut self, texture: &Texture, content: Content) -> Result<Arc<Image>, String> {
        let source = self.json["textures"][texture.index()]["source"]
            .as_u64()
            .ok_or("is of a kind that is not read; save it as PNG or JPEG")?
            as usize;
        let key = (source, content as u8);
        if let Some(known) = self.images.get(&key) {
            return known.clone();
        }
        let read = self.bytes_of(source).and_then(|bytes| {
            let image = Image::read(&bytes)?;
            let before = [image.width, image.height];
            let fitted = image.fitted(content);
            if [fitted.width, fitted.height] != before {
                note(
                    &mut self.dropped,
                    format!(
                        "has a picture of {}x{} pixels, which is made smaller, {}x{}",
                        before[0], before[1], fitted.width, fitted.height
                    ),
                );
            }
            Ok(Arc::new(fitted))
        });
        self.images.insert(key, read.clone());
        read
    }

    fn bytes_of(&self, source: usize) -> Result<Cow<'a, [u8]>, String> {
        let image = &self.json["images"][source];
        if let Some(uri) = image["uri"].as_str() {
            return linked(uri, self.fetch).map(Cow::Owned);
        }
        check::view(self.json, self.buffers, &image["bufferView"]).map(Cow::Borrowed)
    }
}

fn triangles(mode: Mode, mut listed: Vec<u32>) -> Option<Vec<u32>> {
    match mode {
        Mode::Triangles => {
            listed.truncate(listed.len() / 3 * 3);
            Some(listed)
        }
        Mode::TriangleStrip => Some(
            listed
                .windows(3)
                .enumerate()
                .flat_map(|(at, corners)| match at % 2 {
                    0 => [corners[0], corners[1], corners[2]],
                    _ => [corners[1], corners[0], corners[2]],
                })
                .collect(),
        ),
        Mode::TriangleFan => {
            let (first, rest) = listed.split_first()?;
            let pairs = rest.windows(2);
            Some(pairs.flat_map(|pair| [*first, pair[0], pair[1]]).collect())
        }
        Mode::Points | Mode::Lines | Mode::LineLoop | Mode::LineStrip => None,
    }
}
