mod common;

use common::scene::{SUB_STEPS, TICK, add_body, add_box, assert_near, at, step};
use common::{SEED, random_raw, xorshift};
use std::collections::{BTreeMap, BTreeSet};
use tickora_solver::body::{
    self, BodySim, body_get_linear_velocity, body_get_mass_data, body_get_position, body_is_awake,
    body_set_angular_velocity, body_set_awake, body_set_linear_velocity, body_set_mass_data,
    body_set_transform, body_set_type, create_body, destroy_body,
};
use tickora_solver::constants::{self, GRAPH_COLOR_COUNT};
use tickora_solver::constraint_graph::{ConstraintGraph, DYNAMIC_COLOR_COUNT, OVERFLOW_INDEX};
use tickora_solver::contact::{
    Contact, can_collide, contact_flags, contact_get_data, contact_is_valid,
};
use tickora_solver::core::NULL_INDEX;
use tickora_solver::events::ContactHitEvent;
use tickora_solver::fix;
use tickora_solver::geometry::{Capsule, ShapeType, Sphere, SurfaceMaterial};
use tickora_solver::hull::make_box_hull;
use tickora_solver::id::{BodyId, JointId, ShapeId};
use tickora_solver::joint::{create_spherical_joint, destroy_joint};
use tickora_solver::math_functions::{
    POS_ZERO, Pos, QUAT_IDENTITY, Quat, VEC3_AXIS_X, VEC3_AXIS_Y, VEC3_AXIS_Z, VEC3_ONE, VEC3_ZERO,
    Vec3, make_quat_from_axis_angle,
};
use tickora_solver::mesh::{self, create_box_mesh};
use tickora_solver::real::Real;
use tickora_solver::shape::{
    create_capsule_shape, create_hull_shape, create_mesh_shape, create_sphere_shape,
};
use tickora_solver::solver_set::{
    AWAKE_SET, DISABLED_SET, FIRST_SLEEPING_SET, STATIC_SET, try_sleep_island,
};
use tickora_solver::types::{BodyDef, BodyType, ShapeDef, SphericalJointDef, WorldDef};
use tickora_solver::world::{self, World, world_get_contact_events};

const FEW_STEPS: Real = Real::from_raw(8);
const PATIENCE: i32 = 300;
const HALF: Real = fix!(0.5);
const HALF_CUBE: Vec3 = Vec3 {
    x: HALF,
    y: HALF,
    z: HALF,
};

fn still_world() -> World {
    World::new(&WorldDef {
        gravity: VEC3_ZERO,
        ..WorldDef::default()
    })
}

fn restless_world() -> World {
    World::new(&WorldDef {
        enable_sleep: false,
        ..WorldDef::default()
    })
}

fn up(y: Real) -> Pos {
    at(Real::ZERO, y, Real::ZERO)
}

fn turned(axis: Vec3, angle: Real) -> Quat {
    make_quat_from_axis_angle(axis, angle)
}

fn slot(id: BodyId) -> usize {
    (id.index1 - 1) as usize
}

fn simulated(world: &World, id: BodyId) -> &BodySim {
    let body = &world.bodies[slot(id)];
    &world.solver_sets[body.set_index as usize].body_sims[body.local_index as usize]
}

fn add_ball(
    world: &mut World,
    type_: BodyType,
    position: Pos,
    radius: Real,
    def: &ShapeDef,
) -> (BodyId, ShapeId) {
    let body = add_body(world, type_, position);
    let sphere = Sphere {
        center: VEC3_ZERO,
        radius,
    };
    let shape = create_sphere_shape(world, body, def, &sphere);
    (body, shape)
}

fn add_floor(world: &mut World) -> (BodyId, ShapeId) {
    let half = Vec3::new(fix!(10.0), HALF, fix!(10.0));
    add_box(
        world,
        BodyType::Static,
        up(-HALF),
        half,
        &ShapeDef::default(),
    )
}

fn add_cube(world: &mut World, position: Pos) -> BodyId {
    let def = ShapeDef::default();
    add_box(world, BodyType::Dynamic, position, HALF_CUBE, &def).0
}

fn collide_only(world: &mut World) {
    world.step(Real::ZERO, SUB_STEPS);
}

fn recycled(world: &World) -> i32 {
    world::world_get_counters(world).recycled_contact_count
}

fn live(world: &World) -> Vec<&Contact> {
    world
        .contacts
        .iter()
        .filter(|contact| contact.contact_id != NULL_INDEX)
        .collect()
}

fn only_contact(world: &World) -> &Contact {
    let contacts = live(world);
    assert_eq!(contacts.len(), 1);
    contacts[0]
}

fn separations(world: &World) -> BTreeMap<u32, Real> {
    let contact = only_contact(world);
    contact
        .manifolds
        .iter()
        .flat_map(|manifold| &manifold.points[..manifold.point_count as usize])
        .map(|point| (point.feature_id, point.separation))
        .collect()
}

fn touches(contact: &Contact) -> bool {
    contact.flags & contact_flags::TOUCHING != 0
}

fn is_scalar(contact: &Contact) -> bool {
    contact.color_index == OVERFLOW_INDEX || contact.flags & contact_flags::SIM_MESH_CONTACT != 0
}

fn check_contacts(world: &World) {
    let mut listed = 0;
    for (index, contact) in world.contacts.iter().enumerate() {
        if contact.contact_id == NULL_INDEX {
            assert_eq!(contact.set_index, NULL_INDEX);
            continue;
        }
        let id = index as i32;
        listed += 1;
        assert_eq!(contact.contact_id, id);
        let place = contact.local_index as usize;
        let set = &world.solver_sets[contact.set_index as usize];
        let bodies = contact
            .edges
            .map(|edge| &world.bodies[edge.body_id as usize]);
        assert_eq!(
            contact.encoded_body_sim_a,
            body::encode_body_sim_index(bodies[0])
        );
        assert_eq!(
            contact.encoded_body_sim_b,
            body::encode_body_sim_index(bodies[1])
        );
        assert_eq!(touches(contact), !contact.manifolds.is_empty());
        assert_eq!(touches(contact), contact.island_id != NULL_INDEX);
        if contact.set_index == AWAKE_SET && touches(contact) {
            let color = &world.constraint_graph.colors[contact.color_index as usize];
            if is_scalar(contact) {
                let spec = color.contacts[place];
                assert_eq!(spec.contact_id, id);
                assert_eq!(i32::from(spec.manifold_count), contact.manifold_count());
            } else {
                assert_eq!(color.convex_contacts[place], id);
            }
        } else {
            assert_eq!(contact.color_index, NULL_INDEX);
            assert_eq!(set.contact_indices[place], id);
            assert_eq!(contact.set_index >= FIRST_SLEEPING_SET, touches(contact));
        }
        if contact.set_index == DISABLED_SET {
            assert!(bodies.iter().all(|body| body.set_index != AWAKE_SET));
        }
    }
    let in_sets: usize = world
        .solver_sets
        .iter()
        .map(|set| set.contact_indices.len())
        .sum();
    let in_colors: usize = world
        .constraint_graph
        .colors
        .iter()
        .map(|color| color.contacts.len() + color.convex_contacts.len())
        .sum();
    assert_eq!(in_sets + in_colors, listed);
    assert_eq!(world.contact_id_pool.id_count() as usize, listed);
}

