use std::collections::BTreeMap;
use std::sync::Arc;

use tickora_core::rng::Rng;
use tickora_render::decal::{DecalBox, DecalLook, Marks, Stain};
use tickora_render::marks::{self, Area, Laid, Place, Rules, Surface, Thing};
use tickora_render::{Mesh, MeshInstance, Rotator};

use super::boards;

const RULES: &str = include_str!("../../../../specs/mine/look/marks/mine.marks.json");
const FILE: &str = "mine.marks.json";
const TILE_CM: f64 = 300.0;
const HIGH_CM: f64 = 400.0;
const WAY_STEP_CM: f64 = 25.0;
const HIP_CM: f64 = 95.0;
const RAIL_CM: f64 = 30.0;
const SLEEPER_CM: f64 = 75.0;
const LAMP_DROP_CM: f64 = 12.0;
const ROCKS: [&str; 6] = [
    "look_wall_coal_",
    "look_wall_shale_",
    "look_wall_limewash_",
    "look_wall_fault_",
    "look_rock_",
    "look_wall_brick_wet_",
];
const WET_FLOORS: [&str; 2] = ["look_floor_drain_", "look_floor_wet_"];
const SEEPS_OF_TEN: [f64; 2] = [6.0, 9.0];
const DENSE: &str = "look_rock_";
const CAUSES: [&str; 3] = ["seep", "beside a seep", "iron"];
const SEEP_ALONG_CM: f64 = 115.0;
const SEEP_UP_CM: [f64; 2] = [168.0, 214.0];
const BESIDE_A_SEEP_CM: [f64; 2] = [24.0, 46.0];
const CABLE: &str = "look_line_";
const PIN_BEHIND_CM: f32 = -1.0;
const PIN_WIDE_CM: f64 = 10.0;
const AMOUNTS: [(&str, f64); 9] = [
    ("look_floor_wet_", 1.6),
    ("look_floor_drain_", 1.6),
    ("look_floor_damp_", 1.0),
    ("look_floor_brick_", 1.0),
    ("look_floor_dry_", 0.55),
    ("look_floor_coal_", 0.55),
    ("look_floor_stone_", 0.55),
    ("look_floor_lime_", 0.55),
    ("look_floor_bark_", 0.55),
];
const CUTS: &str = "marks/axe";
const CUTS_IN_OLD_WOOD: [f32; 3] = [0.1, 0.1, 0.112];
pub(super) const STAINED_LEVELS: usize = 2;

pub(super) struct Standing<'a> {
    pub name: &'a str,
    pub levels: &'a [Arc<Mesh>],
    pub at: [f64; 3],
    pub yaw: f64,
}

pub(super) struct Spot<'a> {
    pub seed: u64,
    pub middle: [f64; 2],
    pub open: [bool; 4],
    pub lamp_cm: Option<f64>,
    pub rail_yaw: Option<f64>,
    pub pieces: Vec<Standing<'a>>,
    pub by_hand: Vec<Stain>,
}

pub(super) struct Stained {
    pub marks: Vec<Vec<Option<Arc<Marks>>>>,
    pub said: Vec<String>,
    pub stains: usize,
}

