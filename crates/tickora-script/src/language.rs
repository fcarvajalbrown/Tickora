#![allow(deprecated)]

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ops::{Range, RangeInclusive};
use std::rc::Rc;

use rhai::{
    AST, CallFnOptions, Dynamic, Engine, EvalAltResult, INT, ImmutableString, NativeCallContext,
    NativeCallContextStore, OptimizationLevel, Position, Scope,
};
use tickora_project::is_graph;

use tickora_core::debugging::Watched;

use crate::debugger;
use crate::graph::{self, Graph};
use crate::watching::Watching;
use crate::{Hands, Mistake, Reason, number};

pub mod limits {
    pub const OPERATIONS: u64 = 10_000;
    pub const OPERATIONS_PER_TICK: u64 = 50_000;
    pub const OPERATIONS_OF_RUN: u64 = 10;
    pub const OPERATIONS_OF_A_BOX: u64 = 10;
    pub const DEPTH: usize = 8;
    pub const EXPRESSION_DEPTH: usize = 32;
    pub const TEXT: usize = 4_000;
    pub const VARIABLES: usize = 256;
    pub const FUNCTIONS: usize = 500;
}

const LOOKUP_SEED: [u64; 4] = [0x7469, 0x636b, 0x6f72, 0x6121];

const LEFT_OUT: [&str; 16] = [
    "eval",
    "print",
    "debug",
    "type_of",
    "Fn",
    "call",
    "curry",
    "this",
    "is_def_fn",
    "is_def_var",
    "is_shared",
    "try",
    "catch",
    "throw",
    "#{",
    "**",
];

type Outcome = Result<Dynamic, Box<EvalAltResult>>;

#[derive(Clone)]
pub(crate) enum Owner {
    Script(Rc<AST>),
    Graph(Rc<Graph>),
}

pub(crate) struct Failed {
    pub file: String,
    pub function: String,
    pub at: String,
}

#[derive(Default)]
pub(crate) struct Running {
    files: RefCell<BTreeMap<String, Owner>>,
    owners: RefCell<BTreeMap<String, Owner>>,
    pub(crate) hands: RefCell<(Dynamic, Dynamic)>,
    doer: RefCell<Option<Rc<RefCell<dyn Hands>>>>,
    failed: RefCell<Option<Failed>>,
    spent: Cell<u64>,
    spent_in_tick: Cell<u64>,
    pub(crate) watching: RefCell<Watching>,
}

impl Owner {
    fn is(&self, other: &Owner) -> bool {
        match (self, other) {
            (Owner::Script(one), Owner::Script(other)) => Rc::ptr_eq(one, other),
            (Owner::Graph(one), Owner::Graph(other)) => Rc::ptr_eq(one, other),
            _ => false,
        }
    }
}

impl Running {
    #[cfg(feature = "live-debugging")]
    pub(crate) fn scripts(&self) -> Vec<(String, Rc<AST>)> {
        let files = self.files.borrow();
        let scripts = files.iter().filter_map(|(file, owner)| match owner {
            Owner::Script(script) => Some((file.clone(), Rc::clone(script))),
            Owner::Graph(_) => None,
        });
        scripts.collect()
    }

    pub(crate) fn spend(&self, operations: u64) -> u64 {
        let spent = self.spent.get() + operations;
        self.spent.set(spent);
        spent
    }

    pub(crate) fn owner(&self, name: &str) -> Option<Owner> {
        self.owners.borrow().get(name).cloned()
    }

    pub(crate) fn doer(&self) -> Option<Rc<RefCell<dyn Hands>>> {
        self.doer.borrow().clone()
    }

    pub(crate) fn tell_of_a_call(&self, name: &str) {
        if self.is_watched()
            && let Some(hands) = self.doer()
        {
            hands.borrow_mut().called(name);
        }
    }

    pub(crate) fn fail(&self, failed: Failed) {
        let mut known = self.failed.borrow_mut();
        if known.is_none() {
            *known = Some(failed);
        }
    }
}

pub struct Language {
    engine: Engine,
    running: Rc<Running>,
}

