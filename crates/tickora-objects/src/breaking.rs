use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, Entity, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_core::rng::Rng;
use tickora_physics::{
    Body as Pose, BodySetup, CollisionProfile, Impact, PhysicalMaterial, PhysicsError,
    PhysicsWorld, Placed, Placement, Rotation, Shape, Struck,
};
use tickora_script::Thing;

use crate::drawn::Drawn;
use crate::dropped::{MOST_DROPPED, floor_under};
use crate::events::hash_text;
use crate::loose::{LoosePlan, LooseState};
use crate::plan::{Body, Plan, Row};
use crate::stages::Objects;
use crate::waiting::ticks;

pub const MOST_PIECES: usize = 64;
pub(crate) const BROKEN: &str = "broken";
pub(crate) const STRUCK: &str = "struck";
const LOOKS: [&str; 4] = [
    "broken_model",
    "piece_model",
    "piece_model_2",
    "piece_model_3",
];
const THE_BROKEN_THING: u8 = 0;
const TICKS_BETWEEN_BLOWS: u32 = 60;
const TICKS_TO_SLOW_DOWN: u32 = 300;
const STILL: Fx = Fx::from_int(20);
const FASTEST_SPIN: Fx = Fx::from_int(6);
const HALF_A_TURN: Fx = Fx::from_int(180);
const LIGHTEST: Fx = Fx::from_raw(Fx::ONE.raw() / 20);
const CENTIMETRES_IN_A_METRE: Fx = Fx::from_int(100);
const PARTS_OF_A_THROW_OF_DICE: u32 = 1_000;
const ONLY_SOLID_THINGS: CollisionProfile = CollisionProfile {
    bodies: true,
    characters: false,
    sight: false,
    sound: false,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Piece {
    entity: Option<Entity>,
    look: u8,
    place: Placement,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Broken {
    id: String,
    is_laid: bool,
    ticks: u32,
    pieces: Vec<Piece>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Leaves {
    Nothing,
    Broken,
    Pieces,
}

#[derive(Clone, Debug)]
pub(crate) struct BreakPlan {
    stands: Fx,
    pub creature_breaks: bool,
    holds_for: u32,
    sound: String,
    loudness: Fx,
    leaves: Leaves,
    looks: Vec<u8>,
    count: u32,
    half: Location,
    weight: Fx,
    material: PhysicalMaterial,
    flies: Fx,
    moves_for: u32,
    contains: String,
}

pub(crate) struct Blow {
    pub impact: Impact,
    strength: Fx,
    is_by_the_player: bool,
}

fn plus(a: Location, b: Location) -> Location {
    Location::new(a.x + b.x, a.y + b.y, a.z + b.z)
}

fn times(a: Location, share: Fx) -> Location {
    Location::new(a.x * share, a.y * share, a.z * share)
}

fn length(a: Location) -> Fx {
    (a.x * a.x + a.y * a.y + a.z * a.z).sqrt()
}

fn dice(rng: &mut Rng) -> Fx {
    let thrown = rng.below(2 * PARTS_OF_A_THROW_OF_DICE + 1);
    let part = i64::from(thrown) - i64::from(PARTS_OF_A_THROW_OF_DICE);
    Fx::from_ratio(part, PARTS_OF_A_THROW_OF_DICE.into())
}

fn around(rng: &mut Rng) -> Location {
    let [x, y, z] = [(); 3].map(|()| dice(rng));
    Location::new(x, y, z)
}

fn hash_place(place: &Placement, hasher: &mut StateHasher) {
    let turn = place.turn;
    Component::hash_into(&place.at, hasher);
    for part in [turn.x, turn.y, turn.z, turn.w] {
        part.hash_into(hasher);
    }
}

impl BreakPlan {
    pub fn new(row: &Row) -> Option<Box<BreakPlan>> {
        if !row.flag("breaks") {
            return None;
        }
        let leaves = match row.text("leaves").as_str() {
            "broken" => Leaves::Broken,
            "pieces" => Leaves::Pieces,
            _ => Leaves::Nothing,
        };
        let looks = (1..LOOKS.len()).filter(|look| !row.text(LOOKS[*look]).is_empty());
        let two = Fx::from_int(2);
        let [x, y, z] = row.vector("piece_size").map(|side| side.to_fx() / two);
        let count = row.count("pieces").max(1);
        let weight = row.number("weight").to_fx() / Fx::from_int(count as i32);
        let material = PhysicalMaterial::known(&row.text("physical_material"));
        Some(Box::new(BreakPlan {
            stands: row.number("breaks_at").to_fx(),
            creature_breaks: row.flag("creature_breaks"),
            holds_for: ticks(row.number("holds_for")),
            sound: row.text("break_sound"),
            loudness: row.share("break_loudness"),
            leaves,
            looks: looks.map(|look| look as u8).collect(),
            count,
            half: Location::new(x, y, z),
            weight: weight.max(LIGHTEST),
            material: material.unwrap_or_default(),
            flies: row.number("pieces_fly").to_fx(),
            moves_for: ticks(row.number("moves_for")),
            contains: row.text("contains"),
        }))
    }

    fn setup_of_a_piece(&self) -> BodySetup {
        let middle = Placement::at(Location::new(Fx::ZERO, Fx::ZERO, self.half.z));
        let shapes = vec![Placed {
            shape: Shape::Box { half: self.half },
            place: middle,
        }];
        BodySetup {
            material: self.material.clone(),
            profile: ONLY_SOLID_THINGS,
            ..BodySetup::loose(shapes, self.weight)
        }
    }

    fn piece_inside(&self, thing: &LoosePlan, pose: &Pose, rng: &mut Rng) -> (Pose, u8) {
        let axes = pose.place.turn.axes();
        let part = around(rng);
        let room = |whole: Fx, piece: Fx| (whole - piece).max(Fx::ZERO);
        let half = thing.half();
        let from_the_middle = Location::new(
            part.x * room(half.x, self.half.x),
            part.y * room(half.y, self.half.y),
            part.z * room(half.z, self.half.z),
        );
        let long = length(part);
        let away = if long > Fx::ZERO {
            times(part, Fx::ONE / long)
        } else {
            Location::new(Fx::ZERO, Fx::ZERO, Fx::ONE)
        };
        let low = from_the_middle.z + half.z - self.half.z;
        let foot = Location::new(from_the_middle.x, from_the_middle.y, low);
        let yaw = Rotation::from_degrees(Fx::ZERO, dice(rng) * HALF_A_TURN, Fx::ZERO);
        let look = self.looks[rng.below(self.looks.len() as u32) as usize];
        let piece = Pose {
            place: Placement {
                at: plus(pose.place.at, axes.turn(foot)),
                turn: pose.place.turn.after(yaw),
            },
            velocity: plus(pose.velocity, times(axes.turn(away), self.flies)),
            spin: times(around(rng), FASTEST_SPIN),
            asleep: false,
        };
        (piece, look)
    }
}

impl Broken {
    fn hash_into(&self, hasher: &mut StateHasher) {
        hash_text(hasher, &self.id);
        hasher.write_bool(self.is_laid);
        hasher.write_u32(self.ticks);
        hasher.write_u64(self.pieces.len() as u64);
        for piece in &self.pieces {
            hasher.write_bool(piece.entity.is_some());
            if let Some(entity) = piece.entity {
                hasher.write_u32(entity.index());
                hasher.write_u32(entity.generation());
            }
            hasher.write_u8(piece.look);
            hash_place(&piece.place, hasher);
        }
    }

    pub(crate) fn lying_still(&self) -> Broken {
        let pieces = self.pieces.iter().map(|piece| Piece {
            entity: None,
            ..*piece
        });
        Broken {
            pieces: pieces.collect(),
            ..self.clone()
        }
    }

    pub(crate) fn id(&self) -> &str {
        &self.id
    }

    pub(crate) fn fits(&self, plan: &Plan) -> bool {
        breaks(plan, &self.id).is_some()
    }

    pub(crate) fn is_a_loose_thing(&self, plan: &Plan) -> bool {
        let row = plan.row(&self.id);
        row.is_some_and(|row| matches!(row.body, Body::Loose(_)))
    }
}

fn breaks<'a>(plan: &'a Plan, id: &str) -> Option<(&'a Row, &'a LoosePlan, &'a BreakPlan)> {
    let row = plan.row(id)?;
    match &row.body {
        Body::Loose(loose) => Some((row, loose, loose.breaking.as_deref()?)),
        _ => None,
    }
}

fn drop_the_body(piece: &mut Piece, world: &mut World, physics: &mut PhysicsWorld) {
    if let Some(entity) = piece.entity.take() {
        physics.remove_body(entity);
        world.despawn(entity);
    }
}

fn take_away(entity: Entity, world: &mut World, physics: &mut PhysicsWorld) {
    physics.remove_body(entity);
    let known = "a level with loose things registers what they are made of";
    world.remove::<LooseState>(entity).expect(known);
    world.remove::<Pose>(entity).expect(known);
}

fn spawn_a_piece(
    world: &mut World,
    physics: &mut PhysicsWorld,
    setup: BodySetup,
    pose: &Pose,
    look: u8,
) -> Option<Piece> {
    let entity = world.spawn();
    let is_built = physics.spawn_piece(entity, setup, pose.place).is_ok()
        && physics.set_speeds(entity, pose.velocity, pose.spin).is_ok();
    if !is_built {
        physics.remove_body(entity);
        world.despawn(entity);
        return None;
    }
    Some(Piece {
        entity: Some(entity),
        look,
        place: pose.place,
    })
}

fn strength_of(world: &World, physics: &PhysicsWorld, impact: &Impact) -> Fx {
    let speed_before = |entity: Entity| {
        let pose = world.get::<Pose>(entity);
        pose.map_or(Fx::ZERO, |pose| length(pose.velocity))
    };
    let mut weights = Fx::ZERO;
    let mut speeds = Fx::ZERO;
    let mut lightest = None;
    for struck in impact.between {
        let Struck::Body(entity) = struck else {
            continue;
        };
        let mass = physics.setup(entity).map_or(Fx::ZERO, |it| it.mass);
        if mass > Fx::ZERO {
            let speed = speed_before(entity);
            weights += mass * speed;
            speeds += speed;
            lightest = Some(lightest.map_or(mass, |least: Fx| least.min(mass)));
        }
    }
    let mass = if speeds > Fx::ZERO {
        weights / speeds
    } else {
        lightest.unwrap_or(Fx::ZERO)
    };
    mass * impact.speed / CENTIMETRES_IN_A_METRE
}

impl Objects {
    pub fn is_broken(&self, id: &str) -> bool {
        self.broken().iter().any(|it| it.id == id)
    }

    pub(crate) fn is_gone_to_pieces(&self, id: &str) -> bool {
        let mut broken = self.broken().iter();
        broken.any(|it| it.is_laid && it.id == id)
    }

    pub(crate) fn take_away_the_broken(&self, world: &mut World, physics: &mut PhysicsWorld) {
        let plan = self.plan();
        for broken in self.broken().iter().filter(|it| it.is_laid) {
            if let Some(entity) = plan.row(&broken.id).and_then(|row| row.entity) {
                take_away(entity, world, physics);
            }
        }
    }

    pub(crate) fn blows(&self, world: &World, physics: &PhysicsWorld) -> Vec<Blow> {
        let held = self.lifted();
        let is_his = |struck: &Struck| match struck {
            Struck::Body(entity) => {
                let state = world.get::<LooseState>(*entity);
                held == Some(*entity) || state.is_some_and(|state| state.flies)
            }
            Struck::Level => false,
        };
        let impacts = physics.impacts().into_iter();
        let blows = impacts.map(|impact| Blow {
            strength: strength_of(world, physics, &impact),
            is_by_the_player: impact.between.iter().any(is_his),
            impact,
        });
        blows.collect()
    }

    pub(crate) fn breaks_by_a_blow(&mut self, world: &World, struck: Struck, blow: &Blow) -> bool {
        let Struck::Body(entity) = struck else {
            return false;
        };
        let plan = self.plan();
        let row = plan.rows.iter().find(|row| row.entity == Some(entity));
        let Some(row) = row else {
            return false;
        };
        if self.is_broken(&row.id) {
            return true;
        }
        let Some((_, _, breaking)) = breaks(&plan, &row.id) else {
            return false;
        };
        let is_too_hard = breaking.stands > Fx::ZERO && blow.strength > breaking.stands;
        let who = blow.is_by_the_player.then_some(Thing::Player);
        is_too_hard && row.is_on(world) && self.break_thing(world, row, who) == Ok(true)
    }

    pub(crate) fn break_thing(
        &mut self,
        world: &World,
        row: &Row,
        who: Option<Thing>,
    ) -> Result<bool, &'static str> {
        let Body::Loose(loose) = &row.body else {
            return Ok(false);
        };
        let breaking = loose.breaking.as_deref().ok_or("it does not break")?;
        if self.is_broken(&row.id) {
            return Ok(false);
        }
        let not_laid = self.broken().iter().filter(|it| !it.is_laid).count();
        let is_full = self.dropped().len() + not_laid >= MOST_DROPPED;
        if !breaking.contains.is_empty() && is_full {
            return Err("too many items lie on the floor for the one in it");
        }
        let pose = row.entity.and_then(|it| world.get::<Pose>(it));
        let at = pose.map_or(row.at, |pose| loose.middle(pose));
        self.noise_by(who.as_ref(), at, breaking.loudness);
        self.sound(&breaking.sound, at);
        self.raise(row, "broken", who);
        self.struck_mut().remove(&row.id);
        self.broken_mut().push(Broken {
            id: row.id.clone(),
            is_laid: false,
            ticks: 0,
            pieces: Vec::new(),
        });
        Ok(true)
    }

    pub(crate) fn strike(&mut self, world: &World, row: &Row, creature: Thing) {
        let Body::Loose(loose) = &row.body else {
            return;
        };
        let Some(breaking) = loose.breaking.as_deref() else {
            return;
        };
        let struck = self.struck_mut().entry(row.id.clone()).or_default();
        let is_a_blow = struck.is_multiple_of(TICKS_BETWEEN_BLOWS);
        *struck = struck.saturating_add(1);
        let is_done = *struck >= breaking.holds_for;
        if is_done {
            let _ = self.break_thing(world, row, Some(creature));
        } else if is_a_blow {
            let pose = row.entity.and_then(|it| world.get::<Pose>(it));
            let at = pose.map_or(row.at, |pose| loose.middle(pose));
            self.noise_by(Some(&creature), at, Fx::ONE);
            self.sound(loose.sound_of_a_hard_hit(), at);
        }
    }

    pub(crate) fn lay_the_broken(&mut self, world: &mut World, physics: &mut PhysicsWorld) {
        while let Some(index) = self.broken().iter().position(|it| !it.is_laid) {
            let id = self.broken()[index].id.clone();
            if self.in_his_hand() == Some(id.as_str()) {
                self.let_go(world, physics);
            }
            let pieces = self.pieces_of(world, physics, &id);
            let broken = &mut self.broken_mut()[index];
            broken.is_laid = true;
            broken.pieces = pieces;
        }
        self.keep_to_the_most(world, physics);
    }

    fn pieces_of(&mut self, world: &mut World, physics: &mut PhysicsWorld, id: &str) -> Vec<Piece> {
        let plan = self.plan();
        let row = plan.row(id);
        let Some((row, entity)) = row.and_then(|row| Some((row, row.entity?))) else {
            return Vec::new();
        };
        let kept = world.get::<Pose>(entity).copied();
        let pose = physics.body(entity).or(kept);
        take_away(entity, world, physics);
        let (Some(pose), Some((_, loose, breaking))) = (pose, breaks(&plan, id)) else {
            return Vec::new();
        };
        if !breaking.contains.is_empty() {
            let middle = loose.middle(&pose);
            let floor = floor_under(physics, middle).unwrap_or(pose.place.at);
            match self.known_item(&breaking.contains) {
                Ok(()) => {
                    self.lay_down(&breaking.contains, floor);
                }
                Err(reason) => self.mistake(row, &reason),
            }
        }
        match breaking.leaves {
            Leaves::Nothing => Vec::new(),
            Leaves::Broken if loose.is_fixed => vec![Piece {
                entity: None,
                look: THE_BROKEN_THING,
                place: pose.place,
            }],
            Leaves::Broken => {
                let setup = BodySetup {
                    profile: ONLY_SOLID_THINGS,
                    ..loose.setup().clone()
                };
                let piece = spawn_a_piece(world, physics, setup, &pose, THE_BROKEN_THING);
                piece.into_iter().collect()
            }
            Leaves::Pieces if breaking.looks.is_empty() => Vec::new(),
            Leaves::Pieces => {
                let mut hasher = StateHasher::new();
                hash_text(&mut hasher, id);
                let mut rng = Rng::from_seed(hasher.finish());
                let setup = breaking.setup_of_a_piece();
                let pieces = (0..breaking.count).filter_map(|_| {
                    let (pose, look) = breaking.piece_inside(loose, &pose, &mut rng);
                    spawn_a_piece(world, physics, setup.clone(), &pose, look)
                });
                pieces.collect()
            }
        }
    }

    fn keep_to_the_most(&mut self, world: &mut World, physics: &mut PhysicsWorld) {
        let is_small = |piece: &Piece| piece.look != THE_BROKEN_THING;
        let pieces = self.broken().iter().flat_map(|it| &it.pieces);
        let mut too_many = pieces
            .filter(|piece| is_small(piece))
            .count()
            .saturating_sub(MOST_PIECES);
        for broken in self.broken_mut() {
            broken.pieces.retain_mut(|piece| {
                if too_many == 0 || !is_small(piece) {
                    return true;
                }
                too_many -= 1;
                drop_the_body(piece, world, physics);
                false
            });
        }
    }

    pub(crate) fn follow_the_pieces(&mut self, world: &mut World, physics: &mut PhysicsWorld) {
        let plan = self.plan();
        for broken in self.broken_mut() {
            if broken.pieces.iter().all(|piece| piece.entity.is_none()) {
                continue;
            }
            broken.ticks = broken.ticks.saturating_add(1);
            let ticks = broken.ticks;
            let moves_for = breaks(&plan, &broken.id).map_or(0, |(_, _, it)| it.moves_for);
            broken.pieces.retain_mut(|piece| {
                let Some(entity) = piece.entity else {
                    return true;
                };
                let Some(pose) = physics.body(entity) else {
                    drop_the_body(piece, world, physics);
                    return true;
                };
                piece.place = pose.place;
                if ticks < moves_for {
                    return true;
                }
                let is_still = pose.asleep || length(pose.velocity) < STILL;
                let is_late = ticks >= moves_for.saturating_add(TICKS_TO_SLOW_DOWN);
                if is_still || is_late {
                    drop_the_body(piece, world, physics);
                }
                is_still || !is_late
            });
        }
    }

    pub(crate) fn drawn_pieces(&self) -> Vec<Drawn> {
        let plan = self.plan();
        let mut drawn = Vec::new();
        for broken in self.broken() {
            let Some((row, _, _)) = breaks(&plan, &broken.id) else {
                continue;
            };
            for (number, piece) in broken.pieces.iter().enumerate() {
                let setting = LOOKS.get(usize::from(piece.look));
                drawn.push(Drawn {
                    id: format!("piece:{}:{number}", broken.id),
                    file: setting.map(|it| row.text(it)).unwrap_or_default(),
                    at: piece.place.at,
                    turn: piece.place.turn.to_degrees(),
                    glow: None,
                    scale: Fx::ONE,
                    poses: Vec::new(),
                });
            }
        }
        drawn.retain(|piece| !piece.file.is_empty());
        drawn
    }

    pub(crate) fn hash_what_broke(&self, hasher: &mut StateHasher) {
        if !self.broken().is_empty() {
            hash_text(hasher, BROKEN);
            hasher.write_u64(self.broken().len() as u64);
            for broken in self.broken() {
                broken.hash_into(hasher);
            }
        }
        if !self.struck().is_empty() {
            hash_text(hasher, STRUCK);
            hasher.write_u64(self.struck().len() as u64);
            for (id, ticks) in self.struck() {
                hash_text(hasher, id);
                hasher.write_u32(*ticks);
            }
        }
    }
}
