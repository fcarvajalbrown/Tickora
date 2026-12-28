use std::fmt;

pub const FORMAT: &str = "tickora-tree 0";
pub const MOST_STEPS_INWARDS: usize = 16;
const STEP_INWARDS: usize = 2;
const FIRST: &str = "first";
const ASK: &str = "ask";
const DO: &str = "do";

#[derive(Debug)]
pub enum Node<C: 'static, A: 'static> {
    First(&'static [Node<C, A>]),
    When(C, &'static Node<C, A>),
    Do(A),
}

impl<C: Copy, A: Copy> Node<C, A> {
    pub fn choose(&self, holds: &impl Fn(C) -> bool) -> Option<A> {
        match self {
            Node::First(children) => children.iter().find_map(|child| child.choose(holds)),
            Node::When(condition, child) if holds(*condition) => child.choose(holds),
            Node::When(..) => None,
            Node::Do(act) => Some(*act),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Branch<C, A> {
    First(Vec<Branch<C, A>>),
    Ask(C, Box<Branch<C, A>>),
    Do(A),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mistake {
    pub line: usize,
    pub reason: String,
}

#[derive(Clone, Copy, Debug)]
pub struct Words<'a, C, A> {
    pub facts: &'a [(&'a str, C)],
    pub acts: &'a [(&'a str, A)],
}

struct Line<'a> {
    number: usize,
    depth: usize,
    word: &'a str,
    rest: &'a str,
}

impl fmt::Display for Mistake {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.reason)
    }
}

fn mistake<T>(line: usize, reason: impl Into<String>) -> Result<T, Mistake> {
    Err(Mistake {
        line,
        reason: reason.into(),
    })
}

fn named<T: Copy>(words: &[(&str, T)], name: &str) -> Option<T> {
    let mut words = words.iter();
    words.find(|(word, _)| *word == name).map(|(_, it)| *it)
}

fn unknown<T>(what: &str, name: &str, words: &[(&str, T)]) -> String {
    let names: Vec<&str> = words.iter().map(|(word, _)| *word).collect();
    let known = names.join(", ");
    format!("no {what} is called {name:?}; the {what}s are {known}")
}

fn lines(text: &str) -> Result<Vec<Line<'_>>, Mistake> {
    let mut found = Vec::new();
    for (index, raw) in text.lines().enumerate() {
        let number = index + 1;
        if raw.trim().is_empty() {
            continue;
        }
        if raw.contains('\t') {
            let reason = "a tab stands here; indent with two spaces for each step inwards";
            return mistake(number, reason);
        }
        let bare = raw.trim_start_matches(' ');
        let spaces = raw.len() - bare.len();
        if !spaces.is_multiple_of(STEP_INWARDS) {
            let reason = format!("is indented by {spaces} spaces; each step inwards is two spaces");
            return mistake(number, reason);
        }
        let bare = bare.trim_end();
        let (word, rest) = bare.split_once(' ').unwrap_or((bare, ""));
        found.push(Line {
            number,
            depth: spaces / STEP_INWARDS,
            word,
            rest: rest.trim(),
        });
    }
    Ok(found)
}

fn below<'a>(lines: &'a [Line<'a>], at: usize, depth: usize) -> Option<&'a Line<'a>> {
    lines.get(at).filter(|line| line.depth > depth)
}

fn one_step_in(line: &Line, depth: usize) -> Result<(), Mistake> {
    if line.depth == depth + 1 {
        return Ok(());
    }
    let reason = "is indented too far; a line stands two spaces further in than the one above it";
    mistake(line.number, reason)
}

fn branch<C: Copy, A: Copy>(
    lines: &[Line],
    at: &mut usize,
    words: &Words<C, A>,
) -> Result<Branch<C, A>, Mistake> {
    let line = &lines[*at];
    let depth = line.depth;
    *at += 1;
    if depth > MOST_STEPS_INWARDS {
        let reason = format!("is more than {MOST_STEPS_INWARDS} steps inwards; make it flatter");
        return mistake(line.number, reason);
    }
    match line.word {
        FIRST => {
            if !line.rest.is_empty() {
                let reason = "\"first\" stands alone; its branches go on the lines below it";
                return mistake(line.number, reason);
            }
            let mut branches = Vec::new();
            while let Some(next) = below(lines, *at, depth) {
                one_step_in(next, depth)?;
                branches.push(branch(lines, at, words)?);
            }
            if branches.is_empty() {
                let reason = "\"first\" has no branches; write them on the lines below it";
                return mistake(line.number, reason);
            }
            Ok(Branch::First(branches))
        }
        ASK => {
            let Some(fact) = named(words.facts, line.rest) else {
                return mistake(line.number, unknown("fact", line.rest, words.facts));
            };
            let Some(next) = below(lines, *at, depth) else {
                let asked = line.rest;
                let reason = format!("\"ask {asked}\" has nothing below it; a yes leads there");
                return mistake(line.number, reason);
            };
            one_step_in(next, depth)?;
            let follows = branch(lines, at, words)?;
            if let Some(more) = below(lines, *at, depth) {
                let reason = "an \"ask\" has one line below it; put several under a \"first\"";
                return mistake(more.number, reason);
            }
            Ok(Branch::Ask(fact, Box::new(follows)))
        }
        DO => {
            let Some(act) = named(words.acts, line.rest) else {
                return mistake(line.number, unknown("act", line.rest, words.acts));
            };
            if let Some(next) = below(lines, *at, depth) {
                let reason = "nothing can stand under a \"do\"; a branch ends there";
                return mistake(next.number, reason);
            }
            Ok(Branch::Do(act))
        }
        other => {
            let reason = format!("a line begins with \"first\", \"ask\" or \"do\", not {other:?}");
            mistake(line.number, reason)
        }
    }
}

