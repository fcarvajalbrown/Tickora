use tickora_render::{Fog, Haze, Look, LookArea, Post, Scene3};

use super::{
    AMBIENT, EXPOSURE, Eye, FILL_INTENSITY, FOG, GLOW_INTENSITY, HOUSING_INTENSITY,
    HOUSING_RADIUS_CM, LAMP_COLOUR, LAMP_CONE_FALLOFF, LAMP_FALLOFF, LAMP_FOV, LAMP_HAZE,
    LAMP_RADIUS_CM, POST, TILE, centre, laid, tile_under,
};
use crate::grid::{Grid, Tile};

const MAP: &str = include_str!("../../../../specs/mine/look/places.txt");
const LONG_HAULAGE: char = 'b';
const BOARDED_ROAD: char = 'h';
const FADE_CM: f64 = TILE;
const HIGH_CM: f64 = 100_000.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Air {
    pub haze: f32,
    pub fill: f32,
    pub glow: f32,
    pub shade: f32,
    pub fov: f64,
    pub reach: f64,
    pub power: f32,
    pub saturation: f32,
    pub fog_density: f32,
    pub fog_end: f64,
    pub lamp: [f32; 3],
    pub dark: [f32; 3],
    pub cone_falloff: f32,
    pub bulb: f32,
    pub housing: f32,
    pub housing_reach: f64,
    pub haze_tint: [f32; 3],
    pub haze_near: f32,
    pub cool_shadows: f32,
    pub falloff: f32,
    pub shade_keeps: f32,
    pub fog_height_falloff: f32,
    pub bounce: f32,
    pub carried: f64,
    pub haze_by_distance: [(f64, f32); 4],
    pub glint: f32,
}

const MINE_WIDE: Air = Air {
    haze: LAMP_HAZE,
    fill: FILL_INTENSITY,
    glow: GLOW_INTENSITY,
    shade: 0.0,
    fov: LAMP_FOV,
    reach: LAMP_RADIUS_CM,
    power: 1.0,
    saturation: POST.saturation,
    fog_density: FOG.density,
    fog_end: FOG.end,
    lamp: LAMP_COLOUR,
    dark: AMBIENT,
    cone_falloff: LAMP_CONE_FALLOFF,
    bulb: 1.0,
    housing: HOUSING_INTENSITY,
    housing_reach: HOUSING_RADIUS_CM,
    haze_tint: Haze::PLAIN.tint,
    haze_near: Haze::PLAIN.near_cm,
    cool_shadows: POST.cool_shadows,
    falloff: LAMP_FALLOFF,
    shade_keeps: 0.0,
    fog_height_falloff: FOG.height_falloff,
    bounce: 1.0,
    carried: 1.0,
    haze_by_distance: [(0.0, 1.0); 4],
    glint: 0.0,
};
const BOARDED: Air = Air {
    haze: 0.0009,
    fill: 0.2,
    glow: 0.0,
    shade: 0.3,
    fov: 150.0,
    reach: 500.0,
    power: 5.0,
    saturation: 0.85,
    fog_density: 0.9,
    fog_end: 1_500.0,
    lamp: [1.0, 0.7, 0.38],
    dark: [0.005, 0.006, 0.0085],
    cone_falloff: 2.4,
    bulb: 2.0,
    housing: 3.0,
    housing_reach: 22.0,
    haze_tint: [0.8, 0.86, 1.0],
    haze_near: 55.0,
    cool_shadows: 1.0,
    falloff: 1.5,
    shade_keeps: 0.035,
    fog_height_falloff: 0.0,
    bounce: 7.0,
    carried: 4.0,
    haze_by_distance: [(0.0, 1.0); 4],
    glint: 0.0,
};
const ROADS: Air = Air {
    haze: 0.0004,
    power: 2.5,
    bounce: 14.0,
    carried: 5.5,
    glint: 1.0,
    haze_by_distance: [(60.0, 0.0), (220.0, 1.0), (450.0, 1.0), (1_000.0, 0.0)],
    fog_density: MINE_WIDE.fog_density,
    fog_end: MINE_WIDE.fog_end,
    fog_height_falloff: MINE_WIDE.fog_height_falloff,
    ..BOARDED
};
const ROADS_FROM: char = 'a';
const ROADS_TO: char = 's';
const OF_PLACES: [(char, Air); 2] = [
    (
        LONG_HAULAGE,
        Air {
            haze: 0.0,
            ..MINE_WIDE
        },
    ),
    (BOARDED_ROAD, BOARDED),
];

pub(super) fn letter(tile: Tile) -> Option<char> {
    let line = MAP.lines().nth(usize::try_from(tile.row).ok()?)?;
    let found = line.chars().nth(usize::try_from(tile.column).ok()?)?;
    found.is_ascii_lowercase().then_some(found)
}

fn of_place(letter: char) -> Air {
    let standard = laid::kit().is_some() && (ROADS_FROM..=ROADS_TO).contains(&letter);
    match OF_PLACES.iter().find(|(of, _)| *of == letter) {
        Some((BOARDED_ROAD, air)) => *air,
        _ if standard => ROADS,
        Some((_, air)) => *air,
        None => MINE_WIDE,
    }
}

