use super::create::create_height_field;
use super::types::{HEIGHT_FIELD_HOLE, HeightFieldData, HeightFieldDef};
use crate::math_functions::{PI, Vec3, compute_cos_sin};
use crate::real::Real;
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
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
        let row_height = compute_cos_sin(omega_z * (Real::from_int(i as i64))).sine;
        for j in 0..column_count {
            let k = (i * column_count + j) as usize;
            let column_height = compute_cos_sin(omega_x * (Real::from_int(j as i64))).sine;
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
    let whole: u32 = whole.parse().ok()?;
    let fraction: u32 = format!("{fraction:0<DECIMALS$}").parse().ok()?;
    let scaled = (whole as i128 * DECIMAL_SCALE + fraction as i128) * Real::ONE.raw() as i128;
    let raw = ((scaled + DECIMAL_SCALE / 2) / DECIMAL_SCALE) as i64;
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
        let _ = writeln!(file, "{}", data.material_indices[i]);
    }
}

pub fn load_height_field(file_name: impl AsRef<Path>) -> Option<HeightFieldData> {
    let file = File::open(file_name).ok()?;
    let mut lines = BufReader::new(file).lines().map_while(Result::ok);

    let dim_line = lines.next()?;
    let mut dim_parts = dim_line.split_whitespace();
    let count_x: i32 = dim_parts.next()?.parse().ok()?;
    let count_z: i32 = dim_parts.next()?.parse().ok()?;

    let scale_line = lines.next()?;
    let mut scale_parts = scale_line.split_whitespace();
    let scale = Vec3 {
        x: parse_decimal(scale_parts.next()?)?,
        y: parse_decimal(scale_parts.next()?)?,
        z: parse_decimal(scale_parts.next()?)?,
    };

    let bounds_line = lines.next()?;
    let mut bounds_parts = bounds_line.split_whitespace();
    let global_minimum_height: Real = parse_decimal(bounds_parts.next()?)?;
    let global_maximum_height: Real = parse_decimal(bounds_parts.next()?)?;

    let clockwise_line = lines.next()?;
    let clockwise: i32 = clockwise_line.trim().parse().ok()?;
    let clockwise_winding = clockwise != 0;

    let height_count = (count_x * count_z) as usize;
    let mut heights = Vec::with_capacity(height_count);
    for _ in 0..height_count {
        let line = lines.next()?;
        heights.push(parse_decimal(line.trim())?);
    }

    let material_count = ((count_x - 1) * (count_z - 1)) as usize;
    let mut material_indices = Vec::with_capacity(material_count);
    for _ in 0..material_count {
        let line = lines.next()?;
        let material_index: i32 = line.trim().parse().ok()?;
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
        clockwise_winding,
    };

    Some(create_height_field(&def))
}