fn check_colors(world: &World) {
    let is_dynamic = |id: i32| world.bodies[id as usize].type_ == BodyType::Dynamic;
    for (index, color) in world.constraint_graph.colors.iter().enumerate() {
        let index = index as i32;
        let contacts = color
            .convex_contacts
            .iter()
            .copied()
            .chain(color.contacts.iter().map(|spec| spec.contact_id))
            .map(|id| world.contacts[id as usize].edges.map(|edge| edge.body_id));
        let joints = color.joint_sims.iter().map(|sim| {
            world.joints[sim.joint_id as usize]
                .edges
                .map(|edge| edge.body_id)
        });
        let mut held = BTreeSet::new();
        for pair in contacts.chain(joints) {
            if index == OVERFLOW_INDEX {
                continue;
            }
            match pair.map(is_dynamic) {
                [true, true] => assert!(index < DYNAMIC_COLOR_COUNT),
                _ => assert!(index >= 1),
            }
            for id in pair.into_iter().filter(|&id| is_dynamic(id)) {
                assert!(held.insert(id), "body {id} twice in colour {index}");
            }
        }
        if index != OVERFLOW_INDEX {
            for body in world.bodies.iter().filter(|body| body.id != NULL_INDEX) {
                let marked = color.body_set.get_bit(body.id as u32);
                assert_eq!(marked, held.contains(&body.id), "colour {index}");
            }
        }
    }
}

fn root(parents: &mut [usize], mut node: usize) -> usize {
    while parents[node] != node {
        node = parents[node];
    }
    node
}

fn check_islands(world: &World) {
    let mut parents: Vec<usize> = (0..world.bodies.len()).collect();
    let mut island_of_link = Vec::new();
    let contacts = live(world)
        .into_iter()
        .filter(|contact| touches(contact))
        .map(|contact| (contact.edges, contact.island_id))
        .collect::<Vec<_>>();
    let joints = world
        .joints
        .iter()
        .filter(|joint| joint.joint_id != NULL_INDEX && joint.island_id != NULL_INDEX)
        .map(|joint| {
            let edges = joint.edges.map(|edge| edge.body_id);
            (edges, joint.island_id)
        });
    let links = contacts
        .into_iter()
        .map(|(edges, island)| (edges.map(|edge| edge.body_id), island))
        .chain(joints);
    for (pair, island) in links {
        let members: Vec<usize> = pair
            .iter()
            .map(|&id| id as usize)
            .filter(|&id| world.bodies[id].island_id != NULL_INDEX)
            .collect();
        assert!(!members.is_empty());
        if let [first, second] = members[..] {
            let (first, second) = (root(&mut parents, first), root(&mut parents, second));
            parents[first] = second;
        }
        island_of_link.push((members[0], island));
    }
    for (member, island) in island_of_link {
        assert_eq!(world.bodies[member].island_id, island);
    }
    let mut groups: BTreeMap<i32, BTreeSet<usize>> = BTreeMap::new();
    for id in 0..world.bodies.len() {
        let body = &world.bodies[id];
        if body.id == NULL_INDEX {
            continue;
        }
        let kept = body.type_ == BodyType::Static || body.set_index == DISABLED_SET;
        assert!(!kept || body.island_id == NULL_INDEX);
        if body.island_id == NULL_INDEX {
            continue;
        }
        let top = root(&mut parents, id);
        assert_eq!(body.island_id, world.bodies[top].island_id);
        groups.entry(body.island_id).or_default().insert(top);
        let island = &world.islands[body.island_id as usize];
        assert_eq!(island.bodies[body.island_index as usize], body.id);
        assert_eq!(island.set_index, body.set_index);
    }
    for (island, tops) in groups {
        let island = &world.islands[island as usize];
        assert!(tops.len() == 1 || island.constraint_remove_count > 0);
        let set = &world.solver_sets[island.set_index as usize];
        let place = island.local_index as usize;
        assert_eq!(set.island_sims[place].island_id, island.island_id);
    }
}

fn check_world(world: &World) {
    check_contacts(world);
    check_colors(world);
    check_islands(world);
    world.validate_solver_sets();
}

fn step_checked(world: &mut World, ticks: i32) {
    for _ in 0..ticks {
        step(world, 1);
        check_world(world);
    }
}

fn sleeps(world: &mut World, id: BodyId) -> bool {
    (0..PATIENCE).any(|_| {
        step_checked(world, 1);
        !body_is_awake(world, id)
    })
}

fn pin(world: &mut World, first: BodyId, second: BodyId) -> JointId {
    let mut def = SphericalJointDef::default();
    def.base.body_id_a = first;
    def.base.body_id_b = second;
    def.base.collide_connected = true;
    create_spherical_joint(world, &def)
}

#[test]
fn a_bouncing_ball_begins_and_ends_its_contact() {
    let mut world = World::new(&WorldDef::default());
    let (_, floor) = add_floor(&mut world);
    let def = ShapeDef {
        density: fix!(1.0),
        enable_contact_events: true,
        base_material: SurfaceMaterial {
            restitution: fix!(0.6),
            ..SurfaceMaterial::default()
        },
        ..ShapeDef::default()
    };
    let (_, ball) = add_ball(&mut world, BodyType::Dynamic, up(fix!(5.0)), HALF, &def);
    let mut story = Vec::new();
    for _ in 0..120 {
        step_checked(&mut world, 1);
        let events = world_get_contact_events(&world);
        for event in events.begin_events {
            assert_eq!((event.shape_id_a, event.shape_id_b), (floor, ball));
            assert!(contact_is_valid(&world, event.contact_id));
            story.push((true, event.contact_id));
        }
        for event in events.end_events {
            assert_eq!((event.shape_id_a, event.shape_id_b), (floor, ball));
            story.push((false, event.contact_id));
        }
    }
    assert!(story.len() >= 2);
    for (index, &(began, id)) in story.iter().enumerate() {
        assert_eq!(began, index % 2 == 0);
        assert_eq!(id, story[index - index % 2].1);
    }
}

#[test]
fn contacts_without_the_wish_for_events_stay_silent() {
    for wishes in [[false, false], [true, false], [false, true]] {
        let mut world = still_world();
        for (place, wish) in wishes.into_iter().enumerate() {
            let def = ShapeDef {
                enable_contact_events: wish,
                ..ShapeDef::default()
            };
            let position = up(fix!(0.9) * Real::from_int(place as i64));
            add_ball(&mut world, BodyType::Dynamic, position, HALF, &def);
        }
        collide_only(&mut world);
        let begun = world_get_contact_events(&world).begin_events.len();
        assert_eq!(begun, usize::from(wishes != [false, false]));
        assert!(touches(only_contact(&world)));
    }
}

