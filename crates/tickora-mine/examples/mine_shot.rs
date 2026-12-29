use std::path::PathBuf;
use std::sync::Arc;

use tickora_core::input::InputLog;
use tickora_core::rng::Rng;
use tickora_core::sim::Runner;
use tickora_mine::component::Generator;
use tickora_mine::grid::TILE_CM;
use tickora_mine::{Belt, Command, Dream, Grid, Mine, Outcome, Start, Tile, Tools, creature, look};
use tickora_play::hunter;
use tickora_render::{
    AdapterChoice, Display, Grade, GradeTable, LampBox, PointLight, Relief, Renderer, Scene3,
    ViewMode,
};

const LAYOUT: &str = include_str!("../../../specs/mine/layout.txt");
const BOX_INTO_ROCK_CM: f64 = 60.0;
const MORE_LAMPS: &str = "TICKORA_MINE_MORE_LAMPS";
const USAGE: &str = "mine_shot [--out DIR] [--no-contact-shadows] [--wire|--unlit] [--size WIDTHxHEIGHT] [--eye-light SHARE] [--view-width DEGREES] [--lamp-box ROW COLUMN TOP LEFT BOTTOM RIGHT] [--relief off|simple|full] [--aside CM] [--grade off|NUMBERS] [--pick X,Y[;X,Y]] [NAME ROW COLUMN YAW PITCH lit|lamp|glow|torch|dark|new [MONSTER_ROW MONSTER_COLUMN]]\n\
ROW and COLUMN count tiles of specs/mine/layout.txt from 0 and may be fractional. \
Set TICKORA_MINE_MORE_LAMPS to draw the two bulbs of the switch that is off. lit is the generator running, lamp is the player's lamp with the generator off and its shutter closed, glow is the same with the shutter open, torch is both, open is both with the shutter open, dark is neither, new is a new game with the lamp on its rack, the door shut and the generator running. \
--lamp-box keeps the bulb at ROW and COLUMN in a box over the tiles from TOP and LEFT to BOTTOM and RIGHT. \
SHARE makes the little light at the eye, and with the lantern out the cold lights of the openings, stronger or weaker, 1 as the game has it. \
DEGREES is the width of the view, 60 to 80 in the game. \
--relief says how the depth of height pictures is drawn, full as the game starts. --aside moves the eye to its right. \
--grade leaves the colour grade out, or draws another: twelve numbers with commas between, shadows, middle and lights for red, green and blue, then contrast, the value it turns around and saturation. \
--pick draws nothing and names what lies behind each pixel of the picture, nearest first: the mesh, its material, its distance and place, and the stains on it. \
Without a view it renders the standard set. \
--unlit draws each surface in its own colour with no light, to measure how much light it gives back. \
--creature [NAME...] renders the monster's ranges and poses. \
--idea NAME [VIEW...], with the creature-ideas feature, renders the judging views of a creature to pick from, or of the present one with NAME now. \
--dream [NAME...] renders the dream: the cage, the stable, the chasm from its ledge, four layouts, a gangway, a bell and the gate. \
--mare [NAME...] renders the mare at 2, 5 and 10 m, across the chasm, in the stable, as she catches the player and in frames of each of her clips. \
--hide [NAME...] renders the hide at 2, 5 and 10 m, on the roof, coming at the player, and frames of each of its clips. \
--turn renders eight frames of the monster walking round a right angle. \
--walk renders twelve frames of a step of each of its walks. \
--way renders the way from the lamp room down to the vault. \
--events renders the weak roofs, the falls, the closed way in and the lift with its cage away, coming and landed. \
--crush renders what the player sees after a weak roof falls on them. \
--catch renders the frames after the monster catches the player with the lamp lit, off and run down. \
--hands renders the player's arms after driving the rules to each pose, at 1280x720; names after it pick the poses that begin with them.";

struct View {
    name: String,
    at: (f64, f64),
    yaw: f64,
    pitch: f64,
    light: String,
    monster: Option<Tile>,
}

fn view(name: &str, at: (f64, f64), yaw: f64, light: &str, monster: Option<(i32, i32)>) -> View {
    View {
        name: name.to_string(),
        at,
        yaw,
        pitch: -4.0,
        light: light.to_string(),
        monster: monster.map(|(row, column)| Tile::new(row, column)),
    }
}

fn standard() -> Vec<View> {
    vec![
        view("start_power", (20.0, 3.0), 90.0, "lit", None),
        view("start_lamp", (20.0, 3.0), 90.0, "lamp", None),
        view("start_dark", (20.0, 3.0), 90.0, "dark", None),
        view("tunnel_power", (13.0, 7.0), 0.0, "lit", None),
        view("tunnel_dark", (13.0, 7.0), 0.0, "dark", None),
        view("generator", (10.0, 11.4), 270.0, "lit", None),
        view("lift", (3.2, 23.0), 0.0, "lamp", None),
        view("can", (3.8, 2.0), 0.0, "lamp", None),
        view("monster_4m", (10.33, 7.0), 0.0, "lamp", Some((9, 7))),
        view("monster_12m", (13.0, 7.0), 0.0, "lamp", Some((9, 7))),
        view("monster_4m_power", (10.33, 7.0), 0.0, "lit", Some((9, 7))),
        view("monster_12m_power", (13.0, 7.0), 0.0, "lit", Some((9, 7))),
        view("lamp_near", (8.0, 6.3), 270.0, "lit", None),
        view("wall_2m", (8.17, 8.0), 0.0, "lamp", None),
    ]
}

fn way_down() -> Vec<View> {
    let shot = |name: &str, at: (f64, f64), yaw: f64, pitch: f64, light: &str| View {
        pitch,
        ..view(name, at, yaw, light, None)
    };
    vec![
        shot("way_01_start", (30.0, 6.0), 270.0, -4.0, "new"),
        shot("way_02_racks", (29.6, 5.6), 45.0, -4.0, "new"),
        shot("way_03_door_shut", (30.0, 5.2), 270.0, -4.0, "new"),
        shot("way_04_door_open", (30.0, 5.2), 270.0, -4.0, "torch"),
        shot("way_05_outside", (30.0, 3.6), 270.0, -2.0, "torch"),
        shot("way_06_yard", (31.6, 3.0), 0.0, 0.0, "torch"),
        shot("way_07_shed", (29.0, 3.0), 0.0, -4.0, "torch"),
        shot("way_08_landing", (26.6, 3.0), 0.0, -14.0, "torch"),
        shot("way_09_stair", (24.8, 3.0), 0.0, -12.0, "torch"),
        shot("way_10_mouth", (23.4, 3.0), 0.0, -14.0, "lit"),
        shot("way_11_vault", (22.4, 3.0), 0.0, -4.0, "lit"),
        shot("way_12_gallery", (21.0, 3.0), 0.0, -4.0, "lit"),
        shot("way_13_look_back", (20.0, 3.0), 180.0, 4.0, "lit"),
        shot("way_14_up_the_stair", (22.6, 3.0), 180.0, 24.0, "lit"),
        shot("way_15_vault_dark", (22.4, 3.0), 0.0, -4.0, "lamp"),
        shot("way_16_back_to_shed", (26.6, 3.0), 180.0, -2.0, "torch"),
        shot("way_17_cart_wreck", (3.0, 6.6), 90.0, -8.0, "lit"),
        shot("way_18_under_the_front", (24.0, 3.0), 0.0, 0.0, "torch"),
    ]
}

fn parse_grade(text: &str) -> Result<Option<Arc<GradeTable>>, String> {
    if text == "off" {
        return Ok(None);
    }
    let numbers: Vec<f32> = text
        .split(',')
        .map(|number| number.parse().map_err(|_| USAGE.to_string()))
        .collect::<Result<_, _>>()?;
    let numbers: [f32; 12] = numbers.try_into().map_err(|_| USAGE)?;
    let three = |from: usize| [numbers[from], numbers[from + 1], numbers[from + 2]];
    let grade = Grade {
        shadows: three(0),
        middle: three(3),
        lights: three(6),
        contrast: numbers[9],
        around: numbers[10],
        saturation: numbers[11],
    };
    Ok(Some(Arc::new(grade.table()?)))
}

fn parse(args: &[String]) -> Result<View, String> {
    let number = |index: usize| -> Result<f64, String> {
        args.get(index)
            .ok_or(USAGE)?
            .parse()
            .map_err(|_| USAGE.to_string())
    };
    Ok(View {
        name: args.first().ok_or(USAGE)?.clone(),
        at: (number(1)?, number(2)?),
        yaw: number(3)?,
        pitch: number(4)?,
        light: args.get(5).ok_or(USAGE)?.clone(),
        monster: match args.len() {
            8 => Some(Tile::new(number(6)? as i32, number(7)? as i32)),
            _ => None,
        },
    })
}

