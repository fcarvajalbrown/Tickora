use std::path::PathBuf;
use std::time::Instant;

use tickora_mine::look::bounce::{self, BAKE, FAINT};
use tickora_mine::{Mine, Start};
use tickora_render::bake::{Bake, bake_field, sets_hash};

const USAGE: &str = "bake_light [--check] [--threads N] [FILE]\n\
Bakes the light that comes back from floor and walls of the coal mine, one set for each lamp, \
and writes it to FILE (when left out assets/gen/mine/light/mine.tkp, or kit.tkp there \
when TICKORA_MINE_KIT names the kit's folder, whose walls and lamp dishes are then in the light). \
The same mine gives the same bytes on every computer and with any number of threads. \
--check bakes nothing: it says whether the file is the one this mine would bake.";

fn run() -> Result<(), String> {
    let mut check = false;
    let mut threads = Bake::default().threads;
    let mut file = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/gen/mine/light")
        .join(bounce::file_name());
    let mut words = std::env::args().skip(1);
    while let Some(word) = words.next() {
        match word.as_str() {
            "--check" => check = true,
            "--threads" => {
                let count = words.next().and_then(|count| count.parse().ok());
                threads = count.filter(|count| *count > 0).ok_or(USAGE)?;
            }
            "--help" | "-h" => return Err(USAGE.to_string()),
            _ => file = PathBuf::from(word),
        }
    }
    let mine = Mine::starting(0, Start::Underground);
    let (scene, boxes, sets) = bounce::bake_scene(&mine);
    let settings = Bake { threads, ..BAKE };
    let triangles: usize = scene
        .instances
        .iter()
        .map(|instance| instance.mesh.triangle_count())
        .sum();
    println!(
        "{} boxes, {} lamps, {triangles} triangles, {} rays, {} passes, {threads} threads",
        boxes.len(),
        sets.len(),
        settings.rays,
        settings.passes
    );
    if check {
        let wanted = sets_hash(&scene, &boxes, &sets, settings)?;
        let bytes =
            std::fs::read(&file).map_err(|e| format!("cannot read {}: {e}", file.display()))?;
        let found = bounce::Bounce::read(mine.grid(), &bytes)?.input_hash();
        if found != wanted {
            return Err(format!(
                "{} is older than the mine. Bake the light again.",
                file.display()
            ));
        }
        println!("{} is current", file.display());
        return Ok(());
    }
    let started = Instant::now();
    let field = bake_field(&scene, &boxes, &sets, settings)?.without_faint(FAINT);
    let seconds = started.elapsed().as_secs_f64();
    let bytes = field.write();
    std::fs::write(&file, &bytes).map_err(|e| format!("cannot write {}: {e}", file.display()))?;
    println!(
        "baked in {seconds:.2} s, {} bytes, {}",
        bytes.len(),
        file.display()
    );
    Ok(())
}

fn main() {
    if let Err(message) = run() {
        eprintln!("{message}");
        std::process::exit(1);
    }
}
