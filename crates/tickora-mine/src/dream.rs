pub mod component;
pub mod mare;
pub mod place;
pub mod words;

use tickora_audio::component::{self as audio, SoundEmitter, audio_rng};
use tickora_audio::{Listener, TakeHistory};
use tickora_core::ecs::{Component, Entity, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::input::InputEvent;
use tickora_core::noise::{self, Location, Noise};
use tickora_core::rng::Rng;
use tickora_core::save::{Parts, SaveError};
use tickora_play::mover::{self, clear_of};
use tickora_play::{
    Brace, Collapse, CollapseTuning, Crank, Grid, Mover, Spot, Stance, Stride, Tile,
};

use crate::command::Command;
use crate::component::{Lamp, Outcome, Player};
use crate::hands::REACH_TICKS;
use crate::lantern::SHUTTER_TICKS;
use crate::movement::{self, HALF_WIDTH_CM, STATION_TUNING, TUNING};
use crate::power::{CRANK_GAZE_ASIDE, CRANK_GAZE_DOWN, CRANK_STAND_CM, CRANK_TUNING};
use crate::sim::{
    CLICK_LOUDNESS, CRANK_LOUDNESS, EAR_HEIGHT_CM, KNOCK_WARNING_TICKS, LAMP_LOUDNESS,
    LAMP_NOISE_TICKS, PROP_LOUDNESS, ROOF_LOUDNESS, RUN_LOUDNESS, SETTLE_TICKS, WALK_LOUDNESS,
    WEAK_WARNING_TICKS, WIND_LOUDNESS, WIND_NOISE_TICKS, place, put,
};
use crate::sounds;
use crate::words::Ending;
use component::{Bell, Gangway, Gate, Sleep};
use mare::Mare;
use place::{CAGE, DAYLIGHT, Node, Place, RAISED_GATE, TILE_CM, VOID, VOID_CELL, WATER};
use words::Line;

const STREAM: u64 = 0x0064_7265_616d;
pub const RINGS_BY_ITSELF: u32 = 60;
pub const STOPS: u32 = 240;
pub const LIGHT_IS_BACK: u32 = 420;
pub const CAGE_OPENS: u32 = 480;
pub const GATE_TICKS: u32 = 1_200;
pub const GATE_RISES_TICKS: u32 = 60;
pub const BELL_REACH_CM: i32 = 130;
pub const PROP_REACH_CM: i32 = 100;
pub const CRANK_REACH_CM: i32 = 130;
pub const CRANK_FROM_GATE_CM: f64 = 110.0;
const CRANK_BEHIND_THE_WALL_CM: i32 = 150;
pub const SHIFT_BELL_LOUDNESS: Fx = Fx::from_int(4);
pub const WATER_LOUDNESS: Fx = Fx::from_raw(3 << 31);
pub const LAST_PICTURE_TICKS: u64 = 110;
const SHE_WALKS_OFF: u64 = 90;
const HER_STEPS: [u64; 12] = [0, 26, 60, 78, 112, 138, 172, 190, 224, 250, 284, 302];
const SHE_SNORTS: u64 = 380;
const SHE_STANDS_CM: i32 = 500;
const HER_STEP_CM: i32 = 70;
const COUNTED_TICKS: u32 = 100_000;
const GANGWAY: CollapseTuning = CollapseTuning {
    fallen_cell: VOID_CELL,
    settle_ticks: SETTLE_TICKS,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Ring(Entity),
    KnockOut(Entity),
    Crank,
}

pub struct Dream {
    place: Place,
    world: World,
    player: Entity,
    sleep: Entity,
    gate: Entity,
    gangways: Vec<Entity>,
    bells: Vec<Entity>,
    mare: Option<Entity>,
    seed: u64,
    charge: u32,
    shut: bool,
    audio_rng: Rng,
    takes: TakeHistory,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SavedDream {
    seed: u64,
    charge: u32,
    shut: bool,
    parts: Parts,
}

impl Dream {
    pub fn new(seed: u64, charge: u32, shut: bool) -> Self {
        let place = Place::drawn(&mut Rng::new(seed, STREAM));
        Dream::standing(place, seed, (charge, shut), Sleep::default())
    }

    fn standing(ground: Place, seed: u64, (charge, shut): (u32, bool), sleep: Sleep) -> Self {
        let mut world = World::new();
        world.register::<Player>();
        world.register::<Lamp>();
        world.register::<Brace>();
        world.register::<Crank>();
        world.register::<Gangway>();
        world.register::<Bell>();
        world.register::<Gate>();
        world.register::<Sleep>();
        world.register::<Mare>();
        noise::register(&mut world);
        audio::register(&mut world);
        let grid = &ground.grid;
        let arrives = sleep.clock < CAGE_OPENS;
        let first = if arrives {
            ground.start()
        } else {
            ground.stable()
        };
        let mut at = grid.centre(first);
        at.y += Fx::from_int(TILE_CM / 2);
        let player = place(&mut world, at);
        let standing = Player {
            descended: true,
            ..Player::default()
        };
        put(&mut world, player, standing);
        let lamp = Lamp {
            charge,
            held: true,
            on: charge > 0,
            shut,
            shutter: if shut { SHUTTER_TICKS } else { 0 },
            ..Lamp::default()
        };
        put(&mut world, player, lamp);
        put(&mut world, player, Brace::default());
        put(&mut world, player, Listener::default());
        let deep = place(&mut world, grid.centre(Tile::new(22, 12)));
        put(&mut world, deep, sleep);
        let gate = place(&mut world, crank_anchor(&ground));
        put(&mut world, gate, Gate::default());
        put(&mut world, gate, Crank::default());
        let mut gangways = Vec::new();
        for (link, gangway) in ground.links.iter().enumerate() {
            if gangway.is_gangway {
                let middle = gangway.tiles[gangway.tiles.len() / 2];
                let entity = place(&mut world, grounded(grid, grid.centre(middle)));
                let fall = Collapse::propped(middle);
                put(&mut world, entity, Gangway { link, fall });
                gangways.push(entity);
            }
        }
        let mut bells = Vec::new();
        for (pillar, stand) in ground.pillars.iter().enumerate() {
            let entity = place(&mut world, grounded(grid, grid.centre(stand.bell)));
            put(
                &mut world,
                entity,
                Bell {
                    pillar,
                    ..Bell::default()
                },
            );
            bells.push(entity);
        }
        let mut dream = Dream {
            place: ground,
            world,
            player,
            sleep: deep,
            gate,
            gangways,
            bells,
            mare: None,
            seed,
            charge,
            shut,
            audio_rng: audio_rng(seed ^ u64::from(sleep.deaths)),
            takes: TakeHistory::new(),
        };
        if charge > 0 {
            dream.start_loop(player, sounds::LAMP_LOOP);
        }
        dream.start_loop(deep, sounds::SEA_LOOP);
        if arrives {
            dream.start_loop(gate, sounds::WINCH_LOOP);
        }
        dream.bring_the_mare();
        dream.follow_with_listener();
        dream
    }

    fn start_again(&mut self) {
        let sleep = Sleep {
            clock: CAGE_OPENS,
            deaths: self.sleep().deaths + 1,
            ..Sleep::default()
        };
        let mut place = self.place.clone();
        place.grid.undo_changes();
        *self = Dream::standing(place, self.seed, (self.charge, self.shut), sleep);
    }

    pub fn already_in_the_stable(mut self) -> Self {
        self.start_again();
        self.edit::<Sleep>(self.sleep).deaths = 0;
        self
    }

    pub fn awake(mut self) -> Self {
        self.edit::<Sleep>(self.sleep).clock = CAGE_OPENS;
        self
    }

    pub fn standing_at(mut self, tile: Tile, yaw: i32, pitch: i32) -> Self {
        let at = grounded(&self.place.grid, self.place.grid.centre(tile));
        *self.edit::<Location>(self.player) = at;
        let player: &mut Player = self.edit(self.player);
        player.yaw = yaw;
        player.pitch = pitch;
        self.follow_with_listener();
        self
    }

    pub fn won(mut self, beast_fell: bool) -> Self {
        self.edit::<Sleep>(self.sleep).beast_fell = beast_fell;
        let player: &mut Player = self.edit(self.player);
        player.outcome = Outcome::Escaped;
        player.ended = 1;
        self
    }

    pub fn with_the_shutter(mut self, shut: bool) -> Self {
        let lamp: &mut Lamp = self.edit(self.player);
        lamp.shut = shut;
        lamp.shutter = if shut { SHUTTER_TICKS } else { 0 };
        self
    }

    pub fn with_the_lamp_out(mut self) -> Self {
        self.edit::<Lamp>(self.player).on = false;
        self
    }

    pub fn with_gate_wound(mut self, wound: u32) -> Self {
        self.edit::<Gate>(self.gate).wound = wound.min(GATE_TICKS);
        self
    }

    pub fn with_gangway_down(mut self, link: usize, ticks: u32) -> Self {
        for entity in self.gangways.clone() {
            if self.get::<Gangway>(entity).link == link {
                self.let_fall(entity);
                let fall = &mut self.edit::<Gangway>(entity).fall;
                fall.stage = tickora_play::collapse::Stage::Fallen;
                fall.ticks = ticks;
            }
        }
        self
    }

    pub fn place(&self) -> &Place {
        &self.place
    }

    pub fn grid(&self) -> &Grid {
        &self.place.grid
    }

    pub fn world(&self) -> &World {
        &self.world
    }

    pub fn player(&self) -> Entity {
        self.player
    }

    pub fn sleep_entity(&self) -> Entity {
        self.sleep
    }

    pub fn gate_entity(&self) -> Entity {
        self.gate
    }

    pub fn outcome(&self) -> Outcome {
        self.get::<Player>(self.player).outcome
    }

    pub fn sleep(&self) -> &Sleep {
        self.get(self.sleep)
    }

    pub fn beast_fell(&self) -> bool {
        self.sleep().beast_fell
    }

    pub fn ending(&self) -> Option<Ending> {
        (self.outcome() == Outcome::Escaped).then(|| Ending::of(self.beast_fell()))
    }

    pub fn shows_the_last_picture(&self, tick: u64) -> Option<u64> {
        let player: &Player = self.get(self.player);
        if player.outcome != Outcome::Escaped || player.ended == 0 {
            return None;
        }
        (tick + 1).checked_sub(player.ended + LAST_PICTURE_TICKS)
    }

    pub fn gate(&self) -> &Gate {
        self.get(self.gate)
    }

    pub fn gate_is_open(&self) -> bool {
        self.gate().wound >= GATE_TICKS
    }

    pub fn crank(&self) -> &Crank {
        self.get(self.gate)
    }

    pub fn crank_anchor(&self) -> Location {
        self.location(self.gate)
    }

    pub fn brace(&self) -> &Brace {
        self.get(self.player)
    }

    pub fn lamp(&self) -> &Lamp {
        self.get(self.player)
    }

    pub fn gangways(&self) -> impl Iterator<Item = &Gangway> + '_ {
        self.gangways.iter().map(|gangway| self.get(*gangway))
    }

    pub fn bells(&self) -> impl Iterator<Item = &Bell> + '_ {
        self.bells.iter().map(|bell| self.get(*bell))
    }

    pub fn get<T: Component>(&self, entity: Entity) -> &T {
        self.world
            .get(entity)
            .expect("the dream never removes this component")
    }

    fn edit<T: Component>(&mut self, entity: Entity) -> &mut T {
        self.world
            .get_mut(entity)
            .expect("the dream never removes this component")
    }

    pub fn location(&self, entity: Entity) -> Location {
        *self.get(entity)
    }

    pub fn player_tile(&self) -> Tile {
        let at = self.location(self.player);
        self.place.grid.tile_at(at.x, at.y)
    }

    pub fn is_arriving(&self) -> bool {
        self.sleep().clock < CAGE_OPENS
    }

    pub fn is_dark(&self) -> bool {
        (STOPS..LIGHT_IS_BACK).contains(&self.sleep().clock)
    }

    fn is_void(&self, tile: Tile) -> bool {
        self.place.grid.has_mark(tile, VOID)
    }

    pub fn crank_station(&self) -> Stance {
        let mut at = self.crank_anchor();
        at.x -= Fx::from_int(CRANK_STAND_CM[0]);
        at.y -= Fx::from_int(CRANK_STAND_CM[1]);
        Stance {
            at: grounded(&self.place.grid, at),
            yaw: CRANK_GAZE_ASIDE,
            pitch: CRANK_GAZE_DOWN,
        }
    }

    pub fn line(&self) -> Option<Line> {
        if self.outcome() != Outcome::Playing || self.is_arriving() {
            return None;
        }
        let here = self.player_tile();
        let underfoot = self.place.link_at(here);
        let given = |stage: fn(&Collapse) -> bool| {
            self.gangways()
                .any(|gangway| Some(gangway.link) == underfoot && stage(&gangway.fall))
        };
        if given(Collapse::is_cracking) {
            return Some(Line::GangwayGives);
        }
        match self.action() {
            Some(Action::Ring(_)) => return Some(Line::RingTheBell),
            Some(Action::KnockOut(_)) => return Some(Line::KnockThePropOut),
            Some(Action::Crank) => return Some(Line::TurnTheCrank),
            None => {}
        }
        if given(Collapse::is_propped) {
            return Some(Line::DoNotRun);
        }
        let on_top = self.place.node_at(here) == Some(Node::GateLedge);
        (self.gate_is_open() && on_top).then_some(Line::GoUp)
    }

    fn action(&self) -> Option<Action> {
        let at = self.location(self.player);
        let grid = &self.place.grid;
        let stands = self.place.node_at(self.player_tile()).is_some();
        let bells = self
            .bells
            .iter()
            .filter(|bell| !self.get::<Bell>(**bell).rung)
            .map(|bell| {
                let tile = self.place.pillars[self.get::<Bell>(*bell).pillar].bell;
                Spot::tile(Action::Ring(*bell), grid, tile, BELL_REACH_CM).ranked(1)
            });
        let props = self
            .gangways
            .iter()
            .filter(|entity| stands && self.get::<Gangway>(**entity).fall.is_propped())
            .flat_map(|entity| {
                let tiles = &self.place.links[self.get::<Gangway>(*entity).link].tiles;
                [tiles[0], tiles[tiles.len() - 1]]
                    .map(|tile| Spot::tile(Action::KnockOut(*entity), grid, tile, PROP_REACH_CM))
            });
        let crank = Spot::item(Action::Crank, self.crank_station().at, CRANK_REACH_CM);
        let crank = (!self.gate_is_open()).then_some(crank);
        tickora_play::interact::choose(at, bells.chain(props).chain(crank))
    }

    pub(super) fn play(&mut self, sound: &str, at: Location) {
        let bank = sounds::sound_bank();
        let sound = bank.id(sound).expect("the mine bank has its sounds");
        audio::play(
            &mut self.world,
            bank,
            &mut self.audio_rng,
            &mut self.takes,
            sound,
            at,
        )
        .expect("audio::register was called on this world");
    }

    fn start_loop(&mut self, entity: Entity, sound: &str) {
        let bank = sounds::sound_bank();
        let sound = bank.id(sound).expect("the mine bank has its sounds");
        let emitter = audio::emitter(bank, &mut self.audio_rng, sound)
            .expect("the mine loops are single sources");
        put(&mut self.world, entity, emitter);
    }

    fn stop_loop(&mut self, entity: Entity) {
        self.world
            .remove::<SoundEmitter>(entity)
            .expect("audio::register was called on this world");
    }

    fn make_noise(&mut self, at: Location, loudness: Fx) {
        let mut heard = Noise::new(at, loudness);
        heard.instigator = Some(self.player);
        noise::emit(&mut self.world, heard);
    }

    fn toggle_lamp(&mut self) {
        let lamp: &mut Lamp = self.edit(self.player);
        lamp.toggle();
        let (on, charged) = (lamp.on, lamp.charge > 0);
        let at = self.location(self.player);
        self.play(sounds::LAMP_CLICK, at);
        self.make_noise(at, CLICK_LOUDNESS);
        if on && charged {
            self.start_loop(self.player, sounds::LAMP_LOOP);
        } else if !on && charged {
            self.stop_loop(self.player);
        }
    }

    fn turn_the_shutter(&mut self) {
        let lamp: &mut Lamp = self.edit(self.player);
        lamp.shut = !lamp.shut;
        let at = self.location(self.player);
        self.play(sounds::LAMP_SHUTTER, at);
        self.make_noise(at, CLICK_LOUDNESS);
    }

    fn work_the_lamp(&mut self) {
        let winding = self.get::<Player>(self.player).winding;
        let at = self.location(self.player);
        let wound = self
            .edit::<Lamp>(self.player)
            .wind(winding, WIND_NOISE_TICKS);
        if wound.clicks {
            self.play(sounds::WIND_RATCHET, at);
            self.make_noise(at, WIND_LOUDNESS);
        }
        if wound.relights {
            self.start_loop(self.player, sounds::LAMP_LOOP);
        }
        let burnt = self.edit::<Lamp>(self.player).burn(LAMP_NOISE_TICKS);
        if burnt.hisses {
            self.make_noise(at, LAMP_LOUDNESS);
        }
        if burnt.goes_out {
            self.stop_loop(self.player);
        }
        let lamp: &mut Lamp = self.edit(self.player);
        lamp.easing = lamp.easing.saturating_sub(1);
        lamp.move_the_shutter();
    }

    fn arrive(&mut self) {
        let clock = self.sleep().clock;
        if clock > CAGE_OPENS {
            return;
        }
        self.edit::<Sleep>(self.sleep).clock = clock + 1;
        let here = self.location(self.player);
        let lit = self.charge > 0;
        match clock {
            RINGS_BY_ITSELF => self.play(sounds::SHIFT_BELL, here),
            STOPS => {
                self.play(sounds::CAGE_LANDS, here);
                if lit {
                    self.toggle_lamp();
                }
            }
            LIGHT_IS_BACK if lit => self.toggle_lamp(),
            CAGE_OPENS => {
                self.play(sounds::CREAK, here);
                self.stop_loop(self.gate);
            }
            _ => {}
        }
    }

    fn apply(&mut self, command: Command) {
        if command == Command::Restart {
            self.start_again();
            return;
        }
        if self.outcome() != Outcome::Playing {
            return;
        }
        let arriving = self.is_arriving();
        let player_entity = self.player;
        let player: &mut Player = self.edit(player_entity);
        match command {
            Command::Move { forward, right } => {
                player.forward = forward;
                player.right = right;
            }
            Command::Run(on) => player.run = on,
            Command::Look { yaw, pitch } => movement::turn(player, yaw, pitch),
            Command::Wind(on) => player.winding = on,
            Command::Hold(on) => player.holding = on,
            Command::Lamp if !arriving => self.toggle_lamp(),
            Command::Use if !arriving => self.use_nearby(),
            Command::Shutter if !arriving => self.turn_the_shutter(),
            Command::Lamp
            | Command::Shutter
            | Command::Use
            | Command::Restart
            | Command::Begin
            | Command::Creep(_) => {}
        }
    }

    fn use_nearby(&mut self) {
        match self.action() {
            Some(Action::Ring(bell)) => {
                self.edit::<Player>(self.player).reach = REACH_TICKS;
                let state: &mut Bell = self.edit(bell);
                state.rung = true;
                state.since = 0;
                let pillar = state.pillar;
                let at = self.location(bell);
                self.play(sounds::SHIFT_BELL, at);
                let stand = self.place.pillars[pillar].stand;
                let beside = grounded(&self.place.grid, self.place.grid.centre(stand));
                self.make_noise(beside, SHIFT_BELL_LOUDNESS);
                self.edit::<Sleep>(self.sleep).woken = true;
            }
            Some(Action::KnockOut(gangway)) => {
                self.edit::<Player>(self.player).reach = REACH_TICKS;
                let at = self.location(self.player);
                self.play(sounds::PROP_KNOCK, at);
                self.make_noise(at, PROP_LOUDNESS);
                self.crack(gangway, KNOCK_WARNING_TICKS);
            }
            Some(Action::Crank) | None => {}
        }
    }

    fn crack(&mut self, gangway: Entity, warning_ticks: u32) {
        let gives = self.edit::<Gangway>(gangway).fall.knock_out(warning_ticks);
        if gives {
            let at = self.location(gangway);
            self.play(sounds::ROOF_CRACK, at);
        }
    }

    fn take_up_the_crank(&mut self, before: Stance) -> bool {
        let player: &Player = self.get(self.player);
        let both_hands = player.holding && !player.winding && player.standing();
        let near = self.action() == Some(Action::Crank)
            || self.brace().is_engaged() && !self.gate_is_open();
        if !(both_hands && near) {
            self.edit::<Brace>(self.player).let_go();
            return false;
        }
        let mut player: Player = *self.get(self.player);
        let wanted = movement::stance(&player, before.at);
        let station = self.crank_station();
        let mut brace = *self.brace();
        let to = brace.take_up(&STATION_TUNING, &self.place.grid, before, wanted, station);
        let stride = movement::take_stance(&mut player, before.at, to);
        *self.edit(self.player) = brace;
        self.step_to(player, stride);
        true
    }

    fn walk(&mut self) {
        let from = self.location(self.player);
        let mut player: Player = *self.get(self.player);
        let mut mover = Mover {
            yaw: player.yaw,
            pitch: player.pitch,
            forward: player.forward,
            right: player.right,
            running: player.sprinting(),
            stride: player.stride,
            lean: [0, 0],
        };
        let stride = mover.step(&TUNING, &self.place.grid, from);
        player.stride = mover.stride;
        self.step_to(player, stride);
    }

    fn step_to(&mut self, player: Player, stride: Stride) {
        let to = grounded(&self.place.grid, stride.to);
        *self.edit::<Player>(self.player) = player;
        *self.edit::<Location>(self.player) = to;
        if !stride.footfall {
            return;
        }
        let tile = self.place.grid.tile_at(to.x, to.y);
        let wet = self.place.grid.has_mark(tile, WATER);
        let (dry, loudness) = if player.sprinting() {
            (sounds::STEP_RUN, RUN_LOUDNESS)
        } else {
            (sounds::STEP_WALK, WALK_LOUDNESS)
        };
        self.play(if wet { sounds::STEP_WATER } else { dry }, to);
        let carried = if wet {
            loudness * WATER_LOUDNESS
        } else {
            loudness
        };
        self.make_noise(to, carried);
        if self.place.grid.has_mark(tile, place::GANGWAY) {
            self.play(sounds::GANGWAY_GROAN, to);
        }
    }

    fn work_the_gate(&mut self) {
        let turning = self.brace().has_hold(&STATION_TUNING) && !self.gate_is_open();
        let report = self.edit::<Crank>(self.gate).step(&CRANK_TUNING, turning);
        let stand = self.crank_station().at;
        if report.clank {
            self.play(sounds::CRANK, stand);
            self.make_noise(stand, CRANK_LOUDNESS);
        }
        let open = self.gate_is_open();
        let gate: &mut Gate = self.edit(self.gate);
        if open {
            gate.since = (gate.since + 1).min(COUNTED_TICKS);
            return;
        }
        gate.wound += u32::from(turning);
        if gate.wound < GATE_TICKS {
            return;
        }
        for tile in self.place.gate() {
            self.place
                .grid
                .set_cell(tile, RAISED_GATE)
                .expect("the legend has a raised gate");
        }
        self.play(sounds::GATE_LOCKS, stand);
    }

    fn work_the_gangways(&mut self) {
        let player: Player = *self.get(self.player);
        let running = player.sprinting() && !player.standing();
        let underfoot = self.place.link_at(self.player_tile());
        for entity in self.gangways.clone() {
            let link = self.get::<Gangway>(entity).link;
            if running && underfoot == Some(link) {
                self.crack(entity, WEAK_WARNING_TICKS);
            }
            let mut state: Gangway = *self.get(entity);
            let fell = state
                .fall
                .step(&GANGWAY, &mut self.place.grid)
                .expect("the legend has a void");
            *self.edit(entity) = state;
            if fell {
                self.let_fall(entity);
            }
        }
    }

    fn let_fall(&mut self, gangway: Entity) {
        let link = self.get::<Gangway>(gangway).link;
        for tile in self.place.links[link].tiles.clone() {
            self.place
                .grid
                .set_cell(tile, VOID_CELL)
                .expect("the legend has a void");
        }
        let at = self.location(gangway);
        self.play(sounds::GANGWAY_FALL, at);
        self.make_noise(at, ROOF_LOUDNESS);
        self.drop_the_mare();
        if self.outcome() == Outcome::Playing && self.is_void(self.player_tile()) {
            self.edit::<Player>(self.player).outcome = Outcome::Fallen;
            return;
        }
        let mut stood = self.location(self.player);
        for tile in &self.place.links[link].tiles {
            stood = clear_of(&self.place.grid, HALF_WIDTH_CM, stood, *tile);
        }
        *self.edit::<Location>(self.player) = grounded(&self.place.grid, stood);
    }

    fn swing_the_bells(&mut self) {
        for bell in self.bells.clone() {
            let state: &mut Bell = self.edit(bell);
            if state.rung {
                state.since = (state.since + 1).min(COUNTED_TICKS);
            }
        }
    }

    fn look_where_he_is(&mut self) {
        let here = self.player_tile();
        if self.place.is_half_way(here) {
            self.edit::<Sleep>(self.sleep).woken = true;
        }
        if self.place.grid.has_mark(here, DAYLIGHT) {
            self.edit::<Player>(self.player).outcome = Outcome::Escaped;
            let at = self.location(self.player);
            self.play(sounds::ESCAPED, at);
        }
    }

    fn settle_the_hands(&mut self, tick: u64) {
        let playing = self.outcome() == Outcome::Playing;
        let coming = self.brace().is_coming();
        let player: &mut Player = self.edit(self.player);
        if playing {
            player.settle_the_body(coming);
        } else if player.ended == 0 {
            player.ended = tick + 1;
        }
    }

    fn be_heard_in_the_last_picture(&mut self, tick: u64) {
        let Some(since) = self.shows_the_last_picture(tick) else {
            return;
        };
        if since == 0 {
            for entity in [Some(self.player), Some(self.sleep), self.mare] {
                entity.into_iter().for_each(|entity| self.stop_loop(entity));
            }
        }
        let Some(walked) = since
            .checked_sub(SHE_WALKS_OFF)
            .filter(|_| !self.beast_fell())
        else {
            return;
        };
        let away = |steps: usize| SHE_STANDS_CM + HER_STEP_CM * steps as i32;
        let heard = match HER_STEPS.iter().position(|at| *at == walked) {
            Some(steps) => Some((sounds::MARE_STEP, away(steps))),
            None => (walked == SHE_SNORTS).then(|| (sounds::MARE_SNORT, away(HER_STEPS.len()))),
        };
        if let Some((sound, away)) = heard {
            let mut at = self.location(self.player);
            at.x -= Fx::from_int(away);
            self.play(sound, at);
        }
    }

    fn follow_with_listener(&mut self) {
        let mut location = self.location(self.player);
        location.z += Fx::from_int(EAR_HEIGHT_CM);
        let yaw = Fx::from_ratio(i64::from(self.get::<Player>(self.player).yaw), 100);
        *self.edit::<Listener>(self.player) = Listener { location, yaw };
    }

    pub fn step(&mut self, tick: u64, inputs: &[InputEvent<Command>], rng: &mut Rng) {
        audio::clear(&mut self.world);
        noise::clear(&mut self.world);
        let before = movement::stance(self.get(self.player), self.location(self.player));
        for event in inputs {
            self.apply(event.input);
        }
        if self.outcome() == Outcome::Playing {
            self.arrive();
            if !self.is_arriving() && !self.take_up_the_crank(before) {
                self.walk();
            }
            self.look_where_he_is();
        }
        self.work_the_gangways();
        self.swing_the_bells();
        if self.outcome() == Outcome::Playing {
            self.work_the_lamp();
            self.work_the_gate();
            self.work_the_mare(tick, rng);
        }
        self.count_her_fall();
        self.settle_the_hands(tick);
        self.be_heard_in_the_last_picture(tick);
        self.follow_with_listener();
    }

    pub fn hash_state(&self, hasher: &mut StateHasher) {
        self.world.hash_into(hasher);
        hasher.write_u64(self.seed);
        hasher.write_u32(self.charge);
        hasher.write_bool(self.shut);
        self.place.grid.hash_changes(hasher);
        let (state, increment) = self.audio_rng.raw_parts();
        hasher.write_u64(state);
        hasher.write_u64(increment);
        self.takes.hash_into(hasher);
    }

    pub fn save(&self) -> Result<SavedDream, SaveError> {
        let mut parts = Parts::default();
        self.world.save(&mut parts)?;
        self.place.grid.save(&mut parts)?;
        parts.put("sound", &(&self.takes, &self.audio_rng))?;
        Ok(SavedDream {
            seed: self.seed,
            charge: self.charge,
            shut: self.shut,
            parts,
        })
    }

    pub fn load(saved: SavedDream) -> Result<Self, SaveError> {
        let SavedDream {
            seed,
            charge,
            shut,
            mut parts,
        } = saved;
        let mut dream = Dream::new(seed, charge, shut);
        dream.world.load(&mut parts)?;
        dream.place.grid.load(&mut parts)?;
        (dream.takes, dream.audio_rng) = parts.take("sound")?;
        parts.finish()?;
        Ok(dream)
    }
}

fn crank_anchor(ground: &Place) -> Location {
    let [left, right] = ground.gate().map(|tile| ground.grid.centre(tile));
    let mut at = left;
    let wall = left.x - Fx::from_int(TILE_CM / 2);
    at.x = wall + Fx::from_int(CRANK_BEHIND_THE_WALL_CM);
    at.y = (left.y + right.y) / Fx::from_int(2) + Fx::from_int(CRANK_FROM_GATE_CM as i32);
    at.z = ground.grid.floor_height(left.x, left.y);
    at
}

fn grounded(grid: &Grid, at: Location) -> Location {
    Location::new(at.x, at.y, grid.floor_height(at.x, at.y))
}

pub fn free(grid: &Grid, at: Location) -> bool {
    mover::is_free(grid, HALF_WIDTH_CM, at.x, at.y)
}

pub fn in_the_cage(dream: &Dream) -> bool {
    dream.grid().has_mark(dream.player_tile(), CAGE)
}