struct BoxedLamp {
    lamp: Tile,
    from: Tile,
    to: Tile,
}

impl BoxedLamp {
    fn parse(numbers: &[String]) -> Result<BoxedLamp, String> {
        let numbers: Vec<i32> = numbers
            .iter()
            .map(|number| number.parse().map_err(|_| USAGE.to_string()))
            .collect::<Result<_, _>>()?;
        let tile = |at: usize| Tile::new(numbers[at], numbers[at + 1]);
        Ok(BoxedLamp {
            lamp: tile(0),
            from: tile(2),
            to: tile(4),
        })
    }

    fn keep_in(&self, scene: &mut Scene3) -> Result<(), String> {
        let grid = Grid::parse(LAYOUT)?;
        let half = f64::from(TILE_CM) / 2.0;
        let middle = |tile: Tile| {
            let at = grid.centre(tile);
            [at.x.to_f64(), at.y.to_f64()]
        };
        let ([lamp_x, lamp_y], from, to) = (middle(self.lamp), middle(self.from), middle(self.to));
        let hangs_there =
            |[x, y, _]: [f64; 3]| (x - lamp_x).abs() < half && (y - lamp_y).abs() < half;
        let reach = half + BOX_INTO_ROCK_CM;
        let low = |axis: usize| from[axis].min(to[axis]) - reach;
        let high = |axis: usize| from[axis].max(to[axis]) + reach;
        let kept_in = Some(LampBox::between(
            [low(0), low(1), -100.0],
            [high(0), high(1), 500.0],
        ));
        for spot in &mut scene.spots {
            if hangs_there(spot.location) && spot.rotation.pitch == -90.0 {
                spot.kept_in = kept_in;
            }
        }
        for light in &mut scene.lights {
            if hangs_there(light.location) && !of_the_eye(light) {
                light.kept_in = kept_in;
            }
        }
        Ok(())
    }
}

fn parse_size(text: &str) -> Result<(u32, u32), String> {
    text.split_once('x')
        .and_then(|(width, height)| Some((width.parse().ok()?, height.parse().ok()?)))
        .ok_or_else(|| USAGE.to_string())
}

fn layout_with_monster(monster: Option<Tile>) -> Result<String, String> {
    let Some(tile) = monster else {
        return Ok(LAYOUT.to_string());
    };
    let mut rows: Vec<Vec<u8>> = LAYOUT.lines().map(|line| line.bytes().collect()).collect();
    for cell in rows.iter_mut().flatten() {
        if *cell == b'M' {
            *cell = b'.';
        }
    }
    let cell = rows
        .get_mut(tile.row as usize)
        .and_then(|row| row.get_mut(tile.column as usize))
        .filter(|cell| **cell == b'.' || **cell == b'o')
        .ok_or_else(|| format!("the monster cannot stand on {tile:?}"))?;
    *cell = b'M';
    Ok(rows
        .into_iter()
        .map(|row| String::from_utf8_lossy(&row).into_owned() + "\n")
        .collect())
}

fn scene(view: &View) -> Result<Scene3, String> {
    staged(view, |mine| mine)
}

fn staged(view: &View, staging: Staging) -> Result<Scene3, String> {
    let more_lamps = std::env::var_os(MORE_LAMPS).is_some_and(|set| !set.is_empty());
    let tools = Tools {
        more_lamps,
        ..Tools::ALL
    };
    let grid = Grid::parse(&tools.laid_out(&layout_with_monster(view.monster)?))?;
    let new_game = view.light == "new";
    let start = if new_game {
        Start::Surface
    } else {
        Start::Underground
    };
    let mine = staging(Mine::with_grid_from(grid, Rng::from_seed(1), start));
    let eye = look::eye_at(mine.grid(), view.at, view.yaw, view.pitch);
    let generator = Generator {
        running: new_game || matches!(view.light.as_str(), "lit" | "torch" | "open"),
        fuel: 1_000,
    };
    let mine = mine.with_the_shutter(!matches!(view.light.as_str(), "glow" | "open"));
    let lamp_on = matches!(view.light.as_str(), "lamp" | "glow" | "torch" | "open");
    Ok(look::staged(&mine, 0, eye, generator, lamp_on))
}

type Staging = fn(Mine) -> Mine;

fn events() -> Vec<(View, Staging)> {
    const WEAK: Tile = Tile { row: 6, column: 10 };
    const WEAK_SIDE: Tile = Tile { row: 3, column: 15 };
    const ARCH: Tile = Tile { row: 23, column: 3 };
    let gallery = (7.7, 10.0);
    let side = (3.0, 13.0);
    let stair = (20.6, 3.0);
    let lift = (3.2, 23.0);
    let up = |name: &str, at: (f64, f64), yaw: f64, light: &str| View {
        pitch: 5.0,
        ..view(name, at, yaw, light, None)
    };
    let facing = |name: &str, at: (f64, f64), yaw: f64, light: &str| View {
        pitch: -14.0,
        ..view(name, at, yaw, light, None)
    };
    let down = |name: &str, at: (f64, f64), light: &str| facing(name, at, 0.0, light);
    vec![
        (up("weak_standing", gallery, 0.0, "torch"), |mine| mine),
        (up("weak_standing_side", side, 90.0, "lit"), |mine| mine),
        (up("weak_fall_08", gallery, 0.0, "torch"), |mine| {
            mine.with_fallen_roof(WEAK, 8)
        }),
        (up("weak_fall_16", gallery, 0.0, "torch"), |mine| {
            mine.with_fallen_roof(WEAK, 16)
        }),
        (up("weak_fall_60", gallery, 0.0, "torch"), |mine| {
            mine.with_fallen_roof(WEAK, 60)
        }),
        (up("weak_settled", gallery, 0.0, "torch"), |mine| {
            mine.with_fallen_roof(WEAK, 600)
        }),
        (up("weak_settled_side", side, 90.0, "lit"), |mine| {
            mine.with_fallen_roof(WEAK_SIDE, 600)
        }),
        (up("way_in_open", stair, 180.0, "lamp"), |mine| mine),
        (up("way_in_fall_12", stair, 180.0, "lamp"), |mine| {
            mine.with_fallen_roof(ARCH, 12)
        }),
        (up("way_in_dust", stair, 180.0, "lamp"), |mine| {
            mine.with_fallen_roof(ARCH, 90)
        }),
        (up("way_in_closed", stair, 180.0, "lamp"), |mine| {
            mine.with_fallen_roof(ARCH, 600)
        }),
        (down("way_in_from_landing", (26.6, 3.0), "torch"), |mine| {
            mine.with_fallen_roof(ARCH, 600)
        }),
        (down("way_in_from_above", (25.2, 3.0), "torch"), |mine| {
            mine.with_fallen_roof(ARCH, 600)
        }),
        (up("lift_away", lift, 0.0, "torch"), |mine| mine),
        (up("lift_coming", lift, 0.0, "torch"), |mine| {
            mine.with_cage_after(610)
        }),
        (up("lift_landed", lift, 0.0, "torch"), |mine| {
            mine.with_cage_after(720)
        }),
        (
            View {
                pitch: -22.0,
                ..view("crank", (2.1, 23.1), 35.0, "torch", None)
            },
            |mine| mine,
        ),
        (facing("roof_propped", (6.7, 20.0), 0.0, "torch"), |mine| {
            mine
        }),
        (facing("prop_loose", (13.0, 3.6), 90.0, "torch"), |mine| {
            mine
        }),
    ]
}

type Act = fn(&mut creature::Body);

