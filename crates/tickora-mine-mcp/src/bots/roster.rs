use tickora_mine::{Start, power};

use super::hush::Hush;
use super::senses::Senses;
use super::{Bot, Kit, LIMIT, Manner, Nerve, Tool, cage, landing};

#[derive(Clone, Copy)]
pub struct Persona {
    pub name: &'static str,
    nerve: Nerve,
    knows_everything: bool,
    play: fn(&mut Bot),
    pub(super) on_trial: Option<Tool>,
    hush: Option<Manner>,
}

const STRAIGHT: Persona = Persona {
    name: "straight",
    nerve: Nerve::Careless,
    knows_everything: true,
    play: run_straight_to_the_lift,
    on_trial: None,
    hush: None,
};
const CARELESS: Persona = Persona {
    name: "careless",
    nerve: Nerve::Careless,
    knows_everything: true,
    play: run_and_escape,
    on_trial: None,
    hush: None,
};
const CAREFUL: Persona = Persona {
    name: "careful",
    nerve: Nerve::Careful,
    knows_everything: true,
    play: Bot::escape,
    on_trial: None,
    hush: None,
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
    hush: None,
};
const DAWDLER: Persona = Persona {
    name: "dawdler",
    play: waste_and_escape,
    ..CAREFUL
};
const TIMBERMAN: Persona = Persona {
    name: "timberman",
    play: prop_and_escape,
    ..CAREFUL
};
const fn trying(name: &'static str, tool: Tool) -> Persona {
    Persona {
        name,
        on_trial: Some(tool),
        ..HUMAN
    }
}
const HIDER: Persona = Persona {
    name: "hider",
    hush: Some(Manner::Freezes),
    ..HUMAN
};
const FIDGET: Persona = Persona {
    name: "fidget",
    hush: Some(Manner::Fidgets),
    ..HUMAN
};
const SHUTTER: Persona = Persona {
    name: "shutter",
    hush: Some(Manner::Shuts),
    ..HUMAN
};
const DOUSER: Persona = Persona {
    name: "douser",
    hush: Some(Manner::Douses),
    ..HUMAN
};
const TUCKER: Persona = Persona {
    name: "tucker",
    hush: Some(Manner::Tucks),
    ..HUMAN
};
const PRESSER: Persona = Persona {
    name: "presser",
    hush: Some(Manner::Presses),
    ..HUMAN
};
const CAMPER: Persona = Persona {
    name: "camper",
    play: camp,
    ..CAREFUL
};
pub const ROSTER: [Persona; 15] = [
    STRAIGHT,
    CARELESS,
    CAREFUL,
    HUMAN,
    HURRIED,
    DAWDLER,
    TIMBERMAN,
    trying("try-props", Tool::Props),
    HIDER,
    FIDGET,
    CAMPER,
    SHUTTER,
    DOUSER,
    TUCKER,
    PRESSER,
];

impl Persona {
    pub fn named(name: &str) -> Option<Persona> {
        ROSTER.into_iter().find(|persona| persona.name == name)
    }

    pub fn sent_in(&self, seed: u64, kit: Kit) -> Bot {
        let mut bot = Bot::supplied(seed, Start::Underground, kit.placed);
        bot.nerve = self.nerve;
        bot.forbidden = kit.forbidden;
        bot.hush = self.hush.map(Hush::new);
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

fn camp(bot: &mut Bot) {
    let here = bot.tile();
    let grid = bot.grid();
    let deepest = grid
        .tiles()
        .filter(|tile| grid.is_dead_end(*tile) && *tile != here)
        .filter_map(|tile| Some((grid.path(here, tile)?.len(), tile)))
        .max();
    if let Some((_, tile)) = deepest {
        bot.follow(tile);
    }
    bot.wait(LIMIT);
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

fn prop_and_escape(bot: &mut Bot) {
    bot.prop_every_roof();
    bot.escape();
}

pub fn careless(seed: u64) -> Bot {
    CARELESS.played(seed)
}

pub fn careful(seed: u64) -> Bot {
    CAREFUL.played(seed)
}
