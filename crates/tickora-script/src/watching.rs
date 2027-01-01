use std::collections::{BTreeMap, BTreeSet};

use rhai::{AST, ASTNode, Stmt};
use tickora_core::debugging::Watched;

use crate::Language;
use crate::debugger::Lines;
use crate::language::Running;

#[derive(Default)]
pub(crate) struct Watching {
    pub by: Option<Watched>,
    pub lines: Lines,
    pub knows_lines: bool,
}

pub(crate) fn address<T>(of: &T) -> usize {
    std::ptr::from_ref(of).addr()
}

pub(crate) fn starts(script: &AST) -> BTreeMap<usize, (usize, usize)> {
    let mut starts: BTreeMap<usize, (usize, usize)> = BTreeMap::new();
    script.walk(&mut |path| {
        let (place, start) = match path.last() {
            Some(ASTNode::Stmt(Stmt::Expr(inner))) => (address(&**inner), inner.start_position()),
            Some(ASTNode::Stmt(Stmt::Noop(_) | Stmt::Block(..))) | None => return true,
            Some(ASTNode::Stmt(statement)) => (address(*statement), statement.position()),
            Some(_) => return true,
        };
        if let (Some(line), Some(column)) = (start.line(), start.position()) {
            let first = starts.entry(line).or_insert((column, place));
            if column < first.0 {
                *first = (column, place);
            }
        }
        true
    });
    starts
}

pub fn lines_that_run(text: &str) -> Option<BTreeSet<usize>> {
    let script = Language::new(|_| {}).parse("", text).ok()?;
    Some(starts(&script).into_keys().collect())
}

pub fn line_of(text: &str, function: &str) -> Option<usize> {
    let begins = |line: &str| {
        let after = line.trim_start().strip_prefix("fn ")?.trim_start();
        let rest = after.strip_prefix(function)?;
        rest.trim_start().starts_with('(').then_some(())
    };
    let line = text.lines().position(|line| begins(line).is_some())?;
    Some(line + 1)
}

impl Running {
    pub(crate) fn is_watched(&self) -> bool {
        self.watching.borrow().by.is_some()
    }

    pub(crate) fn be_watched(&self, by: Option<&Watched>) -> bool {
        let mut watching = self.watching.borrow_mut();
        watching.by = by.cloned();
        let looks = by.is_some_and(|by| by.borrow().looks_at_lines());
        let is_news = looks && !watching.knows_lines;
        if is_news {
            watching.lines = Lines::of(self);
            watching.knows_lines = true;
        }
        is_news
    }

    pub(crate) fn forget_lines(&self) {
        self.watching.borrow_mut().knows_lines = false;
    }
}
