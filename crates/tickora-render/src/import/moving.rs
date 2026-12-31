use gltf::Document;

use super::{CollisionKind, IDENTITY, Reader, note};
use crate::mesh::{Mesh, Primitive};
use crate::skin::{
    Influence, Joint, SkinnedMesh, read_bones, read_clip, read_influences, read_joints,
};

type Part = (Primitive, Vec<Influence>);

impl Reader<'_> {
    pub(super) fn moving(&mut self, name: &str, document: &Document) -> Option<SkinnedMesh> {
        if document.animations().len() == 0 {
            return None;
        }
        match self.with_its_bones(name, document) {
            Ok(moving) => Some(moving),
            Err(reason) => {
                let reason = format!("has animations, which are not played: {reason}");
                note(&mut self.dropped, reason);
                None
            }
        }
    }

    fn with_its_bones(&mut self, name: &str, document: &Document) -> Result<SkinnedMesh, String> {
        let all = self.buffers;
        let buffers: Vec<&[u8]> = all.iter().map(Vec::as_slice).collect();
        let (bones, places) = read_bones(document, self.reading)?;
        let clips = document
            .animations()
            .map(|animation| read_clip(&animation, &buffers, &places))
            .collect::<Result<Vec<_>, String>>()?;
        let mut joints: Vec<Joint> = Vec::new();
        let mut parts: Vec<Part> = Vec::new();
        for node in document.nodes() {
            let (Some(mesh), Some(&bone)) = (node.mesh(), places.get(&node.index())) else {
                continue;
            };
            if node.name().and_then(CollisionKind::of).is_some() {
                continue;
            }
            let first = u16::try_from(joints.len()).map_err(|_| "it has too many bones")?;
            let own = match node.skin() {
                Some(skin) => read_joints(&skin, &buffers, &places)?,
                None => vec![Joint {
                    bone,
                    unbind: IDENTITY,
                }],
            };
            for primitive in mesh.primitives() {
                let Some(part) = self.primitive(&primitive, &IDENTITY, None)? else {
                    continue;
                };
                let held = if node.skin().is_some() {
                    let held = read_influences(&primitive, &buffers, own.len())?;
                    held.into_iter().map(|one| one.after(first)).collect()
                } else {
                    vec![Influence::whole(first); part.positions.len()]
                };
                if held.len() != part.positions.len() {
                    return Err("a part with bones has no normals; save it with them".to_string());
                }
                parts.push((part, held));
            }
            joints.extend(own);
        }
        parts.sort_by(|(one, _), (other, _)| one.material.cmp(&other.material));
        let (primitives, influences) = parts.into_iter().unzip();
        Ok(SkinnedMesh {
            mesh: Mesh {
                name: name.to_string(),
                primitives,
            },
            influences,
            bones,
            joints,
            clips,
        })
    }
}