fn first_hit(wants_hits: bool) -> Option<ContactHitEvent> {
    let mut world = World::new(&WorldDef {
        hit_event_threshold: fix!(1.0),
        ..WorldDef::default()
    });
    add_floor(&mut world);
    let ball = create_body(
        &mut world,
        &BodyDef {
            type_: BodyType::Dynamic,
            gravity_scale: Real::ZERO,
            position: up(fix!(2.0)),
            linear_velocity: Vec3::new(Real::ZERO, -fix!(30.0), Real::ZERO),
            ..BodyDef::default()
        },
    );
    let def = ShapeDef {
        density: fix!(1.0),
        enable_hit_events: wants_hits,
        base_material: SurfaceMaterial {
            user_material_id: 7,
            ..SurfaceMaterial::default()
        },
        ..ShapeDef::default()
    };
    let sphere = Sphere {
        center: VEC3_ZERO,
        radius: HALF,
    };
    create_sphere_shape(&mut world, ball, &def, &sphere);
    (0..30).find_map(|_| {
        step(&mut world, 1);
        world_get_contact_events(&world).hit_events.first().copied()
    })
}

#[test]
fn a_fast_ball_reports_its_hit() {
    let hit = first_hit(true).expect("a hit");
    assert!(hit.approach_speed > fix!(1.0));
    assert_near(hit.normal.x, Real::ZERO, fix!(0.01));
    assert_near(hit.normal.z, Real::ZERO, fix!(0.01));
    assert_eq!((hit.user_material_id_a, hit.user_material_id_b), (0, 7));
    assert!(first_hit(false).is_none());
}

fn lowest_gap_of_a_slow_ball(target_is_capsule: bool) -> Real {
    let mut world = still_world();
    let def = ShapeDef::default();
    if target_is_capsule {
        let target = add_body(&mut world, BodyType::Static, POS_ZERO);
        let capsule = Capsule {
            center1: Vec3::new(-fix!(1.0), Real::ZERO, Real::ZERO),
            center2: VEC3_AXIS_X,
            radius: HALF,
        };
        create_capsule_shape(&mut world, target, &def, &capsule);
    } else {
        add_ball(&mut world, BodyType::Static, POS_ZERO, HALF, &def);
    }
    let radii = fix!(0.75);
    let start = up(radii + fix!(0.25) * constants::speculative_distance());
    let (ball, _) = add_ball(&mut world, BodyType::Dynamic, start, fix!(0.25), &def);
    let speed = HALF * constants::speculative_distance() / TICK;
    let down = Vec3::new(Real::ZERO, -speed, Real::ZERO);
    body_set_linear_velocity(&mut world, ball, down);
    let mut lowest = Real::MAX;
    for _ in 0..20 {
        step_checked(&mut world, 1);
        lowest = lowest.min(body_get_position(&world, ball).y - radii);
    }
    lowest
}

#[test]
#[ignore = "needs the early points of round shapes from step 18"]
fn a_slow_ball_does_not_sink_in_through_a_kept_empty_contact() {
    assert!(lowest_gap_of_a_slow_ball(false) > -constants::linear_slop());
    assert!(lowest_gap_of_a_slow_ball(true) > -constants::linear_slop());
}

fn accept_when_told(_: ShapeId, _: ShapeId, _: Pos, _: Vec3, accept: u64) -> bool {
    accept == 1
}

#[test]
fn a_refused_contact_is_asked_again_at_the_next_step() {
    let mut world = restless_world();
    add_floor(&mut world);
    let radius = fix!(0.25);
    let def = ShapeDef {
        enable_pre_solve_events: true,
        ..ShapeDef::default()
    };
    let (ball, _) = add_ball(&mut world, BodyType::Dynamic, up(radius), radius, &def);
    world::world_set_pre_solve_callback(&mut world, Some(accept_when_told), 0);
    step_checked(&mut world, 1);
    let refused = only_contact(&world);
    assert!(!touches(refused));
    assert_eq!(refused.flags & contact_flags::RELATIVE_TRANSFORM_VALID, 0);
    world::world_set_pre_solve_callback(&mut world, Some(accept_when_told), 1);
    for _ in 0..30 {
        step_checked(&mut world, 1);
        assert!(body_get_position(&world, ball).y - radius > -constants::linear_slop());
    }
    assert!(touches(only_contact(&world)));
}

fn expect_the_top_of_the_floor(
    _: ShapeId,
    b: ShapeId,
    point: Pos,
    normal: Vec3,
    ball: u64,
) -> bool {
    assert_eq!(b.index1 as u64, ball);
    assert_near(point.x, fix!(3.0), FEW_STEPS);
    assert_near(point.y, Real::ZERO, fix!(0.01));
    assert_near(normal.y, Real::ONE, FEW_STEPS);
    false
}

#[test]
fn the_caller_is_asked_only_by_shapes_that_want_it_and_gets_a_world_point() {
    for wants in [false, true] {
        let mut world = still_world();
        add_floor(&mut world);
        let def = ShapeDef {
            enable_pre_solve_events: wants,
            ..ShapeDef::default()
        };
        let place = at(fix!(3.0), fix!(0.25), Real::ZERO);
        let (_, ball) = add_ball(&mut world, BodyType::Dynamic, place, fix!(0.25), &def);
        let context = ball.index1 as u64;
        world::world_set_pre_solve_callback(&mut world, Some(expect_the_top_of_the_floor), context);
        collide_only(&mut world);
        assert_eq!(touches(only_contact(&world)), !wants);
    }
}

fn recycled_at_rest(enable_speculative_contact: bool) -> i32 {
    let mut world = restless_world();
    add_floor(&mut world);
    let def = ShapeDef {
        enable_speculative_contact,
        ..ShapeDef::default()
    };
    add_box(&mut world, BodyType::Dynamic, up(HALF), HALF_CUBE, &def);
    (0..60)
        .map(|_| {
            step_checked(&mut world, 1);
            recycled(&world)
        })
        .sum()
}

#[test]
fn contacts_without_early_points_are_never_recycled() {
    assert!(recycled_at_rest(true) > 0);
    assert_eq!(recycled_at_rest(false), 0);
}

#[test]
fn both_bodies_must_allow_recycling() {
    for allowed in [[true, true], [false, true], [true, false]] {
        let mut world = still_world();
        for (place, enable_contact_recycling) in allowed.into_iter().enumerate() {
            let def = BodyDef {
                type_: BodyType::Dynamic,
                position: up(fix!(0.99) * Real::from_int(place as i64)),
                enable_contact_recycling,
                ..BodyDef::default()
            };
            let body = create_body(&mut world, &def);
            let hull = make_box_hull(HALF, HALF, HALF);
            create_hull_shape(&mut world, body, &ShapeDef::default(), &hull.base);
        }
        collide_only(&mut world);
        collide_only(&mut world);
        assert_eq!(recycled(&world), i32::from(allowed == [true, true]));
    }
}

#[test]
fn a_step_of_no_time_finds_the_contact_and_moves_nothing() {
    let mut world = still_world();
    let def = ShapeDef {
        enable_contact_events: true,
        ..ShapeDef::default()
    };
    add_ball(&mut world, BodyType::Static, POS_ZERO, HALF, &def);
    let start = up(fix!(0.75));
    let (ball, _) = add_ball(&mut world, BodyType::Dynamic, start, HALF, &def);
    let down = Vec3::new(Real::ZERO, -fix!(1.0), Real::ZERO);
    body_set_linear_velocity(&mut world, ball, down);
    collide_only(&mut world);
    check_world(&world);
    assert_eq!(world_get_contact_events(&world).begin_events.len(), 1);
    assert_eq!(body_get_position(&world, ball), start);
    assert_eq!(body_get_linear_velocity(&world, ball), down);
    assert_eq!(world::world_get_counters(&world).sat_call_count, 0);
}