fn creature_views() -> Vec<(View, Act)> {
    let still: Act = |_| {};
    let quarter: Act = |body| {
        body.heading += 40.0;
    };
    let side: Act = |body| {
        body.heading += 90.0;
    };
    let listening: Act = |body| {
        body.listen = 1.0;
        body.time = 38.0;
        body.heading += 25.0;
    };
    let lunge: Act = |body| body.lunge = 1.0;
    let hunting: Act = |body| {
        body.hunt = 1.0;
        body.stride(55.0);
    };
    let far = (13.0, 7.0);
    let near = (10.33, 7.0);
    let middle = (11.0, 7.0);
    let caught = (9.37, 7.0);
    let mut views: Vec<(View, Act)> = [
        ("far_lamp", far, "lamp", still),
        ("far_power", far, "lit", still),
        ("nine_lamp", (12.0, 7.0), "lamp", still),
        ("middle_lamp", middle, "lamp", hunting),
        ("near_lamp", near, "lamp", still),
        ("near_power", near, "lit", still),
        ("near_quarter", near, "lamp", quarter),
        ("near_side", near, "lamp", side),
        ("near_side_power", near, "lit", side),
        ("idle", near, "lit", still),
        ("listening", near, "lamp", listening),
        ("lunge", near, "lamp", lunge),
        ("caught", caught, "lamp", lunge),
    ]
    .into_iter()
    .map(|(name, at, light, act)| (view(name, at, 0.0, light, Some((9, 7))), act))
    .collect();
    for (metres, row) in [(2, 9.67), (5, 10.67), (10, 12.33)] {
        for (light, look) in [("lamp", "lantern"), ("lit", "power")] {
            let name = format!("at_{metres:02}m_{look}");
            views.push((view(&name, (row, 7.0), 0.0, light, Some((9, 7))), still));
        }
    }
    views
}

fn hide_views() -> Result<Vec<(String, Scene3)>, String> {
    const PLACE: Tile = Tile { row: 9, column: 7 };
    let body_in = |eye: [f64; 3]| {
        let mine = Mine::starting(1, Start::Underground).with_the_hide_at(PLACE);
        creature::hide::Body::of(&mine, 0, eye).expect("it hangs there")
    };
    let mut scenes = Vec::new();
    for (metres, row) in [(2, 9.67), (5, 10.67), (10, 12.33)] {
        for (light, look) in [("lamp", "lantern"), ("lit", "power"), ("dark", "dark")] {
            for (part, pitch) in [("level", -4.0), ("aimed", 4.0)] {
                let name = format!("hang_{metres:02}m_{look}_{part}");
                let view = View {
                    pitch,
                    ..view(&name, (row, 7.0), 0.0, light, None)
                };
                let mut scene = scene(&view)?;
                let body = body_in(scene.camera.location);
                creature::hide::appear(&mut scene, &body);
                scenes.push((name, scene));
            }
        }
    }
    let clips = [
        ("hang", 4, false),
        ("shrink", 4, false),
        ("crawl", 6, false),
        ("drop", 8, true),
        ("burst", 4, true),
        ("fly", 6, false),
    ];
    for (clip, frames, faces) in clips {
        for frame in 0..frames {
            let along =
                f64::from(frame) / f64::from(if clip == "drop" { frames - 1 } else { frames });
            let name = format!("clip_{clip}_{frame}");
            let up = View {
                pitch: if clip == "burst" || clip == "drop" {
                    0.0
                } else {
                    12.0
                },
                ..view(&name, (9.6, 7.0), 0.0, "lamp", None)
            };
            let mut scene = scene(&up)?;
            let eye = scene.camera.location;
            let mut body = body_in(eye).posed_as(clip, along);
            let near = [eye[0] + 66.0, eye[1], eye[2] - 6.0];
            match clip {
                "drop" => {
                    let from = [eye[0] + 150.0, eye[1], body.at[2]];
                    body.at = [0, 1, 2].map(|i| from[i] + (near[i] - from[i]) * along);
                }
                "burst" => body.at = near,
                "fly" => body.at[2] = 172.0,
                _ => {}
            }
            body.heading = if faces { 180.0 } else { 60.0 };
            creature::hide::appear(&mut scene, &body);
            scenes.push((name, scene));
        }
    }
    for light in ["lamp", "lit", "dark"] {
        let name = format!("face_{light}");
        let mut scene = scene(&view(&name, (12.0, 7.0), 0.0, light, None))?;
        let eye = scene.camera.location;
        let mut body = body_in(eye).posed_as("burst", 0.3);
        body.at = [eye[0] + 66.0, eye[1], eye[2] - 6.0];
        body.heading = 180.0;
        creature::hide::appear(&mut scene, &body);
        scenes.push((name, scene));
    }
    Ok(scenes)
}

fn dream_views() -> Vec<(String, Scene3)> {
    let asleep = |seed: u64| Mine::starting(seed, Start::Dream);
    let stable = |seed: u64| asleep(seed).dreaming(Dream::already_in_the_stable);
    let shown = |mine: &Mine| look::scene3(mine, 40, look::eye(mine));
    let stood = |seed: u64, tile: Tile, yaw: i32, pitch: i32| {
        stable(seed).dreaming(|dream| dream.standing_at(tile, yaw, pitch))
    };
    let mut views = vec![("cage".to_string(), shown(&asleep(1).dreaming(Dream::awake)))];
    for (name, row, yaw, pitch) in [
        ("stable-start", 66, 0, 0),
        ("stable-stalls", 57, 3_500, -500),
        ("stable-water", 60, 0, -3_500),
        ("stable-mouth", 44, 0, 0),
        ("ledge", 38, 0, -600),
        ("ledge-down", 37, 0, -4_000),
    ] {
        let mine = stood(1, Tile::new(row, 12), yaw, pitch);
        views.push((name.to_string(), shown(&mine)));
    }
    for seed in 1..=4 {
        let mine = stood(seed, Tile::new(38, 9), 700, -300);
        views.push((format!("seed-{seed}"), shown(&mine)));
    }
    let mine = stable(1);
    let place = mine.dream().expect("it starts asleep").place().clone();
    let gangway = place.links.iter().position(|link| link.is_gangway);
    let gangway = gangway.expect("every layout has gangways");
    let along = if place.links[gangway].along_x {
        0
    } else {
        9_000
    };
    let first = place.links[gangway].tiles[0];
    let end = place.links[gangway].tiles[place.links[gangway].tiles.len() - 1];
    let near = if along == 0 {
        Tile::new(end.row + 1, end.column)
    } else {
        Tile::new(first.row, first.column - 1)
    };
    let bell = place.pillars[place.farthest_bell().expect("there are bells")];
    let ahead = f64::from(bell.middle.row - bell.bell.row);
    let aside = f64::from(bell.bell.column - bell.middle.column);
    let to_the_bell = (aside.atan2(ahead).to_degrees() * 100.0) as i32;
    let crank = place.crank();
    for (name, tile, yaw, pitch) in [
        ("gangway", near, along, -2_500),
        (
            "on-the-gangway",
            place.links[gangway].tiles[1],
            along,
            -1_500,
        ),
        ("bell", bell.middle, to_the_bell, -500),
        (
            "back",
            place.pillars[place.pillars.len() / 2].middle,
            18_000,
            -400,
        ),
        ("gate", Tile::new(crank.row + 2, 11), 2_000, 200),
        ("crank", crank, 800, -3_000),
    ] {
        views.push((name.to_string(), shown(&stood(1, tile, yaw, pitch))));
    }
    let raised = stood(1, Tile::new(crank.row + 2, 11), 1_000, 200)
        .dreaming(|dream| dream.with_gate_wound(900));
    views.push(("gate-raised".to_string(), shown(&raised)));
    let falling =
        stood(1, near, along, -2_500).dreaming(|dream| dream.with_gangway_down(gangway, 34));
    let over_the_sea = stood(1, Tile::new(38, 9), 700, -3_000);
    for tick in [0, 60, 120] {
        let scene = look::scene3(&over_the_sea, tick, look::eye(&over_the_sea));
        views.push((format!("sea-{tick:03}"), scene));
    }
    for (name, beast_fell) in [("ending-fell", true), ("ending-followed", false)] {
        let mine = stable(1).dreaming(|dream| dream.won(beast_fell));
        for tick in [200, 1_200] {
            let scene = look::scene3(&mine, tick, look::eye(&mine));
            views.push((format!("{name}-{tick}"), scene));
        }
    }
    views.push(("gangway-falls".to_string(), shown(&falling)));
    views
}

