use std::path::PathBuf;

use tickora_mine::component::Generator;
use tickora_mine::{Eye, Grid, Mine, Tile, look};
use tickora_render::{AdapterChoice, Display, Renderer, Scene3, ViewMode};

const LAYOUT: &str = include_str!("../../../specs/mine/layout.txt");
const USAGE: &str = "mine_shot [--out DIR] [NAME ROW COLUMN YAW PITCH lit|lamp|dark [MONSTER_ROW MONSTER_COLUMN]]\n\
ROW and COLUMN count tiles of specs/mine/layout.txt from 0 and may be fractional. \
lit is the generator running, lamp is the player's lamp with the generator off, dark is neither. \
Without a view it renders the standard set.";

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
    ]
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
    let grid = Grid::parse(&layout_with_monster(view.monster)?)?;
    let location = [
        (f64::from(grid.rows()) - 0.5 - view.at.0) * 300.0,
        (view.at.1 + 0.5) * 300.0,
        look::EYE_HEIGHT_CM,
    ];
    let mine = Mine::with_grid(grid, tickora_core::rng::Rng::from_seed(1));
    let eye = Eye {
        location,
        yaw: view.yaw,
        pitch: view.pitch,
    };
    let generator = Generator {
        running: view.light == "lit",
        fuel: 1_000,
    };
    Ok(look::staged(&mine, 0, eye, generator, view.light == "lamp"))
}

fn main() -> Result<(), String> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut out = PathBuf::from("target/mine-shots");
    if args.first().is_some_and(|arg| arg == "--out") {
        out = PathBuf::from(args.get(1).ok_or(USAGE)?);
        args.drain(..2);
    }
    let views = if args.is_empty() {
        standard()
    } else {
        vec![parse(&args)?]
    };
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    for view in views {
        let scene = scene(&view)?;
        let (image, _) = renderer.render3(
            &scene,
            &scene.camera,
            ViewMode::Lit,
            &Display::default(),
            960,
            540,
        )?;
        let triangles: usize = scene
            .instances
            .iter()
            .map(|instance| instance.mesh.triangle_count())
            .sum();
        let path = out.join(format!("{}.png", view.name));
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
