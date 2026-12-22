use crate::image::Image;
use crate::tone;

pub const MAX_ANISOTROPY: u16 = 16;

const GAMMA: f64 = 2.2;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Content {
    Colour,
    Normal,
}

pub fn mip_level_count(width: u32, height: u32) -> u32 {
    32 - width.max(height).max(1).leading_zeros()
}

pub fn mip_size(width: u32, height: u32, level: u32) -> (u32, u32) {
    ((width >> level).max(1), (height >> level).max(1))
}

pub fn mip_chain(image: &Image, content: Content) -> Vec<Image> {
    let mut texels: Vec<[f64; 4]> = image
        .pixels
        .chunks(4)
        .map(|pixel| decode(pixel, content))
        .collect();
    let mut levels = vec![image.clone()];
    let (mut width, mut height) = (image.width, image.height);
    for level in 1..mip_level_count(image.width, image.height) {
        let next = mip_size(image.width, image.height, level);
        texels = downsample(&texels, (width, height), next);
        (width, height) = next;
        levels.push(Image {
            width,
            height,
            pixels: texels
                .iter()
                .flat_map(|texel| encode(*texel, content))
                .collect(),
        });
    }
    levels
}

fn decode(pixel: &[u8], content: Content) -> [f64; 4] {
    let channel = |index: usize| match content {
        Content::Colour => tone::decode_byte(pixel[index]),
        Content::Normal => f64::from(pixel[index]) / 255.0 * 2.0 - 1.0,
    };
    [
        channel(0),
        channel(1),
        channel(2),
        f64::from(pixel[3]) / 255.0,
    ]
}

fn encode(texel: [f64; 4], content: Content) -> [u8; 4] {
    let byte = |value: f64| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    let [r, g, b, a] = texel;
    match content {
        Content::Colour => {
            let [r, g, b] = [r, g, b].map(|v| byte(v.powf(1.0 / GAMMA)));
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
    let mut out = Vec::with_capacity(columns.len() * rows.len());
    for row in &rows {
        for column in &columns {
            let mut sum = [0.0; 4];
            for &(y, down) in row {
                for &(x, across) in column {
                    let texel = texels[y * from.0 as usize + x];
                    for (total, value) in sum.iter_mut().zip(texel) {
                        *total += value * down * across;
                    }
                }
            }
            out.push(sum);
        }
    }
    out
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
        let flat = image(7, 5, &vec![[13, 101, 250, 40]; 35]);
        for level in mip_chain(&flat, Content::Colour) {
            assert!(level.pixels.chunks(4).all(|p| p == [13, 101, 250, 40]));
        }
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