pub(super) fn air(tile: Tile) -> Air {
    let mut air = letter(tile).map_or(MINE_WIDE, of_place);
    if laid::lamp_cm(tile).is_none() {
        air.shade = MINE_WIDE.shade;
        air.fov = MINE_WIDE.fov;
        air.reach = MINE_WIDE.reach;
        air.power = MINE_WIDE.power;
        air.glow = MINE_WIDE.glow;
        air.lamp = MINE_WIDE.lamp;
        air.cone_falloff = MINE_WIDE.cone_falloff;
        air.falloff = MINE_WIDE.falloff;
        air.shade_keeps = MINE_WIDE.shade_keeps;
        air.bounce = MINE_WIDE.bounce;
        air.carried = MINE_WIDE.carried;
        air.bulb = MINE_WIDE.bulb;
    }
    air
}

fn mine_wide() -> Look {
    Look {
        fog: FOG,
        post: POST,
        exposure: EXPOSURE,
        ambient: AMBIENT,
    }
}

fn look_of(air: &Air) -> Look {
    Look {
        fog: Fog {
            density: air.fog_density,
            end: air.fog_end,
            height_falloff: air.fog_height_falloff,
            ..FOG
        },
        post: Post {
            saturation: air.saturation,
            cool_shadows: air.cool_shadows,
            haze: Haze {
                tint: air.haze_tint,
                near_cm: air.haze_near,
            },
            ..POST
        },
        ambient: air.dark,
        ..mine_wide()
    }
}

pub(super) fn look_at(grid: &Grid, eye: Eye) -> Look {
    let under = tile_under(grid, eye.location[0], eye.location[1]);
    let mut areas = Vec::new();
    for row in under.row - 1..=under.row + 1 {
        for column in under.column - 1..=under.column + 1 {
            let tile = Tile { row, column };
            let air = air(tile);
            if air.saturation == MINE_WIDE.saturation && air.fog_density == MINE_WIDE.fog_density {
                continue;
            }
            let [x, y] = centre(grid, tile);
            areas.push(LookArea {
                min: [x - TILE / 2.0, y - TILE / 2.0, -HIGH_CM],
                max: [x + TILE / 2.0, y + TILE / 2.0, HIGH_CM],
                fade: FADE_CM,
                look: look_of(&air),
            });
        }
    }
    mine_wide().at(&areas, eye.location)
}

pub fn mine_wide_again(scene: &mut Scene3) {
    let wide = mine_wide();
    scene.post.saturation = wide.post.saturation;
    scene.post.cool_shadows = wide.post.cool_shadows;
    scene.post.haze = wide.post.haze;
    scene.fog.end = wide.fog.end;
    scene.fog.density = wide.fog.density;
    scene.fog.height_falloff = wide.fog.height_falloff;
    for spot in &mut scene.spots {
        if spot.haze > 0.0 && spot.haze != super::TORCH_HAZE as f32 {
            spot.haze = LAMP_HAZE;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::Start;
    use crate::look::eye_at;
    use crate::sim::Mine;

    #[test]
    fn every_place_of_the_map_is_a_letter_and_the_two_with_their_own_air_are_found() {
        assert_eq!(letter(Tile { row: 1, column: 8 }), Some(BOARDED_ROAD));
        assert_eq!(letter(Tile { row: 17, column: 4 }), Some(LONG_HAULAGE));
        assert_eq!(letter(Tile { row: 0, column: 0 }), None);
        assert_eq!(
            letter(Tile {
                row: -1,
                column: 400
            }),
            None
        );
        assert_eq!(air(Tile { row: 17, column: 4 }).haze, 0.0);
        assert_eq!(
            air(Tile {
                row: 10,
                column: 11
            }),
            MINE_WIDE
        );
        for air in OF_PLACES.map(|(_, air)| air).into_iter().chain([ROADS]) {
            assert!(look_of(&air).check().is_ok());
            assert!(air.fill <= MINE_WIDE.fill && air.haze <= MINE_WIDE.haze);
            assert!(air.fov < 180.0 && air.reach <= MINE_WIDE.reach && air.power > 0.0);
            assert!(air.cone_falloff > 0.0 && air.cool_shadows <= 1.0);
            assert!(
                air.shade == 0.0 || air.housing_reach < 30.0,
                "no light above a dish"
            );
            assert!(air.shade == 0.0 || (air.shade_keeps > 0.0 && air.shade_keeps < 0.2));
        }
    }

    #[test]
    fn the_look_of_a_place_comes_in_over_one_tile_and_no_other_place_is_touched() {
        let mine = Mine::starting(7, Start::Underground);
        let grid = mine.grid();
        let at = |row: f64, column: f64| look_at(grid, eye_at(grid, (row, column), 90.0, 0.0));
        assert_eq!(at(17.0, 4.0), mine_wide());
        assert_eq!(at(10.0, 11.0), mine_wide());
        assert_eq!(at(1.0, 9.0).post.saturation, 0.85);
        assert_eq!(at(1.0, 9.0).post.cool_shadows, 1.0);
        let coming = [(3.0, 7.0), (2.4, 7.0), (2.0, 7.0), (1.6, 7.0), (1.0, 7.0)]
            .map(|(row, column)| at(row, column).post.saturation);
        assert!(
            coming.windows(2).all(|pair| pair[1] <= pair[0]),
            "{coming:?}"
        );
        assert!(coming[0] > coming[4]);
    }
}