fn settled(half: Real, gap: Real, recycle: bool) -> (World, BodyId) {
    let mut world = still_world();
    if !recycle {
        world::world_set_contact_recycle_distance(&mut world, Real::ZERO);
    }
    add_floor(&mut world);
    let sides = Vec3::new(half, half, half);
    let def = ShapeDef::default();
    let position = up(half + gap);
    let (cube, _) = add_box(&mut world, BodyType::Dynamic, position, sides, &def);
    collide_only(&mut world);
    assert_eq!(recycled(&world), 0);
    (world, cube)
}

fn is_recycled_after(half: Real, gap: Real, lift: Real, turn: Quat) -> bool {
    let (mut world, cube) = settled(half, gap, true);
    body_set_transform(&mut world, cube, up(half + gap + lift), turn);
    collide_only(&mut world);
    recycled(&world) == 1
}

#[test]
fn a_touching_contact_is_kept_for_ten_slops_and_an_empty_one_for_four() {
    let lifted = |gap, lift| is_recycled_after(HALF, gap, lift, QUAT_IDENTITY);
    assert!(lifted(Real::ZERO, fix!(0.047)));
    assert!(!lifted(Real::ZERO, fix!(0.053)));
    assert!(lifted(fix!(0.05), fix!(0.017)));
    assert!(!lifted(fix!(0.05), fix!(0.024)));
}

#[test]
fn a_turned_contact_is_kept_while_its_corners_stay_near() {
    let spun =
        |half, angle| is_recycled_after(half, Real::ZERO, Real::ZERO, turned(VEC3_AXIS_Y, angle));
    assert!(spun(HALF, fix!(0.05)));
    assert!(!spun(HALF, fix!(0.09)));
    assert!(spun(fix!(0.05), fix!(0.15)));
    assert!(!spun(fix!(0.05), fix!(0.2)));
    let lifted_and_spun =
        |lift| is_recycled_after(HALF, Real::ZERO, lift, turned(VEC3_AXIS_Y, fix!(0.05)));
    assert!(lifted_and_spun(fix!(0.008)));
    assert!(!lifted_and_spun(fix!(0.025)));
}

#[test]
fn small_moves_add_up_until_the_contact_is_built_again() {
    let (mut world, cube) = settled(HALF, Real::ZERO, true);
    let mut history = Vec::new();
    for tick in 1..=6 {
        let height = HALF + fix!(0.02) * Real::from_int(tick);
        body_set_transform(&mut world, cube, up(height), QUAT_IDENTITY);
        collide_only(&mut world);
        history.push(recycled(&world));
    }
    assert_eq!(history, [1, 1, 0, 0, 0, 0]);
}

#[test]
fn a_recycled_contact_gets_the_separation_of_a_new_one() {
    let turn = turned(VEC3_AXIS_Z, fix!(0.02));
    let sunk = -fix!(0.01);
    let (mut kept, kept_cube) = settled(HALF, sunk, true);
    let (mut fresh, fresh_cube) = settled(HALF, sunk, false);
    let anchors = |world: &World| {
        let manifold = &only_contact(world).manifolds[0];
        manifold
            .points
            .map(|point| (point.anchor_a, point.anchor_b))
    };
    let before = anchors(&kept);
    kept.contacts[0].manifolds[0].points[0].normal_velocity = -fix!(3.0);
    for (world, cube) in [(&mut kept, kept_cube), (&mut fresh, fresh_cube)] {
        body_set_transform(world, cube, up(HALF), turn);
        collide_only(world);
    }
    assert_eq!((recycled(&kept), recycled(&fresh)), (1, 0));
    assert_eq!(anchors(&kept), before);
    assert_ne!(anchors(&fresh), before);
    let (kept_gaps, fresh_gaps) = (separations(&kept), separations(&fresh));
    assert_eq!(kept_gaps.len(), 4);
    assert!(kept_gaps.keys().eq(fresh_gaps.keys()));
    for (feature, gap) in &kept_gaps {
        assert_near(*gap, fresh_gaps[feature], fix!(0.0005));
    }
    let highest = kept_gaps.values().max().unwrap();
    let lowest = kept_gaps.values().min().unwrap();
    assert_near(*highest - *lowest, fix!(0.02), fix!(0.001));
    let point = &only_contact(&kept).manifolds[0].points[0];
    assert!(point.persisted);
    assert_eq!(point.normal_velocity, -fix!(3.0));
    assert_near(point.base_separation, sunk, FEW_STEPS);

    collide_only(&mut kept);
    assert_eq!(separations(&kept), kept_gaps);
}

#[test]
fn a_fast_body_never_keeps_its_contact() {
    let (mut world, cube) = settled(HALF, Real::ZERO, true);
    let body = world.bodies[slot(cube)].clone();
    let sims = &mut world.solver_sets[body.set_index as usize].body_sims;
    sims[body.local_index as usize].flags |= body::body_flags::IS_FAST;
    collide_only(&mut world);
    assert_eq!(recycled(&world), 0);
}

#[test]
fn points_keep_their_push_while_their_feature_stays() {
    let mut world = restless_world();
    add_floor(&mut world);
    let cube = add_cube(&mut world, up(HALF));
    step(&mut world, 30);
    world::world_set_contact_recycle_distance(&mut world, Real::ZERO);
    let pushes = |world: &World| {
        let manifold = &only_contact(world).manifolds[0];
        manifold.points.map(|point| point.normal_impulse)
    };
    let before = pushes(&world);
    assert!(before.iter().all(|&push| push > Real::ZERO));
    collide_only(&mut world);
    assert_eq!(pushes(&world), before);
    for point in only_contact(&world).manifolds[0].points {
        assert!(point.persisted);
        assert_eq!(point.total_normal_impulse, Real::ZERO);
        assert_eq!(point.triangle_index, NULL_INDEX);
    }
    let quarter = turned(VEC3_AXIS_X, fix!(1.5707963));
    let height = body_get_position(&world, cube);
    body_set_transform(&mut world, cube, height, quarter);
    collide_only(&mut world);
    let manifold = &only_contact(&world).manifolds[0];
    assert_eq!(manifold.point_count, 4);
    for point in manifold.points {
        assert_eq!(point.persisted, point.normal_impulse > Real::ZERO);
    }
    assert!(manifold.points.iter().any(|point| !point.persisted));
}

#[test]
fn both_anchors_reach_the_same_place_from_the_centres_of_mass() {
    let mut world = still_world();
    let lean = turned(VEC3_AXIS_Y, fix!(0.7));
    let first = add_cube(&mut world, at(fix!(2.0), fix!(3.0), -fix!(1.0)));
    let second = add_cube(&mut world, at(fix!(2.2), fix!(3.99), -fix!(1.1)));
    for (body, center) in [
        (first, Vec3::new(fix!(0.2), -fix!(0.1), fix!(0.3))),
        (second, Vec3::new(-fix!(0.1), fix!(0.25), Real::ZERO)),
    ] {
        let mut data = body_get_mass_data(&world, body);
        data.center = center;
        body_set_mass_data(&mut world, body, data);
        let position = body_get_position(&world, body);
        body_set_transform(&mut world, body, position, lean);
    }
    collide_only(&mut world);
    let (center_a, center_b) = (
        simulated(&world, first).center,
        simulated(&world, second).center,
    );
    let manifold = &only_contact(&world).manifolds[0];
    assert!(manifold.point_count > 0);
    for point in &manifold.points[..manifold.point_count as usize] {
        let reach = |center: Pos, anchor: Vec3| {
            [
                center.x + anchor.x,
                center.y + anchor.y,
                center.z + anchor.z,
            ]
        };
        let from_a = reach(center_a, point.anchor_a);
        let from_b = reach(center_b, point.anchor_b);
        for axis in 0..3 {
            assert_near(from_a[axis], from_b[axis], FEW_STEPS);
        }
        assert_near(from_a[1], fix!(3.495), fix!(0.01));
    }
}

