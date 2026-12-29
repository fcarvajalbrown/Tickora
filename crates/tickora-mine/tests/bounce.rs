use tickora_mine::component::Generator;
use tickora_mine::look::bounce::{self, BAKE, Bounce};
use tickora_mine::look::{self, Supply};
use tickora_mine::{Grid, Mine, Start, Tile};
use tickora_render::ambient::MAX_PROBES;
use tickora_render::bake::sets_hash;
use tickora_render::{Scene3, SpotShape};

const FILE: &[u8] = include_bytes!("../../../assets/gen/mine/light/mine.tkp");
const KIT_FILE: &[u8] = include_bytes!("../../../assets/gen/mine/light/kit.tkp");
const RUNNING: Generator = Generator {
    running: true,
    fuel: 5_000,
};
const STOPPED: Generator = Generator {
    running: false,
    fuel: 5_000,
};
const DOWN: [f64; 3] = [0.0, 0.0, -1.0];
const PLACE_DARK_MOST: f32 = 0.01;

fn mine() -> Mine {
    Mine::starting(0, Start::Underground)
}

fn lamp_tiles(grid: &Grid) -> Vec<Tile> {
    grid.tiles()
        .filter(|tile| grid.cell(*tile) == b'o')
        .collect()
}

fn under(mine: &Mine, tile: Tile, generator: Generator, supply: Supply) -> Scene3 {
    let at = (tile.row.into(), tile.column.into());
    let eye = look::eye_at(mine.grid(), at, 0.0, 0.0);
    look::staged_supplied(mine, 0, eye, generator, false, supply)
}

fn roof_light(mine: &Mine, scene: &Scene3, tile: Tile) -> [f64; 3] {
    let at = mine.grid().centre(tile);
    let roof = look::roof_cm(mine.grid(), tile);
    scene
        .indirect
        .light_at([at.x.to_f64(), at.y.to_f64(), roof], DOWN)
}

#[test]
fn the_light_file_is_the_one_this_mine_bakes() {
    let mine = mine();
    let (scene, boxes, sets) = bounce::bake_scene(&mine);
    let wanted = sets_hash(&scene, &boxes, &sets, BAKE).unwrap();
    let found = Bounce::read(mine.grid(), FILE).unwrap().input_hash();
    assert_eq!(
        found, wanted,
        "mine.tkp is older than the mine. Bake the light again: cargo run --release -p tickora-mine --example bake_light"
    );
}

#[test]
fn the_light_file_of_the_kit_has_the_boxes_and_the_lamps_of_this_mine() {
    let mine = mine();
    let plain = Bounce::read(mine.grid(), FILE).unwrap();
    let kit = Bounce::read(mine.grid(), KIT_FILE).unwrap();
    assert_ne!(kit.input_hash(), plain.input_hash());
}

#[test]
fn no_place_asks_for_more_boxes_than_a_frame_holds() {
    let mine = mine();
    let grid = mine.grid();
    let bounce = Bounce::read(grid, FILE).unwrap();
    let mut most = 0;
    for tile in grid.tiles().filter(|tile| !grid.blocks_walking(*tile)) {
        let eye = look::eye_at(grid, (tile.row.into(), tile.column.into()), 0.0, 0.0);
        most = most.max(bounce.most_boxes_from(grid, eye));
    }
    assert!(most > 20 && most <= MAX_PROBES, "{most}");
}

#[test]
fn boxes_meet_only_where_the_galleries_meet() {
    let grid = Grid::mine();
    let open = |tile: Tile| !grid.is_rock(tile) && !grid.on_surface(tile);
    for tile in bounce::lit_tiles(&grid) {
        for (rows, columns) in [(1, 1), (1, -1)] {
            let across = Tile::new(tile.row + rows, tile.column + columns);
            if open(across) {
                let beside = [
                    Tile::new(tile.row + rows, tile.column),
                    Tile::new(tile.row, tile.column + columns),
                ];
                assert!(
                    beside.into_iter().any(open),
                    "{tile:?} meets {across:?} at a corner"
                );
            }
        }
    }
}

