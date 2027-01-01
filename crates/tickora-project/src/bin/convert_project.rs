use std::path::PathBuf;
use std::process::ExitCode;

use tickora_project::{Conversion, before_the_last_conversion, take_back};

const USAGE: &str = "\
convert_project [--convert | --take-back] PROJECT
Lists what this Tickora would change in the older project in the folder PROJECT, and changes
nothing.

  --convert    keep a backup of the whole project, then make the changes
  --take-back  bring back every file as it was before the last conversion

It ends with 0 when nothing is left to change, with 1 when the project is an older one that was
not converted, and with 2 when something is wrong.
";

enum Wish {
    List,
    Convert,
    TakeBack,
}

fn read_words(words: impl Iterator<Item = String>) -> Result<(Wish, PathBuf), String> {
    let mut wish = Wish::List;
    let mut project = None;
    for word in words {
        match word.as_str() {
            "--convert" => wish = Wish::Convert,
            "--take-back" => wish = Wish::TakeBack,
            _ if word.starts_with('-') || project.is_some() => return Err(USAGE.to_string()),
            _ => project = Some(PathBuf::from(word)),
        }
    }
    Ok((wish, project.ok_or(USAGE)?))
}

fn run() -> Result<ExitCode, String> {
    let (wish, root) = read_words(std::env::args().skip(1))?;
    if !root.join(tickora_project::PROJECT_FILE).is_file() {
        return Err(format!("there is no project in {}", root.display()));
    }
    if matches!(wish, Wish::TakeBack) {
        let backup = before_the_last_conversion(&root)?;
        let now = take_back(&root, &backup)?;
        println!(
            "Every file is as it was before the conversion. What was there until now is kept in {}",
            now.folder().display()
        );
        return Ok(ExitCode::SUCCESS);
    }
    let found = Conversion::look(&root)?;
    if !found.is_needed() {
        println!("Nothing has to change");
        return Ok(ExitCode::SUCCESS);
    }
    print!("{}", found.text());
    if matches!(wish, Wish::List) {
        println!("Nothing was changed. --convert does it, after a backup of the whole project");
        return Ok(ExitCode::from(1));
    }
    let backup = found.convert()?;
    println!(
        "Converted. The project as it was is kept in {}",
        backup.folder().display()
    );
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    run().unwrap_or_else(|reason| {
        eprintln!("{reason}");
        ExitCode::from(2)
    })
}