fn mare_views() -> Vec<(String, Scene3)> {
    use creature::mare;
    const HERS: Tile = Tile {
        row: 38,
        column: 16,
    };
    let night = |hers: Tile, his: Tile, yaw: i32, pitch: i32, lit: bool| {
        Mine::starting(1, Start::Dream)
            .dreaming(Dream::already_in_the_stable)
            .dreaming(|dream| dream.standing_at(his, yaw, pitch))
            .dreaming(|dream| dream.with_the_mare_at(hers, his, hunter::Act::Prowl))
            .dreaming(|dream| {
                if lit {
                    dream
                } else {
                    dream.with_the_lamp_out()
                }
            })
    };
    let shown = |mine: &Mine, act: &dyn Fn(&mut mare::Body)| {
        let eye = look::eye(mine);
        let mut scene = look::scene3(mine, 40, eye);
        let dream = mine.dream().expect("it starts asleep");
        let mut body = mare::Body::of(dream, 40, eye.location).expect("she is there");
        act(&mut body);
        mare::vanish(&mut scene);
        mare::appear(&mut scene, &body);
        scene
    };
    let mut views = Vec::new();
    for (metres, columns) in [(2, 2), (5, 4), (10, 7)] {
        for (lit, light) in [(true, "lantern"), (false, "dark")] {
            for (side, turned) in [("front", 0.0), ("quarter", 40.0), ("side", 90.0)] {
                let his = Tile::new(38, HERS.column - columns);
                let mine = night(HERS, his, 9_000, -200, lit);
                let name = format!("at_{metres:02}m_{light}_{side}");
                let act = |body: &mut mare::Body| {
                    *body = body.posed_as("walk", 0.1);
                    body.heading += turned;
                };
                views.push((name, shown(&mine, &act)));
            }
        }
    }
    let ledge = Tile::new(38, 12);
    let far = Mine::starting(1, Start::Dream);
    let pillars = far
        .dream()
        .expect("it starts asleep")
        .place()
        .pillars
        .clone();
    let middle = pillars.iter().find(|p| p.rank == 2 && p.lane == 1);
    let near = pillars.iter().find(|p| p.rank == 1);
    for (name, stand) in [
        ("across_10m", near.map(|p| p.middle)),
        ("across_25m", middle.or(pillars.last()).map(|p| p.middle)),
        ("across_48m", Some(Tile::new(5, 10))),
    ] {
        let stand = stand.expect("every layout has pillars");
        let along = f64::from(ledge.row - stand.row);
        let aside = f64::from(stand.column - ledge.column);
        let yaw = (aside.atan2(along).to_degrees() * 100.0) as i32 - 1_100;
        for (pose, turned) in [("listen", 80.0), ("walk", 60.0)] {
            let mine = night(stand, ledge, yaw, 0, false);
            let act = |body: &mut mare::Body| {
                *body = body.posed_as(pose, 0.3);
                body.heading += turned;
            };
            views.push((format!("{name}_{pose}"), shown(&mine, &act)));
        }
    }
    for (name, columns, pose, along) in [("hunts", 4, "hunt", 0.1), ("strikes", 1, "strike", 1.0)] {
        let mine = night(HERS, Tile::new(38, HERS.column - columns), 9_000, 300, true);
        let act = |body: &mut mare::Body| *body = body.posed_as(pose, along);
        views.push((name.to_string(), shown(&mine, &act)));
    }
    let mine = night(Tile::new(54, 12), Tile::new(58, 12), 0, 0, true);
    views.push(("stable_5m".to_string(), shown(&mine, &|_| {})));
    let across = mine.dreaming(|dream| {
        dream.with_the_mare_at(Tile::new(54, 12), Tile::new(54, 11), hunter::Act::Prowl)
    });
    views.push(("stable_across_5m".to_string(), shown(&across, &|_| {})));
    for (clip, frames) in [
        ("stand", 2),
        ("listen", 4),
        ("walk", 6),
        ("hunt", 6),
        ("strike", 4),
        ("fall", 4),
    ] {
        for frame in 0..frames {
            let along =
                f64::from(frame) / f64::from(if clip == "strike" { frames - 1 } else { frames });
            let mine = night(HERS, Tile::new(38, HERS.column - 4), 9_000, -200, true);
            let act = |body: &mut mare::Body| {
                *body = body.posed_as(clip, along);
                body.heading += 75.0;
            };
            views.push((format!("clip_{clip}_{frame}"), shown(&mine, &act)));
        }
    }
    views
}

#[cfg(not(feature = "creature-ideas"))]
fn idea_views(_: &[String]) -> Result<Vec<(String, Scene3)>, String> {
    Err("build with --features creature-ideas for --idea".to_string())
}

#[cfg(feature = "creature-ideas")]
fn idea_views(args: &[String]) -> Result<Vec<(String, Scene3)>, String> {
    use creature::ideas::{Idea, Pose, show};
    let name = args.first().ok_or(USAGE)?;
    let idea = Idea::named(name);
    if idea.is_none() && name != "now" {
        return Err(format!("no creature is called {name}"));
    }
    let list = [
        ("even_side", 10.45, 90.0, Pose::Stand),
        ("even_front", 10.45, 12.0, Pose::Stand),
        ("even_walk", 10.45, 78.0, Pose::Walk),
        ("even_search", 10.45, 35.0, Pose::Search),
        ("even_attack", 10.45, 60.0, Pose::Attack),
        ("even_shy", 10.45, 60.0, Pose::Shy),
        ("lamp_far", 12.2, 0.0, Pose::Stand),
        ("lamp_middle", 10.6, 0.0, Pose::Walk),
        ("lamp_search", 10.45, 20.0, Pose::Search),
        ("lamp_caught", 9.37, 0.0, Pose::Attack),
    ];
    let mut scenes = Vec::new();
    for (label, row, turned, pose) in list {
        if args.len() > 1 && !args[1..].iter().any(|wanted| wanted == label) {
            continue;
        }
        let view = view(label, (row, 7.0), 0.0, "lamp", Some((9, 7)));
        let mut scene = scene(&view)?;
        let grid = Grid::parse(&layout_with_monster(view.monster)?)?;
        let mine = Mine::with_grid_from(grid, Rng::from_seed(1), Start::Underground);
        let mut body = creature::Body::of(&mine, 0, scene.camera.location);
        body.heading += turned;
        body.time = 38.0;
        body.listen = f64::from(u8::from(pose == Pose::Search));
        body.lunge = f64::from(u8::from(pose == Pose::Attack));
        body.flare = f64::from(u8::from(label == "lamp_caught"));
        if pose == Pose::Walk {
            body.hunt = 1.0;
            body.stride(55.0);
        }
        creature::vanish(&mut scene);
        if label.starts_with("even") {
            even_light(&mut scene, body.at);
        }
        match idea {
            Some(idea) => show(&mut scene, &body, idea, pose),
            None => creature::appear(&mut scene, &body),
        }
        scenes.push((format!("{name}_{label}"), scene));
    }
    Ok(scenes)
}

fn even_light(scene: &mut Scene3, at: [f64; 2]) {
    let eye = scene.camera.location;
    let [x, y, _] = eye;
    scene
        .instances
        .retain(|instance| (instance.location[0] - x).hypot(instance.location[1] - y) > 90.0);
    scene.camera.location[2] = 125.0;
    scene.camera.rotation.pitch = -3.0;
    scene.camera.fov = 52.0;
    scene.spots.clear();
    scene.lights.clear();
    scene.ambient = [0.10, 0.10, 0.11];
    for (away, aside, up, intensity) in [
        (0.35, 110.0, 190.0, 5.0),
        (0.35, -110.0, 120.0, 3.0),
        (1.5, 60.0, 190.0, 3.0),
    ] {
        scene.lights.push(PointLight {
            location: [eye[0] + (at[0] - eye[0]) * away, at[1] + aside, up],
            color: [1.0, 0.97, 0.92],
            intensity,
            attenuation_radius: 900.0,
            falloff_pow: 1.0,
            specular_color: None,
            cast_specular: true,
            affected_by_ssao: false,
            kept_in: None,
        });
    }
}

const WALK_FRAMES: u32 = 12;

fn walks() -> Result<Vec<(String, Scene3)>, String> {
    let mut scenes = Vec::new();
    for (gait, hunt, low) in [("walk", 0.0, 0.0), ("low", 0.0, 1.0), ("hunt", 1.0, 0.0)] {
        for frame in 0..WALK_FRAMES {
            let name = format!("{gait}{frame:02}");
            let over = view(&name, (10.5, 7.0), 0.0, "lit", Some((9, 7)));
            let act = |body: &mut creature::Body| {
                body.heading += 80.0;
                body.stride(creature::CYCLE_CM * f64::from(frame) / f64::from(WALK_FRAMES));
                (body.hunt, body.low) = (hunt, low);
            };
            let mut scene = acted(&over, act)?;
            let at = Grid::mine().centre(Tile::new(9, 7));
            even_light(&mut scene, [at.x.to_f64(), at.y.to_f64()]);
            scenes.push((name, scene));
        }
    }
    Ok(scenes)
}

