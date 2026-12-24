use std::path::PathBuf;

use tickora_mcp::lighting;
use tickora_render::{
    AdapterChoice, Display, PerspectiveCamera, Renderer, Rotator, ShadowQuality, ViewMode,
};

const USAGE: &str = "lighting_shots [OUT_DIR]\n\
Draws the shadow views of the lighting scenario headless at 960x540, each at low, medium and high shadow quality.";
const SIZE: (u32, u32) = (960, 540);
const VIEWS: [(&str, [f64; 3], f64, f64); 4] = [
    ("second_overview", [-2590.0, 0.0, 170.0], 0.0, 0.0),
    ("shadow_floor", [-1900.0, -150.0, 180.0], -25.0, 180.0),
    ("shadow_gobo", [-1950.0, -250.0, 150.0], 0.0, 0.0),
    ("shadow_maps", [-1800.0, 0.0, 250.0], -30.0, 180.0),
];

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() > 1 || args.first().is_some_and(|arg| arg.starts_with("--")) {
        return Err(USAGE.to_string());
    }
    let out = PathBuf::from(args.first().map_or("target/lighting-shots", String::as_str));
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    let scene = lighting::scene3(0);
    for (name, location, pitch, yaw) in VIEWS {
        let camera = PerspectiveCamera::new(location, Rotator::new(pitch, yaw, 0.0), 90.0)?;
        for quality in [
            ShadowQuality::Low,
            ShadowQuality::Medium,
            ShadowQuality::High,
        ] {
            let display = Display {
                shadow_quality: quality,
                ..Display::default()
            };
            let (image, _) =
                renderer.render3(&scene, &camera, ViewMode::Lit, &display, SIZE.0, SIZE.1)?;
            let path = out.join(format!("{name}_{}.png", quality.name()));
            std::fs::write(&path, image.to_png()?).map_err(|e| e.to_string())?;
            println!("{}", path.display());
        }
    }
    Ok(())
}
