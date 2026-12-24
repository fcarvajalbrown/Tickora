use egui::epaint::{CubicBezierShape, PathStroke};
use egui::{Color32, Mesh, Pos2, Rect, Shape, Stroke, pos2};

const FIRST_LINE: u32 = 0x2500;
const FIRST_BLOCK: u32 = 0x2580;
const LAST_BLOCK: u32 = 0x259F;
const ROUND: f32 = 0.55;

const ARMS: &str = "\
    1100 2200 0011 0022 1100 2200 0011 0022 1100 2200 0011 0022 0101 0201 0102 0202 \
    1001 2001 1002 2002 0110 0210 0120 0220 1010 2010 1020 2020 0111 0211 0121 0112 \
    0122 0221 0212 0222 1011 2011 1021 1012 1022 2021 2012 2022 1101 2101 1201 2201 \
    1102 2102 1202 2202 1110 2110 1210 2210 1120 2120 1220 2220 1111 2111 1211 2211 \
    1121 1112 1122 2121 1221 2112 1212 2221 2212 2122 1222 2222 1100 2200 0011 0022 \
    3300 0033 0301 0103 0303 3001 1003 3003 0310 0130 0330 3010 1030 3030 0311 0133 \
    0333 3011 1033 3033 3301 1103 3303 3310 1130 3330 3311 1133 3333 0101 1001 1010 \
    0110 0000 0000 0000 1000 0010 0100 0001 2000 0020 0200 0002 1200 0012 2100 0021 ";
const A_CODE: usize = 5;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Arm {
    None,
    Light,
    Heavy,
    Double,
}

pub fn is_drawn(letter: char) -> bool {
    (FIRST_LINE..=LAST_BLOCK).contains(&u32::from(letter))
}

pub fn draw(letter: char, cell: Rect, pixel: f32, ink: Color32, mesh: &mut Mesh) -> Option<Shape> {
    match u32::from(letter) {
        code @ FIRST_LINE..FIRST_BLOCK => lines(code, cell, pixel, ink, mesh),
        code @ FIRST_BLOCK..=LAST_BLOCK => {
            block(code, cell, pixel, ink, mesh);
            None
        }
        _ => None,
    }
}

fn arms(code: u32) -> [Arm; 4] {
    let start = (code - FIRST_LINE) as usize * A_CODE;
    let digits = &ARMS.as_bytes()[start..start + 4];
    [0, 1, 2, 3].map(|arm| match digits[arm] {
        b'1' => Arm::Light,
        b'2' => Arm::Heavy,
        b'3' => Arm::Double,
        _ => Arm::None,
    })
}

fn dashes(code: u32) -> u32 {
    match code {
        0x2504..=0x2507 => 3,
        0x2508..=0x250B => 4,
        0x254C..=0x254F => 2,
        _ => 1,
    }
}

fn turned(rect: Rect) -> Rect {
    Rect::from_min_max(pos2(rect.min.y, rect.min.x), pos2(rect.max.y, rect.max.x))
}

fn lines(code: u32, cell: Rect, pixel: f32, ink: Color32, mesh: &mut Mesh) -> Option<Shape> {
    let snap = |place: f32| (place / pixel).round() * pixel;
    let light = snap(cell.width() / 8.0).max(pixel);
    let start = |middle: f32| snap(middle - light / 2.0);
    let corner = pos2(start(cell.center().x), start(cell.center().y));
    let middle = Rect::from_min_size(corner, egui::Vec2::splat(light));
    match code {
        0x256D..=0x2570 => return Some(round_corner(code, cell, middle.center(), light, ink)),
        0x2571..=0x2573 => {
            let stroke = Stroke::new(light, ink);
            let rising = Shape::line_segment([cell.left_bottom(), cell.right_top()], stroke);
            let falling = Shape::line_segment([cell.left_top(), cell.right_bottom()], stroke);
            return Some(match code {
                0x2571 => rising,
                0x2572 => falling,
                _ => Shape::Vec(vec![rising, falling]),
            });
        }
        _ => {}
    }
    let [left, right, up, down] = arms(code);
    let parts = dashes(code);
    let mut add = |rect: Rect| {
        if parts == 1 {
            mesh.add_colored_rect(rect, ink);
            return;
        }
        let upright = rect.height() > rect.width();
        let whole = if upright { turned(rect) } else { rect };
        let step = whole.width() / parts as f32;
        for part in 0..parts {
            let from = snap(whole.left() + step * part as f32);
            let to = snap(whole.left() + step * (part as f32 + 1.0) - step * 0.35);
            let dash = Rect::from_x_y_ranges(from..=to.max(from + pixel), whole.y_range());
            mesh.add_colored_rect(if upright { turned(dash) } else { dash }, ink);
        }
    };
    let across = Beam {
        cell,
        middle,
        light,
        sides: [up, down],
    };
    let along = Beam {
        cell: turned(cell),
        middle: turned(middle),
        light,
        sides: [left, right],
    };
    across.draw(left, right, &mut add);
    along.draw(up, down, &mut |rect| add(turned(rect)));
    None
}

