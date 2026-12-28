use serde_json::{Map, Number, Value};

use crate::decal::DecalLook;

pub const LEAST_ROUGH: f64 = 0.089;
pub const MOST_SPREAD: f64 = 0.18;
pub const MOST_GLOW_STRENGTH: f64 = 100.0;
pub const MOST_BUMPS: f64 = 4.0;
pub const MOST_DEPTH_CM: f64 = 4.0;
pub const DEPTH_CM: f32 = 1.0;
pub const SURFACE_MARK: &str = "#surface";
pub const GLOW_MARK: &str = "#glow";
pub const BUMPS_MARK: &str = "#bumps";
pub const HEIGHT_MARK: &str = "#height";
pub const LAYER_MARK: &str = "#layer";
pub const LAYERS: usize = 3;
pub const SMOOTHNESS: f32 = 0.25;
pub const MOST_REPEATS: f64 = 64.0;
const LEAST_SMOOTHNESS: f32 = 0.01;
const LEAST_WEIGHT: f64 = 2.0 / 255.0;
pub const MATERIAL_FILE_ENDING: &str = ".material.json";
pub const MATERIAL_FORMAT: &str = "tickora-material";
pub const MATERIAL_VERSION: u64 = 0;
pub const MATERIAL_BYTES_SIZE: usize = 64;