impl<C: Copy, A: Copy> Branch<C, A> {
    pub fn of(node: &Node<C, A>) -> Branch<C, A> {
        match node {
            Node::First(children) => Branch::First(children.iter().map(Branch::of).collect()),
            Node::When(condition, child) => Branch::Ask(*condition, Box::new(Branch::of(child))),
            Node::Do(act) => Branch::Do(*act),
        }
    }

    pub fn choose(&self, holds: &impl Fn(C) -> bool) -> Option<A> {
        match self {
            Branch::First(branches) => branches.iter().find_map(|branch| branch.choose(holds)),
            Branch::Ask(fact, follows) if holds(*fact) => follows.choose(holds),
            Branch::Ask(..) => None,
            Branch::Do(act) => Some(*act),
        }
    }

    pub fn always_chooses(&self) -> bool {
        match self {
            Branch::First(branches) => branches.iter().any(Branch::always_chooses),
            Branch::Ask(..) => false,
            Branch::Do(_) => true,
        }
    }

    pub fn read(text: &str, words: &Words<C, A>) -> Result<Branch<C, A>, Mistake> {
        let lines = lines(text)?;
        let Some((format, tree)) = lines.split_first() else {
            let reason = format!("the file is empty; its first line is {FORMAT:?}");
            return mistake(1, reason);
        };
        let begins = format.depth == 0 && format!("{} {}", format.word, format.rest) == FORMAT;
        if !begins {
            let reason = format!("the first line of a tree is {FORMAT:?}");
            return mistake(format.number, reason);
        }
        let Some(root) = tree.first() else {
            let reason = "the tree has no lines; write \"first\" below and its branches under that";
            return mistake(format.number, reason);
        };
        if root.depth != 0 {
            return mistake(root.number, "the first line of the tree is not indented");
        }
        let mut at = 0;
        let read = branch(tree, &mut at, words)?;
        if let Some(more) = tree.get(at) {
            let reason = "only one line stands at the left edge; put this under a \"first\"";
            return mistake(more.number, reason);
        }
        if !read.always_chooses() {
            let last = tree.last().map_or(root.number, |line| line.number);
            let reason = "the tree can end with nothing to do; end it with a \"do\" of its own";
            return mistake(last, reason);
        }
        Ok(read)
    }
}

impl<C: Copy + PartialEq, A: Copy + PartialEq> Branch<C, A> {
    pub fn write(&self, words: &Words<C, A>) -> String {
        let mut text = format!("{FORMAT}\n\n");
        self.write_into(&mut text, 0, words);
        text
    }