fn acted(view: &View, act: impl Fn(&mut creature::Body)) -> Result<Scene3, String> {
    let mut scene = scene(view)?;
    let grid = Grid::parse(&layout_with_monster(view.monster)?)?;
    let mine = Mine::with_grid_from(grid, Rng::from_seed(1), Start::Underground);
    let mut body = creature::Body::of(&mine, 0, scene.camera.location);
    act(&mut body);
    creature::repose(&mut scene, &body);
    Ok(scene)
}

fn turning() -> Result<Vec<(String, Scene3)>, String> {
    let mut over = view("turn", (10.2, 7.0), 0.0, "lamp", Some((9, 7)));
    over.pitch = -20.0;
    let grid = Grid::parse(&layout_with_monster(over.monster)?)?;
    let mine = Mine::with_grid_from(grid, Rng::from_seed(1), Start::Underground);
    let mut truth = creature::Body::of(&mine, 0, scene(&over)?.camera.location);
    let corner = truth.at;
    truth.at[0] += 90.0;
    truth.heading = 180.0;
    let mut gait = creature::Gait::from_body(truth);
    let mut frames = Vec::new();
    for tick in 1..=58 {
        if truth.at[0] > corner[0] {
            truth.at[0] -= 3.0;
        } else {
            truth.at[1] += 3.0;
            truth.heading = 90.0;
        }
        gait.follow(truth, false, false);
        if tick >= 23 && (tick - 23) % 5 == 0 {
            let mut scene = scene(&over)?;
            creature::repose(&mut scene, &gait.sample(1.0));
            frames.push((format!("turn{}", frames.len()), scene));
        }
    }
    Ok(frames)
}

struct Pose {
    name: String,
    start: (i32, i32),
    yaw: i32,
    pitch: i32,
    power: bool,
    steps: Vec<(u32, Vec<Command>)>,
    belt: Belt,
    can_at: Option<(i32, i32)>,
    charge: Option<u32>,
}

const CRANK_SHOT_TICKS: [u32; 12] = [6, 14, 24, 40, 64, 76, 88, 100, 112, 124, 136, 148];

fn poses() -> Vec<Pose> {
    let walk = Command::Move {
        forward: 1,
        right: 0,
    };
    let lit = |ticks: u32| vec![(ticks, vec![Command::Lamp])];
    let pose = |name: &str, start, yaw, pitch, power, steps| Pose {
        name: name.to_string(),
        start,
        yaw,
        pitch,
        power,
        steps,
        belt: Belt::default(),
        can_at: None,
        charge: None,
    };
    let start = (20, 3);
    let by_can = (15, 10);
    let by_generator = (10, 11);
    let fetch = vec![
        (60, vec![Command::Lamp, walk]),
        (
            1,
            vec![Command::Move {
                forward: 0,
                right: 0,
            }],
        ),
    ];
    let then = |mut steps: Vec<(u32, Vec<Command>)>, more: &[(u32, Vec<Command>)]| {
        steps.extend_from_slice(more);
        steps
    };
    let mut all = vec![
        pose("hands_on", start, 0, -400, false, lit(40)),
        pose("hands_on_power", start, 0, -400, true, lit(40)),
        pose("hands_off", start, 0, -400, false, vec![(40, vec![])]),
        pose("hands_off_power", start, 0, -400, true, vec![(40, vec![])]),
        pose("hands_raising", start, 0, -400, false, lit(8)),
        pose("hands_up", start, 0, 8_000, false, lit(40)),
        pose("hands_down", start, 0, -8_000, false, lit(40)),
        pose(
            "hands_wall",
            start,
            27_000,
            -400,
            false,
            vec![(80, vec![Command::Lamp, walk])],
        ),
        pose(
            "hands_carry",
            by_can,
            27_000,
            -400,
            false,
            then(fetch.clone(), &[(1, vec![Command::Use]), (50, vec![])]),
        ),
        pose(
            "hands_pickup",
            by_can,
            27_000,
            -400,
            false,
            then(fetch.clone(), &[(15, vec![Command::Use])]),
        ),
        pose(
            "hands_switch",
            by_generator,
            27_000,
            -400,
            false,
            vec![(20, vec![Command::Lamp]), (15, vec![Command::Use])],
        ),
    ];
    for (place, yaw, pitch, aside) in [
        ("middle", 3_800, -2_200, 0),
        ("left", -6_000, 500, -1),
        ("right", 15_000, -400, 1),
    ] {
        for ticks in CRANK_SHOT_TICKS {
            let stop = Command::Move {
                forward: 0,
                right: 0,
            };
            let go = |forward, right| vec![Command::Move { forward, right }];
            let face = Command::Look { yaw, pitch };
            let turn = vec![Command::Lamp, Command::Use, Command::Hold(true)];
            let far = 12 * u32::from(aside != 0);
            all.push(pose(
                &format!("hands_crank_{place}_{ticks:03}"),
                (2, 23),
                0,
                0,
                false,
                vec![
                    (far, go(-1, 0)),
                    (25, go(0, aside)),
                    (1_200, vec![stop, face]),
                    (ticks, turn),
                ],
            ));
        }
    }
    let mut laden = Belt::default();
    laden.prop.take(1, 1);
    for (name, script) in [
        ("hands_prop", vec![(20, vec![Command::Lamp])]),
        (
            "hands_prop_set",
            vec![(20, vec![Command::Lamp]), (15, vec![Command::Use])],
        ),
    ] {
        all.push(Pose {
            belt: laden,
            ..pose(name, (11, 12), 9_000, -400, false, script)
        });
    }
    for (name, ticks) in [
        ("hands_walk0", 38),
        ("hands_walk1", 47),
        ("hands_walk2", 56),
        ("hands_walk3", 66),
    ] {
        all.push(pose(
            name,
            start,
            0,
            -400,
            false,
            vec![(ticks, vec![Command::Lamp, walk])],
        ));
    }
    all.push(pose(
        "hands_run",
        start,
        0,
        -400,
        false,
        vec![(40, vec![Command::Lamp, Command::Run(true), walk])],
    ));
    all.extend(lantern_poses());
    all.extend(laden_poses());
    all
}

fn go(forward: i8, right: i8) -> Command {
    Command::Move { forward, right }
}

fn plain(name: String, start: (i32, i32), yaw: i32, power: bool) -> Pose {
    Pose {
        name,
        start,
        yaw,
        pitch: -400,
        power,
        steps: Vec::new(),
        belt: Belt::default(),
        can_at: None,
        charge: None,
    }
}

fn lantern_poses() -> Vec<Pose> {
    let start = (20, 3);
    let look = |pitch: i32| Command::Look { yaw: 0, pitch };
    let mut all = Vec::new();
    let mut add = |name: &str, power, steps: Vec<(u32, Vec<Command>)>| {
        all.push(Pose {
            steps,
            ..plain(format!("hands_lantern_{name}"), start, 0, power)
        });
    };
    for (light, power) in [("dark", false), ("power", true)] {
        let open = vec![Command::Lamp, Command::Shutter];
        add(&format!("open_{light}"), power, vec![(40, open.clone())]);
        for ticks in [3, 6, 9] {
            let half = vec![(40, vec![Command::Lamp]), (ticks, vec![Command::Shutter])];
            add(&format!("shutter_{ticks}_{light}"), power, half);
        }
        for pitch in [-8_000, -4_000, 4_000, 8_000] {
            let steps = vec![(40, [open.clone(), vec![look(pitch)]].concat())];
            add(&format!("open_pitch_{pitch}_{light}"), power, steps);
        }
        let sideways = vec![(47, [open.clone(), vec![go(0, 1)]].concat())];
        add(&format!("sideways_{light}"), power, sideways);
        for ticks in [30, 36, 42, 48] {
            let run = vec![Command::Run(true), go(1, 0)];
            let steps = vec![(ticks, [open.clone(), run].concat())];
            add(&format!("run_{ticks}_{light}"), power, steps);
        }
        let wind = vec![(40, open.clone()), (20, vec![Command::Wind(true)])];
        add(&format!("wind_{light}"), power, wind);
        for ticks in [5, 10, 14] {
            let lower = vec![(40, open.clone()), (ticks, vec![Command::Lamp])];
            add(&format!("lowering_{ticks}_{light}"), power, lower);
        }
    }
    all.push(Pose {
        steps: vec![(40, vec![Command::Lamp, Command::Shutter])],
        charge: Some(0),
        ..plain("hands_lantern_run_down".to_string(), start, 0, false)
    });
    all
}

