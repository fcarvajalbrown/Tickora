use tickora_core::rng::Rng;

use super::LAMPS;

pub struct Writer {
    rng: Rng,
    helpers_from: u32,
    helpers: u32,
    extremes: u32,
}

const NUMBERS: [&str; 16] = [
    "0",
    "1",
    "-1",
    "7",
    "0.1",
    "0.005",
    "-0.005",
    "1.50",
    "60",
    "3.3333333333333333333333333333",
    "9223372036854775807",
    "4611686018427387904",
    "79228162514264337593543950335",
    "0.0000000000000000000000000001",
    "10000000.004",
    "33554432",
];
const WORDS: [&str; 6] = ["", "a", "the door", "ñandú", "lever ", "línea"];
const TABLE: [&str; 5] = ["levers", "doors", "t", "fuel", "ñ"];
const SMALL: u32 = 12;

impl Writer {
    pub fn new(seed: u64) -> Writer {
        Writer {
            rng: Rng::from_seed(seed),
            helpers_from: 0,
            helpers: 1,
            extremes: 4,
        }
    }

    pub fn below(&mut self, count: u32) -> u32 {
        self.rng.next_u32() % count
    }

    fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str {
        from[self.below(from.len() as u32) as usize]
    }

    fn literal(&mut self) -> String {
        if self.below(self.extremes) == 0 {
            return self.pick(&NUMBERS).to_string();
        }
        match self.below(3) {
            0 => format!("{}", self.below(1000)),
            1 => format!("{}.{:02}", self.below(1000), self.below(100)),
            _ => format!("{}.{:07}", self.below(20), self.below(10_000_000)),
        }
    }