fn surface(friction: Real, restitution: Real, rolling: Real, id: u64) -> ShapeDef {
    ShapeDef {
        base_material: SurfaceMaterial {
            friction,
            restitution,
            rolling_resistance: rolling,
            user_material_id: id,
            ..SurfaceMaterial::default()
        },
        ..ShapeDef::default()
    }
}

fn mix_with_ids(a: Real, id_a: u64, b: Real, id_b: u64) -> Real {
    a * Real::from_int(id_a as i64) + b * Real::from_int(id_b as i64)
}

#[test]
fn a_contact_mixes_the_surfaces_of_its_shapes() {
    let mut world = still_world();
    let floor = surface(fix!(0.25), fix!(0.5), Real::ZERO, 2);
    let half = Vec3::new(fix!(10.0), HALF, fix!(10.0));
    add_box(&mut world, BodyType::Static, up(-HALF), half, &floor);
    let ball = surface(fix!(1.0), fix!(0.25), HALF, 3);
    add_ball(&mut world, BodyType::Dynamic, up(HALF), HALF, &ball);
    collide_only(&mut world);
    let contact = only_contact(&world);
    assert_near(contact.friction, fix!(0.5), FEW_STEPS);
    assert_eq!(contact.restitution, fix!(0.5));
    assert_eq!(contact.rolling_resistance, fix!(0.25));

    world::world_set_friction_callback(&mut world, Some(mix_with_ids));
    world::world_set_restitution_callback(&mut world, Some(mix_with_ids));
    world::world_set_contact_recycle_distance(&mut world, Real::ZERO);
    collide_only(&mut world);
    let contact = only_contact(&world);
    assert_eq!(contact.friction, fix!(3.5));
    assert_eq!(contact.restitution, fix!(1.75));
}

#[test]
fn rolling_resistance_uses_the_larger_radius_and_a_quarter_of_a_box() {
    let small = fix!(0.0625);
    for (radius, wanted) in [(small, fix!(0.125)), (HALF, HALF)] {
        let mut world = still_world();
        let rough = surface(HALF, Real::ZERO, Real::ONE, 0);
        let plain = ShapeDef::default();
        add_box(&mut world, BodyType::Dynamic, POS_ZERO, HALF_CUBE, &rough);
        let place = up(HALF + radius);
        add_ball(&mut world, BodyType::Dynamic, place, radius, &plain);
        collide_only(&mut world);
        let resistance = only_contact(&world).rolling_resistance;
        assert_near(resistance, wanted, FEW_STEPS);
    }
    let mut world = still_world();
    let rough = surface(HALF, Real::ZERO, Real::ONE, 0);
    add_ball(&mut world, BodyType::Dynamic, POS_ZERO, HALF, &rough);
    let apart = up(fix!(0.8));
    add_ball(&mut world, BodyType::Dynamic, apart, fix!(0.25), &rough);
    collide_only(&mut world);
    assert!(!touches(only_contact(&world)));
    assert_eq!(only_contact(&world).rolling_resistance, HALF);
}

#[test]
fn moving_surfaces_turn_with_their_bodies() {
    let mut world = still_world();
    let belt = |speed: Vec3| ShapeDef {
        base_material: SurfaceMaterial {
            tangent_velocity: speed,
            ..SurfaceMaterial::default()
        },
        ..ShapeDef::default()
    };
    let quarter = turned(VEC3_AXIS_Y, fix!(1.5707963));
    let lower = add_box(
        &mut world,
        BodyType::Static,
        POS_ZERO,
        HALF_CUBE,
        &belt(VEC3_AXIS_X),
    );
    body_set_transform(&mut world, lower.0, POS_ZERO, quarter);
    let above = up(fix!(0.99));
    let upper = belt(VEC3_AXIS_Z);
    let (cube, _) = add_box(&mut world, BodyType::Dynamic, above, HALF_CUBE, &upper);
    body_set_transform(&mut world, cube, above, quarter);
    collide_only(&mut world);
    let velocity = only_contact(&world).tangent_velocity;
    assert_near(velocity.x, -Real::ONE, FEW_STEPS);
    assert_near(velocity.y, Real::ZERO, FEW_STEPS);
    assert_near(velocity.z, -Real::ONE, FEW_STEPS);
}

#[test]
fn only_pairs_with_a_round_or_flat_shape_collide() {
    use ShapeType::{Capsule, Compound, Height, Hull, Mesh, Sphere};
    let level = [Mesh, Height];
    let loose = [Sphere, Capsule, Hull];
    for first in loose {
        for second in loose.into_iter().chain(level) {
            assert!(can_collide(first, second) && can_collide(second, first));
        }
        assert!(!can_collide(first, Compound));
    }
    for first in level {
        for second in level {
            assert!(!can_collide(first, second));
        }
    }
}

fn add_shape(world: &mut World, body: BodyId, kind: ShapeType) -> ShapeId {
    let def = ShapeDef::default();
    match kind {
        ShapeType::Sphere => {
            let sphere = Sphere {
                center: VEC3_ZERO,
                radius: HALF,
            };
            create_sphere_shape(world, body, &def, &sphere)
        }
        ShapeType::Capsule => {
            let capsule = Capsule {
                center1: Vec3::new(-HALF, Real::ZERO, Real::ZERO),
                center2: Vec3::new(HALF, Real::ZERO, Real::ZERO),
                radius: HALF,
            };
            create_capsule_shape(world, body, &def, &capsule)
        }
        ShapeType::Hull => {
            let hull = make_box_hull(HALF, HALF, HALF);
            create_hull_shape(world, body, &def, &hull.base)
        }
        _ => {
            let mesh = create_box_mesh(VEC3_ZERO, HALF_CUBE, true).unwrap();
            create_mesh_shape(world, body, &def, &mesh, VEC3_ONE)
        }
    }
}

#[test]
fn shapes_of_a_pair_are_put_in_one_order() {
    use ShapeType::{Capsule, Hull, Mesh, Sphere};
    let ranked = [Mesh, Hull, Capsule, Sphere];
    for (rank, &first) in ranked.iter().enumerate() {
        for &second in &ranked[rank.max(1)..] {
            for swapped in [false, true] {
                let mut world = still_world();
                let kinds = if swapped {
                    [second, first]
                } else {
                    [first, second]
                };
                for (index, kind) in kinds.into_iter().enumerate() {
                    let type_ = if kind == Mesh {
                        BodyType::Static
                    } else {
                        BodyType::Dynamic
                    };
                    let place = up(fix!(0.95) * Real::from_int(index as i64));
                    let body = add_body(&mut world, type_, place);
                    add_shape(&mut world, body, kind);
                }
                collide_only(&mut world);
                check_world(&world);
                let contact = only_contact(&world);
                assert!(touches(contact));
                let kind = |id: i32| world.shapes[id as usize].shape_type();
                assert_eq!(kind(contact.shape_id_a), first);
                assert_eq!(kind(contact.shape_id_b), second);
                let is_mesh = contact.flags & contact_flags::SIM_MESH_CONTACT != 0;
                assert_eq!(is_mesh, first == Mesh);
                let is_static = contact.flags & contact_flags::STATIC_FLAG != 0;
                assert_eq!(is_static, first == Mesh);
            }
        }
    }
}

