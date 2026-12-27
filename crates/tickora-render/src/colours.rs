pub type Light = [f64; 3];
pub type Rows = [Light; 3];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColourBlind {
    #[default]
    Off,
    Protanopia,
    Deuteranopia,
    Tritanopia,
}

const UNCHANGED: Rows = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
const PROTANOPIA: Rows = [
    [0.152286, 1.052583, -0.204868],
    [0.114503, 0.786281, 0.099216],
    [-0.003882, -0.048116, 1.051998],
];
const DEUTERANOPIA: Rows = [
    [0.367322, 0.860646, -0.227968],
    [0.280085, 0.672501, 0.047413],
    [-0.011820, 0.042940, 0.968881],
];
const TRITANOPIA: Rows = [
    [1.255528, -0.076749, -0.178779],
    [-0.078411, 0.930809, 0.147602],
    [0.004733, 0.691367, 0.303900],
];
const RED_GOES_TO_THE_OTHERS: Rows = [[0.0, 0.0, 0.0], [0.7, 1.0, 0.0], [0.7, 0.0, 1.0]];
const BLUE_GOES_TO_THE_OTHERS: Rows = [[1.0, 0.0, 0.7], [0.0, 1.0, 0.7], [0.0, 0.0, 0.0]];

fn through(rows: &Rows, light: Light) -> Light {
    rows.map(|row| row[0] * light[0] + row[1] * light[1] + row[2] * light[2])
}

impl ColourBlind {
    pub const ALL: [ColourBlind; 4] = [
        ColourBlind::Off,
        ColourBlind::Protanopia,
        ColourBlind::Deuteranopia,
        ColourBlind::Tritanopia,
    ];

    fn sight_and_shift(self) -> Option<(&'static Rows, &'static Rows)> {
        match self {
            ColourBlind::Off => None,
            ColourBlind::Protanopia => Some((&PROTANOPIA, &RED_GOES_TO_THE_OTHERS)),
            ColourBlind::Deuteranopia => Some((&DEUTERANOPIA, &RED_GOES_TO_THE_OTHERS)),
            ColourBlind::Tritanopia => Some((&TRITANOPIA, &BLUE_GOES_TO_THE_OTHERS)),
        }
    }

    pub fn seen(self, light: Light) -> Light {
        let sight = self.sight_and_shift().map(|(sight, _)| sight);
        through(sight.unwrap_or(&UNCHANGED), light)
    }

    pub fn helped(self, light: Light) -> Light {
        let Some((_, shift)) = self.sight_and_shift() else {
            return light;
        };
        let seen = self.seen(light);
        let lost = [0, 1, 2].map(|channel| light[channel] - seen[channel]);
        let moved = through(shift, lost);
        [0, 1, 2].map(|channel| light[channel] + moved[channel])
    }

    pub fn rows(self) -> Rows {
        let columns = UNCHANGED.map(|light| self.helped(light));
        [0, 1, 2].map(|row| [0, 1, 2].map(|column| columns[column][row]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(found: Light, wanted: Light) {
        for (found_one, wanted_one) in found.iter().zip(wanted) {
            assert!((found_one - wanted_one).abs() < 1e-5, "{found:?} {wanted:?}");
        }
    }

    fn apart(kind: ColourBlind, one: Light, other: Light) -> f64 {
        let shown = |light: Light| light.map(|channel| channel.clamp(0.0, 1.0));
        let [one, other] = [one, other].map(|light| shown(kind.seen(shown(light))));
        let squares = [0, 1, 2].map(|channel| (one[channel] - other[channel]).powi(2));
        squares.iter().sum::<f64>().sqrt()
    }

    #[test]
    fn pure_colours_become_what_the_published_tables_give() {
        let red = [1.0, 0.0, 0.0];
        let blue = [0.0, 0.0, 1.0];
        close(
            ColourBlind::Protanopia.helped(red),
            [1.0, 0.478897, 0.597282],
        );
        close(
            ColourBlind::Deuteranopia.helped(red),
            [1.0, 0.162790, 0.454695],
        );
        close(
            ColourBlind::Tritanopia.helped(blue),
            [0.666049, 0.339668, 1.0],
        );
    }

    #[test]
    fn grey_and_black_stay_as_they_are_for_everybody() {
        for kind in ColourBlind::ALL {
            for grey in [0.0, 0.001, 0.02, 0.5, 1.0] {
                close(kind.seen([grey; 3]), [grey; 3]);
                close(kind.helped([grey; 3]), [grey; 3]);
            }
        }
    }

    #[test]
    fn colours_that_look_alike_are_farther_apart_after_the_help() {
        let dark_red = [0.4, 0.05, 0.05];
        let dark_green = [0.05, 0.2, 0.05];
        let blue = [0.05, 0.2, 0.4];
        let teal = [0.05, 0.3, 0.15];
        for (kind, one, other) in [
            (ColourBlind::Protanopia, dark_red, dark_green),
            (ColourBlind::Deuteranopia, dark_red, dark_green),
            (ColourBlind::Tritanopia, blue, teal),
        ] {
            let without = apart(kind, one, other);
            let with = apart(kind, kind.helped(one), kind.helped(other));
            assert!(with > 2.0 * without, "{kind:?} {without} {with}");
        }
    }

    #[test]
    fn the_rows_for_the_shader_do_the_same_in_one_step() {
        for kind in ColourBlind::ALL {
            let light = [0.3, 0.6, 0.1];
            close(through(&kind.rows(), light), kind.helped(light));
        }
        assert_eq!(ColourBlind::Off.rows(), UNCHANGED);
    }
}
