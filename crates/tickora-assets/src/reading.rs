use std::collections::BTreeMap;

use serde_json::Value;
use tickora_render::Reading;
use tickora_render::import::{LARGEST_UNIT_CM, SMALLEST_UNIT_CM, Up};

use crate::error::{AssetError, Problem};
use crate::json::{self, Node};
use crate::path::AssetPath;
use crate::source::AssetSource;

pub const READINGS_FILE: &str = "meshes/readings.json";
pub const UP: &str = "up";
pub const UNIT_CM: &str = "unit_cm";

pub(crate) type Readings = BTreeMap<String, Reading>;

fn reading(entry: &Node) -> Result<Reading, AssetError> {
    let mut read = Reading::default();
    for (name, value) in entry.fields()? {
        match name {
            UP => {
                let word = value.text()?;
                let up = Up::named(word);
                read.up = Some(up.ok_or_else(|| value.error("should be \"y\" or \"z\""))?);
            }
            UNIT_CM => {
                let unit = value.number()?;
                if !(SMALLEST_UNIT_CM..=LARGEST_UNIT_CM).contains(&unit) {
                    return Err(value.error(format!(
                        "should be from {SMALLEST_UNIT_CM} to {LARGEST_UNIT_CM}"
                    )));
                }
                read.unit_cm = Some(unit);
            }
            _ => return Err(value.error("is not known; there is \"up\" and \"unit_cm\"")),
        }
    }
    Ok(read)
}

fn readings_file() -> Result<AssetPath, AssetError> {
    AssetPath::new(READINGS_FILE).map_err(|e| AssetError::new(READINGS_FILE, Problem::BadPath, e))
}

pub(crate) fn readings_in(table: &Value) -> Result<Readings, AssetError> {
    let file = readings_file()?;
    let root = Node::root(&file, table);
    let entries = root.fields()?.into_iter();
    entries
        .map(|(model, entry)| Ok((model.to_string(), reading(&entry)?)))
        .collect()
}

pub fn read_readings(source: &dyn AssetSource) -> Result<BTreeMap<String, Reading>, AssetError> {
    let file = readings_file()?;
    let bytes = match source.read(&file) {
        Err(error) if error.problem == Problem::Missing => return Ok(BTreeMap::new()),
        read => read?,
    };
    readings_in(&json::parse(&file, &bytes)?)
}

pub fn reading_of(source: &dyn AssetSource, model: &AssetPath) -> Reading {
    let known = read_readings(source).unwrap_or_default();
    known.get(model.as_str()).copied().unwrap_or_default()
}