#[test]
fn a_level_contact_tells_the_solver_how_many_faces_it_touches() {
    let mut world = still_world();
    let room = add_body(&mut world, BodyType::Static, POS_ZERO);
    let half = Vec3::new(fix!(3.0), fix!(3.0), fix!(3.0));
    let walls = mesh::create_hollow_box_mesh(VEC3_ZERO, half).unwrap();
    create_mesh_shape(&mut world, room, &ShapeDef::default(), &walls, VEC3_ONE);
    let cube = add_cube(&mut world, up(-fix!(2.5)));
    let mut counts = Vec::new();
    for x in [Real::ZERO, fix!(2.5), Real::ZERO] {
        let place = at(x, -fix!(2.5), Real::ZERO);
        body_set_transform(&mut world, cube, place, QUAT_IDENTITY);
        collide_only(&mut world);
        check_world(&world);
        counts.push(only_contact(&world).manifold_count());
    }
    assert_eq!(counts, [1, 2, 1]);
}

#[test]
fn contact_data_belongs_to_one_life_of_a_contact() {
    let mut world = still_world();
    let def = ShapeDef {
        enable_contact_events: true,
        ..ShapeDef::default()
    };
    let (_, lower) = add_ball(&mut world, BodyType::Static, POS_ZERO, HALF, &def);
    let above = up(fix!(0.99));
    let (ball, upper) = add_ball(&mut world, BodyType::Dynamic, above, HALF, &def);
    collide_only(&mut world);
    let id = world_get_contact_events(&world).begin_events[0].contact_id;
    let data = contact_get_data(&world, id);
    assert_eq!(data.contact_id, id);
    assert_eq!((data.shape_id_a, data.shape_id_b), (lower, upper));
    assert_eq!(data.manifolds, only_contact(&world).manifolds);
    assert_eq!(data.manifolds.len(), 1);

    let far = up(fix!(5.0));
    body_set_transform(&mut world, ball, far, QUAT_IDENTITY);
    collide_only(&mut world);
    assert!(live(&world).is_empty());
    assert!(!contact_is_valid(&world, id));
    let ended = world_get_contact_events(&world).end_events;
    assert_eq!(ended.len(), 1);
    assert_eq!(ended[0].contact_id, id);

    body_set_transform(&mut world, ball, above, QUAT_IDENTITY);
    collide_only(&mut world);
    let next = world_get_contact_events(&world).begin_events[0].contact_id;
    assert_eq!(next.index1, id.index1);
    assert_eq!(next.generation, id.generation + 1);
    assert!(contact_is_valid(&world, next) && !contact_is_valid(&world, id));
    for index1 in [0, -1, 2] {
        let outside = tickora_solver::id::ContactId { index1, ..next };
        assert!(!contact_is_valid(&world, outside));
    }
    let other_world = tickora_solver::id::ContactId { world0: 9, ..next };
    assert!(!contact_is_valid(&world, other_world));
}

#[test]
fn a_new_graph_has_marks_for_every_colour_but_the_last() {
    for (capacity, room) in [(0, 8), (100, 100)] {
        let graph = ConstraintGraph::new(capacity);
        assert_eq!(graph.colors.len() as i32, GRAPH_COLOR_COUNT);
        for (index, color) in graph.colors.iter().enumerate() {
            let blocks = color.body_set.block_count() as i32;
            let wanted = if index as i32 == OVERFLOW_INDEX {
                0
            } else {
                (room + 63) / 64
            };
            assert_eq!(blocks, wanted);
        }
    }
}

fn hub_with_neighbours(hub_type: BodyType, other_type: BodyType) -> (World, BodyId) {
    let mut world = still_world();
    let half = Vec3::new(fix!(20.0), HALF, HALF);
    let def = ShapeDef::default();
    let (hub, _) = add_box(&mut world, hub_type, POS_ZERO, half, &def);
    for index in 0..30 {
        let place = at(Real::from_int(index) - fix!(14.5), fix!(0.7), Real::ZERO);
        add_ball(&mut world, other_type, place, fix!(0.2), &def);
    }
    collide_only(&mut world);
    check_world(&world);
    (world, hub)
}

fn contacts_by_color(world: &World) -> Vec<usize> {
    let colors = &world.constraint_graph.colors;
    colors
        .iter()
        .map(|color| color.contacts.len() + color.convex_contacts.len())
        .collect()
}

#[test]
fn colours_fill_from_the_front_for_loose_pairs_and_from_the_back_for_fixed_ones() {
    let (dynamic, overflow) = (DYNAMIC_COLOR_COUNT as usize, OVERFLOW_INDEX as usize);
    let count = overflow + 1;
    assert_eq!((dynamic, count), (20, 24));
    let (loose, _) = hub_with_neighbours(BodyType::Dynamic, BodyType::Dynamic);
    let mut wanted = vec![0; count];
    wanted[..dynamic].fill(1);
    wanted[overflow] = 30 - dynamic;
    assert_eq!(contacts_by_color(&loose), wanted);

    let (held, _) = hub_with_neighbours(BodyType::Dynamic, BodyType::Static);
    let mut wanted = vec![1; count];
    wanted[0] = 0;
    wanted[overflow] = 30 - (overflow - 1);
    assert_eq!(contacts_by_color(&held), wanted);

    for hub in [BodyType::Static, BodyType::Kinematic] {
        let (fixed, _) = hub_with_neighbours(hub, BodyType::Dynamic);
        let mut wanted = vec![0; count];
        wanted[overflow - 1] = 30;
        assert_eq!(contacts_by_color(&fixed), wanted);
    }
}

#[test]
fn overflowing_contacts_sleep_wake_and_go_away_in_order() {
    let (mut world, hub) = hub_with_neighbours(BodyType::Dynamic, BodyType::Dynamic);
    assert!(world::world_get_counters(&world).color_counts[OVERFLOW_INDEX as usize] > 0);
    step_checked(&mut world, 10);
    assert!(sleeps(&mut world, hub));
    assert!(contacts_by_color(&world).iter().all(|&count| count == 0));
    body_set_awake(&mut world, hub, true);
    check_world(&world);
    assert!(contacts_by_color(&world)[OVERFLOW_INDEX as usize] > 0);
    for id in 1..=30 {
        let ball = BodyId {
            index1: (id * 7) % 31 + 1,
            ..hub
        };
        if ball != hub {
            let generation = world.bodies[slot(ball)].generation;
            destroy_body(&mut world, BodyId { generation, ..ball });
            check_world(&world);
        }
    }
    assert!(live(&world).is_empty());
}

