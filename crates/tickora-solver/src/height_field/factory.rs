use super::create::create_height_field;
use super::types::{HEIGHT_FIELD_HOLE, HeightFieldData, HeightFieldDef};
use crate::math_functions::{PI, Vec3, sin};
use crate::real::Real;
use std::fs::File;
use std::io::Write;
use std::path::Path;

pub fn create_grid(
    row_count: i32,
    column_count: i32,
    scale: Vec3,
    make_holes: bool,
) -> HeightFieldData {
    let height_count = (row_count * column_count) as usize;
    let heights = vec![fix!(0.0); height_count];

    let cell_count = ((row_count - 1) * (column_count - 1)) as usize;
    let mut material_indices = vec![0u8; cell_count];

    for i in 0..row_count - 1 {
        for j in 0..column_count - 1 {
            let k = (i * (column_count - 1) + j) as usize;
            if make_holes && k > 0 && k.is_multiple_of(16) {
                material_indices[k] = HEIGHT_FIELD_HOLE;
            }
        }
    }

    let def = HeightFieldDef {
        heights,
        material_indices,
        scale,
        count_x: column_count,
        count_z: row_count,
        global_minimum_height: -fix!(256.0),
        global_maximum_height: fix!(256.0),
        clockwise_winding: false,
    };

    create_height_field(&def)
}

pub fn create_wave(
    row_count: i32,
    column_count: i32,
    scale: Vec3,
    row_frequency: Real,
    column_frequency: Real,
    make_holes: bool,
) -> HeightFieldData {
    let height_count = (row_count * column_count) as usize;
    let mut heights = vec![fix!(0.0); height_count];

    let omega_z = fix!(2.0) * PI * row_frequency;
    let omega_x = fix!(2.0) * PI * column_frequency;

    for i in 0..row_count {
        let row_height = sin(omega_z * (Real::from_int(i as i64)));
        for j in 0..column_count {
            let k = (i * column_count + j) as usize;
            let column_height = sin(omega_x * (Real::from_int(j as i64)));
            heights[k] = row_height * column_height;
        }
    }

    let cell_count = ((row_count - 1) * (column_count - 1)) as usize;
    let mut material_indices = vec![0u8; cell_count];

    for i in 0..row_count - 1 {
        for j in 0..column_count - 1 {
            let k = (i * (column_count - 1) + j) as usize;
            if make_holes && k > 0 && k.is_multiple_of(16) {
                material_indices[k] = HEIGHT_FIELD_HOLE;
            }
        }
    }

    let def = HeightFieldDef {
        heights,
        material_indices,
        scale,
        count_x: column_count,
        count_z: row_count,
        global_minimum_height: -fix!(256.0),
        global_maximum_height: fix!(256.0),
        clockwise_winding: false,
    };

    create_height_field(&def)
}

const DECIMALS: usize = 9;
const DECIMAL_SCALE: i128 = 1_000_000_000;

fn decimal_text(value: Real) -> String {
    let one = Real::ONE.raw() as i128;
    let scaled = (value.raw() as i128).abs() * DECIMAL_SCALE;
    let remainder = scaled % one;
    let mut digits = scaled / one;
    if 2 * remainder > one || (2 * remainder == one && digits % 2 == 1) {
        digits += 1;
    }
    let sign = if value < Real::ZERO { "-" } else { "" };
    format!(
        "{sign}{}.{:09}",
        digits / DECIMAL_SCALE,
        digits % DECIMAL_SCALE
    )
}

fn parse_decimal(text: &str) -> Option<Real> {
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    if fraction.len() > DECIMALS || !fraction.bytes().all(|digit| digit.is_ascii_digit()) {
        return None;
    }
    let whole: u64 = whole.parse().ok()?;
    let fraction: u32 = format!("{fraction:0<DECIMALS$}").parse().ok()?;
    let scaled = (whole as i128 * DECIMAL_SCALE + fraction as i128) * Real::ONE.raw() as i128;
    let raw = i64::try_from((scaled + DECIMAL_SCALE / 2) / DECIMAL_SCALE).ok()?;
    Some(Real::from_raw(if negative { -raw } else { raw }))
}

pub fn dump_height_data(data: &HeightFieldDef, file_name: impl AsRef<Path>) {
    let Ok(mut file) = File::create(file_name) else {
        return;
    };

    let _ = writeln!(file, "{} {}", data.count_x, data.count_z);
    let _ = writeln!(
        file,
        "{} {} {}",
        decimal_text(data.scale.x),
        decimal_text(data.scale.y),
        decimal_text(data.scale.z)
    );
    let _ = writeln!(
        file,
        "{} {}",
        decimal_text(data.global_minimum_height),
        decimal_text(data.global_maximum_height)
    );
    let _ = writeln!(file, "{}", i32::from(data.clockwise_winding));

    let height_count = (data.count_x * data.count_z) as usize;
    for i in 0..height_count {
        let _ = writeln!(file, "{}", decimal_text(data.heights[i]));
    }

    let material_count = ((data.count_x - 1) * (data.count_z - 1)) as usize;
    for i in 0..material_count {
        let material_index = data.material_indices.get(i).copied().unwrap_or(0);
        let _ = writeln!(file, "{material_index}");
    }
}

fn grid_size(count_x: i32, count_z: i32) -> Option<(usize, usize)> {
    if count_x < 2 || count_z < 2 {
        return None;
    }
    let height_count = count_x.checked_mul(count_z)?;
    let cell_count = (count_x - 1) * (count_z - 1);
    Some((height_count as usize, cell_count as usize))
}

pub fn load_height_field(file_name: impl AsRef<Path>) -> Option<HeightFieldData> {
    let text = std::fs::read_to_string(file_name).ok()?;
    let mut words = text.split_ascii_whitespace();

    let count_x: i32 = words.next()?.parse().ok()?;
    let count_z: i32 = words.next()?.parse().ok()?;
    let (height_count, material_count) = grid_size(count_x, count_z)?;

    let scale = Vec3 {
        x: parse_decimal(words.next()?)?,
        y: parse_decimal(words.next()?)?,
        z: parse_decimal(words.next()?)?,
    };
    let global_minimum_height = parse_decimal(words.next()?)?;
    let global_maximum_height = parse_decimal(words.next()?)?;
    let clockwise: i32 = words.next()?.parse().ok()?;

    let mut heights = Vec::new();
    for _ in 0..height_count {
        heights.push(parse_decimal(words.next()?)?);
    }

    let mut material_indices = Vec::new();
    for _ in 0..material_count {
        let material_index: i32 = words.next()?.parse().ok()?;
        material_indices.push(material_index as u8);
    }

    let def = HeightFieldDef {
        heights,
        material_indices,
        scale,
        count_x,
        count_z,
        global_minimum_height,
        global_maximum_height,
        clockwise_winding: clockwise != 0,
    };

    Some(create_height_field(&def))
}
