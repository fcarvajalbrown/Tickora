use crate::ambient::{Irradiance, Probe, ProbeBox};
use crate::math::Vec3;

pub const MAX_PROBE_SETS: usize = 256;
pub const MAX_SET_NAME: usize = 96;
pub const FORMAT_VERSION: u32 = 2;

const MAGIC: &[u8; 4] = b"TKPR";
const BOX_VALUES: usize = 10;
const FADES_OVER: f64 = 0.1;

#[derive(Clone, Debug, PartialEq)]
pub struct ProbeSet {
    pub name: String,
    pub lights: Vec<Irradiance>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProbeField {
    input_hash: u64,
    boxes: Vec<ProbeBox>,
    sets: Vec<ProbeSet>,
}

struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], String> {
        if count > self.rest.len() {
            return Err("probe file ends too early".to_string());
        }
        let (taken, rest) = self.rest.split_at(count);
        self.rest = rest;
        Ok(taken)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let mut bytes = [0; N];
        bytes.copy_from_slice(self.take(N)?);
        Ok(bytes)
    }

    fn count(&mut self) -> Result<usize, String> {
        Ok(u32::from_le_bytes(self.array()?) as usize)
    }

    fn floats<const N: usize>(&mut self) -> Result<[f32; N], String> {
        let mut values = [0.0; N];
        for value in &mut values {
            *value = f32::from_le_bytes(self.array()?);
        }
        Ok(values)
    }
}

fn distance_to(bounds: &ProbeBox, eye: Vec3) -> f64 {
    let outside = [0, 1, 2].map(|axis| {
        let away = (eye[axis] - f64::from(bounds.centre[axis])).abs();
        (away - f64::from(bounds.half[axis])).max(0.0)
    });
    outside.iter().map(|side| side * side).sum::<f64>().sqrt()
}

impl ProbeField {
    pub fn new(input_hash: u64, boxes: Vec<ProbeBox>, sets: Vec<ProbeSet>) -> Result<Self, String> {
        for (index, bounds) in boxes.iter().enumerate() {
            bounds.check().map_err(|e| format!("probe {index}: {e}"))?;
        }
        if sets.is_empty() || sets.len() > MAX_PROBE_SETS {
            return Err(format!(
                "{} probe sets; a file holds from 1 to {MAX_PROBE_SETS}",
                sets.len()
            ));
        }
        for (index, set) in sets.iter().enumerate() {
            let name = &set.name;
            if name.is_empty() || name.len() > MAX_SET_NAME {
                return Err(format!(
                    "probe set name {name:?} must have from 1 to {MAX_SET_NAME} bytes"
                ));
            }
            if sets[..index].iter().any(|other| other.name == *name) {
                return Err(format!("two probe sets are named {name:?}"));
            }
            if set.lights.len() != boxes.len() {
                return Err(format!(
                    "probe set {name:?} has {} lights for {} probes",
                    set.lights.len(),
                    boxes.len()
                ));
            }
            if !set.lights.iter().all(Irradiance::is_finite) {
                return Err(format!("probe set {name:?} has a light that is not finite"));
            }
        }
        Ok(ProbeField {
            input_hash,
            boxes,
            sets,
        })
    }

