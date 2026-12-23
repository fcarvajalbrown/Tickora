use std::path::PathBuf;

use tickora_mine::component::Generator;
use tickora_mine::{Eye, Grid, Mine, Tile, look};
use tickora_render::{AdapterChoice, Display, Renderer, Scene3, ViewMode};

const USAGE: &str = "vault_shot [--out DIR]\n\
Renders the entrance vault over three tiles of a straight test corridor, with gallery either side.";
const CORRIDOR: &str =
    "#####\n#L###\n#.###\n#.#M#\n#.###\n#.###\n#.###\n#.###\n#.###\n#S###\n##G##\n#####\n";
const VAULT_ROWS: [i32; 3] = [7, 6, 5];

fn scene(row: f64, yaw: f64, powered: bool, lamp_on: bool) -> Result<Scene3, String> {
    let grid = Grid::parse(CORRIDOR)?;
    let location = [
        (f64::from(grid.rows()) - 0.5 - row) * 300.0,
        450.0,
        look::EYE_HEIGHT_CM,
    ];
    let run: Vec<[f64; 2]> = VAULT_ROWS
        .iter()
        .map(|&row| {
            let at = grid.centre(Tile::new(row, 1));
            [at.x.to_f64(), at.y.to_f64()]
        })
        .collect();
    let mine = Mine::with_grid(grid, tickora_core::rng::Rng::from_seed(1));
    let eye = Eye {
        location,
        yaw,
        pitch: -4.0,
    };
    let generator = Generator {
        running: powered,
        fuel: 1_000,
    };
    let mut scene = look::staged(&mine, 0, eye, generator, lamp_on);
    scene.instances.retain(|instance| {
        let replaced = run.iter().any(|centre| {
            (instance.location[0] - centre[0]).abs() < 151.0
                && (instance.location[1] - centre[1]).abs() < 151.0
        });
        !replaced || instance.mesh.name.starts_with("hand")
    });
    let vault = look::vault(&run, 0.0, powered, 0);
    scene.instances.extend(vault.instances);
    scene.lights.extend(vault.lights);
    Ok(scene)
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = match args.as_slice() {
        [] => PathBuf::from("target/vault-shots"),
        [flag, dir] if flag == "--out" => PathBuf::from(dir),
        _ => return Err(USAGE.to_string()),
    };
    let views = [
        ("vault_approach", 9.0, 0.0, true, false),
        ("vault_inside", 7.2, 0.0, true, false),
        ("vault_inside_lamp", 7.2, 0.0, false, true),
        ("vault_left", 6.5, -45.0, true, true),
        ("vault_back", 3.0, 180.0, true, false),
    ];
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    for (name, row, yaw, powered, lamp_on) in views {
        let scene = scene(row, yaw, powered, lamp_on)?;
        let (image, _) = renderer.render3(
            &scene,
            &scene.camera,
            ViewMode::Lit,
            &Display::default(),
            960,
            540,
        )?;
        let path = out.join(format!("{name}.png"));
        std::fs::write(&path, image.to_png()?).map_err(|e| e.to_string())?;
        println!("{}", path.display());
    }
    Ok(())
}