fn laden_poses() -> Vec<Pose> {
    let look = |yaw: i32, pitch: i32| Command::Look { yaw, pitch };
    let open = vec![Command::Lamp, Command::Shutter];
    let to_the_can = [(60, vec![go(1, 0)]), (1, vec![go(0, 0)])];
    let taken = [
        to_the_can[0].clone(),
        to_the_can[1].clone(),
        (1, vec![Command::Use]),
        (40, vec![look(18_000, 0)]),
    ];
    let by_can = (15, 10);
    let mut all = Vec::new();
    for power in [false, true] {
        let light = if power { "power" } else { "dark" };
        let mut add = |name: &str, first: Vec<Command>, more: &[(u32, Vec<Command>)]| {
            all.push(Pose {
                steps: [&[(20, first)], &taken[..], more].concat(),
                ..plain(format!("hands_can_{name}_{light}"), by_can, 27_000, power)
            });
        };
        add("shut", vec![Command::Lamp], &[]);
        add("open", open.clone(), &[]);
        add("off", vec![], &[]);
        for ticks in [40, 49, 58, 67] {
            add(
                &format!("walk_{ticks}"),
                open.clone(),
                &[(ticks, vec![go(1, 0)])],
            );
        }
        for ticks in [30, 38, 46] {
            let run = vec![Command::Run(true), go(1, 0)];
            add(&format!("run_{ticks}"), open.clone(), &[(ticks, run)]);
        }
        for pitch in [-8_000, -4_000, 4_000, 8_000] {
            add(
                &format!("pitch_{pitch}"),
                open.clone(),
                &[(2, vec![look(0, pitch)])],
            );
        }
        let wall = [(90, vec![look(-9_000, 0), go(1, 0)])];
        add("wall", open.clone(), &wall);
        for ticks in [1, 8, 15, 22, 29] {
            all.push(Pose {
                steps: [
                    &[(20, open.clone())],
                    &to_the_can[..],
                    &[(ticks, vec![Command::Use])],
                ]
                .concat(),
                ..plain(
                    format!("hands_take_{ticks:02}_{light}"),
                    by_can,
                    27_000,
                    power,
                )
            });
            let back = [
                to_the_can[0].clone(),
                (30, vec![go(0, 0), look(9_000, 0)]),
                (ticks, vec![Command::Use]),
            ];
            let steps = [&[(20, open.clone())], &taken[..], &back[..]];
            all.push(Pose {
                steps: steps.concat(),
                can_at: Some((11, 11)),
                ..plain(
                    format!("hands_pour_{ticks:02}_{light}"),
                    (10, 11),
                    18_000,
                    power,
                )
            });
            all.push(Pose {
                steps: vec![(40, open.clone()), (ticks, vec![Command::Use])],
                ..plain(
                    format!("hands_switch_{ticks:02}_{light}"),
                    (10, 11),
                    27_000,
                    power,
                )
            });
        }
    }
    for ticks in CRANK_SHOT_TICKS {
        let face = vec![go(0, 0), look(3_800, -2_200)];
        let hold = vec![Command::Use, Command::Hold(true)];
        all.push(Pose {
            steps: [
                &[(20, open.clone())],
                &taken[..],
                &[(190, vec![go(1, 0)]), (1_200, face), (ticks, hold)],
            ]
            .concat(),
            can_at: Some((4, 23)),
            ..plain(
                format!("hands_can_crank_{ticks:03}"),
                (3, 23),
                18_000,
                false,
            )
        });
    }
    let mut belt = Belt::default();
    belt.prop.take(1, 1);
    for (name, steps) in [
        ("still", vec![(40, open.clone())]),
        (
            "down",
            vec![(40, [open.clone(), vec![look(0, -7_600)]].concat())],
        ),
        (
            "up",
            vec![(40, [open.clone(), vec![look(0, 8_400)]].concat())],
        ),
        (
            "walk_47",
            vec![(47, [open.clone(), vec![go(-1, 0)]].concat())],
        ),
        (
            "walk_66",
            vec![(66, [open.clone(), vec![go(-1, 0)]].concat())],
        ),
        ("set_08", vec![(20, open.clone()), (8, vec![Command::Use])]),
        ("set_22", vec![(20, open.clone()), (22, vec![Command::Use])]),
    ] {
        all.push(Pose {
            belt,
            steps,
            ..plain(format!("hands_timber_{name}"), (11, 12), 9_000, true)
        });
    }
    for ticks in [1, 8, 15, 22, 29] {
        all.push(Pose {
            belt,
            steps: vec![(20, open.clone()), (ticks, vec![Command::Use])],
            ..plain(format!("hands_prop_goes_{ticks:02}"), (7, 10), 0, true)
        });
        let to_it = [(120, vec![go(1, 0)]), (20, vec![go(0, 0)])];
        let steps = [
            &[(20, open.clone())],
            &to_it[..],
            &[(ticks, vec![Command::Use])],
        ];
        all.push(Pose {
            steps: steps.concat(),
            ..plain(
                format!("hands_prop_comes_{ticks:02}"),
                (13, 7),
                27_000,
                true,
            )
        });
    }
    for ticks in [2, 5, 8, 11] {
        let run = vec![Command::Run(true), go(-1, 0)];
        all.push(Pose {
            belt,
            steps: vec![(20, open.clone()), (ticks, run)],
            ..plain(
                format!("hands_prop_falls_{ticks:02}"),
                (11, 12),
                9_000,
                true,
            )
        });
    }
    all
}

fn dream_hands() -> Vec<(String, Scene3)> {
    let place = |mine: &Mine| mine.dream().expect("it starts asleep").place().clone();
    let stable = || Mine::starting(1, Start::Dream).dreaming(Dream::already_in_the_stable);
    let laid = place(&stable());
    let bell = &laid.pillars[laid.farthest_bell().expect("there are bells")];
    let ahead = f64::from(bell.middle.row - bell.bell.row);
    let aside = f64::from(bell.bell.column - bell.middle.column);
    let to_the_bell = (aside.atan2(ahead).to_degrees() * 100.0) as i32;
    let ring = |ticks| vec![(120, vec![]), (ticks, vec![Command::Use])];
    let wind = |ticks| vec![(120, vec![]), (ticks, vec![Command::Hold(true)])];
    let stalls = Tile::new(57, 12);
    let states = [
        ("shut", stalls, 0, -400, vec![(120, vec![])]),
        ("open", stalls, 0, -400, vec![(120, vec![Command::Shutter])]),
        ("off", stalls, 0, -400, vec![(120, vec![Command::Lamp])]),
        (
            "walk",
            stalls,
            0,
            -400,
            vec![(120, vec![]), (47, vec![go(1, 0)])],
        ),
        ("bell_08", bell.stand, to_the_bell, -400, ring(8)),
        ("bell_15", bell.stand, to_the_bell, -400, ring(15)),
        ("crank_014", laid.crank(), 800, -2_200, wind(14)),
        ("crank_040", laid.crank(), 800, -2_200, wind(40)),
        ("crank_070", laid.crank(), 800, -2_200, wind(70)),
        ("crank_100", laid.crank(), 800, -2_200, wind(100)),
    ];
    let racked = [1, 8, 15, 22, 29].into_iter().map(|ticks| {
        let to_the_rack = Command::Look {
            yaw: 9_000,
            pitch: 0,
        };
        let steps = [
            (45, vec![to_the_rack, go(1, 0)]),
            (15, vec![go(0, 0)]),
            (ticks, vec![Command::Use]),
        ];
        let runner = driven(Mine::starting(1, Start::Surface), &steps);
        let eye = look::eye(runner.sim());
        let scene = look::scene3(runner.sim(), runner.tick(), eye);
        (format!("hands_rack_{ticks:02}"), scene)
    });
    states
        .into_iter()
        .map(|(name, tile, yaw, pitch, steps)| {
            let mine = stable().dreaming(|dream| dream.standing_at(tile, yaw, pitch));
            let runner = driven(mine, &steps);
            let eye = look::eye(runner.sim());
            let scene = look::scene3(runner.sim(), runner.tick(), eye);
            (format!("hands_dream_{name}"), scene)
        })
        .chain(racked)
        .collect()
}

fn driven(mine: Mine, steps: &[(u32, Vec<Command>)]) -> Runner<Mine> {
    let mut runner = Runner::new(mine, 1);
    let mut log = InputLog::new();
    for (ticks, commands) in steps {
        for &command in commands {
            log.push(runner.tick(), command);
        }
        for _ in 0..*ticks {
            runner.step(&log);
        }
    }
    runner
}