    pub fn read(bytes: &[u8]) -> Result<Self, String> {
        let mut reader = Reader { rest: bytes };
        if &reader.array::<4>()? != MAGIC {
            return Err("not a probe file".to_string());
        }
        let version = u32::from_le_bytes(reader.array()?);
        if version != FORMAT_VERSION {
            return Err(format!(
                "probe file version {version}; this build reads version {FORMAT_VERSION}"
            ));
        }
        let input_hash = u64::from_le_bytes(reader.array()?);
        let probe_count = reader.count()?;
        let set_count = reader.count()?;
        if set_count > MAX_PROBE_SETS {
            return Err(format!(
                "{set_count} probe sets; a file holds from 1 to {MAX_PROBE_SETS}"
            ));
        }
        let mut names = Vec::with_capacity(set_count);
        for _ in 0..set_count {
            let length = reader.count()?;
            let name = std::str::from_utf8(reader.take(length)?)
                .map_err(|e| format!("probe set name is not text: {e}"))?;
            names.push(name.to_string());
        }
        if (reader.rest.len() / (BOX_VALUES * 4)) < probe_count {
            return Err("probe file ends too early".to_string());
        }
        let mut boxes = Vec::with_capacity(probe_count);
        for _ in 0..probe_count {
            let [cx, cy, cz, hx, hy, hz, bevel, ox, oy, oz] = reader.floats::<BOX_VALUES>()?;
            boxes.push(ProbeBox {
                centre: [cx, cy, cz],
                half: [hx, hy, hz],
                bevel,
                probe_offset: [ox, oy, oz],
            });
        }
        let mut sets = Vec::with_capacity(set_count);
        for name in names {
            let lit = reader.count()?;
            if lit > probe_count {
                return Err(format!(
                    "probe set {name:?} lights {lit} probes of {probe_count}"
                ));
            }
            let mut lights = vec![Irradiance::default(); probe_count];
            let mut next = 0;
            for _ in 0..lit {
                let probe = reader.count()?;
                if probe < next || probe >= probe_count {
                    return Err(format!(
                        "probe set {name:?} names probe {probe} out of order"
                    ));
                }
                next = probe + 1;
                for term in &mut lights[probe].0 {
                    *term = reader.floats()?;
                }
                if lights[probe] == Irradiance::default() {
                    return Err(format!("probe set {name:?} stores a dark probe {probe}"));
                }
            }
            sets.push(ProbeSet { name, lights });
        }
        if !reader.rest.is_empty() {
            return Err(format!(
                "probe file has {} bytes after its last set",
                reader.rest.len()
            ));
        }
        ProbeField::new(input_hash, boxes, sets)
    }

    pub fn write(&self) -> Vec<u8> {
        let mut bytes = MAGIC.to_vec();
        bytes.extend(FORMAT_VERSION.to_le_bytes());
        bytes.extend(self.input_hash.to_le_bytes());
        bytes.extend((self.boxes.len() as u32).to_le_bytes());
        bytes.extend((self.sets.len() as u32).to_le_bytes());
        for set in &self.sets {
            bytes.extend((set.name.len() as u32).to_le_bytes());
            bytes.extend(set.name.as_bytes());
        }
        for bounds in &self.boxes {
            let values = bounds.centre.iter().chain(&bounds.half);
            let values = values.chain([&bounds.bevel]).chain(&bounds.probe_offset);
            bytes.extend(values.flat_map(|v| v.to_le_bytes()));
        }
        for set in &self.sets {
            let dark = Irradiance::default();
            let lit = set
                .lights
                .iter()
                .enumerate()
                .filter(|(_, light)| **light != dark);
            let count = lit.clone().count() as u32;
            bytes.extend(count.to_le_bytes());
            for (probe, light) in lit {
                bytes.extend((probe as u32).to_le_bytes());
                bytes.extend(light.0.as_flattened().iter().flat_map(|v| v.to_le_bytes()));
            }
        }
        bytes
    }

    pub fn len(&self) -> usize {
        self.boxes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.boxes.is_empty()
    }

    pub fn input_hash(&self) -> u64 {
        self.input_hash
    }

    pub fn boxes(&self) -> &[ProbeBox] {
        &self.boxes
    }

    pub fn set_names(&self) -> impl Iterator<Item = &str> {
        self.sets.iter().map(|set| set.name.as_str())
    }

    pub fn set_index(&self, name: &str) -> Option<usize> {
        self.sets.iter().position(|set| set.name == name)
    }

    pub fn lit(&self, index: usize, levels: &[(usize, f32)]) -> Probe {
        let mut light = Irradiance::default();
        for &(set, level) in levels {
            let terms = light.0.as_flattened_mut();
            let stored = self.sets[set].lights[index].0.as_flattened();
            for (sum, value) in terms.iter_mut().zip(stored) {
                *sum += value * level;
            }
        }
        Probe {
            bounds: self.boxes[index],
            light,
        }
    }

