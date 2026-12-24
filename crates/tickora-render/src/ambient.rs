use crate::math::Vec3;

pub const MAX_PROBES: usize = 96;
pub const COEFFICIENTS: usize = 9;
pub const COVERAGE_GAIN: f64 = 4.0;
pub const PROBE_SIZE: usize = 144;
pub const SLABS: usize = 48;
pub const AMBIENT_BYTES_SIZE: usize = 64 + 3 * SLABS * 16 + MAX_PROBES * PROBE_SIZE;

const SLAB_MARGIN: f64 = 0.01;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hemisphere {
    pub sky: [f32; 3],
    pub ground: [f32; 3],
}

impl Hemisphere {
    pub fn is_black(&self) -> bool {
        self.sky.iter().chain(&self.ground).all(|v| *v == 0.0)
    }

    pub fn light(&self, normal: Vec3) -> [f64; 3] {
        let up = 0.5 + 0.5 * normal[2];
        [0, 1, 2].map(|channel| {
            let ground = f64::from(self.ground[channel]);
            ground + (f64::from(self.sky[channel]) - ground) * up
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProbeBox {
    pub centre: [f32; 3],
    pub half: [f32; 3],
    pub bevel: f32,
    pub probe_offset: [f32; 3],
}

impl ProbeBox {
    pub fn new(centre: [f32; 3], half: [f32; 3], bevel: f32) -> Self {
        ProbeBox {
            centre,
            half,
            bevel,
            probe_offset: [0.0; 3],
        }
    }

    pub fn weight(&self, point: Vec3) -> f64 {
        let bevel = f64::from(self.bevel);
        let mut weight = 1.0;
        for (axis, at) in point.into_iter().enumerate() {
            let away = (at - f64::from(self.centre[axis])).abs();
            weight *= ((f64::from(self.half[axis]) - away) / bevel).clamp(0.0, 1.0);
        }
        weight
    }

    pub fn probe_location(&self) -> Vec3 {
        [0, 1, 2].map(|axis| f64::from(self.centre[axis]) + f64::from(self.probe_offset[axis]))
    }

    pub fn check(&self) -> Result<(), String> {
        let numbers = self
            .centre
            .iter()
            .chain(&self.half)
            .chain(&self.probe_offset)
            .chain([&self.bevel]);
        if numbers.into_iter().any(|v| !v.is_finite()) {
            return Err("probe box values must be finite".to_string());
        }
        if self.half.iter().any(|v| *v <= 0.0) || self.bevel <= 0.0 {
            return Err("probe box half and bevel must be above 0".to_string());
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Irradiance(pub [[f32; 3]; COEFFICIENTS]);

pub fn basis([x, y, z]: Vec3) -> [f64; COEFFICIENTS] {
    [
        1.0,
        y,
        z,
        x,
        x * y,
        y * z,
        3.0 * z * z - 1.0,
        x * z,
        x * x - y * y,
    ]
}

impl Irradiance {
    pub fn flat(color: [f32; 3]) -> Self {
        let mut terms = [[0.0; 3]; COEFFICIENTS];
        terms[0] = color;
        Irradiance(terms)
    }

    pub fn light(&self, normal: Vec3) -> [f64; 3] {
        let mut light = [0.0; 3];
        for (term, share) in self.0.iter().zip(basis(normal)) {
            for (total, value) in light.iter_mut().zip(term) {
                *total += f64::from(*value) * share;
            }
        }
        light
    }

    pub fn is_finite(&self) -> bool {
        self.0.iter().flatten().all(|v| v.is_finite())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Probe {
    pub bounds: ProbeBox,
    pub light: Irradiance,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Indirect {
    pub enabled: bool,
    pub hemisphere: Hemisphere,
    pub probes: Vec<Probe>,
}

impl Default for Indirect {
    fn default() -> Self {
        Indirect {
            enabled: true,
            hemisphere: Hemisphere::default(),
            probes: Vec::new(),
        }
    }
}

impl Indirect {
    pub fn active(&self) -> bool {
        self.enabled && !(self.probes.is_empty() && self.hemisphere.is_black())
    }

    pub fn check(&self) -> Result<(), String> {
        let hemisphere = self.hemisphere.sky.iter().chain(&self.hemisphere.ground);
        if hemisphere.into_iter().any(|v| !v.is_finite() || *v < 0.0) {
            return Err("hemisphere colours must be finite and at least 0".to_string());
        }
        if self.probes.len() > MAX_PROBES {
            return Err(format!(
                "{} probes; at most {MAX_PROBES} per frame",
                self.probes.len()
            ));
        }
        for (index, probe) in self.probes.iter().enumerate() {
            probe
                .bounds
                .check()
                .map_err(|e| format!("probe {index}: {e}"))?;
            if !probe.light.is_finite() {
                return Err(format!("probe {index}: light must be finite"));
            }
        }
        Ok(())
    }

    pub fn light_at(&self, point: Vec3, normal: Vec3) -> [f64; 3] {
        if !self.enabled {
            return [0.0; 3];
        }
        let mut sum = [0.0; 3];
        let mut total = 0.0;
        for probe in &self.probes {
            let weight = probe.bounds.weight(point);
            if weight > 0.0 {
                total += weight;
                for (sum, light) in sum.iter_mut().zip(probe.light.light(normal)) {
                    *sum += light * weight;
                }
            }
        }
        let open = self.hemisphere.light(normal);
        if total == 0.0 {
            return open;
        }
        let coverage = (COVERAGE_GAIN * total).min(1.0);
        [0, 1, 2].map(|channel| {
            let covered = (sum[channel] / total).max(0.0);
            open[channel] + (covered - open[channel]) * coverage
        })
    }

    fn slabs(&self) -> Slabs {
        let mut slabs = Slabs {
            origin: [0.0; 3],
            per_cm: [0.0; 3],
            masks: [[[0; 4]; SLABS]; 3],
        };
        if self.probes.is_empty() {
            return slabs;
        }
        for axis in 0..3 {
            let reach = |probe: &Probe| {
                let centre = f64::from(probe.bounds.centre[axis]);
                let half = f64::from(probe.bounds.half[axis]);
                (centre - half, centre + half)
            };
            let spans = self.probes.iter().map(reach);
            let (low, high) = spans.fold((f64::INFINITY, f64::NEG_INFINITY), |all, one| {
                (all.0.min(one.0), all.1.max(one.1))
            });
            let per_cm = SLABS as f64 / (high - low);
            slabs.origin[axis] = low as f32;
            slabs.per_cm[axis] = per_cm as f32;
            for (index, probe) in self.probes.iter().enumerate() {
                let (from, to) = reach(probe);
                let first = ((from - low) * per_cm - SLAB_MARGIN).max(0.0) as usize;
                let last = ((to - low) * per_cm + SLAB_MARGIN) as usize;
                for mask in &mut slabs.masks[axis][first..=last.min(SLABS - 1)] {
                    mask[index / 32] |= 1 << (index % 32);
                }
            }
        }
        slabs
    }

    pub(crate) fn bytes(&self) -> Vec<u8> {
        if !self.active() {
            return vec![0; AMBIENT_BYTES_SIZE];
        }
        let mut bytes = Vec::with_capacity(AMBIENT_BYTES_SIZE);
        let row = |values: [f32; 3], last: f32| {
            let [x, y, z] = values;
            [x, y, z, last]
                .into_iter()
                .flat_map(f32::to_le_bytes)
                .collect::<Vec<u8>>()
        };
        let slabs = self.slabs();
        bytes.extend(row(self.hemisphere.sky, 0.0));
        bytes.extend(row(self.hemisphere.ground, 0.0));
        bytes.extend(row(slabs.origin, 0.0));
        bytes.extend(row(slabs.per_cm, 0.0));
        let words = slabs.masks.as_flattened().as_flattened();
        bytes.extend(words.iter().flat_map(|word| word.to_le_bytes()));
        for probe in &self.probes {
            let bounds = &probe.bounds;
            let spare = bounds.centre.into_iter().chain(bounds.half).chain([
                bounds.bevel.recip(),
                0.0,
                0.0,
            ]);
            for (term, spare) in probe.light.0.iter().zip(spare) {
                bytes.extend(row(*term, spare));
            }
        }
        bytes.resize(AMBIENT_BYTES_SIZE, 0);
        bytes
    }
}

struct Slabs {
    origin: [f32; 3],
    per_cm: [f32; 3],
    masks: [[[u32; 4]; SLABS]; 3],
}

#[cfg(test)]
mod tests {
    use super::*;

    const UP: Vec3 = [0.0, 0.0, 1.0];

    fn cell(x: f32) -> ProbeBox {
        ProbeBox::new([x, 0.0, 125.0], [225.0, 225.0, 275.0], 150.0)
    }

    fn close(value: f64, wanted: f64) {
        assert!((value - wanted).abs() < 1e-6, "{value} {wanted}");
    }

    #[test]
    fn the_hemisphere_blends_from_ground_to_sky() {
        let hemisphere = Hemisphere {
            sky: [1.0, 0.0, 0.0],
            ground: [0.0, 0.0, 0.5],
        };
        assert_eq!(hemisphere.light(UP), [1.0, 0.0, 0.0]);
        assert_eq!(hemisphere.light([0.0, 0.0, -1.0]), [0.0, 0.0, 0.5]);
        assert_eq!(hemisphere.light([0.0, 1.0, 0.0]), [0.5, 0.0, 0.25]);
        assert!(!hemisphere.is_black());
        assert!(Hemisphere::default().is_black());
    }

    #[test]
    fn a_box_fades_out_over_its_bevel() {
        let cell = cell(0.0);
        assert_eq!(cell.weight([0.0, 0.0, 125.0]), 1.0);
        assert_eq!(cell.weight([75.0, 0.0, 125.0]), 1.0);
        close(cell.weight([150.0, 0.0, 125.0]), 0.5);
        close(cell.weight([150.0, -150.0, 125.0]), 0.25);
        assert_eq!(cell.weight([225.0, 0.0, 125.0]), 0.0);
        assert_eq!(cell.weight([900.0, 0.0, 125.0]), 0.0);
    }

    #[test]
    fn neighbours_add_up_to_one_along_a_tunnel() {
        let cells = [cell(-300.0), cell(0.0), cell(300.0)];
        for x in -30..=30 {
            let point = [f64::from(x) * 10.0, 40.0, 125.0];
            close(cells.iter().map(|cell| cell.weight(point)).sum(), 1.0);
        }
    }

    #[test]
    fn a_point_outside_every_box_gets_the_hemisphere() {
        let indirect = Indirect {
            hemisphere: Hemisphere {
                sky: [0.2; 3],
                ground: [0.1; 3],
            },
            probes: vec![Probe {
                bounds: cell(0.0),
                light: Irradiance::flat([0.8, 0.4, 0.0]),
            }],
            ..Indirect::default()
        };
        let sky = indirect.hemisphere.light(UP);
        assert_eq!(indirect.light_at([5_000.0, 0.0, 0.0], UP), sky);
        let inside = indirect.light_at([0.0, 0.0, 125.0], UP);
        assert_eq!(inside, [0.8, 0.4, 0.0].map(|v: f32| f64::from(v)));
        let edge = indirect.light_at([225.0 - 15.0, 0.0, 125.0], UP);
        close(edge[0], sky[0] + (inside[0] - sky[0]) * 0.4);
    }

    #[test]
    fn switched_off_it_gives_nothing() {
        let indirect = Indirect {
            enabled: false,
            hemisphere: Hemisphere {
                sky: [1.0; 3],
                ground: [1.0; 3],
            },
            probes: vec![Probe {
                bounds: cell(0.0),
                light: Irradiance::flat([1.0; 3]),
            }],
        };
        assert!(!indirect.active());
        assert_eq!(indirect.light_at([0.0; 3], UP), [0.0; 3]);
        assert!(indirect.bytes().iter().all(|byte| *byte == 0));
        assert!(!Indirect::default().active());
    }

    #[test]
    fn light_never_goes_below_zero() {
        let mut light = Irradiance::flat([0.1; 3]);
        light.0[2] = [1.0; 3];
        let indirect = Indirect {
            probes: vec![Probe {
                bounds: cell(0.0),
                light,
            }],
            ..Indirect::default()
        };
        let down = indirect.light_at([0.0, 0.0, 125.0], [0.0, 0.0, -1.0]);
        assert_eq!(down, [0.0; 3]);
    }

    #[test]
    fn the_block_fits_the_smallest_uniform_limit() {
        let probe = Probe {
            bounds: cell(0.0),
            light: Irradiance::flat([1.0; 3]),
        };
        let indirect = Indirect {
            probes: vec![probe; MAX_PROBES],
            ..Indirect::default()
        };
        assert_eq!(indirect.bytes().len(), AMBIENT_BYTES_SIZE);
        let limit = wgpu::Limits::downlevel_defaults().max_uniform_buffer_binding_size;
        assert!(AMBIENT_BYTES_SIZE as u64 <= limit);
    }

    #[test]
    fn the_slabs_name_every_box_that_reaches_a_point_and_few_others() {
        let probes = (0..MAX_PROBES)
            .map(|index| Probe {
                bounds: ProbeBox {
                    centre: [
                        (index % 12) as f32 * 300.0 - 71.3,
                        (index / 12) as f32 * 300.0 + 0.7,
                        125.0,
                    ],
                    ..cell(0.0)
                },
                light: Irradiance::default(),
            })
            .collect();
        let indirect = Indirect {
            probes,
            ..Indirect::default()
        };
        let slabs = indirect.slabs();
        let (mut reached, mut named) = (0, 0);
        for step in 0..40_000 {
            let point = [
                f64::from(step % 200) * 19.3 - 400.0,
                f64::from(step / 200) * 14.1 - 300.0,
                125.0,
            ];
            let mut mask = [u32::MAX; 3];
            for (axis, at) in point.into_iter().enumerate() {
                let place = (at as f32 - slabs.origin[axis]) * slabs.per_cm[axis];
                let slab = place.clamp(0.0, SLABS as f32 - 1.0) as usize;
                for (mask, word) in mask.iter_mut().zip(slabs.masks[axis][slab]) {
                    *mask &= word;
                }
            }
            named += mask.iter().map(|word| word.count_ones()).sum::<u32>();
            for (index, probe) in indirect.probes.iter().enumerate() {
                if probe.bounds.weight(point) > 0.0 {
                    reached += 1;
                    assert!(
                        mask[index / 32] >> (index % 32) & 1 == 1,
                        "{point:?} {index}"
                    );
                }
            }
        }
        assert!(named < reached * 3 / 2, "{named} {reached}");
    }

    #[test]
    fn mistakes_are_errors() {
        let changed = |change: fn(&mut Indirect)| {
            let mut indirect = Indirect {
                probes: vec![Probe {
                    bounds: cell(0.0),
                    light: Irradiance::default(),
                }],
                ..Indirect::default()
            };
            change(&mut indirect);
            indirect.check()
        };
        assert!(changed(|_| {}).is_ok());
        assert!(changed(|i| i.hemisphere.sky[0] = -0.1).is_err());
        assert!(changed(|i| i.hemisphere.ground[2] = f32::NAN).is_err());
        assert!(changed(|i| i.probes[0].bounds.bevel = 0.0).is_err());
        assert!(changed(|i| i.probes[0].bounds.half[1] = 0.0).is_err());
        assert!(changed(|i| i.probes[0].bounds.centre[1] = f32::INFINITY).is_err());
        assert!(changed(|i| i.probes[0].bounds.probe_offset[1] = f32::NAN).is_err());
        assert!(changed(|i| i.probes[0].light.0[8][2] = f32::NAN).is_err());
        assert!(changed(|i| i.probes = vec![i.probes[0]; MAX_PROBES]).is_ok());
        assert!(changed(|i| i.probes = vec![i.probes[0]; MAX_PROBES + 1]).is_err());
    }
}
