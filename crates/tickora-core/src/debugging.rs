use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

pub const MOST_MOMENTS: usize = 1_000;
pub const MOST_ROWS: usize = 500;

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
    pub const ALL: [Order; 5] = [
        Order::Stand,
        Order::GoOn,
        Order::NextLine,
        Order::LineBefore,
        Order::NextTick,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Order::Stand => "stand_still",
            Order::GoOn => "go_on",
            Order::NextLine => "next_line",
            Order::LineBefore => "line_before",
            Order::NextTick => "next_tick",
        }
    }

    pub fn named(name: &str) -> Option<Order> {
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
        let next = self.at + 1;
        match order {
            Order::Stand => self.stands = true,
            Order::LineBefore => self.at = self.at.saturating_sub(1),
            Order::NextLine if self.stands && next < self.moments.len() => self.at = next,
            Order::NextLine => self.leave(Goes::ToTheNextLine),
            Order::NextTick => self.leave(Goes::ForATick),
            Order::GoOn => {
                let later = self.moments.iter().skip(next);
                match later.clone().position(|moment| moment.is_marked) {
                    Some(after) if self.stands => self.at = next + after,
                    _ => self.let_go(),
                }
            }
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