    pub fn near(&self, eye: Vec3, levels: &[(usize, f32)], most: usize) -> Vec<Probe> {
        if self.boxes.len() <= most {
            return (0..self.boxes.len())
                .map(|index| self.lit(index, levels))
                .collect();
        }
        let mut found: Vec<(f64, usize)> = self
            .boxes
            .iter()
            .enumerate()
            .map(|(index, bounds)| (distance_to(bounds, eye), index))
            .collect();
        found.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let reach = found[most].0;
        found.truncate(most);
        found.sort_by_key(|(_, index)| *index);
        found
            .into_iter()
            .map(|(away, index)| {
                let left = (reach - away) / (reach * FADES_OVER).max(f64::MIN_POSITIVE);
                let share = left.clamp(0.0, 1.0) as f32;
                let mut probe = self.lit(index, levels);
                for value in probe.light.0.as_flattened_mut() {
                    *value *= share;
                }
                probe
            })
            .collect()
    }

    pub fn without_faint(mut self, below: f32) -> Self {
        for light in self.sets.iter_mut().flat_map(|set| &mut set.lights) {
            if light.0.as_flattened().iter().all(|v| v.abs() < below) {
                *light = Irradiance::default();
            }
        }
        self
    }

    pub fn probe(&self, index: usize, levels: &[(&str, f32)]) -> Result<Probe, String> {
        let bounds = *self
            .boxes
            .get(index)
            .ok_or_else(|| format!("no probe {index}; there are {}", self.boxes.len()))?;
        let mut light = Irradiance::default();
        for (name, level) in levels {
            if !(level.is_finite() && *level >= 0.0) {
                return Err(format!(
                    "probe set {name:?} level must be finite and at least 0"
                ));
            }
            let set = self
                .sets
                .iter()
                .find(|set| set.name == *name)
                .ok_or_else(|| format!("no probe set named {name:?}"))?;
            let terms = light.0.as_flattened_mut();
            for (sum, value) in terms.iter_mut().zip(set.lights[index].0.as_flattened()) {
                *sum += value * level;
            }
        }
        Ok(Probe { bounds, light })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field() -> ProbeField {
        let boxes = (0..3)
            .map(|index| ProbeBox {
                probe_offset: [0.0, 5.0, -10.0],
                ..ProbeBox::new([index as f32 * 300.0, 1.0, 2.0], [225.0; 3], 150.0)
            })
            .collect();
        let set = |name: &str, scale: f32| ProbeSet {
            name: name.to_string(),
            lights: (0..3)
                .map(|probe| {
                    let mut light = Irradiance::default();
                    for (at, value) in light.0.as_flattened_mut().iter_mut().enumerate() {
                        *value = (probe * 27 + at) as f32 * scale;
                    }
                    light
                })
                .collect(),
        };
        ProbeField::new(77, boxes, vec![set("lamps", 0.25), set("fires", 2.0)]).unwrap()
    }

    #[test]
    fn a_written_file_reads_back_the_same() {
        let field = field();
        let bytes = field.write();
        assert_eq!(bytes.len(), 24 + 2 * 9 + 3 * 40 + 2 * 4 + 6 * 112);
        let back = ProbeField::read(&bytes).unwrap();
        assert_eq!(back, field);
        assert_eq!(back.input_hash(), 77);
        assert_eq!(back.len(), 3);
        assert_eq!(back.set_names().collect::<Vec<_>>(), ["lamps", "fires"]);
        assert_eq!(back.write(), bytes);
    }

    #[test]
    fn sets_add_up_by_level() {
        let field = field();
        let at = |levels: &[(&str, f32)]| field.probe(1, levels).unwrap().light.0[2][1];
        let place = 27.0 + 7.0;
        assert_eq!(at(&[]), 0.0);
        assert_eq!(at(&[("lamps", 1.0)]), place * 0.25);
        assert_eq!(at(&[("lamps", 0.5), ("fires", 1.0)]), place * 2.125);
        assert_eq!(field.probe(1, &[]).unwrap().bounds, field.boxes()[1]);
        assert!(field.probe(3, &[]).is_err());
        assert!(field.probe(0, &[("sun", 1.0)]).is_err());
        assert!(field.probe(0, &[("lamps", -0.5)]).is_err());
        assert!(field.probe(0, &[("lamps", f32::NAN)]).is_err());
    }

    #[test]
    fn a_damaged_file_is_an_error() {
        let good = field().write();
        for length in 0..good.len() {
            assert!(ProbeField::read(&good[..length]).is_err(), "{length}");
        }
        assert!(ProbeField::read(&[good.clone(), vec![0]].concat()).is_err());
        let changed = |at: usize, bytes: &[u8]| {
            let mut file = good.clone();
            file[at..at + bytes.len()].copy_from_slice(bytes);
            ProbeField::read(&file)
        };
        assert!(changed(0, b"X").is_err());
        assert!(
            changed(4, &3_u32.to_le_bytes())
                .unwrap_err()
                .contains("version 3")
        );
        assert!(changed(16, &u32::MAX.to_le_bytes()).is_err());
        assert!(changed(20, &u32::MAX.to_le_bytes()).is_err());
        assert!(changed(24, &u32::MAX.to_le_bytes()).is_err());
        assert!(changed(28, &[0xff]).is_err());
        assert!(changed(42, &f32::NAN.to_le_bytes()).is_err());
        assert!(changed(good.len() - 4, &f32::INFINITY.to_le_bytes()).is_err());
    }

    #[test]
    fn a_field_needs_named_sets_that_fit_its_boxes() {
        let boxes = vec![ProbeBox::new([0.0; 3], [100.0; 3], 10.0)];
        let set = |name: &str, count: usize| ProbeSet {
            name: name.to_string(),
            lights: vec![Irradiance::default(); count],
        };
        let made = |sets: Vec<ProbeSet>| ProbeField::new(0, boxes.clone(), sets);
        assert!(made(vec![set("a", 1)]).is_ok());
        assert!(made(vec![]).is_err());
        assert!(made(vec![set("a", 2)]).is_err());
        assert!(made(vec![set("", 1)]).is_err());
        assert!(made(vec![set("a", 1), set("a", 1)]).is_err());
        let many = |count: usize| (0..count).map(|n| set(&format!("s{n}"), 1)).collect();
        assert!(made(many(MAX_PROBE_SETS)).is_ok());
        assert!(made(many(MAX_PROBE_SETS + 1)).is_err());
    }

    #[test]
    fn dark_probes_take_no_room_and_faint_ones_can_be_dropped() {
        let boxes = vec![ProbeBox::new([0.0; 3], [100.0; 3], 10.0); 4];
        let lights = [0.0, 0.5, 0.000_01, 0.0].map(|v| Irradiance::flat([v, 0.0, 0.0]));
        let set = ProbeSet {
            name: "a".to_string(),
            lights: lights.to_vec(),
        };
        let field = ProbeField::new(1, boxes, vec![set]).unwrap();
        let bytes = field.write();
        assert_eq!(bytes.len(), 24 + 5 + 4 * 40 + 4 + 2 * 112);
        assert_eq!(ProbeField::read(&bytes).unwrap(), field);
        let kept = field.without_faint(0.000_02);
        assert_eq!(kept.write().len(), bytes.len() - 112);
        assert_eq!(kept.lit(1, &[(0, 2.0)]).light.0[0], [1.0, 0.0, 0.0]);
        assert_eq!(kept.lit(2, &[(0, 2.0)]).light, Irradiance::default());
        assert_eq!(kept.set_index("a"), Some(0));
        assert_eq!(kept.set_index("b"), None);
    }

    #[test]
    fn the_nearest_boxes_are_taken_and_the_farthest_of_them_fade() {
        let boxes: Vec<ProbeBox> = (0..10)
            .map(|index| ProbeBox::new([index as f32 * 100.0, 0.0, 0.0], [50.0; 3], 10.0))
            .collect();
        let set = ProbeSet {
            name: "a".to_string(),
            lights: vec![Irradiance::flat([1.0; 3]); 10],
        };
        let field = ProbeField::new(1, boxes, vec![set]).unwrap();
        let near = |x: f64, most: usize| -> Vec<(f32, f32)> {
            let near = field.near([x, 0.0, 0.0], &[(0, 1.0)], most);
            near.iter()
                .map(|probe| (probe.bounds.centre[0], probe.light.0[0][0]))
                .collect()
        };
        assert_eq!(near(0.0, 10).len(), 10);
        assert_eq!(near(900.0, 3), [(700.0, 1.0), (800.0, 1.0), (900.0, 1.0)]);
        assert_eq!(near(0.0, 3), [(0.0, 1.0), (100.0, 1.0), (200.0, 1.0)]);
        let far = near(-10_000.0, 3);
        assert_eq!(far[0].0, 0.0);
        assert!(far[0].1 > far[1].1 && far[1].1 > far[2].1, "{far:?}");
        assert!(far[2].1 > 0.0);
    }
}
