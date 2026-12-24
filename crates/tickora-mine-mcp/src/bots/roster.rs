use tickora_mine::{Start, power};

use super::senses::Senses;
use super::{Bot, Kit, LIMIT, Nerve, Tool, cage, landing};

#[derive(Clone, Copy)]
pub struct Persona {
    pub name: &'static str,
    nerve: Nerve,
    knows_everything: bool,
    play: fn(&mut Bot),
    pub(super) on_trial: Option<Tool>,
}

const STRAIGHT: Persona = Persona {
    name: "straight",
    nerve: Nerve::Careless,
    knows_everything: true,
    play: run_straight_to_the_lift,
    on_trial: None,
};
const CARELESS: Persona = Persona {
    name: "careless",
    nerve: Nerve::Careless,
    knows_everything: true,
    play: run_and_escape,
    on_trial: None,
};
const CAREFUL: Persona = Persona {
    name: "careful",
    nerve: Nerve::Careful,
    knows_everything: true,
    play: Bot::escape,
    on_trial: None,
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
    on_trial: None,
};
const DAWDLER: Persona = Persona {
    name: "dawdler",
    play: waste_and_escape,
    ..CAREFUL
};
const DIGGER: Persona = Persona {
    name: "digger",
    play: dig_and_escape,
    ..CAREFUL
};
const TIMBERMAN: Persona = Persona {
    name: "timberman",
    play: prop_and_escape,
    ..CAREFUL
};
const THROWER: Persona = Persona {
    name: "thrower",
    play: stock_up_and_escape,
    ..CAREFUL
};
const fn trying(name: &'static str, tool: Tool) -> Persona {
    Persona {
        name,
        on_trial: Some(tool),
        ..HUMAN
    }
}
pub const ROSTER: [Persona; 12] = [
    STRAIGHT,
    CARELESS,
    CAREFUL,
    HUMAN,
    HURRIED,
    DAWDLER,
    DIGGER,
    TIMBERMAN,
    THROWER,
    trying("try-pickaxe", Tool::Pickaxe),
    trying("try-props", Tool::Props),
    trying("try-lumps", Tool::Lumps),
];

impl Persona {
    pub fn named(name: &str) -> Option<Persona> {
        ROSTER.into_iter().find(|persona| persona.name == name)
    }

    pub fn sent_in(&self, seed: u64, kit: Kit) -> Bot {
        let mut bot = Bot::supplied(seed, Start::Underground, kit.placed);
        bot.nerve = self.nerve;
        bot.forbidden = kit.forbidden;
        if !self.knows_everything {
            bot.senses = Some(Senses::new(seed, bot.runner.sim()));
        }
        bot
    }

    pub fn play(&self, bot: &mut Bot) {
        (self.play)(bot);
    }

    fn played(&self, seed: u64) -> Bot {
        let mut bot = self.sent_in(seed, Kit::default());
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

fn dig_and_escape(bot: &mut Bot) {
    bot.break_every_wall();
    bot.escape();
}

fn prop_and_escape(bot: &mut Bot) {
    bot.prop_every_roof();
    bot.escape();
}

fn stock_up_and_escape(bot: &mut Bot) {
    bot.stay_stocked_with_coal();
    bot.escape();
}

pub fn careless(seed: u64) -> Bot {
    CARELESS.played(seed)
}

pub fn careful(seed: u64) -> Bot {
    CAREFUL.played(seed)
}
