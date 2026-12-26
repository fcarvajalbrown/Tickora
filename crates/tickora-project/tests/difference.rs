mod support;

use tickora_core::path::AssetPath;
use tickora_core::rng::Rng;
use tickora_project::{Author, Command, Kinds, Level, Project};

fn changed(kinds: &Kinds, rng: &mut Rng, from: &Level) -> Level {
    let mut level = from.clone();
    level.name = support::pick(rng, &support::NAMES).to_string();
    let ids: Vec<_> = level.objects().map(|object| object.id().clone()).collect();
    for id in ids {
        match rng.below(4) {
            0 => {
                level.remove(&id);
            }
            1 => {
                let object = level.object_mut(&id).unwrap();
                object.at = support::place(rng);
                object.folder = support::pick(rng, &support::FOLDERS).to_string();
            }
            2 => {
                let kind = level.object(&id).unwrap().kind().to_string();
                let kind = kinds.get(&kind).unwrap();
                let mut object = level.remove(&id).unwrap();
                support::fill(kinds, kind, rng, &mut object);
                level.insert(kinds, object).unwrap();
            }
            _ => {}
        }
    }
    let more = support::random_level(kinds, rng, 5);
    for object in more.objects() {
        let _ = level.insert(kinds, object.clone());
    }
    for setting in kinds.world().settings() {
        if rng.chance(1, 3) {
            let value = support::value(rng, &setting.takes);
            level.set_world(kinds, &setting.name, value).unwrap();
        }
    }
    level
}

#[test]
fn the_difference_of_two_levels_run_on_the_first_gives_the_bytes_of_the_second() {
    let kinds = support::kinds();
    let file = AssetPath::new("levels/cellar.level.json").unwrap();
    let mut steps = 0;
    for seed in 0..300 {
        let mut rng = Rng::from_seed(seed);
        let from = support::random_level(&kinds, &mut rng, 20);
        let to = match seed % 3 {
            0 => support::random_level(&kinds, &mut rng, 20),
            _ => changed(&kinds, &mut rng, &from),
        };
        let edits = from.difference(&to);
        let mut project = Project::new(kinds.clone(), [(file.clone(), from.clone())]).unwrap();
        let commands = edits.into_iter().map(|edit| Command::new(&file, edit));
        let step = project.run(Author::Outside, "Difference", commands.collect());
        steps += usize::from(step.unwrap().is_some());
        assert_eq!(
            project.level(&file).unwrap().write(),
            to.write(),
            "seed {seed}"
        );
        assert!(to.difference(&to).is_empty());
    }
    assert!(steps > 290, "{steps}");
}