impl Language {
    pub fn new(words: impl FnOnce(&mut Engine)) -> Language {
        let _ = rhai::config::hashing::set_hashing_seed(Some(LOOKUP_SEED));
        let running = Rc::new(Running::default());
        let mut engine = Engine::new_raw();
        set_limits(&mut engine);
        for word in LEFT_OUT {
            engine.disable_symbol(word);
        }
        engine
            .set_optimization_level(OptimizationLevel::None)
            .set_allow_anonymous_fn(false)
            .set_strict_variables(true)
            .set_max_strings_interned(0)
            .set_fast_operators(false)
            .register_fn("-", text_minus_text)
            .register_fn("-=", |a: &mut ImmutableString, b: ImmutableString| {
                text_minus_text(a.clone(), b)
            })
            .register_fn("!", |value: bool| !value)
            .register_iterator::<Range<INT>>()
            .register_iterator::<RangeInclusive<INT>>();
        number::add_words(&mut engine);
        words(&mut engine);
        let counted = Rc::clone(&running);
        engine
            .on_progress(move |_| (counted.spend(1) > limits::OPERATIONS).then_some(Dynamic::UNIT));
        let named = Rc::clone(&running);
        engine.register_fn("run", move |context: NativeCallContext, name: &str| {
            run_inside(&named, &context, name)
        });
        Language { engine, running }
    }

    pub(crate) fn engine(&self) -> &Engine {
        &self.engine
    }

    pub(crate) fn parse(&self, file: &str, text: &str) -> Result<AST, Mistake> {
        let refused = |line, reason: String| Mistake {
            file: file.to_string(),
            line,
            at: None,
            function: String::new(),
            reason: crate::Reason::Other(reason),
        };
        let mut read = self
            .engine
            .compile(text)
            .map_err(|error| refused(error.position().line(), error.err_type().to_string()))?;
        if let Some(statement) = read.statements().first() {
            let line = statement.position().line();
            return Err(refused(line, "only functions may stand here".to_string()));
        }
        read.set_source(file);
        Ok(read)
    }

    pub fn read(&mut self, file: &str, text: &str) -> Result<Vec<String>, Mistake> {
        let (owner, mut names) = if is_graph(file) {
            let graph = Graph::read(file, text).map_err(|reason| Mistake {
                file: file.to_string(),
                line: None,
                at: None,
                function: String::new(),
                reason: Reason::Other(reason),
            })?;
            let names: Vec<String> = graph.names().cloned().collect();
            (Owner::Graph(Rc::new(graph)), names)
        } else {
            let read = Rc::new(self.parse(file, text)?);
            let names: Vec<String> = read
                .iter_functions()
                .filter(|function| function.params.len() == 2)
                .map(|function| function.name.to_string())
                .collect();
            (Owner::Script(read), names)
        };
        names.sort_unstable();
        self.running.be_watched(None);
        let mut owners = self.running.owners.borrow_mut();
        if let Some(before) = self.running.files.borrow().get(file) {
            owners.retain(|_, owner| !owner.is(before));
        }
        for name in &names {
            owners.insert(name.clone(), owner.clone());
        }
        let mut files = self.running.files.borrow_mut();
        files.insert(file.to_string(), owner);
        Ok(names)
    }

    pub fn give_hands(&self, hands: Rc<RefCell<dyn Hands>>) {
        *self.running.doer.borrow_mut() = Some(hands);
    }

    pub fn be_watched(&mut self, by: Option<&Watched>) {
        if self.running.be_watched(by) {
            debugger::register(&mut self.engine, &self.running);
        }
    }

    pub fn names(&self) -> Vec<String> {
        self.running.owners.borrow().keys().cloned().collect()
    }

    pub fn knows(&self, name: &str) -> bool {
        self.running.owners.borrow().contains_key(name)
    }

    pub fn forget(&self, name: &str) {
        self.running.owners.borrow_mut().remove(name);
    }

    pub fn begin_tick(&self) {
        self.running.spent_in_tick.set(0);
    }

    pub fn has_room_in_tick(&self) -> bool {
        self.running.spent_in_tick.get() < limits::OPERATIONS_PER_TICK
    }