#[test]
fn a_joint_takes_a_colour_like_a_contact() {
    for (types, wanted) in [
        ([BodyType::Dynamic, BodyType::Dynamic], 0),
        ([BodyType::Dynamic, BodyType::Static], OVERFLOW_INDEX - 1),
        ([BodyType::Static, BodyType::Dynamic], OVERFLOW_INDEX - 1),
    ] {
        let mut world = still_world();
        let bodies = types.map(|type_| add_body(&mut world, type_, POS_ZERO));
        let first = pin(&mut world, bodies[0], bodies[1]);
        let second = pin(&mut world, bodies[0], bodies[1]);
        let color = |world: &World, id: JointId| world.joints[(id.index1 - 1) as usize].color_index;
        assert_eq!(color(&world, first), wanted);
        assert_eq!((color(&world, second) - wanted).abs(), 1);
        check_world(&world);
        destroy_joint(&mut world, first, false);
        check_world(&world);
        let third = pin(&mut world, bodies[0], bodies[1]);
        assert_eq!(color(&world, third), wanted);
        check_world(&world);
    }
}

fn sets_of(world: &World, bodies: &[BodyId]) -> Vec<i32> {
    bodies
        .iter()
        .map(|&id| world.bodies[slot(id)].set_index)
        .collect()
}

#[test]
fn an_empty_contact_between_sleepers_belongs_to_nobody() {
    let mut world = still_world();
    let left = add_cube(&mut world, POS_ZERO);
    let right = add_cube(&mut world, at(fix!(1.06), Real::ZERO, Real::ZERO));
    step_checked(&mut world, 1);
    assert_eq!(only_contact(&world).set_index, AWAKE_SET);
    assert!(!touches(only_contact(&world)));

    body_set_awake(&mut world, left, false);
    check_world(&world);
    assert_eq!(only_contact(&world).set_index, AWAKE_SET);
    assert_eq!(only_contact(&world).encoded_body_sim_a, NULL_INDEX);
    body_set_awake(&mut world, right, false);
    check_world(&world);
    assert_eq!(only_contact(&world).set_index, DISABLED_SET);
    assert_eq!(world.solver_sets[AWAKE_SET as usize].body_sims.len(), 0);

    body_set_awake(&mut world, right, true);
    check_world(&world);
    assert_eq!(only_contact(&world).set_index, AWAKE_SET);
    assert!(!body_is_awake(&world, left));
    step_checked(&mut world, 1);
    body_set_awake(&mut world, left, true);
    check_world(&world);
    assert!(body_is_awake(&world, left) && body_is_awake(&world, right));
}

#[test]
fn a_contact_that_begins_wakes_the_sleeper() {
    for sleeper_first in [true, false] {
        let mut world = still_world();
        let (near, far) = (POS_ZERO, at(fix!(3.0), Real::ZERO, Real::ZERO));
        let places = if sleeper_first {
            [near, far]
        } else {
            [far, near]
        };
        let bodies = places.map(|place| add_cube(&mut world, place));
        let (sleeper, mover) = if sleeper_first {
            (bodies[0], bodies[1])
        } else {
            (bodies[1], bodies[0])
        };
        body_set_awake(&mut world, sleeper, false);
        let left = Vec3::new(-fix!(3.0), Real::ZERO, Real::ZERO);
        body_set_linear_velocity(&mut world, mover, left);
        let woke = (0..60).any(|_| {
            step_checked(&mut world, 1);
            body_is_awake(&world, sleeper)
        });
        assert!(woke);
        assert!(touches(only_contact(&world)));
        assert_eq!(
            world.bodies[slot(sleeper)].island_id,
            world.bodies[slot(mover)].island_id
        );
    }
}

#[test]
fn falling_asleep_is_told_once_and_waking_resets_the_clock() {
    let mut world = World::new(&WorldDef::default());
    add_floor(&mut world);
    let cube = add_cube(&mut world, up(HALF));
    let mut told = 0;
    for _ in 0..PATIENCE {
        step_checked(&mut world, 1);
        let events = &world.body_move_events;
        told += events.iter().filter(|event| event.fell_asleep).count();
    }
    assert_eq!(told, 1);
    assert!(!body_is_awake(&world, cube));
    let set = world.bodies[slot(cube)].set_index;
    assert_eq!(only_contact(&world).set_index, set);
    let pushes = only_contact(&world).manifolds.clone();
    body_set_awake(&mut world, cube, true);
    assert_eq!(world.bodies[slot(cube)].sleep_time, Real::ZERO);
    assert_eq!(world.solver_sets[set as usize].set_index, NULL_INDEX);
    assert_eq!(only_contact(&world).manifolds, pushes);
    check_world(&world);
}

#[test]
fn a_joint_between_sleepers_puts_them_in_one_set() {
    for (left_count, right_count) in [(1, 3), (3, 1)] {
        let mut world = World::new(&WorldDef::default());
        add_floor(&mut world);
        let mut piles = Vec::new();
        for (x, count) in [(-fix!(3.0), left_count), (fix!(3.0), right_count)] {
            let pile: Vec<BodyId> = (0..count)
                .map(|level| add_cube(&mut world, at(x, HALF + Real::from_int(level), Real::ZERO)))
                .collect();
            for pair in pile.windows(2) {
                pin(&mut world, pair[0], pair[1]);
            }
            piles.push(pile);
        }
        for pile in &piles {
            for &id in pile {
                body_set_linear_velocity(&mut world, id, VEC3_ZERO);
            }
        }
        step_checked(&mut world, 1);
        for pile in &piles {
            body_set_awake(&mut world, pile[0], false);
            check_world(&world);
        }
        let all: Vec<BodyId> = piles.concat();
        let before = sets_of(&world, &all);
        assert!(before.iter().all(|&set| set >= FIRST_SLEEPING_SET));
        let bigger = if left_count > right_count {
            before[0]
        } else {
            before[3]
        };
        assert_ne!(before[0], before[3]);
        pin(&mut world, piles[0][0], piles[1][0]);
        check_world(&world);
        assert_eq!(sets_of(&world, &all), [bigger; 4]);
        body_set_awake(&mut world, piles[1][0], true);
        check_world(&world);
        assert_eq!(sets_of(&world, &all), [AWAKE_SET; 4]);
        step_checked(&mut world, 30);
    }
}

#[test]
fn an_island_that_lost_its_link_splits_before_it_sleeps() {
    let mut world = still_world();
    let xs = [0, 1, 2, 10, 11].map(|x| Real::from_int(x) * fix!(0.99));
    let row = xs.map(|x| add_cube(&mut world, at(x, Real::ZERO, Real::ZERO)));
    let bridge = pin(&mut world, row[2], row[3]);
    collide_only(&mut world);
    check_world(&world);
    let islands = |world: &World| row.map(|id| world.bodies[slot(id)].island_id);
    assert!(islands(&world).iter().all(|&id| id == islands(&world)[0]));
    let old = islands(&world)[0] as usize;
    assert_eq!(world.islands[old].joints.len(), 1);
    assert_eq!(world.islands[old].contacts.len(), 3);

    destroy_joint(&mut world, bridge, true);
    check_world(&world);
    assert_eq!(world.islands[old].constraint_remove_count, 1);
    body_set_awake(&mut world, row[0], false);
    check_world(&world);
    let after = islands(&world);
    assert_eq!(after[..3], [after[0]; 3]);
    assert_eq!(after[3], after[4]);
    assert_ne!(after[0], after[3]);
    assert!(!body_is_awake(&world, row[2]));
    assert!(body_is_awake(&world, row[3]));
    let sizes = [after[0], after[3]].map(|id| {
        let island = &world.islands[id as usize];
        (island.bodies.len(), island.contacts.len())
    });
    assert_eq!(sizes, [(3, 2), (2, 1)]);
}