struct Beam {
    cell: Rect,
    middle: Rect,
    light: f32,
    sides: [Arm; 2],
}

impl Beam {
    fn row(&self, arm: Arm) -> Rect {
        match arm {
            Arm::Heavy => {
                let rows = self.middle.top()..=self.middle.bottom() + self.light;
                Rect::from_x_y_ranges(self.middle.x_range(), rows)
            }
            _ => self.middle,
        }
    }

    fn draw(&self, first: Arm, second: Arm, add: &mut dyn FnMut(Rect)) {
        for (arm, other, is_first) in [(first, second, true), (second, first, false)] {
            let span = |inner: f32| {
                if is_first {
                    self.cell.left()..=inner
                } else {
                    inner..=self.cell.right()
                }
            };
            match arm {
                Arm::None => {}
                Arm::Light | Arm::Heavy => {
                    let end = self.end_of_single(other, is_first);
                    let rows = self.row(arm).y_range();
                    add(Rect::from_x_y_ranges(span(end), rows));
                }
                Arm::Double => {
                    for (side, by) in [(0, -self.light), (1, self.light)] {
                        let end = self.end_of_double(side, is_first);
                        let rows = self.middle.translate(egui::vec2(0.0, by)).y_range();
                        add(Rect::from_x_y_ranges(span(end), rows));
                    }
                }
            }
        }
    }

    fn far_end(&self, is_first: bool, by: f32) -> f32 {
        if is_first {
            self.middle.right() + by
        } else {
            self.middle.left() - by
        }
    }

    fn end_of_single(&self, other: Arm, is_first: bool) -> f32 {
        let doubles = self.sides.map(|side| side == Arm::Double);
        let by = match doubles {
            [true, true] if other == Arm::None => -self.light,
            [false, false] if is_first && self.sides.contains(&Arm::Heavy) => self.light,
            [false, false] => 0.0,
            _ if other == Arm::None => self.light,
            _ => 0.0,
        };
        self.far_end(is_first, by)
    }

    fn end_of_double(&self, side: usize, is_first: bool) -> f32 {
        let by = match (self.sides[side], self.sides[1 - side]) {
            (Arm::Double, _) => -self.light,
            (Arm::None, Arm::Double) => self.light,
            _ => 0.0,
        };
        self.far_end(is_first, by)
    }
}

fn round_corner(code: u32, cell: Rect, middle: Pos2, light: f32, ink: Color32) -> Shape {
    let to_the_right = matches!(code, 0x256D | 0x2570);
    let downwards = matches!(code, 0x256D | 0x256E);
    let side = if to_the_right { 1.0 } else { -1.0 };
    let below = if downwards { 1.0 } else { -1.0 };
    let radius = cell.width().min(cell.height()) / 2.0;
    let edge_x = if to_the_right {
        cell.right()
    } else {
        cell.left()
    };
    let edge_y = if downwards { cell.bottom() } else { cell.top() };
    let from = pos2(middle.x + side * radius, middle.y);
    let to = pos2(middle.x, middle.y + below * radius);
    let curve = CubicBezierShape {
        points: [
            from,
            pos2(from.x - side * radius * ROUND, from.y),
            pos2(to.x, to.y - below * radius * ROUND),
            to,
        ],
        closed: false,
        fill: Color32::TRANSPARENT,
        stroke: PathStroke::NONE,
    };
    let mut points = vec![pos2(edge_x, middle.y)];
    points.extend(curve.flatten(None));
    points.push(pos2(middle.x, edge_y));
    Shape::line(points, Stroke::new(light, ink))
}

