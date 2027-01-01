use std::collections::BTreeMap;

use rhai::{
    AST, ASTNode, Engine, Expr, FnCallExpr, Position, Stmt, Token, TokenIterator, TokenizerControl,
};

use tickora_project::graph::{Input, Sort};
use tickora_project::is_graph;

use crate::check::Found;
use crate::{Language, graph_uses};

const PARAMETERS_OF_AN_EVENT: usize = 2;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Thing {
    Me,
    Who,
    Level,
    Object(String),
    Value,
    Unknown,
    Variable(String),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Origin {
    Of(Sort),
    Written(String),
    GivenBy(String),
    Unknown,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum What {
    Object {
        name: Option<String>,
    },
    Member {
        of: Thing,
        word: String,
        given: Option<Vec<Option<String>>>,
    },
    Named {
        word: String,
        function: String,
    },
    Call {
        word: String,
        given: usize,
        first: Thing,
        second: Thing,
    },
    Hands {
        function: String,
        given: Vec<(Option<String>, Origin)>,
    },
    Fed {
        entry: String,
        wanted: Option<Sort>,
        by: String,
        function: String,
        until_done: bool,
    },
    Change,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Use {
    pub line: Option<usize>,
    pub at: Option<String>,
    pub what: What,
}

#[derive(Clone, Debug)]
pub(crate) struct Function {
    pub file: String,
    pub line: Option<usize>,
    pub name: String,
    pub takes: Vec<String>,
    pub inputs: Vec<Input>,
    pub gives: Option<Sort>,
    pub waits: bool,
    pub uses: Vec<Use>,
}

#[derive(Default)]
struct Body {
    uses: Vec<Use>,
    variables: BTreeMap<String, Thing>,
}

impl Function {
    pub fn is_for_events(&self) -> bool {
        self.takes.len() == PARAMETERS_OF_AN_EVENT
    }
}

fn text(expr: &Expr) -> Option<String> {
    match expr {
        Expr::StringConstant(text, _) => Some(text.to_string()),
        _ => None,
    }
}

fn origin(expr: &Expr) -> Origin {
    match expr {
        Expr::BoolConstant(..) => Origin::Of(Sort::YesOrNo),
        Expr::IntegerConstant(..) => Origin::Of(Sort::Number),
        Expr::StringConstant(..) | Expr::InterpolatedString(..) => Origin::Of(Sort::Text),
        _ => match thing(expr) {
            Thing::Level | Thing::Object(_) => Origin::Of(Sort::Object),
            _ => Origin::Unknown,
        },
    }
}

fn thing(expr: &Expr) -> Thing {
    match expr {
        Expr::Variable(variable, ..) => Thing::Variable(variable.1.to_string()),
        Expr::FnCall(call, _) => match (call.name.as_str(), call.args.as_slice()) {
            ("level", []) => Thing::Level,
            ("object", [name]) => text(name).map_or(Thing::Unknown, Thing::Object),
            _ => Thing::Unknown,
        },
        Expr::Dot(..)
        | Expr::MethodCall(..)
        | Expr::Property(..)
        | Expr::And(..)
        | Expr::Or(..)
        | Expr::InterpolatedString(..)
        | Expr::BoolConstant(..)
        | Expr::IntegerConstant(..)
        | Expr::StringConstant(..)
        | Expr::CharConstant(..)
        | Expr::DynamicConstant(..) => Thing::Value,
        _ => Thing::Unknown,
    }
}

impl Body {
    fn declare(&mut self, name: &str, thing: Thing) {
        self.variables
            .entry(name.to_string())
            .and_modify(|known| *known = Thing::Unknown)
            .or_insert(thing);
    }

    fn found(&mut self, at: Position, what: What) {
        self.uses.push(Use {
            line: at.line(),
            at: None,
            what,
        });
    }

    fn call(&mut self, call: &FnCallExpr, at: Position) {
        let first = call.args.first();
        let second = call.args.get(1);
        let name = || first.and_then(text);
        let word = call.name.to_string();
        if call.op_token.is_some() {
            return;
        }
        self.found(
            at,
            What::Call {
                word: word.clone(),
                given: call.args.len(),
                first: first.map_or(Thing::Unknown, thing),
                second: second.map_or(Thing::Unknown, thing),
            },
        );
        let function = match word.as_str() {
            "object" => {
                self.found(at, What::Object { name: name() });
                None
            }
            "run" | "cancel" | "cancel_all" => name(),
            "after" => call.args.get(1).and_then(text),
            _ => None,
        };
        if let Some(function) = function {
            let given = match word.as_str() {
                "run" => Some(call.args.iter().skip(1)),
                "after" => Some(call.args.iter().skip(call.args.len())),
                _ => None,
            };
            if let Some(given) = given {
                let given = given.map(|value| (None, origin(value))).collect();
                let function = function.clone();
                self.found(at, What::Hands { function, given });
            }
            self.found(at, What::Named { word, function });
        }
    }

    fn member(&mut self, of: Thing, member: &Expr) {
        match member {
            Expr::Property(names, at) => self.found(
                *at,
                What::Member {
                    of,
                    word: names.2.to_string(),
                    given: None,
                },
            ),
            Expr::MethodCall(call, at) => self.found(
                *at,
                What::Member {
                    of,
                    word: call.name.to_string(),
                    given: Some(call.args.iter().map(text).collect()),
                },
            ),
            _ => {}
        }
    }

    fn node(&mut self, path: &[ASTNode]) {
        match path.last() {
            Some(ASTNode::Expr(Expr::Dot(sides, ..))) => {
                let member = match &sides.rhs {
                    Expr::Dot(inner, ..) => &inner.lhs,
                    alone => alone,
                };
                self.member(thing(&sides.lhs), member);
            }
            Some(ASTNode::Expr(Expr::FnCall(call, at)) | ASTNode::Stmt(Stmt::FnCall(call, at))) => {
                self.call(call, *at);
            }
            Some(ASTNode::Stmt(Stmt::Var(variable, ..))) => {
                self.declare(&variable.0.name, thing(&variable.1));
            }
            Some(ASTNode::Stmt(Stmt::For(each, _))) => {
                self.declare(&each.0.name, Thing::Value);
            }
            Some(ASTNode::Stmt(Stmt::Assignment(sides))) => match &sides.1.lhs {
                Expr::Variable(variable, ..) => self.declare(&variable.1, Thing::Unknown),
                Expr::Dot(..) => self.found(sides.1.lhs.position(), What::Change),
                _ => {}
            },
            _ => {}
        }
    }

    fn known(&self, thing: &Thing) -> Thing {
        let mut thing = thing.clone();
        for _ in 0..=self.variables.len() {
            let Thing::Variable(name) = &thing else {
                return thing;
            };
            thing = self.variables.get(name).cloned().unwrap_or(Thing::Unknown);
        }
        Thing::Unknown
    }

    fn settled(self) -> Vec<Use> {
        let settle = |mut one: Use| {
            match &mut one.what {
                What::Member { of, .. } => *of = self.known(of),
                What::Call { first, second, .. } => {
                    *first = self.known(first);
                    *second = self.known(second);
                }
                _ => {}
            }
            one
        };
        self.uses.iter().cloned().map(settle).collect()
    }
}

pub(crate) struct Tokens<'a> {
    tokens: TokenIterator<'a>,
    control: TokenizerControl,
    open_braces: Vec<usize>,
}

impl<'a> Tokens<'a> {
    pub fn of(engine: &'a Engine, texts: &'a [&'a str; 1]) -> Tokens<'a> {
        let (tokens, control) = engine.lex(texts);
        Tokens {
            tokens,
            control,
            open_braces: Vec::new(),
        }
    }
}

impl Iterator for Tokens<'_> {
    type Item = (Token, Position);

    fn next(&mut self) -> Option<Self::Item> {
        let (token, at) = self.tokens.next()?;
        match (&token, self.open_braces.last_mut()) {
            (Token::EOF, _) => return None,
            (Token::InterpolatedString(_), _) => self.open_braces.push(0),
            (Token::LeftBrace | Token::MapStart, Some(open)) => *open += 1,
            (Token::RightBrace, Some(open)) => {
                *open = open.saturating_sub(1);
                if *open == 0 {
                    self.open_braces.pop();
                    self.control.borrow_mut().is_within_text = true;
                }
            }
            _ => {}
        }
        Some((token, at))
    }
}

fn places(engine: &Engine, text: &str) -> BTreeMap<(String, usize), usize> {
    let mut places = BTreeMap::new();
    let texts = [text];
    let mut tokens = Tokens::of(engine, &texts);
    while let Some((token, _)) = tokens.next() {
        if token != Token::Fn {
            continue;
        }
        let Some((Token::Identifier(name), at)) = tokens.next() else {
            continue;
        };
        let takes = tokens
            .by_ref()
            .take_while(|(token, _)| *token != Token::RightParen)
            .filter(|(token, _)| matches!(token, Token::Identifier(_)))
            .count();
        if let Some(line) = at.line() {
            places.insert((name.to_string(), takes), line);
        }
    }
    places
}

fn uses(tree: &AST, name: &str, takes: &[String]) -> Vec<Use> {
    let count = takes.len();
    let mut alone = tree.clone();
    alone.retain_functions(|_, _, other, others| (other, others) == (name, count));
    let mut body = Body::default();
    for (place, parameter) in takes.iter().enumerate() {
        let thing = match (count, place) {
            (PARAMETERS_OF_AN_EVENT, 0) => Thing::Me,
            (PARAMETERS_OF_AN_EVENT, 1) => Thing::Who,
            _ => Thing::Unknown,
        };
        body.declare(parameter, thing);
    }
    alone.walk(&mut |path| {
        body.node(path);
        true
    });
    body.settled()
}

pub(crate) fn functions(
    language: &Language,
    file: &str,
    text: &str,
) -> Result<Vec<Function>, Box<Found>> {
    if is_graph(file) {
        return graph_uses::functions(file, text, None).map(|read| read.functions);
    }
    let refused = |mistake: crate::Mistake| Found {
        file: Some(file.to_string()),
        line: mistake.line,
        at_box: None,
        object: None,
        reason: format!(
            "{}. None of its functions run until this is mended",
            mistake.reason
        ),
    };
    let tree = language
        .parse(file, text)
        .map_err(|mistake| Box::new(refused(mistake)))?;
    let places = places(language.engine(), text);
    let mut functions: Vec<Function> = Vec::new();
    for known in tree.iter_functions() {
        let takes: Vec<String> = known.params.iter().map(|it| it.to_string()).collect();
        functions.push(Function {
            file: file.to_string(),
            line: places.get(&(known.name.to_string(), takes.len())).copied(),
            name: known.name.to_string(),
            uses: uses(&tree, known.name, &takes),
            takes,
            inputs: Vec::new(),
            gives: None,
            waits: false,
        });
    }
    functions.sort_by(|a, b| (a.line, &a.name).cmp(&(b.line, &b.name)));
    Ok(functions)
}