fn posed(pose: &Pose) -> Result<Scene3, String> {
    let mut rows: Vec<Vec<u8>> = LAYOUT.lines().map(|line| line.bytes().collect()).collect();
    for cell in rows.iter_mut().flatten() {
        if *cell == b'S' {
            *cell = b'.';
        }
    }
    rows[pose.start.0 as usize][pose.start.1 as usize] = b'S';
    if let Some((row, column)) = pose.can_at {
        rows[row as usize][column as usize] = b'F';
    }
    let layout: String = rows
        .into_iter()
        .map(|row| String::from_utf8_lossy(&row).into_owned() + "\n")
        .collect();
    let mut mine = Mine::with_grid(Grid::parse(&layout)?, Rng::from_seed(1)).with_belt(pose.belt);
    if let Some(charge) = pose.charge {
        mine = mine.with_lamp_charge(charge);
    }
    let face = Command::Look {
        yaw: pose.yaw,
        pitch: pose.pitch,
    };
    let runner = driven(mine, &[&[(0, vec![face])], &pose.steps[..]].concat());
    let mine = runner.sim();
    let generator = Generator {
        running: pose.power,
        fuel: 1_000,
    };
    let lamp: &tickora_mine::Lamp = mine.get(mine.player());
    Ok(look::staged(
        mine,
        runner.tick(),
        look::eye(mine),
        generator,
        lamp.on,
    ))
}

const CRUSH_TICKS: [u64; 6] = [0, 8, 16, 30, 60, 600];
const CRUSH_PATIENCE: u64 = 600;

fn crushes() -> Result<Vec<(String, Scene3)>, String> {
    let start = Tile::new(14, 2);
    let mut rows: Vec<Vec<u8>> = LAYOUT.lines().map(|line| line.bytes().collect()).collect();
    for cell in rows.iter_mut().flatten() {
        if *cell == b'S' {
            *cell = b'.';
        }
    }
    rows[start.row as usize][start.column as usize] = b'S';
    let layout: String = rows
        .into_iter()
        .map(|row| String::from_utf8_lossy(&row).into_owned() + "\n")
        .collect();
    let mine = Mine::with_grid(Grid::parse(&layout)?, Rng::from_seed(1));
    let mut runner = Runner::new(mine, 1);
    let mut log = InputLog::new();
    let ahead = |forward| Command::Move { forward, right: 0 };
    for command in [Command::Lamp, Command::Run(true), ahead(1)] {
        log.push(0, command);
    }
    let mut stopped = false;
    while runner.sim().outcome() == Outcome::Playing {
        if runner.tick() > CRUSH_PATIENCE {
            return Err("no roof fell on the player".to_string());
        }
        if !stopped && runner.sim().roofs().any(|roof| roof.is_cracking()) {
            log.push(runner.tick(), ahead(0));
            stopped = true;
        }
        runner.step(&log);
    }
    if runner.sim().outcome() != Outcome::Crushed {
        return Err("the run ended before the roof fell".to_string());
    }
    let ended = runner.tick();
    let mut scenes = Vec::new();
    for after in CRUSH_TICKS {
        while runner.tick() < ended + after {
            runner.step(&log);
        }
        let mine = runner.sim();
        let scene = look::scene3(mine, runner.tick(), look::eye(mine));
        scenes.push((format!("crushed_{after:03}"), scene));
    }
    Ok(scenes)
}

const CATCH_TICKS: [u64; 4] = [5, 15, 25, 45];
const CATCH_PATIENCE: u64 = 3_600;

fn catches() -> Result<Vec<(String, Scene3)>, String> {
    let mut scenes = Vec::new();
    for (state, lamp_lit, charge) in [
        ("on", true, u32::MAX),
        ("off", false, u32::MAX),
        ("rundown", true, 0),
    ] {
        let layout = layout_with_monster(Some(Tile::new(9, 7)))?.replacen('S', ".", 1);
        let mut rows: Vec<Vec<u8>> = layout.lines().map(|line| line.bytes().collect()).collect();
        rows[12][7] = b'S';
        let layout: String = rows
            .into_iter()
            .map(|row| String::from_utf8_lossy(&row).into_owned() + "\n")
            .collect();
        let mine =
            Mine::with_grid(Grid::parse(&layout)?, Rng::from_seed(1)).with_lamp_charge(charge);
        let mut runner = Runner::new(mine, 1);
        let mut log = InputLog::new();
        if lamp_lit {
            log.push(0, Command::Lamp);
        }
        log.push(0, Command::Run(true));
        log.push(
            0,
            Command::Move {
                forward: 1,
                right: 0,
            },
        );
        let at = look::eye(runner.sim()).location;
        let mut gait = creature::Gait::new(runner.sim(), 0, at);
        let mut caught = None;
        while runner.tick() < CATCH_PATIENCE {
            runner.step(&log);
            let at = look::eye(runner.sim()).location;
            gait.step(runner.sim(), runner.tick(), at);
            if runner.sim().outcome() != Outcome::Playing {
                let since = runner.tick() - *caught.get_or_insert(runner.tick());
                if CATCH_TICKS.contains(&since) {
                    let mine = runner.sim();
                    let mut eye = look::eye(mine);
                    let monster = mine.location(mine.monster());
                    eye.yaw = (monster.y.to_f64() - eye.location[1])
                        .atan2(monster.x.to_f64() - eye.location[0])
                        .to_degrees();
                    eye.pitch = 0.0;
                    let mut scene = look::scene3(mine, runner.tick(), eye);
                    creature::repose(&mut scene, &gait.sample(1.0));
                    scenes.push((format!("catch_{state}_{since:02}"), scene));
                }
                if since >= CATCH_TICKS[3] {
                    break;
                }
            }
        }
        let (charge, _) = runner.sim().lamp_charge();
        println!("{state}: caught at tick {caught:?}, lamp charge {charge}");
    }
    Ok(scenes)
}