fn block(code: u32, cell: Rect, pixel: f32, ink: Color32, mesh: &mut Mesh) {
    let snap = |place: f32| (place / pixel).round() * pixel;
    let mut add = |[left, top, right, bottom]: [u8; 4], ink: Color32| {
        let x = |eighth: u8| snap(cell.left() + cell.width() * f32::from(eighth) / 8.0);
        let y = |eighth: u8| snap(cell.top() + cell.height() * f32::from(eighth) / 8.0);
        let rect = Rect::from_min_max(pos2(x(left), y(top)), pos2(x(right), y(bottom)));
        mesh.add_colored_rect(rect, ink);
    };
    let step = (code - FIRST_BLOCK) as u8;
    match step {
        0x00 => add([0, 0, 8, 4], ink),
        0x01..=0x08 => add([0, 8 - step, 8, 8], ink),
        0x09..=0x0F => add([0, 0, 16 - step, 8], ink),
        0x10 => add([4, 0, 8, 8], ink),
        0x11..=0x13 => add(
            [0, 0, 8, 8],
            ink.gamma_multiply(f32::from(step - 0x10) / 4.0),
        ),
        0x14 => add([0, 0, 8, 1], ink),
        0x15 => add([7, 0, 8, 8], ink),
        _ => {
            const QUARTERS: [u8; 10] = [
                0b0100, 0b1000, 0b0001, 0b1101, 0b1001, 0b0111, 0b1011, 0b0010, 0b0110, 0b1110,
            ];
            let filled = QUARTERS[usize::from(step - 0x16)];
            for (bit, place) in [
                (0b0001, [0, 0, 4, 4]),
                (0b0010, [4, 0, 8, 4]),
                (0b0100, [0, 4, 4, 8]),
                (0b1000, [4, 4, 8, 8]),
            ] {
                if filled & bit != 0 {
                    add(place, ink);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CELL: Rect = Rect {
        min: pos2(0.0, 0.0),
        max: pos2(8.0, 16.0),
    };

    fn covered(letter: char) -> Vec<Rect> {
        let mut mesh = Mesh::default();
        draw(letter, CELL, 1.0, Color32::WHITE, &mut mesh);
        let corners = mesh.vertices.chunks(4);
        corners
            .map(|corners| Rect::from_points(&[corners[0].pos, corners[3].pos]))
            .collect()
    }

    fn reaches(letter: char) -> [bool; 4] {
        let rects = covered(letter);
        let any = |test: &dyn Fn(&Rect) -> bool| rects.iter().any(test);
        [
            any(&|rect| rect.left() <= 0.0),
            any(&|rect| rect.right() >= 8.0),
            any(&|rect| rect.top() <= 0.0),
            any(&|rect| rect.bottom() >= 16.0),
        ]
    }

    #[test]
    fn every_line_reaches_the_edges_its_name_says() {
        for (letter, edges) in [
            ('─', [true, true, false, false]),
            ('│', [false, false, true, true]),
            ('┌', [false, true, false, true]),
            ('┘', [true, false, true, false]),
            ('┼', [true, true, true, true]),
            ('╔', [false, true, false, true]),
            ('╩', [true, true, true, false]),
            ('╋', [true, true, true, true]),
            ('╴', [true, false, false, false]),
        ] {
            assert_eq!(reaches(letter), edges, "{letter}");
        }
    }

    #[test]
    fn lines_of_neighbours_meet_in_the_same_rows() {
        let rows = |letter: char| {
            let rects = covered(letter);
            let at_the_right = rects.iter().find(|rect| rect.right() >= 8.0).unwrap();
            at_the_right.y_range()
        };
        for other in ['┌', '├', '┼', '└', '┬'] {
            assert_eq!(rows(other), rows('─'), "{other}");
        }
    }

    #[test]
    fn blocks_cover_their_share_of_the_cell() {
        let area = |letter| -> f32 { covered(letter).iter().map(Rect::area).sum() };
        for (letter, share) in [
            ('█', 1.0),
            ('▀', 0.5),
            ('▄', 0.5),
            ('▌', 0.5),
            ('▐', 0.5),
            ('▁', 0.125),
            ('▏', 0.125),
            ('▘', 0.25),
            ('▙', 0.75),
            ('▚', 0.5),
        ] {
            assert_eq!(area(letter) / CELL.area(), share, "{letter}");
        }
    }

    #[test]
    fn every_letter_of_the_two_groups_is_drawn() {
        for code in FIRST_LINE..=LAST_BLOCK {
            let letter = char::from_u32(code).unwrap();
            let mut mesh = Mesh::default();
            let shape = draw(letter, CELL, 1.0, Color32::WHITE, &mut mesh);
            assert!(is_drawn(letter));
            assert!(shape.is_some() || !mesh.is_empty(), "{code:x}");
        }
    }
}