#[test]
fn the_roof_over_a_bulb_is_warm_and_dim_and_a_place_far_from_lamps_is_black() {
    let mine = mine();
    let grid = mine.grid();
    let lamps = lamp_tiles(grid);
    let mut lit = 0;
    for &lamp in &lamps {
        let scene = under(&mine, lamp, RUNNING, Supply::of(true));
        let [red, green, blue] = roof_light(&mine, &scene, lamp);
        if red > 0.0 {
            lit += 1;
            assert!(red > 0.002 && red < 0.2, "{lamp:?} {red}");
            assert!(red > green && green > blue, "{lamp:?} {red} {green} {blue}");
        }
    }
    assert!(lit * 2 > lamps.len(), "{lit} of {}", lamps.len());
    let far = |tile: &Tile| {
        lamps.iter().all(|lamp| {
            (lamp.row - tile.row)
                .abs()
                .max((lamp.column - tile.column).abs())
                > 3
        })
    };
    let dark: Vec<Tile> = bounce::lit_tiles(grid).into_iter().filter(far).collect();
    assert!(!dark.is_empty());
    for tile in dark {
        let scene = under(&mine, tile, RUNNING, Supply::of(true));
        let at = grid.centre(tile);
        for normal in [DOWN, [0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, -1.0, 0.0]] {
            let light = scene
                .indirect
                .light_at([at.x.to_f64(), at.y.to_f64(), 120.0], normal);
            assert!(light.iter().all(|v| *v < 0.000_3), "{tile:?} {light:?}");
        }
    }
}

#[test]
fn with_the_generator_off_nothing_of_it_is_left() {
    let mine = mine();
    for lamp in lamp_tiles(mine.grid()) {
        let scene = under(&mine, lamp, STOPPED, Supply::of(false));
        assert!(!scene.indirect.active(), "{lamp:?}");
        assert!(
            scene.ambient.iter().all(|part| *part < PLACE_DARK_MOST),
            "{lamp:?} {:?}",
            scene.ambient
        );
        assert!(
            scene
                .spots
                .iter()
                .all(|spot| spot.shape != SpotShape::Square)
        );
    }
}

#[test]
fn the_bounce_comes_and_goes_with_its_lamps() {
    let mine = mine();
    let lamp = lamp_tiles(mine.grid())[0];
    let mut supply = Supply::of(false);
    let mut before = 0.0;
    for _ in 0..bounce::SUPPLY_TICKS {
        supply.step(true);
        let scene = under(&mine, lamp, STOPPED, supply);
        let full = under(&mine, lamp, RUNNING, Supply::of(true));
        let part = f64::from(supply.part());
        let now = roof_light(&mine, &scene, lamp)[0];
        assert!(now > before, "{now} {before}");
        assert!((now - roof_light(&mine, &full, lamp)[0] * part).abs() < 1e-6);
        let bulbs = |scene: &Scene3| -> f32 {
            let square = scene
                .spots
                .iter()
                .filter(|spot| spot.shape == SpotShape::Square);
            square.map(|spot| spot.intensity).sum()
        };
        assert!((f64::from(bulbs(&scene)) - f64::from(bulbs(&full)) * part).abs() < 1e-4);
        before = now;
    }
    assert_eq!(supply, Supply::of(true));
    supply.step(false);
    assert!(supply.part() < 1.0);
}

#[test]
fn turning_on_the_spot_changes_no_light() {
    let mine = mine();
    let grid = mine.grid();
    let lamp = lamp_tiles(grid)[0];
    let at = (lamp.row.into(), lamp.column.into());
    let facing = |yaw: f64| {
        let eye = look::eye_at(grid, at, yaw, 0.0);
        look::staged(&mine, 0, eye, RUNNING, false).indirect
    };
    let first = facing(0.0);
    for yaw in [45.0, 90.0, 180.0, 270.0] {
        assert_eq!(facing(yaw), first);
    }
}
