use std::path::Path;

use tickora_mcp::{Host, scenario};
use tickora_mine::{Command, Start};
use tickora_mine_mcp::sight::Sighting;
use tickora_mine_mcp::{MineHost, to_json};
use tickora_render::{AdapterChoice, Renderer};

fn at_the_picture(yaw: i32, pitch: i32) -> MineHost {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/mine-look-monster.json");
    let shot = scenario::load(&path).unwrap();
    let mut host = MineHost::starting(shot.seed, Start::Underground);
    assert_eq!(shot.start.as_deref(), Some(Start::Underground.name()));
    let mut batches = shot.inputs.iter().peekable();
    while host.tick() < shot.run_to - 1 {
        let tick = host.tick();
        let mut inputs = batches
            .next_if(|batch| batch.at == tick)
            .map_or(Vec::new(), |batch| batch.inputs.clone());
        if tick + 2 == shot.run_to {
            inputs.push(to_json(Command::Look { yaw, pitch }));
        }
        host.step(&inputs).unwrap();
    }
    host
}

fn sighting(renderer: &Renderer, host: &MineHost) -> Sighting {
    Sighting::drawn(renderer, host.mine(), &host.scene3()).unwrap()
}

#[test]
fn the_monster_picture_shows_the_monster_and_the_check_fails_when_it_does_not() {
    let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
    let seen = sighting(&renderer, &at_the_picture(0, 0));
    assert!(seen.is_clear(), "{seen:?}");
    for (yaw, pitch) in [(18_000, 0), (4_500, 0), (0, 2_400)] {
        let away = sighting(&renderer, &at_the_picture(yaw, pitch));
        assert!(!away.is_clear(), "turned {yaw} {pitch}: {away:?}");
    }
}