fn amount(pieces: &[Standing<'_>]) -> f64 {
    let floor = |start: &str| pieces.iter().any(|piece| piece.name.starts_with(start));
    let found = AMOUNTS.iter().find(|(start, _)| floor(start));
    found.map_or(1.0, |(_, amount)| *amount)
}

fn on_the_wall(spot: &Spot<'_>, piece: &Standing<'_>, along: f64, up: f64) -> [f64; 3] {
    let (sin, cos) = piece.yaw.to_radians().sin_cos();
    let [ahead, right, level] = piece.at;
    let [x, y] = spot.middle;
    [x + ahead - sin * along, y + right + cos * along, level + up]
}

fn pins(piece: &Standing<'_>) -> Vec<[f64; 2]> {
    let mut found: Vec<[f64; 2]> = Vec::new();
    let corners = piece
        .levels
        .iter()
        .take(1)
        .flat_map(|mesh| &mesh.primitives);
    for [out, along, up] in corners.flat_map(|part| part.positions.iter().copied()) {
        let at = [f64::from(along), f64::from(up)];
        let known = |pin: &[f64; 2]| (pin[0] - at[0]).abs() < PIN_WIDE_CM;
        if out < PIN_BEHIND_CM && !found.iter().any(known) {
            found.push(at);
        }
    }
    found
}

fn seeps_and_iron(spot: &Spot<'_>) -> Vec<(String, &'static str, [f64; 3])> {
    let starts = |piece: &Standing<'_>, names: &[&str]| {
        names.iter().any(|name| piece.name.starts_with(name))
    };
    let wet = spot.pieces.iter().any(|piece| starts(piece, &WET_FLOORS));
    let mut found = Vec::new();
    for (at, piece) in spot.pieces.iter().enumerate() {
        if starts(piece, &ROCKS) {
            let mut rng = Rng::new(spot.seed, at as u64);
            let mut lot = |[low, high]: [f64; 2]| {
                low + (high - low) * f64::from(rng.next_u32()) / f64::from(u32::MAX)
            };
            let along = lot([-SEEP_ALONG_CM, SEEP_ALONG_CM]);
            let up = lot(SEEP_UP_CM);
            let aside = lot(BESIDE_A_SEEP_CM).copysign(-along);
            let runs =
                piece.name.starts_with(DENSE) || lot([0.0, 10.0]) < SEEPS_OF_TEN[usize::from(wet)];
            if runs {
                let seep = on_the_wall(spot, piece, along, up);
                let beside = on_the_wall(spot, piece, along + aside, up);
                found.push((format!("seep/{at:03}"), "seep", seep));
                found.push((format!("beside/{at:03}"), "beside a seep", beside));
            }
        }
        if piece.name.starts_with(CABLE) {
            for (pin, [along, up]) in pins(piece).into_iter().enumerate() {
                let at_pin = on_the_wall(spot, piece, along, up);
                found.push((format!("pin/{at:03}/{pin}"), "iron", at_pin));
            }
        }
    }
    found
}

fn thinned(rules: &Rules, amount: f64) -> Rules {
    let mut rules = rules.clone();
    for rule in &mut rules.rules {
        let caused = |near: &marks::Near| CAUSES.contains(&near.kind.as_str());
        if !rule.near.as_ref().is_some_and(caused) {
            rule.each_square_metre *= amount;
            rule.share *= amount;
        }
    }
    rules
}

fn aged(mut stain: Stain) -> Stain {
    if &*stain.material == CUTS {
        stain.color = CUTS_IN_OLD_WOOD;
    }
    stain
}

fn whole_on_a_board(laid: Laid, ids: &[String], instances: &[MeshInstance]) -> Option<Stain> {
    let on = ids.iter().position(|id| *id == laid.on);
    let boarded = on.filter(|at| boards::is_boarded(&instances[*at].mesh.name));
    match boarded {
        Some(at) if &*laid.stain.material == boards::CHALK => {
            boards::on_one_board(laid.stain, &instances[at])
        }
        _ => Some(laid.stain),
    }
}

fn things(spot: &Spot<'_>, sides: &[[f64; 2]; 4]) -> Vec<(String, &'static str, [f64; 3])> {
    let [x, y] = spot.middle;
    let mut found = vec![("way/middle".to_string(), "way", [x, y, HIP_CM])];
    if let Some(top) = spot.lamp_cm {
        found.push(("lamp".to_string(), "spot_light", [x, y, top - LAMP_DROP_CM]));
    }
    let steps = (TILE_CM / 2.0 / WAY_STEP_CM) as usize;
    for (side, towards) in sides
        .iter()
        .enumerate()
        .filter(|(side, _)| spot.open[*side])
    {
        for step in 1..=steps {
            let part = step as f64 * WAY_STEP_CM / (TILE_CM / 2.0);
            let at = [x + towards[0] * part, y + towards[1] * part, HIP_CM];
            found.push((format!("way/{side}/{step:02}"), "way", at));
        }
    }
    if let Some(yaw) = spot.rail_yaw {
        let (sin, cos) = yaw.to_radians().sin_cos();
        let sleepers = (TILE_CM / SLEEPER_CM) as usize;
        for sleeper in 0..sleepers {
            let along = (sleeper as f64 + 0.5) * SLEEPER_CM - TILE_CM / 2.0;
            for (name, across) in [("left", -RAIL_CM), ("right", RAIL_CM)] {
                let at = [
                    x + cos * along - sin * across,
                    y + sin * along + cos * across,
                    4.0,
                ];
                found.push((format!("rail/{sleeper}/{name}"), "rail", at));
            }
        }
    }
    found
}