    pub fn spent(&self) -> u64 {
        self.running.spent.get()
    }

    pub fn run(&self, name: &str, me: Dynamic, who: Dynamic) -> Result<Dynamic, Mistake> {
        self.run_from(name, None, me, who)
    }

    #[allow(deprecated)]
    pub fn run_from(
        &self,
        name: &str,
        at: Option<&str>,
        me: Dynamic,
        who: Dynamic,
    ) -> Result<Dynamic, Mistake> {
        let running = &self.running;
        running.spent.set(0);
        *running.failed.borrow_mut() = None;
        let Some(owner) = running.owner(name) else {
            return Err(Mistake::new("", name, &no_such_function(name)));
        };
        *running.hands.borrow_mut() = (me.clone(), who.clone());
        let (file, outcome) = match &owner {
            Owner::Script(owner) => {
                let outcome = self.engine.call_fn_with_options::<Dynamic>(
                    CallFnOptions::new().eval_ast(false),
                    &mut Scope::new(),
                    owner,
                    name,
                    (me, who),
                );
                (owner.source().unwrap_or_default(), outcome)
            }
            Owner::Graph(graph) => {
                let mut global = self.engine.new_global_runtime_state();
                global.level = 1;
                let place = NativeCallContextStore {
                    fn_name: name.to_string(),
                    source: Some(graph.file.clone()),
                    global,
                    pos: Position::NONE,
                };
                let outcome = graph::run(running, &self.engine, graph, name, at, &place);
                (graph.file.as_str(), outcome.map(|()| Dynamic::UNIT))
            }
        };
        let in_tick = running.spent_in_tick.get() + running.spent.get();
        running.spent_in_tick.set(in_tick);
        outcome.map_err(|error| {
            let mut mistake = Mistake::new(file, name, &error);
            if let Some(failed) = running.failed.take() {
                mistake.file = failed.file;
                mistake.function = failed.function;
                mistake.at = Some(failed.at);
                mistake.line = None;
            }
            mistake
        })
    }
}

fn set_limits(engine: &mut Engine) {
    engine
        .set_max_operations(limits::OPERATIONS + 1)
        .set_max_call_levels(limits::DEPTH)
        .set_max_expr_depths(limits::EXPRESSION_DEPTH, limits::EXPRESSION_DEPTH)
        .set_max_string_size(limits::TEXT)
        .set_max_map_size(1)
        .set_max_variables(limits::VARIABLES)
        .set_max_functions(limits::FUNCTIONS);
}

fn text_minus_text(_: ImmutableString, _: ImmutableString) -> Outcome {
    Err(no_such_function("- (text, text)").into())
}

fn no_such_function(name: &str) -> EvalAltResult {
    EvalAltResult::ErrorFunctionNotFound(name.to_string(), Position::NONE)
}

#[allow(deprecated)]
pub(crate) fn call_script(
    running: &Running,
    engine: &Engine,
    owner: &AST,
    name: &str,
    mut place: NativeCallContextStore,
) -> Outcome {
    let (mut me, mut who) = running.hands.borrow().clone();
    place.global.lib.clear();
    place.global.lib.push(owner.shared_lib().clone());
    place.global.source = owner.source().map(Into::into);
    NativeCallContext::from_stored_data(engine, &place).call_fn_raw(
        name,
        false,
        false,
        &mut [&mut me, &mut who],
    )
}

#[allow(deprecated)]
fn run_inside(running: &Running, context: &NativeCallContext, name: &str) -> Outcome {
    let Some(owner) = running.owner(name) else {
        return Err(no_such_function(name).into());
    };
    running.spend(limits::OPERATIONS_OF_RUN);
    running.tell_of_a_call(name);
    let mut place = context.store_data();
    match owner {
        Owner::Script(owner) => call_script(running, context.engine(), &owner, name, place),
        Owner::Graph(graph) => {
            place.global.level += graph::LEVELS_OF_A_RUN;
            graph::run(running, context.engine(), &graph, name, None, &place)?;
            Ok(Dynamic::UNIT)
        }
    }
}
