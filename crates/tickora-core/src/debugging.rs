use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

pub const MOST_MOMENTS: usize = 1_000;
pub const MOST_ROWS: usize = 500;

const STEP_INTO: &str = "step_into";

pub type Watched = Rc<RefCell<Debugger>>;
pub type Named = (String, String);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Spot {
    Line(usize),
    Box { function: String, id: String },
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Mark {
    pub file: String,
    pub spot: Spot,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Caller {
    pub file: String,
    pub function: String,
    pub spot: Option<Spot>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cause {
    pub object: String,
    pub event: Option<String>,
    pub who: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moment {
    pub tick: u64,
    pub mark: Mark,
    pub function: String,
    pub cause: Cause,
    pub callers: Vec<Caller>,
    pub locals: Vec<Named>,
    pub kept: Vec<Named>,
    pub is_marked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ran {
    pub object: String,
    pub event: Option<String>,
    pub function: Option<String>,
    pub what: String,
    pub is_mistake: bool,
    pub tick: u64,
    pub times: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Values {
    pub kept: Vec<Named>,
    pub readings: Vec<Named>,
    pub items: Vec<Named>,
    pub meters: Vec<Named>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Stand,
    GoOn,
    NextLine,
    StepOver,
    LineBefore,
    NextTick,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Goes {
    #[default]
    On,
    ToTheNextLine,
    ForATick,
}

#[derive(Clone, Debug, Default)]
pub struct Debugger {
    marks: BTreeSet<Mark>,
    rows: Vec<Ran>,
    moments: Vec<Moment>,
    at: usize,
    stands: bool,
    goes: Goes,
    tick: u64,
    cause: Cause,
}

impl Order {
    pub const ALL: [Order; 6] = [
        Order::Stand,
        Order::GoOn,
        Order::NextLine,
        Order::StepOver,
        Order::LineBefore,
        Order::NextTick,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Order::Stand => "stand_still",
            Order::GoOn => "go_on",
            Order::NextLine => "next_line",
            Order::StepOver => "step_over",
            Order::LineBefore => "line_before",
            Order::NextTick => "next_tick",
        }
    }

    pub fn names() -> impl Iterator<Item = &'static str> {
        let names = Order::ALL.into_iter().map(Order::name);
        names.chain([STEP_INTO])
    }

    pub fn named(name: &str) -> Option<Order> {
        if name == STEP_INTO {
            return Some(Order::NextLine);
        }
        Order::ALL.into_iter().find(|order| order.name() == name)
    }
}

impl Mark {
    pub fn line(file: &str, line: usize) -> Mark {
        Mark {
            file: file.to_string(),
            spot: Spot::Line(line),
        }
    }

    pub fn of_a_box(file: &str, function: &str, id: &str) -> Mark {
        Mark {
            file: file.to_string(),
            spot: Spot::Box {
                function: function.to_string(),
                id: id.to_string(),
            },
        }
    }
}

impl Debugger {
    pub fn set_marks(&mut self, marks: impl IntoIterator<Item = Mark>) {
        self.marks = marks.into_iter().collect();
    }

    pub fn mark(&mut self, mark: Mark) {
        self.marks.insert(mark);
    }

    pub fn take_away(&mut self, mark: &Mark) -> bool {
        self.marks.remove(mark)
    }

    pub fn marks(&self) -> &BTreeSet<Mark> {
        &self.marks
    }

    pub fn rows(&self) -> &[Ran] {
        &self.rows
    }

    pub fn forget_rows(&mut self) {
        self.rows.clear();
    }

    pub fn note(&mut self, ran: Ran) {
        let is_the_same = |row: &Ran| {
            row.object == ran.object
                && row.event == ran.event
                && row.function == ran.function
                && row.what == ran.what
        };
        let times = match self.rows.iter().rposition(is_the_same) {
            Some(known) => self.rows.remove(known).times,
            None => 0,
        };
        if self.rows.len() == MOST_ROWS {
            self.rows.remove(0);
        }
        self.rows.push(Ran {
            times: times + ran.times,
            ..ran
        });
    }

    pub fn begin_tick(&mut self) {
        self.moments.clear();
        self.at = 0;
    }

    pub fn begins(&mut self, tick: u64, cause: Cause) {
        self.tick = tick;
        self.cause = cause;
    }

    pub fn looks_at_lines(&self) -> bool {
        !self.marks.is_empty() || self.goes == Goes::ToTheNextLine
    }

    pub fn is_marked(&self, mark: &Mark) -> bool {
        self.marks.contains(mark)
    }

    pub fn wants(&self, mark: &Mark) -> bool {
        let has_begun = !self.moments.is_empty() || self.goes == Goes::ToTheNextLine;
        self.moments.len() < MOST_MOMENTS && (has_begun || self.is_marked(mark))
    }

    pub fn reach(&mut self, reached: Moment) {
        self.moments.push(Moment {
            tick: self.tick,
            cause: self.cause.clone(),
            is_marked: self.is_marked(&reached.mark),
            ..reached
        });
    }

    pub fn end_tick(&mut self) {
        self.stands = !self.moments.is_empty() || self.goes == Goes::ForATick;
        if self.stands {
            self.goes = Goes::On;
        }
    }

    pub fn stands(&self) -> bool {
        self.stands
    }

    pub fn is_on_its_way(&self) -> bool {
        self.goes != Goes::On
    }

    pub fn now(&self) -> Option<&Moment> {
        self.moments.get(self.at).filter(|_| self.stands)
    }

    pub fn has_a_line_before(&self) -> bool {
        self.stands && self.at > 0
    }

    pub fn let_go(&mut self) {
        self.stands = false;
        self.goes = Goes::On;
        self.moments.clear();
        self.at = 0;
    }

    pub fn follow(&mut self, order: Order) {
        match order {
            Order::Stand => self.stands = true,
            Order::LineBefore => self.at = self.at.saturating_sub(1),
            Order::NextLine => self.go_to(self.later(|_| true), Goes::ToTheNextLine),
            Order::StepOver => {
                let depth = self.now().map_or(0, |now| now.callers.len());
                let ends = |later: &Moment| later.is_marked || later.callers.len() <= depth;
                self.go_to(self.later(ends), Goes::ToTheNextLine);
            }
            Order::NextTick => self.leave(Goes::ForATick),
            Order::GoOn => self.go_to(self.later(|later| later.is_marked), Goes::On),
        }
    }

    fn later(&self, is_wanted: impl Fn(&Moment) -> bool) -> Option<usize> {
        let next = self.at + 1;
        let after = self.moments.iter().skip(next).position(is_wanted)?;
        self.stands.then_some(next + after)
    }

    fn go_to(&mut self, found: Option<usize>, otherwise: Goes) {
        match found {
            Some(at) => self.at = at,
            None => self.leave(otherwise),
        }
    }

    fn leave(&mut self, goes: Goes) {
        self.let_go();
        self.goes = goes;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reached(line: usize) -> Moment {
        Moment {
            tick: 0,
            mark: Mark::line("levels/a.rhai", line),
            function: "bang".to_string(),
            cause: Cause::default(),
            callers: Vec::new(),
            locals: Vec::new(),
            kept: Vec::new(),
            is_marked: false,
        }
    }

    fn a_tick(debugger: &mut Debugger, tick: u64, lines: &[usize]) {
        debugger.begin_tick();
        debugger.begins(tick, Cause::default());
        for line in lines {
            let moment = reached(*line);
            if debugger.looks_at_lines() && debugger.wants(&moment.mark) {
                debugger.reach(moment);
            }
        }
        debugger.end_tick();
    }

    fn line(debugger: &Debugger) -> Option<&Spot> {
        debugger.now().map(|moment| &moment.mark.spot)
    }

    #[test]
    fn a_mark_stops_the_game_and_each_order_goes_as_far_as_it_says() {
        let mut debugger = Debugger::default();
        a_tick(&mut debugger, 1, &[1, 2, 3, 4]);
        assert!(!debugger.stands());
        debugger.set_marks([2, 4].map(|line| Mark::line("levels/a.rhai", line)));
        a_tick(&mut debugger, 2, &[1, 2, 3, 4, 5]);
        assert_eq!(line(&debugger), Some(&Spot::Line(2)));
        assert_eq!(debugger.now().unwrap().tick, 2);
        debugger.follow(Order::NextLine);
        assert_eq!(line(&debugger), Some(&Spot::Line(3)));
        debugger.follow(Order::LineBefore);
        debugger.follow(Order::LineBefore);
        assert_eq!(line(&debugger), Some(&Spot::Line(2)));
        debugger.follow(Order::GoOn);
        assert_eq!(line(&debugger), Some(&Spot::Line(4)));
        debugger.follow(Order::NextLine);
        debugger.follow(Order::NextLine);
        assert!(!debugger.stands() && debugger.is_on_its_way());
        a_tick(&mut debugger, 3, &[]);
        assert!(!debugger.stands());
        a_tick(&mut debugger, 4, &[7, 8]);
        assert_eq!(line(&debugger), Some(&Spot::Line(7)));
        debugger.follow(Order::GoOn);
        assert!(!debugger.stands());
    }

    #[test]
    fn a_step_over_passes_what_is_called_but_not_a_mark_in_it() {
        let called = |line: usize, depth: usize| {
            let caller = Caller {
                file: "levels/a.rhai".to_string(),
                function: "bang".to_string(),
                spot: None,
            };
            Moment {
                callers: vec![caller; depth],
                ..reached(line)
            }
        };
        let tick = |debugger: &mut Debugger| {
            debugger.begin_tick();
            for (line, depth) in [(1, 0), (2, 0), (11, 1), (21, 2), (12, 1), (3, 0)] {
                let moment = called(line, depth);
                if debugger.wants(&moment.mark) {
                    debugger.reach(moment);
                }
            }
            debugger.end_tick();
        };
        let mut debugger = Debugger::default();
        debugger.mark(Mark::line("levels/a.rhai", 1));
        tick(&mut debugger);
        debugger.follow(Order::StepOver);
        assert_eq!(line(&debugger), Some(&Spot::Line(2)));
        debugger.follow(Order::StepOver);
        assert_eq!(line(&debugger), Some(&Spot::Line(3)));
        debugger.follow(Order::StepOver);
        assert!(!debugger.stands() && debugger.is_on_its_way());

        tick(&mut debugger);
        debugger.follow(Order::NextLine);
        debugger.follow(Order::NextLine);
        assert_eq!(line(&debugger), Some(&Spot::Line(11)));
        debugger.follow(Order::StepOver);
        assert_eq!(line(&debugger), Some(&Spot::Line(12)));

        debugger.mark(Mark::line("levels/a.rhai", 21));
        tick(&mut debugger);
        debugger.follow(Order::StepOver);
        debugger.follow(Order::StepOver);
        assert_eq!(line(&debugger), Some(&Spot::Line(21)));
        assert!(debugger.take_away(&Mark::line("levels/a.rhai", 21)));
    }

    #[test]
    fn the_older_name_of_a_step_into_a_function_still_works() {
        for name in ["next_line", "step_into"] {
            assert_eq!(Order::named(name), Some(Order::NextLine));
        }
        assert!(Order::names().all(|name| Order::named(name).is_some()));
    }

    #[test]
    fn the_next_tick_is_one_tick_and_standing_needs_no_mark() {
        let mut debugger = Debugger::default();
        debugger.follow(Order::Stand);
        assert!(debugger.stands() && debugger.now().is_none());
        debugger.follow(Order::NextTick);
        assert!(!debugger.stands());
        a_tick(&mut debugger, 9, &[1]);
        assert!(debugger.stands() && debugger.now().is_none());
        debugger.let_go();
        a_tick(&mut debugger, 10, &[1]);
        assert!(!debugger.stands());
    }

    #[test]
    fn what_ran_is_counted_and_the_newest_is_last() {
        let ran = |object: usize, tick| Ran {
            object: object.to_string(),
            event: None,
            function: None,
            what: "runs".to_string(),
            is_mistake: false,
            tick,
            times: 1,
        };
        let mut debugger = Debugger::default();
        for (object, tick) in [(1, 5), (2, 6), (1, 7)] {
            debugger.note(ran(object, tick));
        }
        let rows = debugger.rows().iter();
        let rows: Vec<_> = rows.map(|row| (row.tick, row.times)).collect();
        assert_eq!(rows, [(6, 1), (7, 2)]);
        for object in 0..MOST_ROWS + 9 {
            debugger.note(ran(object, 8));
        }
        assert_eq!(debugger.rows().len(), MOST_ROWS);
    }
}