pub(super) fn laid(
    spots: &[Spot<'_>],
    sides: &[[f64; 2]; 4],
    looks: &BTreeMap<String, DecalLook>,
    known: &(dyn Fn(&str) -> bool + Sync),
) -> Result<Stained, String> {
    let rules = Rules::parse(FILE, RULES)?;
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let mut stained = Stained {
        marks: Vec::with_capacity(spots.len()),
        said: Vec::new(),
        stains: 0,
    };
    for spot in spots {
        let instances: Vec<MeshInstance> = (spot.pieces.iter())
            .map(|piece| {
                let [ahead, right, up] = piece.at;
                let at = [spot.middle[0] + ahead, spot.middle[1] + right, up];
                let mut instance = MeshInstance::new(piece.levels[0].clone(), at);
                instance.rotation = Rotator::new(0.0, piece.yaw, 0.0);
                instance
            })
            .collect();
        let ids: Vec<String> = (spot.pieces.iter().enumerate())
            .map(|(at, piece)| format!("{at:03}/{}", piece.name))
            .collect();
        let surfaces: Vec<Surface<'_>> = (ids.iter().zip(&instances))
            .map(|(id, instance)| Surface { id, instance })
            .collect();
        let mut named = things(spot, sides);
        named.extend(seeps_and_iron(spot));
        let things: Vec<Thing<'_>> = (named.iter())
            .map(|(id, kind, at)| Thing { id, kind, at: *at })
            .collect();
        let area = Area {
            bounds: DecalBox {
                centre: [spot.middle[0], spot.middle[1], HIGH_CM / 2.0],
                rotation: Rotator::default(),
                size: [TILE_CM, TILE_CM, HIGH_CM],
            },
            seed: spot.seed,
            amount: 1.0,
        };
        let place = Place {
            surfaces: &surfaces,
            things: &things,
            looks,
            known,
        };
        let layout = marks::lay(
            &thinned(&rules, amount(&spot.pieces)),
            &area,
            &place,
            threads,
        );
        for said in layout.said {
            if !stained.said.contains(&said) && !said.contains("no surface fits") {
                stained.said.push(said);
            }
        }
        let whole = |laid| whole_on_a_board(laid, &ids, &instances);
        let stains = layout.laid.into_iter().filter_map(whole).map(aged);
        let stains: Vec<_> = stains.chain(spot.by_hand.iter().cloned()).collect();
        stained.stains += stains.len();
        let placed: Vec<(&MeshInstance, Vec<Arc<Mesh>>)> = (instances.iter().zip(&spot.pieces))
            .map(|(instance, piece)| {
                let kept = piece.levels.len().min(STAINED_LEVELS);
                (instance, piece.levels[..kept].to_vec())
            })
            .collect();
        let (cut, _) = marks::stick(&placed, &stains, threads);
        stained.marks.push(cut);
    }
    Ok(stained)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tickora_render::decal::Paints;

    const TABLE: &str = include_str!("../../../../specs/mine/look/laid.json");
    const FLOOR: &str = "look_floor_";
    const FIRST_FLOORS: [&str; 3] = ["wet", "damp", "dry"];

    #[test]
    fn the_rules_of_the_mine_read_and_lay_on_the_kit_alone() {
        let rules = Rules::parse(FILE, RULES).unwrap();
        assert!(rules.rules.len() >= 12, "{}", rules.rules.len());
        for rule in &rules.rules {
            assert!(rule.material.starts_with("marks/"), "{}", rule.name);
            assert!(!rule.on.is_empty(), "{}", rule.name);
            assert!(
                rule.on.iter().all(|on| on.starts_with("look_")),
                "{}",
                rule.name
            );
        }
    }

    #[test]
    fn only_axe_cuts_are_darkened_to_the_old_wood_and_their_rule_names_them() {
        let bounds = DecalBox {
            centre: [0.0; 3],
            rotation: Rotator::default(),
            size: [10.0; 3],
        };
        let of = |material| aged(Stain::new(material, Paints::Covers, bounds)).color;
        assert_eq!(of(CUTS), CUTS_IN_OLD_WOOD);
        assert_eq!(of("marks/chalk"), [1.0; 3]);
        let rules = Rules::parse(FILE, RULES).unwrap();
        assert!(rules.rules.iter().any(|rule| rule.material == CUTS));
    }

    #[test]
    fn the_pins_of_a_cable_are_found_where_its_mesh_has_them() {
        let pin = |along: f32| {
            [
                [-2.0, along, 180.0],
                [6.0, along + 1.0, 180.0],
                [-2.0, along + 1.0, 181.0],
            ]
        };
        let cable = tickora_render::Primitive {
            material: "look_iron".to_string(),
            base_color: [1.0; 4],
            positions: [pin(-60.0), pin(70.0)].concat(),
            normals: vec![[1.0, 0.0, 0.0]; 6],
            uvs: vec![[0.0; 2]; 6],
            colors: Vec::new(),
            indices: (0..6).collect(),
            normal_map: None,
        };
        let mesh = tickora_render::Mesh {
            name: "look_line_a".to_string(),
            primitives: vec![cable],
        };
        let found = pins(&Standing {
            name: "look_line_a",
            levels: &[mesh.into()],
            at: [0.0; 3],
            yaw: 0.0,
        });
        assert_eq!(found, [[-60.0, 180.0], [70.0, 180.0]]);
    }

    #[test]
    fn a_wet_floor_gets_more_stains_than_a_dry_one() {
        let floor = |name| Standing {
            name,
            levels: &[],
            at: [0.0; 3],
            yaw: 0.0,
        };
        let wet = amount(&[floor("look_floor_wet_0101_0000_a")]);
        let dry = amount(&[floor("look_floor_dry_0101_0000_a")]);
        assert!(wet > 2.0 * dry, "{wet} {dry}");
        assert_eq!(amount(&[floor("look_wall_brick_a")]), 1.0);
    }

    #[test]
    fn every_floor_of_the_table_has_its_share_of_stains_and_a_rule_that_names_it() {
        let table: serde_json::Value = serde_json::from_str(TABLE).unwrap();
        let rules = Rules::parse(FILE, RULES).unwrap();
        let named = |material: &str| {
            let on = |rule: &marks::Rule| rule.on.iter().any(|on| on == material);
            rules.rules.iter().any(on)
        };
        for pieces in table["tiles"].as_object().unwrap().values() {
            let name = pieces[0][0].as_str().unwrap();
            let kind = name
                .strip_prefix(FLOOR)
                .and_then(|rest| rest.split('_').next());
            let kind = kind.unwrap_or_else(|| panic!("{name} is no floor"));
            let start = format!("{FLOOR}{kind}_");
            assert!(AMOUNTS.iter().any(|(known, _)| *known == start), "{name}");
            let material = if FIRST_FLOORS.contains(&kind) {
                "look_floor".to_string()
            } else {
                format!("{FLOOR}{kind}")
            };
            assert!(
                named(&material),
                "no stain rule names {material}, of {name}"
            );
        }
    }

    #[test]
    fn water_comes_out_of_most_walls_of_rock_and_of_no_wall_of_boards() {
        let count = |wall: &str, floor: &str| {
            let of = |seed| {
                let standing = |name, at| Standing {
                    name,
                    levels: &[],
                    at,
                    yaw: 0.0,
                };
                let spot = Spot {
                    seed,
                    middle: [0.0; 2],
                    open: [true; 4],
                    lamp_cm: None,
                    rail_yaw: None,
                    pieces: vec![
                        standing(floor, [0.0; 3]),
                        standing(wall, [-150.0, 0.0, 0.0]),
                    ],
                    by_hand: Vec::new(),
                };
                let found = seeps_and_iron(&spot);
                assert!(
                    found
                        .iter()
                        .all(|(_, _, at)| at[0] == -150.0 && at[1].abs() < 150.0)
                );
                found.iter().filter(|(_, kind, _)| *kind == "seep").count()
            };
            (0..200).map(of).sum::<usize>()
        };
        let dry = count("look_wall_shale_low_a", "look_floor_stone_0101_0000_a");
        let wet = count("look_wall_shale_low_a", "look_floor_drain_0101_0000_a");
        assert!((90..150).contains(&dry), "{dry}");
        assert!(wet > dry + 20, "{wet} {dry}");
        assert_eq!(
            count("look_wall_boards_a", "look_floor_damp_0101_0000_a"),
            0
        );
    }

    #[test]
    fn hands_and_lamps_are_named_where_the_tile_is_open() {
        let spot = Spot {
            seed: 1,
            middle: [300.0, 600.0],
            open: [true, false, true, false],
            lamp_cm: Some(222.0),
            rail_yaw: Some(0.0),
            pieces: Vec::new(),
            by_hand: Vec::new(),
        };
        let sides = [[150.0, 0.0], [0.0, 150.0], [-150.0, 0.0], [0.0, -150.0]];
        let found = things(&spot, &sides);
        let of = |kind: &str| found.iter().filter(|thing| thing.1 == kind).count();
        assert_eq!(of("spot_light"), 1);
        assert_eq!(of("way"), 13);
        assert_eq!(of("rail"), 8);
        assert!(
            found
                .iter()
                .all(|thing| (thing.2[1] - 600.0).abs() <= RAIL_CM)
        );
    }
}
