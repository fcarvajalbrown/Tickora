use tickora_core::rng::Rng;
use tickora_mine::Outcome;

use super::tally::Tally;
use super::{Bot, Kit, Persona, Tool};

const QUESTIONS: usize = 2;
const FUTURES: u64 = 4;
const ASK_AGAIN_TICKS: u64 = 900;
const DICE_STREAM: u64 = 0x6469_6365;

#[derive(Clone, Debug)]
pub(super) struct Trial {
    tool: Tool,
    answers: Vec<usize>,
    dice: Option<u64>,
    asked: usize,
    options: usize,
    quiet_until: u64,
    refused_until: u64,
}

impl Trial {
    fn of(tool: Tool, answers: Vec<usize>, dice: Option<u64>) -> Trial {
        Trial {
            tool,
            answers,
            dice,
            asked: 0,
            options: 0,
            quiet_until: 0,
            refused_until: 0,
        }
    }
}

#[derive(Default)]
pub(super) struct Futures {
    used: (i64, i64),
    unused: (i64, i64),
}

impl Futures {
    pub(super) fn write_to(&self, tally: &mut Tally) {
        for (name, count) in [
            ("futures with the tool", self.used.0),
            ("futures with the tool, won", self.used.1),
            ("futures without the tool", self.unused.0),
            ("futures without the tool, won", self.unused.1),
        ] {
            tally.add(name, count);
        }
    }

    fn note(&mut self, answer: usize, won: bool) {
        let side = if answer == 0 {
            &mut self.unused
        } else {
            &mut self.used
        };
        side.0 += 1;
        side.1 += i64::from(won);
    }
}

impl Bot {
    pub(super) fn may_ask(&self, tool: Tool) -> bool {
        self.trial.as_ref().is_some_and(|trial| {
            trial.tool == tool
                && trial.asked < trial.answers.len()
                && self.tick() >= trial.quiet_until
        })
    }

    pub(super) fn told_not_to(&self, tool: Tool) -> bool {
        self.trial
            .as_ref()
            .is_some_and(|trial| trial.tool == tool && self.tick() < trial.refused_until)
    }

    pub(super) fn ask(&mut self, options: usize) -> usize {
        let now = self.tick();
        let Some(trial) = &mut self.trial else {
            return 0;
        };
        let answer = trial.answers[trial.asked].min(options - 1);
        trial.asked += 1;
        trial.quiet_until = now + ASK_AGAIN_TICKS;
        if answer == 0 {
            trial.refused_until = now + ASK_AGAIN_TICKS;
        }
        if trial.asked == trial.answers.len() {
            trial.options = options;
            if let Some(dice) = trial.dice {
                self.runner.reseed_and_give_up_replay(dice);
            }
        }
        answer
    }
}

pub(super) fn weigh_both(persona: &Persona, seed: u64, kit: &Kit) -> (Option<Trial>, Futures) {
    let mut futures = Futures::default();
    let Some(tool) = persona
        .on_trial
        .filter(|tool| !kit.forbidden.contains(tool))
    else {
        return (None, futures);
    };
    let mut answers = Vec::new();
    while answers.len() < QUESTIONS {
        let Some(best) = best_answer(persona, seed, kit, tool, &answers, &mut futures) else {
            break;
        };
        answers.push(best);
    }
    (Some(Trial::of(tool, answers, None)), futures)
}

fn best_answer(
    persona: &Persona,
    seed: u64,
    kit: &Kit,
    tool: Tool,
    before: &[usize],
    futures: &mut Futures,
) -> Option<usize> {
    let mut scores = Vec::new();
    let mut options = 1;
    while scores.len() < options {
        let answer = scores.len();
        let mut score = 0.0;
        for future in 0..FUTURES {
            let mut answers = before.to_vec();
            answers.push(answer);
            let stream = DICE_STREAM + future + FUTURES * before.len() as u64;
            let dice = u64::from(Rng::new(seed, stream).next_u32());
            let mut bot = persona.sent_in(seed, kit.clone());
            bot.trial = Some(Trial::of(tool, answers, Some(dice)));
            persona.play(&mut bot);
            options = bot.trial.as_ref().map_or(0, |trial| trial.options);
            if options == 0 {
                return None;
            }
            let won = bot.mine().outcome() == Outcome::Escaped;
            futures.note(answer, won);
            let length = bot.tick() as f64 / 1e6;
            score += if won { 2.0 - length } else { length };
        }
        scores.push(score);
    }
    (0..scores.len()).max_by(|a, b| scores[*a].total_cmp(&scores[*b]))
}
