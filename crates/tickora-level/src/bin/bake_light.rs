use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use tickora_core::path::AssetPath;
use tickora_level::{Baking, ProjectAssets, has_light_boxes, material_texts};
use tickora_project::{
    Author, Command, Edit, Kinds, Project, ProjectFolder, level_name, light_of,
};
use tickora_render::bake::{Bake, Progress};

const USAGE: &str = "\
bake_light [--check] [--threads N] PROJECT [LEVEL ...]
Bakes the light that floor and walls throw back, for every level of the project in the folder
PROJECT that has a light box, or only for each LEVEL, such as small_room. It is written beside the
level, as levels/small_room.light.tkp. The same level gives the same file on every computer.

  --check      bake nothing and say whether every level with a light box has its light, and
               whether it is still the light of that level
  --threads N  how many processors to use; it changes nothing in the file
";

struct Asked {
    check: bool,
    threads: usize,
    project: PathBuf,
    levels: Vec<String>,
}

fn read_words(mut words: impl Iterator<Item = String>) -> Result<Asked, String> {
    let mut check = false;
    let mut threads = Bake::default().threads;
    let mut names = Vec::new();
    while let Some(word) = words.next() {
        match word.as_str() {
            "--check" => check = true,
            "--threads" => {
                let count = words.next().and_then(|count| count.parse().ok());
                threads = count.filter(|count| *count > 0).ok_or(USAGE)?;
            }
            option if option.starts_with('-') => return Err(USAGE.to_string()),
            _ => names.push(word),
        }
    }
    if names.is_empty() {
        return Err(USAGE.to_string());
    }
    Ok(Asked {
        check,
        threads,
        project: names.remove(0).into(),
        levels: names,
    })
}

fn chosen(project: &Project, wanted: &[String]) -> Result<Vec<AssetPath>, String> {
    let named = |file: &AssetPath| level_name(file).map(str::to_string);
    let all: Vec<&AssetPath> = project.levels().map(|(file, _)| file).collect();
    if wanted.is_empty() {
        return Ok(all.into_iter().cloned().collect());
    }
    let find = |name: &String| {
        let found = all.iter().find(|file| named(file).as_ref() == Some(name));
        found.map(|file| (*file).clone()).ok_or_else(|| {
            let known: Vec<String> = all.iter().filter_map(|file| named(file)).collect();
            format!("There is no level {name}; there is {}.", known.join(", "))
        })
    };
    wanted.iter().map(find).collect()
}

fn open(root: &Path) -> Result<(ProjectFolder, Project, ProjectAssets), String> {
    let (folder, project) = ProjectFolder::open(root, Kinds::engine())?;
    let mut assets = ProjectAssets::default();
    assets.wear(root, material_texts(&folder, &project));
    assets.refresh(root);
    if let Some(problem) = assets.problem() {
        return Err(problem.to_string());
    }
    Ok((folder, project, assets))
}

fn wrong(
    project: &Project,
    assets: &ProjectAssets,
    file: &AssetPath,
    light: &AssetPath,
) -> Result<Option<String>, String> {
    let level = project.level(file).ok_or("the level is gone")?;
    let has_boxes = has_light_boxes(level, project.kinds());
    let Some(baked) = project.light(light) else {
        let missing = format!("{file} has light boxes and its light was never baked. Bake it.");
        return Ok(has_boxes.then_some(missing));
    };
    let old = format!("{light} is older than the level. Bake the light again.");
    if !has_boxes {
        return Ok(Some(old));
    }
    let baking = Baking::of(level, project.kinds(), assets.set())?;
    Ok((!baking.is_of(baked)?).then_some(old))
}

fn check(asked: &Asked) -> Result<(), String> {
    let (_, project, assets) = open(&asked.project)?;
    let mut found = Vec::new();
    for file in chosen(&project, &asked.levels)? {
        let light = light_of(&file).ok_or("a level has no name for its light")?;
        let told = wrong(&project, &assets, &file, &light);
        let told = told.map_err(|reason| format!("{file}: {reason}"))?;
        if told.is_none() && project.light(&light).is_some() {
            println!("{light} is the light of its level");
        }
        found.extend(told);
    }
    if found.is_empty() {
        return Ok(());
    }
    Err(found.join("\n"))
}

fn bake(asked: &Asked) -> Result<(), String> {
    let (mut folder, mut project, assets) = open(&asked.project)?;
    let mut baked = 0;
    for file in chosen(&project, &asked.levels)? {
        let light = light_of(&file).ok_or("a level has no name for its light")?;
        let level = project.level(&file).ok_or("the level is gone")?;
        let has_boxes = has_light_boxes(level, project.kinds());
        if !has_boxes && project.light(&light).is_none() && asked.levels.is_empty() {
            continue;
        }
        let bytes = if has_boxes || !asked.levels.is_empty() {
            let about = |reason| format!("{file}: {reason}");
            let baking = Baking::of(level, project.kinds(), assets.set()).map_err(about)?;
            let started = Instant::now();
            let bytes = baking.bake(asked.threads, &Progress::default());
            let bytes = bytes.map_err(about)?;
            println!(
                "{light}: {} light boxes, {} lamps, {:.3} s, {} bytes",
                baking.boxes(),
                baking.lamps(),
                started.elapsed().as_secs_f64(),
                bytes.len()
            );
            Some(bytes.into())
        } else {
            println!("{light} is taken away: its level has no light box");
            None
        };
        let command = Command::new(&light, Edit::Light(bytes));
        project
            .run(Author::Person, "Bake Light", vec![command])
            .map_err(|refusal| refusal.to_string())?;
        folder.save_level(&project, &file)?;
        baked += 1;
    }
    if baked == 0 {
        println!("No level has a light box, so there is nothing to bake.");
    }
    Ok(())
}

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    if words.iter().any(|word| word == "--help" || word == "-h") {
        print!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let done = read_words(words.into_iter()).and_then(|asked| {
        if asked.check {
            check(&asked)
        } else {
            bake(&asked)
        }
    });
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) => {
            eprintln!("{reason}");
            ExitCode::FAILURE
        }
    }
}
