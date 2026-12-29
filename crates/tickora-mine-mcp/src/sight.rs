use tickora_mine::{Mine, creature, look};
use tickora_render::{Display, Renderer, Rotator, Scene3, ViewMode};

pub const NEAREST_CM: f64 = 200.0;
pub const FARTHEST_CM: f64 = 400.0;
pub const LEAST_SHARE: f64 = 0.035;
const LEAST_PER_ROW: usize = 6;
const EDGE_ROWS: usize = 4;
const MOST_ASIDE_DEGREES: f64 = 25.0;
const PLAIN_TO_THE_EYE: u8 = 16;
const PICTURE: (u32, u32) = (640, 360);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sighting {
    pub apart_cm: f64,
    pub aside_degrees: f64,
    pub in_the_open: bool,
    pub share: f64,
    pub feet_in_the_picture: bool,
}

fn changed_rows(renderer: &Renderer, scene: &Scene3) -> Result<Vec<usize>, String> {
    let mut empty = scene.clone();
    creature::vanish(&mut empty);
    let picture = |scene: &Scene3| {
        let (width, height) = PICTURE;
        renderer
            .render3(
                scene,
                &scene.camera,
                ViewMode::Lit,
                &Display::default(),
                width,
                height,
            )
            .map(|(image, _)| image.pixels)
    };
    let (with, without) = (picture(scene)?, picture(&empty)?);
    let row_bytes = PICTURE.0 as usize * 4;
    Ok(with
        .chunks_exact(row_bytes)
        .zip(without.chunks_exact(row_bytes))
        .map(|(with, without)| {
            with.chunks_exact(4)
                .zip(without.chunks_exact(4))
                .filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) >= PLAIN_TO_THE_EYE))
                .count()
        })
        .collect())
}

impl Sighting {
    pub fn places(mine: &Mine) -> Sighting {
        let eye = look::eye(mine);
        let (here, there) = (mine.location(mine.player()), mine.location(mine.monster()));
        let to = [
            there.x.to_f64() - eye.location[0],
            there.y.to_f64() - eye.location[1],
        ];
        let [ahead, right, _] = Rotator::new(0.0, eye.yaw, 0.0).axes();
        let along = |axis: [f64; 3]| axis[0] * to[0] + axis[1] * to[1];
        Sighting {
            apart_cm: to[0].hypot(to[1]),
            aside_degrees: along(right).atan2(along(ahead)).to_degrees(),
            in_the_open: mine.grid().line_clear(&here, &there),
            share: 0.0,
            feet_in_the_picture: false,
        }
    }

    pub fn drawn(renderer: &Renderer, mine: &Mine, scene: &Scene3) -> Result<Sighting, String> {
        let mut without_shadows = scene.clone();
        for spot in &mut without_shadows.spots {
            spot.cast_shadows = false;
        }
        let rows = changed_rows(renderer, scene)?;
        let of_the_body = changed_rows(renderer, &without_shadows)?;
        let last_rows = &of_the_body[of_the_body.len() - EDGE_ROWS..];
        Ok(Sighting {
            share: rows.iter().sum::<usize>() as f64 / f64::from(PICTURE.0 * PICTURE.1),
            feet_in_the_picture: last_rows.iter().all(|shown| *shown < LEAST_PER_ROW),
            ..Sighting::places(mine)
        })
    }

    pub fn is_well_placed(&self) -> bool {
        (NEAREST_CM..=FARTHEST_CM).contains(&self.apart_cm)
            && self.aside_degrees.abs() <= MOST_ASIDE_DEGREES
            && self.in_the_open
    }

    pub fn is_clear(&self) -> bool {
        self.is_well_placed() && self.share >= LEAST_SHARE && self.feet_in_the_picture
    }
}
