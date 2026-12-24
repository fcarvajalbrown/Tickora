use std::collections::BTreeSet;

use tickora_mine::power;

use super::senses::Senses;
use super::{Bot, LIMIT, Nerve, Tool, cage, landing};

#[derive(Clone, Copy)]
pub struct Persona {
    pub name: &'static str,
    nerve: Nerve,
    knows_everything: bool,
    play: fn(&mut Bot),
}

const STRAIGHT: Persona = Persona {
    name: "straight",
    nerve: Nerve::Careless,
    knows_everything: true,
    play: run_straight_to_the_lift,
};
const CARELESS: Persona = Persona {
    name: "careless",
    nerve: Nerve::Careless,
    knows_everything: true,
    play: run_and_escape,
};
const CAREFUL: Persona = Persona {
    name: "careful",
    nerve: Nerve::Careful,
    knows_everything: true,
    play: Bot::escape,
};
const HUMAN: Persona = Persona {
    name: "human",
    knows_everything: false,
    ..CAREFUL
};
const HURRIED: Persona = Persona {
    name: "hurried",
    nerve: Nerve::Hurried,
    knows_everything: false,
    play: Bot::escape,
};
const DAWDLER: Persona = Persona {
    name: "dawdler",
    play: waste_and_escape,
    ..CAREFUL
};
pub const ROSTER: [Persona; 6] = [STRAIGHT, CARELESS, CAREFUL, HUMAN, HURRIED, DAWDLER];

impl Persona {
    pub fn named(name: &str) -> Option<Persona> {
        ROSTER.into_iter().find(|persona| persona.name == name)
    }

    pub fn sent_in(&self, seed: u64, forbidden: BTreeSet<Tool>) -> Bot {
        let mut bot = Bot::new(seed);
        bot.nerve = self.nerve;
        bot.forbidden = forbidden;
        if !self.knows_everything {
            bot.senses = Some(Senses::new(seed, bot.runner.sim()));
        }
        bot
    }

    pub fn play(&self, bot: &mut Bot) {
        (self.play)(bot);
    }

    fn played(&self, seed: u64) -> Bot {
        let mut bot = self.sent_in(seed, BTreeSet::new());
        self.play(&mut bot);
        bot
    }
}

fn run_straight_to_the_lift(bot: &mut Bot) {
    bot.set_run(true);
    bot.follow(landing(bot));
    bot.use_it();
    bot.wait(u64::from(power::HOIST_TUNING.travel_ticks) * 2);
    bot.step_to(cage(bot));
}

fn run_and_escape(bot: &mut Bot) {
    bot.set_run(true);
    bot.escape();
}

fn waste_and_escape(bot: &mut Bot) {
    bot.patience = 2 * LIMIT;
    bot.waste_the_fuel();
    bot.escape();
}

pub fn careless(seed: u64) -> Bot {
    CARELESS.played(seed)
}

pub fn careful(seed: u64) -> Bot {
    CAREFUL.played(seed)
}
