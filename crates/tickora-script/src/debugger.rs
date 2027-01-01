#![allow(deprecated)]

use std::collections::BTreeMap;
use std::rc::Rc;

use rhai::debugger::{CallStackFrame, DebuggerCommand};
use rhai::{ASTNode, Engine, EvalContext, NativeCallContextStore, Scope};
use tickora_core::debugging::{Caller, Cause, Mark, Moment, Named, Spot, Watched};

use crate::language::Running;
use crate::watching::{address, starts};
use crate::words::Kept;

fn locals(scope: &Scope) -> Vec<Named> {
    let known: BTreeMap<String, String> = scope
        .iter()
        .map(|(name, _, value)| {
            let shown = Kept::from_script(&value).map(|kept| kept.shown());
            (
                name.to_string(),
                shown.unwrap_or_else(|_| {
                    if value.is_unit() {
                        "nobody".to_string()
                    } else {
                        value.to_string()
                    }
                }),
            )
        })
        .collect();
    known.into_iter().collect()
}

fn chain(frames: &[CallStackFrame], graphs: &[(usize, Caller)]) -> Vec<Caller> {
    let mut graphs = graphs.iter().peekable();
    let mut chain = Vec::new();
    for (depth, frame) in frames.iter().enumerate() {
        while let Some((_, graph)) = graphs.next_if(|(below, _)| *below <= depth) {
            chain.push(graph.clone());
        }
        let stands_at = frames.get(depth + 1).and_then(|next| next.pos.line());
        chain.push(Caller {
            file: frame.source.as_deref().unwrap_or_default().to_string(),
            function: frame.fn_name.to_string(),
            spot: stands_at.map(Spot::Line),
        });
    }
    chain.extend(graphs.map(|(_, graph)| graph.clone()));
    chain
}

#[derive(Clone)]
struct Place {
    file: Rc<str>,
    line: usize,
}

#[derive(Default)]
pub(crate) struct Lines {
    places: BTreeMap<usize, Place>,
    graphs: Vec<(usize, Caller)>,
}

impl Lines {
    pub fn of(running: &Running) -> Lines {
        let scripts = running.scripts();
        let places = scripts.iter().flat_map(|(file, script)| {
            let file: Rc<str> = file.as_str().into();
            let starts = starts(script).into_iter();
            starts.map(move |(line, (_, place))| {
                let file = Rc::clone(&file);
                (place, Place { file, line })
            })
        });
        Lines {
            places: places.collect(),
            graphs: Vec::new(),
        }
    }
}

impl Running {
    fn watched(&self) -> Option<Watched> {
        self.watching.borrow().by.clone()
    }

    pub(crate) fn looks_at_lines(&self) -> bool {
        let watching = self.watching.borrow();
        let by = watching.by.as_ref();
        watching.knows_lines && by.is_some_and(|by| by.borrow().looks_at_lines())
    }

    fn reach(&self, mark: Mark, frames: &[CallStackFrame], locals: impl FnOnce() -> Vec<Named>) {
        let Some(watched) = self.watched() else {
            return;
        };
        if !watched.borrow().wants(&mark) {
            return;
        }
        let mut callers = chain(frames, &self.watching.borrow().lines.graphs);
        let here = callers.pop();
        let kept = self.doer().map(|hands| hands.borrow().all_kept());
        let kept = kept.unwrap_or_default().into_iter();
        watched.borrow_mut().reach(Moment {
            tick: 0,
            mark,
            function: here.map(|here| here.function).unwrap_or_default(),
            cause: Cause::default(),
            callers,
            locals: locals(),
            kept: kept.map(|(name, value)| (name, value.shown())).collect(),
            is_marked: false,
        });
    }

    fn reach_a_line(&self, context: &EvalContext, node: &ASTNode) {
        let place = match node {
            ASTNode::Stmt(statement) => address(*statement),
            ASTNode::Expr(expression) => address(*expression),
            _ => return,
        };
        let Some(place) = self.watching.borrow().lines.places.get(&place).cloned() else {
            return;
        };
        let frames = context.debugger().map_or(&[][..], |it| it.call_stack());
        let mark = Mark::line(&place.file, place.line);
        self.reach(mark, frames, || locals(context.scope()));
    }

    pub(crate) fn enter_graph(&self, file: &str, function: &str, place: &NativeCallContextStore) {
        let caller = Caller {
            file: file.to_string(),
            function: function.to_string(),
            spot: None,
        };
        let depth = place.global.debugger().call_stack().len();
        self.watching
            .borrow_mut()
            .lines
            .graphs
            .push((depth, caller));
    }

    pub(crate) fn leave_graph(&self) {
        self.watching.borrow_mut().lines.graphs.pop();
    }

    pub(crate) fn stands_at_a_box(&self, function: &str, id: &str) {
        if let Some((_, graph)) = self.watching.borrow_mut().lines.graphs.last_mut() {
            graph.spot = Some(Spot::Box {
                function: function.to_string(),
                id: id.to_string(),
            });
        }
    }

    pub(crate) fn reach_a_box(
        &self,
        (file, function, id): (&str, &str, &str),
        values: impl FnOnce() -> Vec<Named>,
        place: &NativeCallContextStore,
    ) {
        self.stands_at_a_box(function, id);
        let mark = Mark::of_a_box(file, function, id);
        let frames = place.global.debugger().call_stack();
        self.reach(mark, frames, values);
    }
}

pub(crate) fn register(engine: &mut Engine, running: &Rc<Running>) {
    let running = Rc::clone(running);
    engine.register_debugger(
        |_, debugger| debugger,
        move |context, _, node, _, _| {
            if !running.looks_at_lines() {
                return Ok(DebuggerCommand::Continue);
            }
            running.reach_a_line(&context, &node);
            Ok(DebuggerCommand::StepInto)
        },
    );
}
