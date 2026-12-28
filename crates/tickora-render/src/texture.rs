use std::sync::LazyLock;

use crate::image::Image;
use crate::tone;

pub const MAX_ANISOTROPY: u16 = 16;

const GAMMA: f64 = 2.2;
const CUT_LEVEL: f64 = 0.5;
const TEXELS_WORTH_A_THREAD: usize = 1 << 15;

static LIGHT_OF_A_BYTE: LazyLock<[f64; 256]> =
    LazyLock::new(|| std::array::from_fn(|byte| tone::decode_byte(byte as u8)));
static LEAST_LIGHT_OF_A_BYTE: LazyLock<[f64; 255]> =
    LazyLock::new(|| std::array::from_fn(|below| least_light_above(below as u8)));

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Sampling {
    #[default]
    Nearest,
    Trilinear {
        anisotropy: u16,
    },
}

impl Sampling {
    pub fn check(self) -> Result<(), String> {
        match self {
            Sampling::Trilinear { anisotropy } if !(1..=MAX_ANISOTROPY).contains(&anisotropy) => {
                Err(format!("anisotropy must be from 1 to {MAX_ANISOTROPY}"))
            }
            _ => Ok(()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Content {
    Colour,
    Normal,
    Data,
    Height,
    CutOut,
}

impl Content {
    pub fn keeping_holes(self) -> Content {
        match self {
            Content::Colour => Content::CutOut,
            other => other,
        }
    }
}

pub fn mip_level_count(width: u32, height: u32) -> u32 {
    32 - width.max(height).max(1).leading_zeros()
}

pub fn mip_size(width: u32, height: u32, level: u32) -> (u32, u32) {
    ((width >> level).max(1), (height >> level).max(1))
}

pub fn mip_chain(image: &Image, content: Content) -> Vec<Image> {
    let width = image.width as usize;
    let mut texels = by_rows(width, image.height as usize, |row, out: &mut [[f64; 4]]| {
        let pixels = &image.pixels[row * width * 4..(row + 1) * width * 4];
        for (texel, pixel) in out.iter_mut().zip(pixels.chunks_exact(4)) {
            *texel = decode(pixel, content);
        }
    });
    let mut levels = vec![image.clone()];
    let solid = match content {
        Content::CutOut => covered(&texels, 1.0),
        Content::Colour | Content::Normal | Content::Data | Content::Height => 1.0,
    };
    let keeps_holes = solid > 0.0 && solid < 1.0;
    let (mut width, mut height) = (image.width, image.height);
    for level in 1..mip_level_count(image.width, image.height) {
        let next = mip_size(image.width, image.height, level);
        texels = downsample(&texels, (width, height), next);
        (width, height) = next;
        let scale = if keeps_holes {
            scale_that_keeps(&texels, solid)
        } else {
            1.0
        };
        let across = width as usize;
        let pixels = by_rows(across, height as usize, |row, out: &mut [[u8; 4]]| {
            let texels = &texels[row * across..(row + 1) * across];
            for (pixel, &[r, g, b, a]) in out.iter_mut().zip(texels) {
                *pixel = encode([r, g, b, (a * scale).min(1.0)], content);
            }
        });
        levels.push(Image {
            width,
            height,
            pixels: pixels.into_flattened(),
        });
    }
    levels
}

fn by_rows<T: Copy + Default + Send>(
    width: usize,
    height: usize,
    fill: impl Fn(usize, &mut [T]) + Sync,
) -> Vec<T> {
    let mut out = vec![T::default(); width * height];
    if out.is_empty() {
        return out;
    }
    let most = std::thread::available_parallelism().map_or(1, usize::from);
    let threads = (out.len() / TEXELS_WORTH_A_THREAD).clamp(1, most.min(height));
    let rows = height.div_ceil(threads);
    let fill_from = |first: usize, part: &mut [T]| {
        for (at, row) in part.chunks_exact_mut(width).enumerate() {
            fill(first + at, row);
        }
    };
    std::thread::scope(|scope| {
        let mut parts = out.chunks_mut(rows * width).enumerate();
        let own = parts.next();
        for (number, part) in parts {
            let fill_from = &fill_from;
            scope.spawn(move || fill_from(number * rows, part));
        }
        if let Some((_, part)) = own {
            fill_from(0, part);
        }
    });
    out
}

fn covered(texels: &[[f64; 4]], scale: f64) -> f64 {
    let solid = texels
        .iter()
        .filter(|texel| texel[3] * scale >= CUT_LEVEL)
        .count();
    solid as f64 / texels.len().max(1) as f64
}

fn scale_that_keeps(texels: &[[f64; 4]], wanted: f64) -> f64 {
    let (mut low, mut high) = (0.25, 4.0);
    for _ in 0..12 {
        let middle = 0.5 * (low + high);
        if covered(texels, middle) < wanted {
            low = middle;
        } else {
            high = middle;
        }
    }
    let missed = |scale: f64| (covered(texels, scale) - wanted).abs();
    if missed(low) < missed(high) {
        low
    } else {
        high
    }
}

fn decode(pixel: &[u8], content: Content) -> [f64; 4] {
    let channel = |index: usize| match content {
        Content::Colour | Content::CutOut => LIGHT_OF_A_BYTE[usize::from(pixel[index])],
        Content::Normal => f64::from(pixel[index]) / 255.0 * 2.0 - 1.0,
        Content::Data | Content::Height => f64::from(pixel[index]) / 255.0,
    };
    [
        channel(0),
        channel(1),
        channel(2),
        f64::from(pixel[3]) / 255.0,
    ]
}

fn byte(value: f64) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn shown_byte(light: f64) -> u8 {
    byte(light.powf(1.0 / GAMMA))
}

fn least_light_above(below: u8) -> f64 {
    let (mut dark, mut bright) = (0.0_f64.to_bits(), 1.0_f64.to_bits());
    while bright - dark > 1 {
        let middle = dark + (bright - dark) / 2;
        if shown_byte(f64::from_bits(middle)) > below {
            bright = middle;
        } else {
            dark = middle;
        }
    }
    f64::from_bits(bright)
}

fn byte_of_light(light: f64) -> u8 {
    LEAST_LIGHT_OF_A_BYTE.partition_point(|least| *least <= light) as u8
}

fn encode(texel: [f64; 4], content: Content) -> [u8; 4] {
    let [r, g, b, a] = texel;
    match content {
        Content::Colour | Content::CutOut => {
            let [r, g, b] = [r, g, b].map(byte_of_light);
            [r, g, b, byte(a)]
        }
        Content::Normal => {
            let length = (r * r + g * g + b * b).sqrt();
            let unit = if length > 1e-6 {
                [r, g, b].map(|v| v / length)
            } else {
                [0.0, 0.0, 1.0]
            };
            let [r, g, b] = unit.map(|v| byte(v * 0.5 + 0.5));
            [r, g, b, byte(a)]
        }
        Content::Data | Content::Height => [byte(r), byte(g), byte(b), byte(a)],
    }
}

fn overlaps(source: u32, target: u32) -> Vec<Vec<(usize, f64)>> {
    let (source, target) = (u64::from(source), u64::from(target));
    (0..target)
        .map(|index| {
            let (low, high) = (index * source, (index + 1) * source);
            (low / target..high.div_ceil(target))
                .map(|texel| {
                    let covered = ((texel + 1) * target).min(high) - (texel * target).max(low);
                    (texel as usize, covered as f64 / source as f64)
                })
                .collect()
        })
        .collect()
}

fn downsample(texels: &[[f64; 4]], from: (u32, u32), to: (u32, u32)) -> Vec<[f64; 4]> {
    let columns = overlaps(from.0, to.0);
    let rows = overlaps(from.1, to.1);
    by_rows(columns.len(), rows.len(), |at, out: &mut [[f64; 4]]| {
        for (column, sum) in columns.iter().zip(out) {
            for &(y, down) in &rows[at] {
                for &(x, across) in column {
                    let texel = texels[y * from.0 as usize + x];
                    for (total, value) in sum.iter_mut().zip(texel) {
                        *total += value * down * across;
                    }
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(width: u32, height: u32, values: &[[u8; 4]]) -> Image {
        Image::new(width, height, values.concat()).unwrap()
    }

    fn grey(value: u8) -> [u8; 4] {
        [value, value, value, 255]
    }

    #[test]
    fn a_table_gives_every_light_the_byte_that_the_power_gives_it() {
        let edges = LEAST_LIGHT_OF_A_BYTE.iter().flat_map(|least| {
            let bits = least.to_bits();
            (bits - 3..=bits + 3).map(f64::from_bits)
        });
        let between = (0..=200_000).map(|step| f64::from(step) / 200_000.0);
        for light in edges.chain(between) {
            assert_eq!(byte_of_light(light), shown_byte(light), "{light}");
        }
        for value in 0..=255u8 {
            assert_eq!(
                LIGHT_OF_A_BYTE[usize::from(value)],
                tone::decode_byte(value)
            );
        }
    }

    #[test]
    fn many_threads_fill_the_rows_that_one_would() {
        let (width, height) = (301, 1_009);
        let filled = by_rows(width, height, |row, out| {
            for (at, value) in out.iter_mut().enumerate() {
                *value = row * width + at;
            }
        });
        assert!(filled.iter().copied().eq(0..width * height));
        assert!(by_rows::<u8>(0, 4, |_, _| {}).is_empty());
    }

    #[test]
    fn level_sizes_halve_each_side_down_to_one() {
        let sizes = |width: u32, height: u32| -> Vec<(u32, u32)> {
            let flat = image(width, height, &vec![grey(9); (width * height) as usize]);
            mip_chain(&flat, Content::Colour)
                .iter()
                .map(|level| (level.width, level.height))
                .collect()
        };
        assert_eq!(sizes(1, 1), [(1, 1)]);
        assert_eq!(sizes(4, 4), [(4, 4), (2, 2), (1, 1)]);
        assert_eq!(sizes(8, 2), [(8, 2), (4, 1), (2, 1), (1, 1)]);
        assert_eq!(sizes(5, 3), [(5, 3), (2, 1), (1, 1)]);
        assert_eq!(sizes(1, 7), [(1, 7), (1, 3), (1, 1)]);
    }

    #[test]
    fn colour_is_averaged_in_linear_space() {
        let checker = image(2, 2, &[grey(0), grey(255), grey(255), grey(0)]);
        let levels = mip_chain(&checker, Content::Colour);
        let half = (0.5f64.powf(1.0 / 2.2) * 255.0).round() as u8;
        assert_eq!(half, 186);
        assert_eq!(levels[0], checker);
        assert_eq!(levels[1].pixels, grey(half));
    }

    #[test]
    fn flat_colour_survives_every_level_of_an_odd_image() {
        let flat = image(7, 5, &[[13, 101, 250, 40]; 35]);
        for level in mip_chain(&flat, Content::Colour) {
            assert!(level.pixels.chunks(4).all(|p| p == [13, 101, 250, 40]));
        }
    }

    #[test]
    fn the_share_of_holes_stays_at_every_shrunk_level() {
        let mut state = 5u32;
        let mut pixels = Vec::new();
        for _ in 0..64 * 64 {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let hole = (state >> 8) % 100 < 30;
            pixels.push([200, 200, 200, if hole { 0 } else { 255 }]);
        }
        let grate = image(64, 64, &pixels);
        let solid = |level: &Image| {
            let kept = level.pixels.chunks(4).filter(|p| p[3] >= 128).count();
            kept as f64 / (level.width * level.height) as f64
        };
        let levels = mip_chain(&grate, Content::CutOut);
        let first = solid(&levels[0]);
        for level in &levels[1..3] {
            assert!((solid(level) - first).abs() < 0.06, "{}", solid(level));
        }
        let plain = mip_chain(&grate, Content::Colour);
        assert!(
            (solid(&plain[2]) - first).abs() > 0.1,
            "{}",
            solid(&plain[2])
        );
        assert_eq!(levels[2].pixels.chunks(4).next().unwrap()[..3], [200; 3]);
    }

    #[test]
    fn odd_sizes_weigh_every_source_texel() {
        let row = image(3, 1, &[grey(0), grey(0), grey(255)]);
        let third = ((1.0f64 / 3.0).powf(1.0 / 2.2) * 255.0).round() as u8;
        assert_eq!(mip_chain(&row, Content::Colour)[1].pixels, grey(third));
        let row = image(5, 1, &[grey(0), grey(0), grey(255), grey(0), grey(0)]);
        let fifth = (0.2f64.powf(1.0 / 2.2) * 255.0).round() as u8;
        assert_eq!(
            mip_chain(&row, Content::Colour)[1].pixels,
            [grey(fifth), grey(fifth)].concat()
        );
    }

    #[test]
    fn normals_are_averaged_as_vectors_and_renormalised() {
        let east = [218, 128, 218, 255];
        let west = [37, 128, 218, 255];
        let pair = image(2, 1, &[east, west]);
        let average = &mip_chain(&pair, Content::Normal)[1].pixels;
        assert_eq!(average[..], [128, 128, 255, 255]);
        let tilted = image(2, 1, &[east, [128, 218, 218, 255]]);
        let average = &mip_chain(&tilted, Content::Normal)[1].pixels;
        let vector: Vec<f64> = average[..3]
            .iter()
            .map(|&v| f64::from(v) / 255.0 * 2.0 - 1.0)
            .collect();
        let length = vector.iter().map(|v| v * v).sum::<f64>().sqrt();
        assert!((length - 1.0).abs() < 0.01, "{length}");
        assert_eq!(average[0], average[1]);
        assert!(average[0] > 160);
    }

    #[test]
    fn opposed_normals_fall_back_to_flat() {
        let pair = image(2, 1, &[[255, 128, 128, 255], [0, 127, 127, 255]]);
        assert_eq!(
            mip_chain(&pair, Content::Normal)[1].pixels,
            [128, 128, 255, 255]
        );
    }

    #[test]
    fn anisotropy_is_from_one_to_sixteen() {
        assert_eq!(Sampling::default(), Sampling::Nearest);
        assert!(Sampling::Nearest.check().is_ok());
        for anisotropy in [1, 8, 16] {
            assert!(Sampling::Trilinear { anisotropy }.check().is_ok());
        }
        for anisotropy in [0, 17] {
            assert!(Sampling::Trilinear { anisotropy }.check().is_err());
        }
    }
}