const KNOWN_MEMBERS: [&str; 32] = [
    "format",
    "version",
    "drawn",
    "layers",
    "smoothness",
    "repeats",
    "pools",
    "mirror",
    "paint",
    "color",
    "color_picture",
    "metal",
    "rough",
    "shine",
    "surface_picture",
    "corners",
    "bumps_picture",
    "bumps",
    "height_picture",
    "depth",
    "glow",
    "glow_strength",
    "glow_picture",
    "cut_at",
    "two_sided",
    "clear",
    "bend",
    "reflection",
    "specular",
    "paints",
    "opacity",
    "cells",
];
const OLD_POWER: &str = "specular_power";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shading {
    #[default]
    Old,
    New,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Drawn {
    #[default]
    Solid,
    CutOut,
    Layers,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
    pub specular: [f32; 3],
    pub specular_power: f32,
    pub shading: Shading,
    pub drawn: Drawn,
    pub color: [f32; 3],
    pub metal: f32,
    pub rough: f32,
    pub shine: f32,
    pub corners: f32,
    pub glow: [f32; 3],
    pub cut_at: f32,
    pub paint: f32,
    pub bumps: f32,
    pub depth: f32,
    pub smoothness: f32,
    pub repeats: [f32; LAYERS],
    pub pools: f32,
    pub mirror: f32,
}

impl Default for Material {
    fn default() -> Self {
        Material::MATTE
    }
}

impl Material {
    pub const MATTE: Material = Material {
        specular: [0.0; 3],
        specular_power: 0.0,
        shading: Shading::Old,
        drawn: Drawn::Solid,
        color: [1.0; 3],
        metal: 0.0,
        rough: 0.8,
        shine: 0.5,
        corners: 1.0,
        glow: [0.0; 3],
        cut_at: 0.5,
        paint: 1.0,
        bumps: 1.0,
        depth: DEPTH_CM,
        smoothness: SMOOTHNESS,
        repeats: [1.0; LAYERS],
        pools: 0.0,
        mirror: 0.0,
    };

    pub const fn surface(metal: f32, rough: f32) -> Material {
        Material {
            shading: Shading::New,
            metal,
            rough,
            ..Material::MATTE
        }
    }

    pub const fn shining(self, shine: f32) -> Material {
        Material { shine, ..self }
    }

    pub const fn glowing(self, glow: [f32; 3]) -> Material {
        Material { glow, ..self }
    }

    pub const fn cut_out(self, cut_at: f32) -> Material {
        Material {
            drawn: Drawn::CutOut,
            cut_at,
            ..self
        }
    }

    pub const fn layered(self, smoothness: f32) -> Material {
        Material {
            drawn: Drawn::Layers,
            smoothness,
            ..self
        }
    }

    pub const fn pooled(self, pools: f32) -> Material {
        Material { pools, ..self }
    }

    pub const fn mirroring(self, mirror: f32) -> Material {
        Material { mirror, ..self }
    }

    pub fn from_old_shine(specular: [f32; 3], specular_power: f32) -> (Material, Option<String>) {
        let strongest = specular.into_iter().fold(0.0f32, f32::max);
        let converted = old_shine(f64::from(strongest), f64::from(specular_power));
        let material =
            Material::surface(0.0, converted.rough as f32).shining(converted.shine as f32);
        let coloured = specular.iter().any(|channel| *channel != strongest);
        let note = match (converted.lost, coloured) {
            (Some((old, new)), _) => Some(format!(
                "its old shine is stronger than a surface that is not metal can have; the highlight falls from {old:.2} to {new:.2}"
            )),
            (None, true) => Some(
                "its old shine was coloured; the highlight keeps the strongest channel".to_string(),
            ),
            (None, false) => None,
        };
        (material, note)
    }

    pub fn check(&self, name: &str) -> Result<(), String> {
        if self.specular.iter().any(|v| !v.is_finite() || *v < 0.0) {
            return Err(format!(
                "material {name:?} specular must be finite and at least 0"
            ));
        }
        if !(0.0..=1.0).contains(&self.specular_power) {
            return Err(format!(
                "material {name:?} specular_power must be from 0 to 1"
            ));
        }
        for (setting, value) in [
            ("metal", self.metal),
            ("rough", self.rough),
            ("shine", self.shine),
            ("corners", self.corners),
            ("cut_at", self.cut_at),
            ("paint", self.paint),
            ("smoothness", self.smoothness),
            ("mirror", self.mirror),
        ] {
            if !(0.0..=1.0).contains(&value) {
                return Err(format!("material {name:?} {setting} must be from 0 to 1"));
            }
        }
        if !(0.0..=MOST_POOLS as f32).contains(&self.pools) {
            return Err(format!(
                "material {name:?} pools must be from 0 to {MOST_POOLS}"
            ));
        }
        for (setting, colour) in [("color", self.color), ("glow", self.glow)] {
            if colour.iter().any(|v| !v.is_finite() || *v < 0.0) {
                return Err(format!(
                    "material {name:?} {setting} must be finite and at least 0"
                ));
            }
        }
        if !(0.0..=MOST_BUMPS as f32).contains(&self.bumps) {
            return Err(format!(
                "material {name:?} bumps must be from 0 to {MOST_BUMPS}"
            ));
        }
        if !(0.0..=MOST_DEPTH_CM as f32).contains(&self.depth) {
            return Err(format!(
                "material {name:?} depth must be from 0 to {MOST_DEPTH_CM} cm"
            ));
        }
        if !self
            .repeats
            .iter()
            .all(|repeat| is_repeat(f64::from(*repeat)))
        {
            return Err(format!(
                "material {name:?} repeats must be above 0 and at most {MOST_REPEATS}"
            ));
        }
        Ok(())
    }

    pub fn reflectance(&self) -> f32 {
        reflectance(f64::from(self.shine)) as f32
    }

    pub fn needs_pictures(&self) -> bool {
        self.shading == Shading::New || self.glow != [0.0; 3]
    }

    pub fn bytes(&self) -> Vec<u8> {
        let new = self.shading == Shading::New;
        let old_shine = if new {
            [0.0, 0.0, 0.0, self.mirror]
        } else {
            self.old_shine()
        };
        let surface = if new {
            self.surface_numbers()
        } else {
            [0.0; 4]
        };
        let cut_at = match self.drawn {
            Drawn::Solid | Drawn::Layers => 0.0,
            Drawn::CutOut => self.cut_at.max(f32::MIN_POSITIVE),
        };
        let paint = match self.drawn {
            Drawn::Layers => 0.0,
            Drawn::Solid | Drawn::CutOut => self.paint,
        };
        let [red, green, blue] = self.glow;
        let [tint_red, tint_green, tint_blue] = self.color;
        old_shine
            .into_iter()
            .chain(surface)
            .chain([red, green, blue, cut_at])
            .chain([tint_red, tint_green, tint_blue, paint])
            .flat_map(f32::to_le_bytes)
            .collect()
    }

    pub(crate) fn surface_numbers(&self) -> [f32; 4] {
        [
            self.metal,
            self.rough.max(LEAST_ROUGH as f32),
            self.reflectance(),
            self.corners,
        ]
    }

    fn old_shine(&self) -> [f32; 4] {
        let [red, green, blue] = self.specular;
        [red, green, blue, self.specular_power]
    }
}

pub fn surface_picture_name(material: &str) -> String {
    format!("{material}{SURFACE_MARK}")
}

pub fn glow_picture_name(material: &str) -> String {
    format!("{material}{GLOW_MARK}")
}

pub fn bumps_picture_name(material: &str) -> String {
    format!("{material}{BUMPS_MARK}")
}

pub fn height_picture_name(material: &str) -> String {
    format!("{material}{HEIGHT_MARK}")
}

pub fn layer_name(material: &str, layer: usize) -> String {
    format!("{material}{LAYER_MARK}{}", layer + 1)
}

pub fn layer_hardness(smoothness: f32) -> f32 {
    1.0 - smoothness.clamp(LEAST_SMOOTHNESS, 1.0)
}

pub const MOST_POOLS: f64 = 4.0;
pub const POOL_EDGE: f64 = 0.14;
pub const POOL_ROUGH: f64 = 0.1;
pub const POOL_REFLECTANCE: f64 = 0.02;
pub const POOL_TURBID: f64 = 2.0;
pub const DAMP_DARK: f64 = 0.45;
pub const DAMP_ROUGH: f64 = 0.45;
pub const DAMP_FULL_AT: f64 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pool {
    pub damp: f64,
    pub standing: f64,
}

pub fn pool(painted: f64, pools: f64, high: f64) -> Pool {
    let level = painted * pools;
    let eased = |t: f64| {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    Pool {
        damp: (level / DAMP_FULL_AT).clamp(0.0, 1.0),
        standing: eased((level - high + POOL_EDGE) / (2.0 * POOL_EDGE)),
    }
}

impl Pool {
    pub fn colour(&self) -> f64 {
        (1.0 + (DAMP_DARK - 1.0) * self.damp) * (1.0 + (POOL_TURBID - 1.0) * self.standing)
    }

    pub fn rough(&self, dry: f64) -> f64 {
        let damp = dry * (1.0 + (DAMP_ROUGH - 1.0) * self.damp);
        damp + (POOL_ROUGH - damp) * self.standing.powi(9)
    }
}

pub fn layer_weights(paint: [f64; LAYERS], smoothness: f32) -> [f64; LAYERS] {
    let raw = paint.map(|part| part + LEAST_WEIGHT);
    let most = raw.into_iter().fold(0.0, f64::max);
    let kept = raw.map(|part| (part - most * f64::from(layer_hardness(smoothness))).max(0.0));
    let sum: f64 = kept.iter().sum();
    kept.map(|part| part / sum)
}

pub const KEPT_MEMBERS: [&str; 5] = ["two_sided", "clear", "bend", "reflection", "specular"];

pub fn known_members() -> impl Iterator<Item = &'static str> {
    KNOWN_MEMBERS.into_iter()
}

pub fn is_known_member(name: &str) -> bool {
    KNOWN_MEMBERS.contains(&name)
}

fn is_repeat(value: f64) -> bool {
    value > 0.0 && value <= MOST_REPEATS
}

pub fn reflectance(shine: f64) -> f64 {
    0.16 * shine * shine
}

pub fn mirror_share(rough: f64, facing: f64) -> [f64; 2] {
    let r = [
        1.0 - rough,
        0.0425 - 0.0275 * rough,
        1.04 - 0.572 * rough,
        0.022 * rough - 0.04,
    ];
    let a004 = (r[0] * r[0]).min((-9.28 * facing).exp2()) * r[0] + r[1];
    [-1.04 * a004 + r[2], 1.04 * a004 + r[3]]
}

pub fn mirrored(f0: f64, rough: f64, facing: f64) -> f64 {
    let [scale, bias] = mirror_share(rough, facing);
    (f0 * scale + bias).clamp(0.0, 1.0)
}

pub fn spread_squared(rough: f64, spread: f64) -> f64 {
    let rough = rough.clamp(LEAST_ROUGH, 1.0);
    let alpha = rough * rough;
    (alpha * alpha + spread.clamp(0.0, MOST_SPREAD)).min(1.0)
}

type Direction = [f64; 3];

fn dot(a: Direction, b: Direction) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(v: Direction) -> Direction {
    let length = dot(v, v).sqrt();
    if length > 0.0 {
        v.map(|part| part / length)
    } else {
        v
    }
}

pub fn highlight(
    alpha_squared: f64,
    f0: f64,
    normal: Direction,
    to_light: Direction,
    to_eye: Direction,
) -> f64 {
    let n_l = dot(normal, to_light);
    if n_l <= 0.0 {
        return 0.0;
    }
    let n_v = dot(normal, to_eye).abs().max(1e-4);
    let half = unit([0, 1, 2].map(|i| to_light[i] + to_eye[i]));
    let n_h = dot(normal, half).clamp(0.0, 1.0);
    let v_h = dot(to_eye, half).clamp(0.0, 1.0);
    let a2 = alpha_squared;
    let d = n_h * n_h * (a2 - 1.0) + 1.0;
    let spread = a2 / (d * d).max(1e-10);
    let seen = 0.5
        / (n_l * (n_v * n_v * (1.0 - a2) + a2).sqrt() + n_v * (n_l * n_l * (1.0 - a2) + a2).sqrt())
            .max(1e-5);
    let fresnel = f0 + (1.0 - f0) * (1.0 - v_h).powi(5);
    spread * seen * fresnel * n_l
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lit {
    pub matte: f64,
    pub highlight: f64,
}

pub fn lit(
    metal: f64,
    rough: f64,
    shine: f64,
    base: f64,
    normal: Direction,
    to_light: Direction,
    to_eye: Direction,
) -> Lit {
    let rough = rough.clamp(LEAST_ROUGH, 1.0);
    let f0 = reflectance(shine) * (1.0 - metal) + base * metal;
    let facing = dot(normal, to_eye).abs().max(1e-4);
    let kept = (1.0 - metal) * (1.0 - mirrored(f0, rough, facing));
    Lit {
        matte: base * kept * dot(normal, to_light).max(0.0),
        highlight: highlight(spread_squared(rough, 0.0), f0, normal, to_light, to_eye),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OldShine {
    pub rough: f64,
    pub shine: f64,
    pub lost: Option<(f64, f64)>,
}

pub fn old_shine(specular: f64, specular_power: f64) -> OldShine {
    let n = crate::light::specular_power(specular_power);
    let rough = (2.0 / (n + 2.0)).powf(0.25).clamp(LEAST_ROUGH, 1.0);
    let alpha_squared = rough.powi(4);
    let wanted = specular * 4.0 * alpha_squared;
    let shine = (wanted / 0.16).sqrt();
    let lost = (shine > 1.0).then_some((specular, 0.16 / (4.0 * alpha_squared)));
    OldShine {
        rough,
        shine: shine.min(1.0),
        lost,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Color,
    Surface,
    Bumps,
    Height,
    Glow,
}

impl Slot {
    pub const ALL: [Slot; 5] = [
        Slot::Color,
        Slot::Surface,
        Slot::Bumps,
        Slot::Height,
        Slot::Glow,
    ];

    pub fn member(self) -> &'static str {
        match self {
            Slot::Color => "color_picture",
            Slot::Surface => "surface_picture",
            Slot::Bumps => "bumps_picture",
            Slot::Height => "height_picture",
            Slot::Glow => "glow_picture",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MaterialFile {
    members: Map<String, Value>,
    material: Material,
    notes: Vec<String>,
}

fn number_text(value: f32) -> Value {
    let short: f64 = format!("{value}").parse().unwrap_or(0.0);
    Number::from_f64(short).map_or(Value::Null, Value::Number)
}

fn colour_value(colour: [f32; 3]) -> Value {
    Value::Array(colour.into_iter().map(number_text).collect())
}

fn within(members: &Map<String, Value>, name: &str, most: f64) -> Result<Option<f32>, String> {
    match members.get(name) {
        None => Ok(None),
        Some(value) => match value.as_f64() {
            Some(number) if (0.0..=most).contains(&number) => Ok(Some(number as f32)),
            _ => Err(format!("{name:?} should be a number from 0 to {most}")),
        },
    }
}

fn depth_of(members: &Map<String, Value>) -> Result<f32, String> {
    let deeper = members
        .get("depth")
        .and_then(Value::as_f64)
        .filter(|depth| *depth > MOST_DEPTH_CM);
    if let Some(depth) = deeper {
        return Err(format!(
            "\"depth\" is {depth}, more than {MOST_DEPTH_CM} cm. Make such depth in the model"
        ));
    }
    Ok(within(members, "depth", MOST_DEPTH_CM)?.unwrap_or(DEPTH_CM))
}

fn why_flat(members: &Map<String, Value>) -> Option<&'static str> {
    if !members.contains_key(Slot::Height.member()) {
        return None;
    }
    match members.get("drawn").and_then(Value::as_str) {
        Some("cut_out") => Some("is drawn flat: \"height_picture\" does not work with \"cut_out\""),
        Some("layers") => Some(
            "is drawn without its own \"height_picture\": each of its three layers has one of its own",
        ),
        Some("decal") => Some("is drawn flat: a stain takes the depth of the wall under it"),
        _ if !members.contains_key(Slot::Bumps.member()) => Some(
            "is drawn flat where the model has no bumps: \"height_picture\" needs a \"bumps_picture\"",
        ),
        _ => None,
    }
}

fn layers_of(members: &Map<String, Value>) -> Result<[String; LAYERS], String> {
    let wrong = "\"layers\" should name three materials: for red, green and blue corners";
    let names = members.get("layers").and_then(Value::as_array);
    let names: Vec<String> = (names.into_iter().flatten())
        .filter_map(|name| name.as_str().map(str::to_string))
        .collect();
    let whole = names.len()
        == members
            .get("layers")
            .and_then(Value::as_array)
            .map_or(0, Vec::len);
    names
        .try_into()
        .ok()
        .filter(|_| whole)
        .ok_or_else(|| wrong.to_string())
}

fn repeats_of(members: &Map<String, Value>) -> Result<[f32; LAYERS], String> {
    let Some(value) = members.get("repeats") else {
        return Ok([1.0; LAYERS]);
    };
    let numbers: Option<Vec<f32>> = value.as_array().and_then(|parts| {
        let number = |part: &Value| part.as_f64().filter(|v| is_repeat(*v)).map(|v| v as f32);
        parts.iter().map(number).collect()
    });
    numbers
        .and_then(|numbers| numbers.try_into().ok())
        .ok_or_else(|| {
            format!("\"repeats\" should be three numbers above 0 and at most {MOST_REPEATS}")
        })
}

fn colour(members: &Map<String, Value>, name: &str) -> Result<Option<[f32; 3]>, String> {
    let wrong = || format!("{name:?} should be three numbers of at least 0: red, green, blue");
    let Some(value) = members.get(name) else {
        return Ok(None);
    };
    let parts = value.as_array().ok_or_else(wrong)?;
    let [red, green, blue] = &parts[..] else {
        return Err(wrong());
    };
    let mut read = [0.0; 3];
    for (slot, part) in read.iter_mut().zip([red, green, blue]) {
        *slot = match part.as_f64() {
            Some(number) if (number as f32).is_finite() && number >= 0.0 => number as f32,
            _ => return Err(wrong()),
        };
    }
    Ok(Some(read))
}

impl MaterialFile {
    pub fn of(material: &Material) -> MaterialFile {
        let plain = Material::MATTE;
        let mut members = Map::new();
        members.insert("format".to_string(), Value::from(MATERIAL_FORMAT));
        members.insert("version".to_string(), Value::from(MATERIAL_VERSION));
        if material.drawn == Drawn::CutOut {
            members.insert("drawn".to_string(), Value::from("cut_out"));
            if material.cut_at != plain.cut_at {
                members.insert("cut_at".to_string(), number_text(material.cut_at));
            }
        }
        if material.paint != plain.paint {
            members.insert("paint".to_string(), number_text(material.paint));
        }
        if material.color != plain.color {
            members.insert("color".to_string(), colour_value(material.color));
        }
        if material.shading == Shading::Old && material.specular != [0.0; 3] {
            let [red, green, blue] = material.specular;
            let shine = if red == green && green == blue {
                number_text(red)
            } else {
                colour_value(material.specular)
            };
            members.insert("specular".to_string(), shine);
            members.insert(OLD_POWER.to_string(), number_text(material.specular_power));
        }
        if material.shading == Shading::New {
            for (name, value) in [
                ("metal", material.metal),
                ("rough", material.rough),
                ("shine", material.shine),
            ] {
                members.insert(name.to_string(), number_text(value));
            }
            if material.corners != plain.corners {
                members.insert("corners".to_string(), number_text(material.corners));
            }
        }
        if material.glow != plain.glow {
            let strength = material.glow.into_iter().fold(1.0f32, f32::max);
            members.insert(
                "glow".to_string(),
                colour_value(material.glow.map(|channel| channel / strength)),
            );
            if strength != 1.0 {
                members.insert("glow_strength".to_string(), number_text(strength));
            }
        }
        MaterialFile::from_members(members).unwrap_or_else(|_| MaterialFile {
            members: Map::new(),
            material: *material,
            notes: Vec::new(),
        })
    }

    pub fn parse(text: &str) -> Result<MaterialFile, String> {
        let value: Value =
            serde_json::from_str(text).map_err(|e| format!("is not readable JSON: {e}"))?;
        let Value::Object(members) = value else {
            return Err("should be one JSON object".to_string());
        };
        if members.get("format").and_then(Value::as_str) != Some(MATERIAL_FORMAT) {
            return Err(format!("\"format\" should be {MATERIAL_FORMAT:?}"));
        }
        match members.get("version").and_then(Value::as_u64) {
            Some(MATERIAL_VERSION) => {}
            Some(version) => {
                return Err(format!(
                    "is version {version}; this engine reads up to version {MATERIAL_VERSION}"
                ));
            }
            None => return Err("\"version\" should be a whole number".to_string()),
        }
        MaterialFile::from_members(members)
    }

    fn from_members(members: Map<String, Value>) -> Result<MaterialFile, String> {
        let mut notes = Vec::new();
        let mut material = Material::MATTE;
        match members.get("drawn").map(Value::as_str) {
            None | Some(Some("solid")) => {}
            Some(Some("cut_out")) => material.drawn = Drawn::CutOut,
            Some(Some("layers")) => {
                layers_of(&members)?;
                material.drawn = Drawn::Layers;
            }
            Some(Some("decal")) => {}
            Some(Some(later @ ("glass" | "mirror"))) => {
                notes.push(format!("is drawn solid: {later} is not built yet"))
            }
            Some(_) => {
                return Err(
                    "\"drawn\" should be \"solid\", \"cut_out\", \"layers\", \"decal\", \"glass\" or \"mirror\""
                        .to_string(),
                );
            }
        }
        let metal = within(&members, "metal", 1.0)?;
        let rough = within(&members, "rough", 1.0)?;
        let shine = within(&members, "shine", 1.0)?;
        let old = match members.get("specular") {
            None => None,
            Some(Value::Number(number)) => {
                let all = number
                    .as_f64()
                    .map(|v| v as f32)
                    .filter(|v| v.is_finite() && *v >= 0.0);
                Some([all.ok_or("\"specular\" should be at least 0")?; 3])
            }
            Some(_) => colour(&members, "specular")?,
        };
        let old_power = within(&members, OLD_POWER, 1.0)?;
        if metal.or(rough).or(shine).is_some() {
            material.shading = Shading::New;
            material.metal = metal.unwrap_or(material.metal);
            material.rough = rough.unwrap_or(material.rough);
            material.shine = shine.unwrap_or(material.shine);
        } else if let Some(specular) = old {
            let (converted, note) = Material::from_old_shine(specular, old_power.unwrap_or(0.0));
            material = Material {
                drawn: material.drawn,
                ..converted
            };
            notes.extend(note);
        }
        if let Some(tint) = colour(&members, "color")? {
            material.color = tint;
        }
        if let Some(corners) = within(&members, "corners", 1.0)? {
            material.corners = corners;
        }
        if let Some(paint) = within(&members, "paint", 1.0)? {
            material.paint = paint;
        }
        if let Some(smoothness) = within(&members, "smoothness", 1.0)? {
            material.smoothness = smoothness;
        }
        if let Some(pools) = within(&members, "pools", MOST_POOLS)? {
            material.pools = pools;
        }
        if let Some(mirror) = within(&members, "mirror", 1.0)? {
            material.mirror = mirror;
            if material.shading != Shading::New && material.drawn != Drawn::Layers {
                notes.push(
                    "\"mirror\" is kept but only counts with \"metal\", \"rough\" or \"shine\", or where \"drawn\" is \"layers\""
                        .to_string(),
                );
            }
        }
        material.repeats = repeats_of(&members)?;
        if material.drawn != Drawn::Layers {
            for only in ["layers", "smoothness", "repeats", "pools"] {
                if members.contains_key(only) {
                    notes.push(format!(
                        "{only:?} is kept but only counts where \"drawn\" is \"layers\""
                    ));
                }
            }
        }
        if let Some(cut_at) = within(&members, "cut_at", 1.0)? {
            material.cut_at = cut_at;
        }
        let strength = within(&members, "glow_strength", MOST_GLOW_STRENGTH)?.unwrap_or(1.0);
        let pictured = members.contains_key(Slot::Glow.member());
        let glow = colour(&members, "glow")?.unwrap_or(if pictured { [1.0; 3] } else { [0.0; 3] });
        material.glow = glow.map(|channel| channel * strength);
        for slot in Slot::ALL {
            match members.get(slot.member()) {
                None | Some(Value::String(_)) => {}
                Some(_) => {
                    return Err(format!(
                        "{:?} should be the path of a picture in the assets folder",
                        slot.member()
                    ));
                }
            }
        }
        material.bumps = within(&members, "bumps", MOST_BUMPS)?.unwrap_or(1.0);
        material.depth = depth_of(&members)?;
        notes.extend(why_flat(&members).map(str::to_string));
        DecalLook::read(&members, material.bumps)?;
        for later in ["two_sided", "clear", "bend", "reflection"] {
            if members.contains_key(later) {
                notes.push(format!("{later:?} is kept but not drawn yet"));
            }
        }
        Ok(MaterialFile {
            members,
            material,
            notes,
        })
    }

    pub fn material(&self) -> Material {
        self.material
    }

    pub fn bumps(&self) -> f32 {
        self.material.bumps
    }

    pub fn layers(&self) -> Option<[String; LAYERS]> {
        (self.material.drawn == Drawn::Layers)
            .then(|| layers_of(&self.members).ok())
            .flatten()
    }

    pub fn decal(&self) -> Result<Option<DecalLook>, String> {
        DecalLook::read(&self.members, self.material.bumps)
    }

    pub fn notes(&self) -> &[String] {
        &self.notes
    }

    pub fn picture(&self, slot: Slot) -> Option<&str> {
        self.members.get(slot.member()).and_then(Value::as_str)
    }

    pub fn with_picture(mut self, slot: Slot, path: &str) -> MaterialFile {
        self.members
            .insert(slot.member().to_string(), Value::from(path));
        if slot == Slot::Glow && !self.members.contains_key("glow") {
            self.material.glow = [1.0; 3];
        }
        self
    }

    pub fn with_bumps(mut self, bumps: f32) -> MaterialFile {
        self.members.insert("bumps".to_string(), number_text(bumps));
        self.material.bumps = bumps;
        self
    }

    pub fn with_layers(mut self, names: [&str; LAYERS], mixing: &Material) -> MaterialFile {
        let members = &mut self.members;
        members.insert("drawn".to_string(), Value::from("layers"));
        members.insert("layers".to_string(), Value::from(names.to_vec()));
        members.insert("smoothness".to_string(), number_text(mixing.smoothness));
        if mixing.repeats != [1.0; LAYERS] {
            members.insert("repeats".to_string(), colour_value(mixing.repeats));
        }
        if mixing.pools > 0.0 {
            members.insert("pools".to_string(), number_text(mixing.pools));
        }
        if mixing.mirror > 0.0 {
            members.insert("mirror".to_string(), number_text(mixing.mirror));
        }
        self.material = Material {
            drawn: Drawn::Layers,
            smoothness: mixing.smoothness,
            repeats: mixing.repeats,
            pools: mixing.pools,
            mirror: mixing.mirror,
            ..self.material
        };
        self
    }

    pub fn text(&self) -> String {
        let known = KNOWN_MEMBERS
            .iter()
            .chain([&OLD_POWER])
            .filter_map(|name| self.members.get_key_value(*name));
        let mut others: Vec<(&String, &Value)> = self
            .members
            .iter()
            .filter(|(name, _)| !KNOWN_MEMBERS.contains(&name.as_str()) && *name != OLD_POWER)
            .collect();
        others.sort_by_key(|(name, _)| *name);
        let lines: Vec<String> = known
            .chain(others)
            .map(|(name, value)| format!("  {}: {value}", Value::from(name.as_str())))
            .collect();
        format!("{{\n{}\n}}\n", lines.join(",\n"))
    }
}

pub fn join_surface_pictures(
    occlusion: Option<&crate::Image>,
    metal_rough: Option<&crate::Image>,
) -> Option<crate::Image> {
    let (width, height) = match (metal_rough, occlusion) {
        (Some(image), _) | (None, Some(image)) => (image.width, image.height),
        (None, None) => return None,
    };
    let texel = |image: Option<&crate::Image>, x: u32, y: u32, channel: usize| {
        image.map_or(255, |image| {
            let across = (u64::from(x) * u64::from(image.width) / u64::from(width.max(1))) as usize;
            let down = (u64::from(y) * u64::from(image.height) / u64::from(height.max(1))) as usize;
            let at = (down * image.width as usize + across) * 4 + channel;
            image.pixels.get(at).copied().unwrap_or(255)
        })
    };
    let mut pixels = Vec::with_capacity(width as usize * height as usize * 4);
    for y in 0..height {
        for x in 0..width {
            pixels.extend([
                texel(occlusion, x, y, 0),
                texel(metal_rough, x, y, 1),
                texel(metal_rough, x, y, 2),
                255,
            ]);
        }
    }
    Some(crate::Image {
        width,
        height,
        pixels,
    })
}

#[cfg(test)]
mod tests {
    use std::f64::consts::PI;

    use super::*;

    fn read(members: &str) -> Result<MaterialFile, String> {
        MaterialFile::parse(&format!(
            "{{\"format\":\"tickora-material\",\"version\":0,{members}}}"
        ))
    }

    #[test]
    fn a_height_picture_comes_with_a_depth_in_centimetres() {
        let brick = r#""bumps_picture":"n/b.png","height_picture":"h/b.png""#;
        let usual = read(brick).unwrap();
        assert_eq!(usual.material().depth, 1.0);
        assert_eq!(usual.picture(Slot::Height), Some("h/b.png"));
        assert!(usual.notes().is_empty(), "{:?}", usual.notes());
        let deep = read(&format!(r#"{brick},"depth":2.5"#)).unwrap();
        assert_eq!(deep.material().depth, 2.5);
        assert_eq!(MaterialFile::parse(&deep.text()).unwrap(), deep);
        assert!(!read(r#""rough":0.5"#).unwrap().text().contains("depth"));
        let refused = read(r#""depth":9"#).unwrap_err();
        assert!(refused.contains("more than 4 cm"), "{refused}");
        assert!(read(r#""depth":-1"#).is_err());
    }

    #[test]
    fn a_height_picture_that_shows_nothing_says_why() {
        let height = r#""height_picture":"h/b.png""#;
        for (members, word) in [
            ("", "bumps_picture"),
            (r#","drawn":"cut_out","bumps_picture":"n/b.png""#, "cut_out"),
            (
                r#","drawn":"layers","layers":["a","b","c"]"#,
                "three layers",
            ),
            (r#","drawn":"decal""#, "stain"),
        ] {
            let file = read(&format!("{height}{members}")).unwrap();
            let told = file.notes().iter().any(|note| note.contains(word));
            assert!(told, "{members}: {:?}", file.notes());
        }
    }

    struct Dice(u64);

    impl Dice {
        fn next(&mut self) -> f64 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            ((self.0 >> 11) as f64) / ((1u64 << 53) as f64)
        }

        fn above(&mut self) -> Direction {
            loop {
                let v = [
                    self.next() * 2.0 - 1.0,
                    self.next() * 2.0 - 1.0,
                    self.next(),
                ];
                let length = dot(v, v);
                if length > 1e-3 && length <= 1.0 && v[2] > 0.02 {
                    return unit(v);
                }
            }
        }
    }

    const UP: Direction = [0.0, 0.0, 1.0];

    #[test]
    fn light_and_eye_can_be_swapped_in_the_highlight() {
        let mut dice = Dice(7);
        for _ in 0..1000 {
            let (light, eye) = (dice.above(), dice.above());
            let a2 = spread_squared(dice.next(), 0.0);
            let f0 = dice.next();
            let one = highlight(a2, f0, UP, light, eye) / dot(UP, light);
            let other = highlight(a2, f0, UP, eye, light) / dot(UP, eye);
            assert!(
                (one - other).abs() <= 1e-9 * one.abs().max(1.0),
                "{one} {other}"
            );
        }
    }

    fn given_back(metal: f64, rough: f64, shine: f64, eye: Direction, matte: bool) -> f64 {
        let (rings, turns) = (160, 96);
        let mut sum = 0.0;
        for ring in 0..rings {
            let cos = (f64::from(ring) + 0.5) / f64::from(rings);
            let sin = (1.0 - cos * cos).sqrt();
            for turn in 0..turns {
                let angle = 2.0 * PI * (f64::from(turn) + 0.5) / f64::from(turns);
                let light = [sin * angle.cos(), sin * angle.sin(), cos];
                let lit = lit(metal, rough, shine, 1.0, UP, light, eye);
                let part = lit.highlight + if matte { lit.matte } else { 0.0 };
                sum += part / PI;
            }
        }
        sum * 2.0 * PI / f64::from(rings * turns)
    }

    #[test]
    fn a_surface_gives_back_little_more_than_it_gets() {
        for metal in [0.0, 0.5, 1.0] {
            for rough in [0.089, 0.2, 0.35, 0.5, 0.8, 1.0] {
                for shine in [0.0, 0.5, 1.0] {
                    for degrees in [5.0f64, 20.0, 45.0, 90.0] {
                        let height = degrees.to_radians().sin();
                        let eye = [(1.0 - height * height).sqrt(), 0.0, height];
                        let shine_only = given_back(metal, rough, shine, eye, false);
                        let all = given_back(metal, rough, shine, eye, true);
                        let at = format!("metal {metal} rough {rough} shine {shine} at {degrees}");
                        assert!(shine_only <= 1.0, "highlight {shine_only} {at}");
                        assert!(all <= 1.12, "all {all} {at}");
                        if degrees >= 20.0 {
                            assert!(all <= 1.04, "all {all} {at}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn old_shine_keeps_its_peak_seen_head_on() {
        for (specular, power) in [(0.25, 0.5), (0.1, 0.7), (0.2, 0.3), (0.5, 0.5)] {
            let converted = old_shine(specular, power);
            assert_eq!(converted.lost, None);
            let f0 = reflectance(converted.shine);
            let a2 = spread_squared(converted.rough, 0.0);
            let peak = highlight(a2, f0, UP, UP, UP);
            assert!(
                (peak - specular).abs() <= 0.01 * specular,
                "{peak} {specular}"
            );
        }
        let half = old_shine(0.25, 0.5);
        assert!((half.rough - 0.49).abs() < 0.005, "{}", half.rough);
        assert!((old_shine(0.1, 0.7).rough - 0.35).abs() < 0.005);
    }

    #[test]
    fn old_shine_that_is_too_strong_stops_at_the_ceiling_and_says_so() {
        let dull = old_shine(0.3, 0.3);
        assert_eq!(dull.shine, 1.0);
        let (old, new) = dull.lost.unwrap();
        assert_eq!(old, 0.3);
        assert!((new - 0.22).abs() < 0.005, "{new}");
        let (material, note) = Material::from_old_shine([0.3; 3], 0.3);
        assert_eq!(material.shading, Shading::New);
        assert!(note.unwrap().contains("falls from 0.30 to 0.22"));
    }

    #[test]
    fn nothing_is_infinite_on_a_polished_surface() {
        for eye in [UP, unit([1.0, 0.0, 1e-6]), unit([1.0, 0.0, 0.5])] {
            for light in [UP, unit([-1.0, 0.0, 1e-6]), unit([-1.0, 0.0, 0.5])] {
                let lit = lit(1.0, 0.0, 1.0, 1.0, UP, light, eye);
                assert!(lit.highlight.is_finite() && lit.matte.is_finite());
            }
        }
    }

    #[test]
    fn the_smoothest_surface_keeps_its_whole_peak() {
        let a2 = spread_squared(LEAST_ROUGH, 0.0);
        let peak = highlight(a2, 1.0, UP, UP, UP);
        let whole = 1.0 / (4.0 * a2);
        assert!((peak / whole - 1.0).abs() < 0.01, "{peak} {whole}");
    }

    #[test]
    fn a_matte_material_packs_as_nothing_new() {
        let bytes = Material::default().bytes();
        assert_eq!(bytes.len(), MATERIAL_BYTES_SIZE);
        let floats: Vec<f32> = bytes
            .chunks(4)
            .map(|chunk| f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
            .collect();
        assert_eq!(floats[..12], [0.0; 12]);
        assert_eq!(floats[12..], [1.0; 4]);
        let brass = Material::surface(1.0, 0.0).bytes();
        let rough = f32::from_le_bytes([brass[20], brass[21], brass[22], brass[23]]);
        assert_eq!(rough, LEAST_ROUGH as f32);
    }

    #[test]
    fn water_stands_where_the_ground_is_low_and_damp_goes_further() {
        assert_eq!(
            pool(0.0, 1.0, 0.5),
            Pool {
                damp: 0.0,
                standing: 0.0
            }
        );
        assert_eq!(pool(1.0, 0.0, 0.5).colour(), 1.0);
        let low = pool(0.6, 1.0, 0.3);
        let high = pool(0.6, 1.0, 0.9);
        assert_eq!((low.standing, high.standing), (1.0, 0.0));
        assert_eq!((low.damp, high.damp), (1.0, 1.0));
        assert!((pool(0.6, 1.0, 0.6).standing - 0.5).abs() < 1e-12);
        assert!((high.colour() - DAMP_DARK).abs() < 1e-12);
        assert!((low.colour() - DAMP_DARK * POOL_TURBID).abs() < 1e-12);
        assert!((low.rough(0.8) - POOL_ROUGH).abs() < 1e-12);
        assert!((high.rough(0.8) - 0.8 * DAMP_ROUGH).abs() < 1e-12);
        assert!(pool(0.1, 1.0, 0.9).damp < pool(0.2, 1.0, 0.9).damp);
        let text = "{\"format\":\"tickora-material\",\"version\":0,\"drawn\":\"layers\",\"layers\":[\"a\",\"b\",\"c\"],\"pools\":0.5}";
        assert_eq!(MaterialFile::parse(text).unwrap().material().pools, 0.5);
        let mirroring =
            "{\"format\":\"tickora-material\",\"version\":0,\"rough\":0.05,\"mirror\":0.5}";
        let water = MaterialFile::parse(mirroring).unwrap().material();
        assert_eq!(water.mirror, 0.5);
        assert_eq!(water.bytes()[12..16], 0.5f32.to_le_bytes());
        let over = "{\"format\":\"tickora-material\",\"version\":0,\"rough\":0.05,\"mirror\":1.5}";
        assert!(MaterialFile::parse(over).is_err());
        assert!(MaterialFile::parse(&text.replace("0.5", "4.5")).is_err());
    }

    #[test]
    fn layers_fade_only_where_their_colours_are_near_each_other() {
        let sums = |weights: [f64; 3]| (weights.iter().sum::<f64>() - 1.0).abs() < 1e-12;
        for paint in [[1.0, 0.0, 0.0], [0.0; 3], [1.0; 3], [0.2, 0.9, 0.8]] {
            for smoothness in [0.0, 0.25, 1.0] {
                let weights = layer_weights(paint, smoothness);
                assert!(sums(weights), "{paint:?} {smoothness}: {weights:?}");
            }
        }
        assert_eq!(layer_weights([1.0, 0.7, 0.0], 0.25), [1.0, 0.0, 0.0]);
        let near = layer_weights([1.0, 0.9, 0.0], 0.25);
        assert!(near[1] > 0.3 && near[1] < 0.5 && near[2] == 0.0, "{near:?}");
        let even = layer_weights([1.0; 3], 0.25);
        assert!(even.iter().all(|weight| (weight - 1.0 / 3.0).abs() < 1e-12));
        assert!(layer_weights([1.0, 0.1, 0.0], 1.0)[1] > 0.05);
    }

    #[test]
    fn a_file_of_layers_names_three_materials_and_says_what_is_wrong() {
        let mixing = Material {
            repeats: [1.0, 2.0, 0.5],
            ..Material::default().layered(0.4)
        };
        let text = MaterialFile::of(&Material::default())
            .with_layers(["rock", "broken", "dust"], &mixing)
            .text();
        let read = MaterialFile::parse(&text).unwrap();
        assert_eq!(read.text(), text);
        assert_eq!(read.layers().unwrap(), ["rock", "broken", "dust"]);
        let material = read.material();
        assert_eq!(material.drawn, Drawn::Layers);
        assert_eq!(material.smoothness, 0.4);
        assert_eq!(material.repeats, [1.0, 2.0, 0.5]);
        assert_eq!(material.check("wall"), Ok(()));
        let head = "{\"format\":\"tickora-material\",\"version\":0,\"drawn\":\"layers\"";
        let wrong = |rest: &str| MaterialFile::parse(&format!("{head}{rest}}}")).unwrap_err();
        for rest in [
            "",
            ",\"layers\":\"rock\"",
            ",\"layers\":[\"rock\",\"dust\"]",
            ",\"layers\":[\"rock\",\"dust\",3]",
        ] {
            assert!(wrong(rest).contains("name three materials"), "{rest}");
        }
        let three = ",\"layers\":[\"a\",\"b\",\"c\"]";
        assert!(wrong(&format!("{three},\"repeats\":[1,0,1]")).contains("\"repeats\""));
        assert!(wrong(&format!("{three},\"smoothness\":2")).contains("\"smoothness\""));
        let plain = "{\"format\":\"tickora-material\",\"version\":0,\"smoothness\":0.5}";
        let plain = MaterialFile::parse(plain).unwrap();
        assert!(plain.layers().is_none());
        assert!(plain.notes()[0].contains("only counts where"));
    }

    fn random_material(dice: &mut Dice) -> Material {
        let step = |dice: &mut Dice| (dice.next() * 100.0).round() as f32 / 100.0;
        let mut material = if dice.next() < 0.2 {
            Material::MATTE
        } else {
            Material::surface(step(dice), step(dice)).shining(step(dice))
        };
        if dice.next() < 0.3 {
            material = material.cut_out(step(dice));
        }
        if dice.next() < 0.3 {
            material.glow = [step(dice) * 4.0, step(dice), step(dice)];
        }
        if dice.next() < 0.3 {
            material.color = [step(dice), step(dice), step(dice)];
        }
        if dice.next() < 0.3 && material.shading == Shading::New {
            material.corners = step(dice);
        }
        material
    }

    #[test]
    fn a_thousand_files_are_read_back_with_the_same_bytes() {
        let mut dice = Dice(11);
        for _ in 0..1000 {
            let material = random_material(&mut dice);
            let mut file = MaterialFile::of(&material);
            if dice.next() < 0.5 {
                file = file.with_picture(Slot::Surface, "textures/iron_surface.png");
            }
            if dice.next() < 0.5 {
                file = file
                    .with_picture(Slot::Bumps, "normals/iron.png")
                    .with_bumps(2.0);
            }
            let text = file.text();
            let read = MaterialFile::parse(&text).unwrap();
            assert_eq!(read.text(), text);
            let close = |a: f32, b: f32| (a - b).abs() <= 1e-5 * a.abs().max(1.0);
            let (a, b) = (read.material(), material);
            assert_eq!((a.shading, a.drawn), (b.shading, b.drawn), "{text}");
            if b.drawn == Drawn::CutOut {
                assert!(close(a.cut_at, b.cut_at), "{text}");
            }
            if b.shading == Shading::New {
                let pairs = [
                    (a.metal, b.metal),
                    (a.rough, b.rough),
                    (a.shine, b.shine),
                    (a.corners, b.corners),
                ];
                assert!(pairs.iter().all(|(a, b)| close(*a, *b)), "{text}");
            }
            for channel in 0..3 {
                assert!(close(a.glow[channel], b.glow[channel]), "{text}");
                assert!(close(a.color[channel], b.color[channel]), "{text}");
            }
        }
    }

    #[test]
    fn a_file_keeps_what_it_does_not_know_and_names_what_is_wrong() {
        let text = "{\n  \"format\": \"tickora-material\",\n  \"version\": 0,\n  \"metal\": 1.0,\n  \"rough\": 0.35,\n  \"surface_picture\": \"textures/brass_surface.png\",\n  \"maker\": \"a tool of later\"\n}\n";
        let file = MaterialFile::parse(text).unwrap();
        assert_eq!(file.text(), text);
        assert_eq!(file.material().metal, 1.0);
        assert_eq!(file.material().shine, 0.5);
        assert_eq!(
            file.picture(Slot::Surface),
            Some("textures/brass_surface.png")
        );
        let wrong = |text: &str| MaterialFile::parse(text).unwrap_err();
        assert!(wrong("[]").contains("one JSON object"));
        assert!(wrong("{\"format\":\"other\",\"version\":0}").contains("\"format\""));
        assert!(wrong("{\"format\":\"tickora-material\",\"version\":9}").contains("version 9"));
        let head = "{\"format\":\"tickora-material\",\"version\":0,";
        assert!(wrong(&format!("{head}\"rough\":2}}")).contains("\"rough\""));
        assert!(wrong(&format!("{head}\"drawn\":\"fog\"}}")).contains("\"drawn\""));
        assert!(wrong(&format!("{head}\"glow\":[1,2]}}")).contains("\"glow\""));
        assert!(wrong(&format!("{head}\"color\":[1e39,1,1]}}")).contains("\"color\""));
        let glass = MaterialFile::parse(&format!("{head}\"drawn\":\"glass\"}}")).unwrap();
        assert_eq!(glass.material().drawn, Drawn::Solid);
        assert!(glass.notes()[0].contains("glass is not built yet"));
    }

    #[test]
    fn old_values_in_a_file_become_roughness_and_shine() {
        let head = "{\"format\":\"tickora-material\",\"version\":0,";
        let file =
            MaterialFile::parse(&format!("{head}\"specular\":0.25,\"specular_power\":0.5}}"))
                .unwrap();
        let material = file.material();
        assert_eq!(material.shading, Shading::New);
        assert!((material.rough - 0.49).abs() < 0.005);
        let glowing =
            MaterialFile::parse(&format!("{head}\"glow_picture\":\"textures/a.png\"}}")).unwrap();
        assert_eq!(glowing.material().glow, [1.0; 3]);
        assert_eq!(glowing.material().shading, Shading::Old);
    }

    #[test]
    fn surface_pictures_join_corners_roughness_and_metal() {
        let picture = |pixel: [u8; 4]| crate::Image {
            width: 1,
            height: 1,
            pixels: pixel.to_vec(),
        };
        let corners = picture([40, 1, 2, 255]);
        let metal_rough = picture([9, 120, 200, 255]);
        let both = join_surface_pictures(Some(&corners), Some(&metal_rough)).unwrap();
        assert_eq!(both.pixels, [40, 120, 200, 255]);
        let alone = join_surface_pictures(None, Some(&metal_rough)).unwrap();
        assert_eq!(alone.pixels, [255, 120, 200, 255]);
        let shaded = join_surface_pictures(Some(&corners), None).unwrap();
        assert_eq!(shaded.pixels, [40, 255, 255, 255]);
        assert_eq!(join_surface_pictures(None, None), None);
    }
}