#[test]
fn a_group_with_a_lost_link_may_not_sleep_unless_it_is_alone() {
    let mut world = still_world();
    let pair = [0, 5].map(|x| add_cube(&mut world, up(Real::from_int(x))));
    let link = pin(&mut world, pair[0], pair[1]);
    destroy_joint(&mut world, link, false);
    let island = world.bodies[slot(pair[0])].island_id;
    assert_eq!(world.islands[island as usize].constraint_remove_count, 1);
    try_sleep_island(&mut world, island);
    assert_eq!(sets_of(&world, &pair), [AWAKE_SET; 2]);

    let post = add_body(&mut world, BodyType::Static, POS_ZERO);
    let alone = add_cube(&mut world, up(fix!(20.0)));
    let link = pin(&mut world, post, alone);
    destroy_joint(&mut world, link, false);
    let island = world.bodies[slot(alone)].island_id;
    assert_eq!(world.islands[island as usize].constraint_remove_count, 1);
    try_sleep_island(&mut world, island);
    assert!(!body_is_awake(&world, alone));
    check_world(&world);
}

#[test]
fn a_ring_that_lost_one_link_stays_whole() {
    let mut world = still_world();
    let bodies = [0, 5, 10].map(|x| add_cube(&mut world, at(Real::from_int(x), HALF, HALF)));
    let joints = [(0, 1), (1, 2), (2, 0)].map(|(a, b)| pin(&mut world, bodies[a], bodies[b]));
    let island = world.bodies[slot(bodies[0])].island_id;
    destroy_joint(&mut world, joints[0], false);
    body_set_awake(&mut world, bodies[0], false);
    check_world(&world);
    for body in bodies {
        assert_eq!(world.bodies[slot(body)].island_id, island);
        assert!(!body_is_awake(&world, body));
    }
    assert_eq!(world.islands[island as usize].constraint_remove_count, 0);
}

#[test]
fn the_larger_island_survives_a_merge() {
    for joins_small_first in [false, true] {
        let mut world = still_world();
        let bodies = [0, 5, 10].map(|x| add_cube(&mut world, at(Real::from_int(x), HALF, HALF)));
        pin(&mut world, bodies[1], bodies[2]);
        let bigger = world.bodies[slot(bodies[1])].island_id;
        let (first, second) = if joins_small_first {
            (bodies[0], bodies[1])
        } else {
            (bodies[1], bodies[0])
        };
        pin(&mut world, first, second);
        check_world(&world);
        for body in bodies {
            assert_eq!(world.bodies[slot(body)].island_id, bigger);
        }
        assert_eq!(world.islands[bigger as usize].joints.len(), 2);
    }
    let mut world = still_world();
    let pair = [0, 5].map(|x| add_cube(&mut world, at(Real::from_int(x), HALF, HALF)));
    let first = world.bodies[slot(pair[0])].island_id;
    pin(&mut world, pair[0], pair[1]);
    assert_eq!(world.bodies[slot(pair[1])].island_id, first);
}

fn places(world: &World) -> Vec<[i64; 3]> {
    let bodies = world.bodies.iter().filter(|body| body.id != NULL_INDEX);
    bodies
        .map(|body| {
            let set = &world.solver_sets[body.set_index as usize];
            let p = set.body_sims[body.local_index as usize].transform.p;
            [p.x.raw(), p.y.raw(), p.z.raw()]
        })
        .collect()
}

fn busy_scene(seed: u64) -> (Vec<[i64; 3]>, [usize; 4]) {
    let mut state = seed;
    let mut world = World::new(&WorldDef::default());
    add_floor(&mut world);
    let mut bodies = Vec::new();
    let mut joints: Vec<JointId> = Vec::new();
    let (mut merged, mut slept, mut split, mut begun) = (0, 0, 0, 0);
    let one = Real::ONE.raw();
    for tick in 0..400 {
        if tick < 120 && tick % 3 == 0 {
            let place = at(
                Real::from_raw(random_raw(&mut state, -3 * one, 3 * one)),
                Real::from_raw(random_raw(&mut state, one, 5 * one)),
                Real::from_raw(random_raw(&mut state, -3 * one, 3 * one)),
            );
            let body = add_body(&mut world, BodyType::Dynamic, place);
            let kinds = [ShapeType::Sphere, ShapeType::Capsule, ShapeType::Hull];
            add_shape(&mut world, body, kinds[(xorshift(&mut state) % 3) as usize]);
            bodies.push(body);
        }
        let mut pick = |bodies: &Vec<BodyId>| (xorshift(&mut state) % bodies.len() as u64) as usize;
        match tick % 40 {
            7 if bodies.len() > 2 => {
                let (first, second) = (pick(&bodies), pick(&bodies));
                if first != second {
                    let near = body_get_position(&world, bodies[first]);
                    body_set_transform(&mut world, bodies[second], near, QUAT_IDENTITY);
                    joints.push(pin(&mut world, bodies[first], bodies[second]));
                }
            }
            17 if !joints.is_empty() => {
                let joint = joints.remove(0);
                if tickora_solver::joint::joint_is_valid(&world, joint) {
                    destroy_joint(&mut world, joint, tick % 80 == 17);
                }
            }
            23 => {
                let index = pick(&bodies);
                destroy_body(&mut world, bodies.swap_remove(index));
            }
            31 => {
                let index = pick(&bodies);
                body_set_awake(&mut world, bodies[index], tick % 80 != 31);
            }
            39 => {
                let index = pick(&bodies);
                body_set_type(&mut world, bodies[index], BodyType::Static);
                check_world(&world);
                body_set_type(&mut world, bodies[index], BodyType::Dynamic);
                let spin = Vec3::new(fix!(2.0), fix!(1.0), Real::ZERO);
                body_set_angular_velocity(&mut world, bodies[index], spin);
            }
            _ => {}
        }
        check_world(&world);
        let islands = world.island_id_pool.id_count();
        step(&mut world, 1);
        check_world(&world);
        let now = world.island_id_pool.id_count();
        merged += usize::from(now < islands);
        split += usize::from(now > islands);
        slept += usize::from(world.body_move_events.iter().any(|event| event.fell_asleep));
        begun = begun.max(live(&world).len());
    }
    world::world_enable_sleeping(&mut world, false);
    check_world(&world);
    assert_eq!(world.solver_sets[STATIC_SET as usize].body_sims.len(), 1);
    (places(&world), [merged, split, slept, begun])
}

#[test]
fn a_busy_scene_keeps_every_list_in_order_and_repeats() {
    let mut seen = [0; 4];
    for offset in 0..3 {
        let (first, counts) = busy_scene(SEED + offset);
        assert_eq!(first, busy_scene(SEED + offset).0);
        for (total, count) in seen.iter_mut().zip(counts) {
            *total += count;
        }
    }
    println!("ticks with merges, splits, sleep and most contacts: {seen:?}");
    assert!(seen.iter().all(|&count| count > 0));
}