    fn operator(&mut self) -> &'static str {
        self.pick(&["+", "-", "*", "/", "%", "+", "-", "*", "/"])
    }

    pub fn number(&mut self, deep: u32, names: &[String]) -> String {
        if deep == 0 || self.below(5) == 0 {
            return if names.is_empty() || self.below(2) == 0 {
                self.literal()
            } else {
                names[self.below(names.len() as u32) as usize].clone()
            };
        }
        let a = self.number(deep - 1, names);
        match self.below(16) {
            0 => format!("round({a})"),
            1 => format!("floor({a})"),
            2 => format!("abs({a})"),
            3 => format!("-({a})"),
            4 => {
                let word = self.pick(&["min", "max"]);
                format!("{word}({a}, {})", self.number(deep - 1, names))
            }
            5 => {
                let truth = self.truth(deep - 1, names);
                let other = self.number(deep - 1, names);
                format!("(if {truth} {{ {a} }} else {{ {other} }})")
            }
            6 => {
                let bits = self.pick(&["&", "|", "^", "<<", ">>"]);
                format!("(round({a}) {bits} {})", self.below(70))
            }
            7 => format!("(round({a}) / {})", self.below(9)),
            _ => {
                let operator = self.operator();
                format!("({a} {operator} {})", self.number(deep - 1, names))
            }
        }
    }

    pub fn truth(&mut self, deep: u32, names: &[String]) -> String {
        if deep > 0 && self.below(3) == 0 {
            let a = self.truth(deep - 1, names);
            let b = self.truth(deep - 1, names);
            return match self.below(3) {
                0 => format!("({a} && {b})"),
                1 => format!("({a} || {b})"),
                _ => format!("!({a})"),
            };
        }
        if self.below(5) == 0 {
            return format!("object(\"{}\").is_lit", self.pick(&LAMPS));
        }
        let compared = self.pick(&["<", "<=", ">", ">=", "==", "!="]);
        let deep = deep.saturating_sub(1);
        let a = self.number(deep, names);
        format!("({a} {compared} {})", self.number(deep, names))
    }

    pub fn calculation(&mut self, name: &str) -> String {
        let deep = 1 + self.below(3);
        let body = match self.below(12) {
            0 => self.truth(deep, &[]),
            1 => format!("`${{{}}}`", self.number(deep, &[])),
            _ => self.number(deep, &[]),
        };
        format!("fn {name}(me, who) {{ {body} }}\n")
    }

    pub fn function(&mut self, name: &str, file: std::ops::Range<u32>, count: u32) -> String {
        (self.helpers_from, self.helpers) = (file.start, file.len() as u32);
        self.extremes = 40;
        let mut names = vec!["n0".to_string()];
        let mut body = format!("    let n0 = {};\n    let t = \"\";\n", self.below(SMALL));
        for _ in 0..3 + self.below(6) {
            body += &self.statement(2, &mut names, count);
        }
        body += &format!("    {}\n", self.number(1, &names));
        let small = self.below(SMALL);
        let start = self.number(1, &[]);
        format!(
            "fn {name}(me, who) {{\n{body}}}\nfn help_{name}(n) {{\n    if n <= 0 {{ {start} }} else {{ help_{name}(n - 1) + {small} }}\n}}\n"
        )
    }

    fn block(&mut self, deep: u32, names: &[String], count: u32) -> String {
        let mut inner = names.to_vec();
        (0..1 + self.below(3))
            .map(|_| self.statement(deep, &mut inner, count))
            .collect()
    }

    fn statement(&mut self, deep: u32, names: &mut Vec<String>, count: u32) -> String {
        let some = names[self.below(names.len() as u32) as usize].clone();
        let other = self.below(count);
        let small = self.below(SMALL);
        let word = self.pick(&WORDS);
        let entry = self.pick(&TABLE);
        let lamp = self.pick(&LAMPS);
        let last = if deep == 0 { 11 } else { 17 };
        let line = match self.below(last) {
            0 | 1 => {
                let value = self.number(2, names);
                let name = format!("n{}", names.len());
                names.push(name.clone());
                format!("let {name} = {value};")
            }
            2 => {
                let operator = self.operator();
                format!("{some} {operator}= {};", self.number(1, names))
            }
            3 => format!("{some} = {};", self.number(2, names)),
            4 => format!("set(\"{entry}\", {} % 1000);", self.number(1, names)),
            5 => format!("{some} += get(\"{entry}\", {small});"),
            6 => {
                let truth = self.truth(1, names);
                format!("if {truth} {{ run(\"f{other}\"); }}")
            }
            7 => format!("t += \"{word}\"; t = `${{t}}|${{{some}}}`; say(t);"),
            8 => {
                let act = self.pick(&["put_out", "light"]);
                format!("object(\"{lamp}\").{act}(); me.{act}();")
            }
            9 => format!("after(abs({}) % 30, \"f{other}\");", self.number(1, names)),
            10 => {
                let helper = self.helpers_from + self.below(self.helpers);
                format!("{some} = help_f{helper}({});", small % 7)
            }
            11 | 12 => {
                let truth = self.truth(2, names);
                let yes = self.block(deep - 1, names, count);
                let no = self.block(deep - 1, names, count);
                format!("if {truth} {{\n{yes}    }} else {{\n{no}    }}")
            }
            13 => {
                let inner = self.block(deep - 1, names, count);
                format!("for i in 0..{small} {{\n    {some} += i;\n{inner}    }}")
            }
            14 => {
                let inner = self.block(deep - 1, names, count);
                format!("while {some} < {small} {{\n    {some} += 1.25;\n{inner}    }}")
            }
            15 => {
                let truth = self.truth(1, names);
                let inner = self.block(deep - 1, names, count);
                format!(
                    "loop {{\n{inner}    if {truth} || t.is_long {{ break; }}\n    t += t;\n    }}"
                )
            }
            _ => {
                let yes = self.block(deep - 1, names, count);
                let no = self.block(deep - 1, names, count);
                format!(
                    "switch round({some}) {{ 0 | 1 => {{\n{yes}    }}, 2..{small} => {{ t += \"r\"; }}, _ => {{\n{no}    }} }}"
                )
            }
        };
        format!("    {line}\n")
    }
}