    fn write_into(&self, text: &mut String, depth: usize, words: &Words<C, A>) {
        let name_of = |name: Option<&str>| name.unwrap_or("?").to_string();
        let line = match self {
            Branch::First(_) => FIRST.to_string(),
            Branch::Ask(fact, _) => {
                let mut facts = words.facts.iter();
                let name = facts.find(|(_, it)| it == fact).map(|(name, _)| *name);
                format!("{ASK} {}", name_of(name))
            }
            Branch::Do(act) => {
                let mut acts = words.acts.iter();
                let name = acts.find(|(_, it)| it == act).map(|(name, _)| *name);
                format!("{DO} {}", name_of(name))
            }
        };
        text.push_str(&" ".repeat(depth * STEP_INWARDS));
        text.push_str(&line);
        text.push('\n');
        match self {
            Branch::First(branches) => {
                for branch in branches {
                    branch.write_into(text, depth + 1, words);
                }
            }
            Branch::Ask(_, follows) => follows.write_into(text, depth + 1, words),
            Branch::Do(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TREE: Node<char, u8> = Node::First(&[
        Node::When('a', &Node::When('b', &Node::Do(1))),
        Node::When('b', &Node::First(&[Node::When('c', &Node::Do(2))])),
        Node::Do(3),
    ]);
    const WORDS: Words<char, u8> = Words {
        facts: &[("sees", 'a'), ("hears", 'b'), ("smells", 'c')],
        acts: &[("run", 1), ("walk", 2), ("stand", 3)],
    };
    const TEXT: &str = concat!(
        "tickora-tree 0\n\nfirst\n  ask sees\n    ask hears\n      do run\n",
        "  ask hears\n    first\n      ask smells\n        do walk\n  do stand\n",
    );

    #[test]
    fn the_first_branch_whose_conditions_all_hold_is_chosen() {
        let chosen = |facts: &str| TREE.choose(&|fact| facts.contains(fact));
        assert_eq!(chosen("abc"), Some(1));
        assert_eq!(chosen("bc"), Some(2));
        assert_eq!(chosen("a"), Some(3));
        assert_eq!(chosen(""), Some(3));
    }

    #[test]
    fn a_tree_with_no_open_branch_chooses_nothing() {
        const SHUT: Node<char, u8> = Node::First(&[Node::When('a', &Node::Do(1))]);
        assert_eq!(SHUT.choose(&|_| false), None);
        assert!(!Branch::of(&SHUT).always_chooses());
    }

    #[test]
    fn a_tree_is_written_as_text_and_read_back_the_same() {
        let tree = Branch::of(&TREE);
        assert_eq!(tree.write(&WORDS), TEXT);
        assert_eq!(Branch::read(TEXT, &WORDS), Ok(tree.clone()));
        let with_windows_line_ends = TEXT.replace('\n', "\r\n");
        assert_eq!(Branch::read(&with_windows_line_ends, &WORDS), Ok(tree));
    }

    #[test]
    fn a_tree_that_was_read_chooses_as_the_one_in_rust() {
        let read = Branch::read(TEXT, &WORDS).unwrap();
        for facts in ["", "a", "b", "c", "ab", "ac", "bc", "abc"] {
            let holds = |fact: char| facts.contains(fact);
            assert_eq!(read.choose(&holds), TREE.choose(&holds), "{facts}");
        }
    }

    #[test]
    fn every_mistake_names_its_line_in_plain_words() {
        let mut deep = format!("{FORMAT}\n");
        for depth in 0..=MOST_STEPS_INWARDS + 1 {
            deep.push_str(&"  ".repeat(depth));
            deep.push_str("first\n");
        }
        for (text, line, part) in [
            ("", 1, "the file is empty"),
            ("first\n  do stand\n", 1, "the first line of a tree is"),
            ("tickora-tree 0\n", 1, "the tree has no lines"),
            ("tickora-tree 0\n  do stand\n", 2, "is not indented"),
            ("tickora-tree 0\nfirst\n\tdo\n", 3, "a tab stands here"),
            ("tickora-tree 0\nfirst\n   do\n", 3, "by 3 spaces"),
            ("tickora-tree 0\nfirst\n      do\n", 3, "too far"),
            ("tickora-tree 0\nfirst now\n  do stand\n", 2, "stands alone"),
            ("tickora-tree 0\nfirst\n", 2, "has no branches"),
            (
                "tickora-tree 0\nfirst\n  ask tastes\n    do run\n  do stand\n",
                3,
                "no fact is called \"tastes\"; the facts are sees, hears, smells",
            ),
            (
                "tickora-tree 0\nfirst\n  ask sees\n  do stand\n",
                3,
                "has nothing below it",
            ),
            (
                "tickora-tree 0\nfirst\n  ask sees\n    do run\n    do walk\n  do stand\n",
                5,
                "has one line below it",
            ),
            (
                "tickora-tree 0\nfirst\n  do fly\n",
                3,
                "no act is called \"fly\"; the acts are run, walk, stand",
            ),
            (
                "tickora-tree 0\nfirst\n  do stand\n    do run\n",
                4,
                "nothing can stand under",
            ),
            ("tickora-tree 0\nfirst\n  when sees\n", 3, "not \"when\""),
            ("tickora-tree 0\ndo stand\ndo run\n", 3, "only one line"),
            (
                "tickora-tree 0\nfirst\n  ask sees\n    do run\n",
                4,
                "can end with nothing to do",
            ),
            (deep.as_str(), MOST_STEPS_INWARDS + 3, "steps inwards"),
        ] {
            let found = Branch::read(text, &WORDS).unwrap_err();
            assert_eq!(found.line, line, "{text:?}: {found}");
            assert!(found.reason.contains(part), "{text:?}: {found}");
            assert!(found.to_string().starts_with(&format!("line {line}: ")));
        }
    }
}