fn parse_pixels(text: &str) -> Result<Vec<[f64; 2]>, String> {
    let pixel = |pair: &str| {
        let (x, y) = pair.split_once(',')?;
        Some([x.parse().ok()?, y.parse().ok()?])
    };
    text.split(';')
        .map(|pair| pixel(pair).ok_or_else(|| USAGE.to_string()))
        .collect()
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn minus(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn struck(from: [f64; 3], along: [f64; 3], corners: [[f64; 3]; 3]) -> Option<f64> {
    let [first, second] = [1, 2].map(|at| minus(corners[at], corners[0]));
    let across = cross(along, second);
    let turned = dot(first, across);
    if turned.abs() < 1e-9 {
        return None;
    }
    let away = minus(from, corners[0]);
    let one = dot(away, across) / turned;
    let over = cross(away, first);
    let two = dot(along, over) / turned;
    let far = dot(second, over) / turned;
    (one >= 0.0 && two >= 0.0 && one + two <= 1.0 && far > 0.0).then_some(far)
}

fn nearest(
    from: [f64; 3],
    along: [f64; 3],
    indices: &[u32],
    corner: impl Fn(usize) -> [f32; 3],
) -> Option<f64> {
    indices
        .chunks_exact(3)
        .filter_map(|triangle| {
            let corners = [0, 1, 2].map(|at| corner(triangle[at] as usize).map(f64::from));
            struck(from, along, corners)
        })
        .min_by(f64::total_cmp)
}

fn of_the_eye(light: &PointLight) -> bool {
    [look::EYE_COLOUR, look::NIGHT_COLOUR].contains(&light.color)
}

fn behind(scene: &Scene3, (width, height): (u32, u32), [x, y]: [f64; 2]) -> Vec<String> {
    const NAMED: usize = 4;
    let camera = &scene.camera;
    let [forward, right, up] = camera.rotation.axes();
    let half = f64::from(width) / 2.0;
    let wide = (camera.fov.to_radians() / 2.0).tan() / half;
    let [aside, above] = [x + 0.5 - half, f64::from(height) / 2.0 - y - 0.5].map(|v| v * wide);
    let ray = [0, 1, 2].map(|i| forward[i] + right[i] * aside + up[i] * above);
    let mut found: Vec<(f64, String)> = Vec::new();
    for instance in &scene.instances {
        if !instance.drawn_in.picture() {
            continue;
        }
        let axes = instance.rotation.axes();
        let local = |v: [f64; 3]| axes.map(|axis| dot(v, axis) / instance.scale);
        let from = local(minus(camera.location, instance.location));
        let along = local(ray);
        let stains = instance.marks.as_ref().and_then(|m| m.of(&instance.mesh));
        for (index, part) in instance.mesh.primitives.iter().enumerate() {
            let hit = nearest(from, along, &part.indices, |at| part.positions[at]);
            let Some(far) = hit else {
                continue;
            };
            let place = [0, 1, 2].map(|i| (from[i] + along[i] * far).round());
            let over: Vec<&str> = (stains.iter())
                .flat_map(|(_, cuts)| cuts.iter())
                .filter(|cut| cut.primitive == index)
                .filter(|cut| {
                    nearest(from, along, &cut.indices, |at| cut.corners[at].position)
                        .is_some_and(|at| (at - far).abs() < 1.0)
                })
                .map(|cut| &*cut.material)
                .collect();
            let told = format!(
                "{far:.0} cm: {} in {}, colour {:?}, at {place:?} of the mesh, stains {over:?}",
                instance.mesh.name, part.material, instance.color
            );
            found.push((far, told));
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.truncate(NAMED);
    found.into_iter().map(|(_, told)| told).collect()
}

fn main() -> Result<(), String> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut out = PathBuf::from("target/mine-shots");
    if args.first().is_some_and(|arg| arg == "--out") {
        out = PathBuf::from(args.get(1).ok_or(USAGE)?);
        args.drain(..2);
    }
    let bare = args
        .first()
        .is_some_and(|arg| arg == "--no-contact-shadows");
    if bare {
        args.remove(0);
    }
    let view_mode = if args.first().is_some_and(|arg| arg == "--wire") {
        args.remove(0);
        ViewMode::Wireframe
    } else if args.first().is_some_and(|arg| arg == "--unlit") {
        args.remove(0);
        ViewMode::Unlit
    } else {
        ViewMode::Lit
    };
    let mut asked = None;
    if args.first().is_some_and(|arg| arg == "--size") {
        asked = Some(parse_size(args.get(1).ok_or(USAGE)?)?);
        args.drain(..2);
    }
    let mut eye_light = 1.0;
    if args.first().is_some_and(|arg| arg == "--eye-light") {
        eye_light = args
            .get(1)
            .and_then(|share| share.parse::<f32>().ok())
            .ok_or(USAGE)?;
        args.drain(..2);
    }
    let mut view_width = None;
    if args.first().is_some_and(|arg| arg == "--view-width") {
        let degrees = args.get(1).and_then(|width| width.parse::<f64>().ok());
        view_width = Some(degrees.ok_or(USAGE)?);
        args.drain(..2);
    }
    let mut lamp_box = None;
    if args.first().is_some_and(|arg| arg == "--lamp-box") {
        lamp_box = Some(BoxedLamp::parse(args.get(1..7).ok_or(USAGE)?)?);
        args.drain(..7);
    }
    let mut relief = Relief::default();
    if args.first().is_some_and(|arg| arg == "--relief") {
        let level = args.get(1).and_then(|level| Relief::parse(level));
        relief = level.ok_or(USAGE)?;
        args.drain(..2);
    }
    let mut aside = 0.0;
    if args.first().is_some_and(|arg| arg == "--aside") {
        let read = args.get(1).and_then(|cm| cm.parse::<f64>().ok());
        aside = read.ok_or(USAGE)?;
        args.drain(..2);
    }
    let mut grade = None;
    if args.first().is_some_and(|arg| arg == "--grade") {
        grade = Some(parse_grade(args.get(1).ok_or(USAGE)?)?);
        args.drain(..2);
    }
    let mut picked = None;
    if args.first().is_some_and(|arg| arg == "--pick") {
        picked = Some(parse_pixels(args.get(1).ok_or(USAGE)?)?);
        args.drain(..2);
    }
    let hands = args.first().is_some_and(|arg| arg == "--hands");
    let monster = args.first().is_some_and(|arg| arg == "--creature");
    let (size, scenes) = if args.first().is_some_and(|arg| arg == "--catch") {
        ((640, 360), catches()?)
    } else if args.first().is_some_and(|arg| arg == "--crush") {
        ((960, 540), crushes()?)
    } else if args.first().is_some_and(|arg| arg == "--turn") {
        ((640, 360), turning()?)
    } else if args.first().is_some_and(|arg| arg == "--walk") {
        ((640, 360), walks()?)
    } else if args.first().is_some_and(|arg| arg == "--events") {
        let scenes = events()
            .into_iter()
            .filter(|(view, _)| args.len() == 1 || args[1..].contains(&view.name))
            .map(|(view, staging)| Ok((view.name.clone(), staged(&view, staging)?)))
            .collect::<Result<Vec<_>, String>>()?;
        ((960, 540), scenes)
    } else if monster {
        let scenes = creature_views()
            .into_iter()
            .filter(|(view, _)| args.len() == 1 || args[1..].contains(&view.name))
            .map(|(view, act)| Ok((view.name.clone(), acted(&view, act)?)))
            .collect::<Result<Vec<_>, String>>()?;
        ((960, 540), scenes)
    } else if args.first().is_some_and(|arg| arg == "--hide") {
        let mut scenes = hide_views()?;
        scenes.retain(|(name, _)| {
            args.len() == 1 || args[1..].iter().any(|wanted| name.starts_with(wanted))
        });
        ((640, 360), scenes)
    } else if args.first().is_some_and(|arg| arg == "--mare") {
        let mut scenes = mare_views();
        scenes.retain(|(name, _)| {
            args.len() == 1 || args[1..].iter().any(|wanted| name.starts_with(wanted))
        });
        ((640, 360), scenes)
    } else if args.first().is_some_and(|arg| arg == "--dream") {
        let mut scenes = dream_views();
        scenes.retain(|(name, _)| {
            args.len() == 1 || args[1..].iter().any(|wanted| name.starts_with(wanted))
        });
        ((960, 540), scenes)
    } else if args.first().is_some_and(|arg| arg == "--idea") {
        ((960, 540), idea_views(&args[1..])?)
    } else if hands {
        let wanted = &args[1..];
        let is_wanted =
            |shown: &str| wanted.is_empty() || wanted.iter().any(|name| shown.starts_with(name));
        let mut scenes = poses()
            .iter()
            .filter(|pose| is_wanted(&pose.name))
            .map(|pose| Ok((pose.name.clone(), posed(pose)?)))
            .collect::<Result<Vec<_>, String>>()?;
        scenes.extend(
            dream_hands()
                .into_iter()
                .filter(|(name, _)| is_wanted(name)),
        );
        ((1_280, 720), scenes)
    } else {
        let views = if args.first().is_some_and(|arg| arg == "--way") {
            way_down()
                .into_iter()
                .filter(|view| args.len() == 1 || args[1..].contains(&view.name))
                .collect()
        } else if args.is_empty() {
            standard()
        } else {
            vec![parse(&args)?]
        };
        let scenes = views
            .into_iter()
            .map(|view| Ok((view.name.clone(), scene(&view)?)))
            .collect::<Result<Vec<_>, String>>()?;
        ((960, 540), scenes)
    };
    let size = asked.unwrap_or(size);
    if let Some(pixels) = picked {
        for (name, scene) in &scenes {
            for pixel in &pixels {
                println!("{name} {},{}", pixel[0], pixel[1]);
                for line in behind(scene, size, *pixel) {
                    println!("  {line}");
                }
            }
        }
        return Ok(());
    }
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    for (name, mut scene) in scenes {
        if bare {
            scene.ssao = Default::default();
        }
        for light in &mut scene.lights {
            if of_the_eye(light) {
                light.intensity *= eye_light;
            }
        }
        if let Some(boxed) = &lamp_box {
            boxed.keep_in(&mut scene)?;
        }
        look::real_surfaces(&mut scene.materials);
        scene.post.smooth_edges = true;
        if let Some(grade) = &grade {
            scene.effects.grade = grade.clone();
        }
        if let Some(degrees) = view_width {
            scene.camera.fov = degrees;
        }
        let [_, right, _] = scene.camera.rotation.axes();
        for (at, step) in scene.camera.location.iter_mut().zip(right) {
            *at += step * aside;
        }
        let display = Display {
            relief,
            ..Display::default()
        };
        let (image, _) =
            renderer.render3(&scene, &scene.camera, view_mode, &display, size.0, size.1)?;
        let triangles: usize = scene
            .instances
            .iter()
            .map(|instance| instance.mesh.triangle_count())
            .sum();
        let path = out.join(format!("{name}.png"));
        std::fs::write(&path, image.to_png()?).map_err(|e| e.to_string())?;
        println!(
            "{}: {triangles} triangles, {} instances, {} point lights, {} spots, {} shadowed",
            path.display(),
            scene.instances.len(),
            scene.lights.len(),
            scene.spots.len(),
            scene.spots.iter().filter(|spot| spot.cast_shadows).count()
        );
    }
    Ok(())
}
