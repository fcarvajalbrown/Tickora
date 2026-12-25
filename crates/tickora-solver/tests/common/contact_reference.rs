use tickora_solver::body::{BodySim, BodyState};
use tickora_solver::constants::speculative_distance;
use tickora_solver::inverse::{
    Inverse, InverseMat2, InverseMatrix3, InverseVec2, inv_reciprocal, invert2_across_scales,
    matrix_of_inverse, scaled_add_mm, world_inverse_inertia,
};
use tickora_solver::math_functions::{Quat, Vec3, distance, mul_quat, perp, rotate_vector};
use tickora_solver::real::Real;
use tickora_solver::solver::{Softness, StepContext};

type Raw3 = [i64; 3];
type Raw33 = [Raw3; 3];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Path {
    Convex { group_rolls: bool },
    Mesh,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub r_a: Raw3,
    pub r_b: Raw3,
    pub separation: i64,
    pub normal_impulse: i64,
    pub total: i64,
    pub restitution: i64,
    pub base: i64,
    pub mass: i64,
    pub lever: i64,
    pub approach: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Patch {
    pub normal: Raw3,
    pub points: Vec<Point>,
    pub friction: Raw3,
    pub twist: i64,
    pub rolling: Raw3,
    tangents: [Raw3; 2],
    slide: [i64; 2],
    centers: [Raw3; 2],
    twist_mass: i64,
    tangent_mass: [i64; 3],
    tangent_speed: [i64; 2],
}

#[derive(Debug, Clone, PartialEq)]
pub struct Reference {
    pub path: Path,
    pub patches: Vec<Patch>,
    pub friction: i64,
    pub restitution: i64,
    pub rolling_resistance: i64,
    pub tangent_velocity: Raw3,
    pub softness: Softness,
    masses: [i64; 2],
    inertias: [Raw33; 2],
    rolling_mass: Raw33,
    velocities: [[Raw3; 2]; 2],
}

pub fn raw(v: Vec3) -> Raw3 {
    [v.x.raw(), v.y.raw(), v.z.raw()]
}

pub fn vector(v: Raw3) -> Vec3 {
    let [x, y, z] = v.map(Real::from_raw);
    Vec3 { x, y, z }
}

fn raw_inverse(m: InverseMatrix3) -> Raw33 {
    [m.cx, m.cy, m.cz].map(|c| [c.x.raw(), c.y.raw(), c.z.raw()])
}

fn shifted(product: i128, bits: u32) -> i64 {
    ((product + (1i128 << (bits - 1))) >> bits) as i64
}

fn mul(a: i64, b: i64) -> i64 {
    shifted(a as i128 * b as i128, 16)
}

fn inv(a: i64, b: i64) -> i64 {
    shifted(a as i128 * b as i128, 40)
}

fn exact(a: Raw3, b: Raw3) -> i128 {
    (0..3).map(|i| a[i] as i128 * b[i] as i128).sum()
}

fn dot(a: Raw3, b: Raw3) -> i64 {
    shifted(exact(a, b), 16)
}

fn each(f: impl Fn(usize) -> i64) -> Raw3 {
    [f(0), f(1), f(2)]
}

fn add(a: Raw3, b: Raw3) -> Raw3 {
    each(|i| a[i] + b[i])
}

fn sub(a: Raw3, b: Raw3) -> Raw3 {
    each(|i| a[i] - b[i])
}

fn scale(s: i64, a: Raw3) -> Raw3 {
    each(|i| mul(s, a[i]))
}

fn cross(a: Raw3, b: Raw3) -> Raw3 {
    let part = |i: usize, j: usize| mul(a[i], b[j]) - mul(a[j], b[i]);
    [part(1, 2), part(2, 0), part(0, 1)]
}

fn full(m: &Raw33, v: Raw3) -> Raw3 {
    each(|row| mul(m[0][row], v[0]) + mul(m[1][row], v[1]) + mul(m[2][row], v[2]))
}

fn full_inv(m: &Raw33, v: Raw3) -> Raw3 {
    each(|row| inv(m[0][row], v[0]) + inv(m[1][row], v[1]) + inv(m[2][row], v[2]))
}

fn upper(m: &Raw33, row: usize, column: usize) -> i64 {
    m[row.min(column)][row.max(column)]
}

fn upper_inv(m: &Raw33, v: Raw3) -> Raw3 {
    each(|row| {
        (0..3)
            .map(|column| inv(upper(m, row, column), v[column]))
            .sum()
    })
}

fn upper_fused(m: &Raw33, v: Raw3) -> Raw3 {
    each(|row| dot(each(|column| upper(m, row, column)), v))
}

fn fused_rotation(q: Quat, v: Raw3) -> Raw3 {
    let [x, y, z] = raw(q.v).map(i128::from);
    let s = q.s.raw() as i128;
    let one = 1i128 << 32;
    let rows = [
        [
            one - 2 * (y * y + z * z),
            2 * (x * y - z * s),
            2 * (x * z + y * s),
        ],
        [
            2 * (x * y + z * s),
            one - 2 * (x * x + z * z),
            2 * (y * z - x * s),
        ],
        [
            2 * (x * z - y * s),
            2 * (y * z + x * s),
            one - 2 * (x * x + y * y),
        ],
    ];
    rows.map(|row| dot(row.map(|entry| shifted(entry, 16)), v))
}

fn root(square: i128) -> i64 {
    let mut low = 0i128;
    let mut high = 1i128 << 63;
    while high - low > 1 {
        let middle = (low + high) / 2;
        if middle * middle <= square {
            low = middle;
        } else {
            high = middle;
        }
    }
    low as i64
}

fn divide(a: i64, b: i64) -> i64 {
    (Real::from_raw(a) / Real::from_raw(b)).raw()
}

fn mass_from(k: i64) -> i64 {
    if k > 0 {
        inv_reciprocal(Inverse::from_raw(k)).raw()
    } else {
        0
    }
}

impl Path {
    fn is_convex(self) -> bool {
        self != Path::Mesh
    }

    fn turned(self, q: Quat, r: Raw3) -> Raw3 {
        if self.is_convex() {
            fused_rotation(q, r)
        } else {
            raw(rotate_vector(q, vector(r)))
        }
    }

    fn separation(self, states: &[BodyState; 2], normal: Raw3, point: &Point) -> i64 {
        let dp = sub(raw(states[1].delta_position), raw(states[0].delta_position));
        let turned = sub(
            self.turned(states[1].delta_rotation, point.r_b),
            self.turned(states[0].delta_rotation, point.r_a),
        );
        dot(add(dp, turned), normal) + point.base
    }
}

impl Patch {
    pub fn new(
        normal: Raw3,
        points: Vec<Point>,
        friction: Raw3,
        twist: i64,
        rolling: Raw3,
    ) -> Patch {
        Patch {
            normal,
            points,
            friction,
            twist,
            rolling,
            tangents: [[0; 3]; 2],
            slide: [0; 2],
            centers: [[0; 3]; 2],
            twist_mass: 0,
            tangent_mass: [0; 3],
            tangent_speed: [0; 2],
        }
    }
}

impl Reference {
    pub fn new(path: Path, patches: Vec<Patch>, softness: Softness) -> Reference {
        Reference {
            path,
            patches,
            friction: 0,
            restitution: 0,
            rolling_resistance: 0,
            tangent_velocity: [0; 3],
            softness,
            masses: [0; 2],
            inertias: [[[0; 3]; 3]; 2],
            rolling_mass: [[0; 3]; 3],
            velocities: [[[0; 3]; 2]; 2],
        }
    }

    pub fn velocities(&self) -> [[Raw3; 2]; 2] {
        self.velocities
    }

    fn point_speed(&self, side: usize, arm: Raw3) -> Raw3 {
        let [v, w] = self.velocities[side];
        add(v, cross(w, arm))
    }

    fn speed_along(&self, axis: Raw3, arms: [Raw3; 2]) -> i64 {
        if self.path.is_convex() {
            let [a, b] = self.velocities;
            let dv = sub(b[0], a[0]);
            let turning = exact(b[1], cross(arms[1], axis)) - exact(a[1], cross(arms[0], axis));
            shifted(exact(dv, axis) + turning, 16)
        } else {
            let speed = sub(self.point_speed(1, arms[1]), self.point_speed(0, arms[0]));
            dot(speed, axis)
        }
    }

    fn turn(&mut self, turns: [Raw3; 2]) {
        self.velocities[0][1] = sub(self.velocities[0][1], turns[0]);
        self.velocities[1][1] = add(self.velocities[1][1], turns[1]);
    }

    fn shift(&mut self, pushes: [Raw3; 2]) {
        self.velocities[0][0] = sub(self.velocities[0][0], pushes[0]);
        self.velocities[1][0] = add(self.velocities[1][0], pushes[1]);
    }

    fn apply_normal(&mut self, impulse: i64, normal: Raw3, arms: [Raw3; 2], inertias: [Raw33; 2]) {
        let masses = self.masses;
        if self.path.is_convex() {
            self.shift(masses.map(|mass| scale(mass, normal).map(|part| inv(impulse, part))));
            self.turn([0, 1].map(|side| {
                full(&inertias[side], cross(arms[side], normal)).map(|part| inv(impulse, part))
            }));
        } else {
            let push = scale(impulse, normal);
            self.shift(masses.map(|mass| push.map(|part| inv(mass, part))));
            self.turn([0, 1].map(|side| full_inv(&inertias[side], cross(arms[side], push))));
        }
    }

    fn apply_friction(&mut self, impulse: [i64; 2], patch: &Patch) {
        let blend = |a: Raw3, b: Raw3| add(scale(impulse[0], a), scale(impulse[1], b));
        let [tangent1, tangent2] = patch.tangents;
        let push = blend(tangent1, tangent2);
        self.shift(self.masses.map(|mass| push.map(|part| inv(mass, part))));
        let turns = [0, 1].map(|side| {
            let center = patch.centers[side];
            if self.path.is_convex() {
                let arm = blend(cross(center, tangent1), cross(center, tangent2));
                upper_inv(&self.inertias[side], arm)
            } else {
                full_inv(&self.inertias[side], cross(center, push))
            }
        });
        self.turn(turns);
    }

    fn apply_twist(&mut self, impulse: i64, normal: Raw3) {
        let turns = self.inertias.map(|inertia| {
            if self.path.is_convex() {
                full(&inertia, normal).map(|part| inv(impulse, part))
            } else {
                full_inv(&inertia, scale(impulse, normal))
            }
        });
        self.turn(turns);
    }

    fn apply_rolling(&mut self, impulse: Raw3) {
        let turns = self.inertias.map(|inertia| {
            if self.path.is_convex() {
                upper_inv(&inertia, impulse)
            } else {
                full_inv(&inertia, impulse)
            }
        });
        self.turn(turns);
    }

    pub fn prepare(&mut self, sims: &[BodySim; 2], states: &[BodyState; 2]) {
        self.masses = [0, 1].map(|side| sims[side].inv_mass.raw());
        self.inertias = [0, 1].map(|side| raw_inverse(sims[side].inv_inertia_world));
        self.read(states);
        let both = scaled_add_mm(sims[0].inv_inertia_world, sims[1].inv_inertia_world);
        if self.rolling_resistance > 0 {
            let mass = matrix_of_inverse(both);
            self.rolling_mass = [mass.cx, mass.cy, mass.cz].map(raw);
        }
        let mass = self.masses[0] + self.masses[1];
        let inertias = self.inertias;
        let share = |arms: [Raw3; 2], others: [Raw3; 2]| -> i64 {
            (0..2)
                .map(|side| dot(arms[side], full(&inertias[side], others[side])))
                .sum()
        };

        let mut patches = std::mem::take(&mut self.patches);
        for patch in &mut patches {
            let normal = patch.normal;
            let tangent1 = raw(perp(vector(normal)));
            let tangent2 = cross(tangent1, normal);
            patch.tangents = [tangent1, tangent2];
            patch.slide = patch.tangents.map(|tangent| dot(patch.friction, tangent));
            patch.tangent_speed = patch
                .tangents
                .map(|tangent| dot(self.tangent_velocity, tangent));

            let mut centers = [[0; 3]; 2];
            let mut total_weight = 0;
            for point in &mut patch.points {
                let arms = [point.r_a, point.r_b];
                point.base = point.separation - dot(sub(point.r_b, point.r_a), normal);
                let turns = arms.map(|arm| cross(arm, normal));
                point.mass = mass_from(mass + share(turns, turns));
                let speed = sub(self.point_speed(1, arms[1]), self.point_speed(0, arms[0]));
                point.approach = dot(normal, speed);
                let depth = divide(point.separation, speculative_distance().raw());
                let weight = (2 * 65536 - depth).clamp(1, 65536);
                for side in 0..2 {
                    centers[side] = add(centers[side], scale(weight, arms[side]));
                }
                total_weight += weight;
            }
            let share_of_one = divide(65536, total_weight);
            patch.centers = centers.map(|center| scale(share_of_one, center));
            for point in &mut patch.points {
                let center = vector(patch.centers[0]);
                point.lever = distance(vector(point.r_a), center).raw();
            }

            let rows = patch
                .tangents
                .map(|tangent| patch.centers.map(|center| cross(center, tangent)));
            let k = [
                mass + share(rows[0], rows[0]),
                share(rows[0], rows[1]),
                mass + share(rows[1], rows[1]),
            ]
            .map(Inverse::from_raw);
            let tangent_mass = invert2_across_scales(InverseMat2 {
                cx: InverseVec2 { x: k[0], y: k[1] },
                cy: InverseVec2 { x: k[1], y: k[2] },
            });
            patch.tangent_mass =
                [tangent_mass.cx.x, tangent_mass.cx.y, tangent_mass.cy.y].map(Real::raw);

            patch.twist_mass = mass_from(if self.path.is_convex() {
                share([normal; 2], [normal; 2])
            } else {
                dot(normal, full(&raw_inverse(both), normal))
            });
        }
        self.patches = patches;
    }

    fn read(&mut self, states: &[BodyState; 2]) {
        self.velocities = [0, 1]
            .map(|side| [states[side].linear_velocity, states[side].angular_velocity].map(raw));
    }

    pub fn warm_start(&mut self, states: &[BodyState; 2]) {
        self.read(states);
        for patch in self.patches.clone() {
            for point in &patch.points {
                let arms = [point.r_a, point.r_b];
                self.apply_normal(point.normal_impulse, patch.normal, arms, self.inertias);
            }
            self.apply_friction(patch.slide, &patch);
            self.apply_twist(patch.twist, patch.normal);
            self.apply_rolling(patch.rolling);
        }
    }

    fn roll(&mut self, patch: &mut Patch, total: i64) {
        let extra = match self.path {
            Path::Convex { group_rolls: false } => return,
            Path::Mesh if self.rolling_resistance <= 0 => return,
            Path::Convex { .. } => 1,
            Path::Mesh => 0,
        };
        let old = patch.rolling;
        let slip = sub(self.velocities[1][1], self.velocities[0][1]);
        let mut wanted = if self.path.is_convex() {
            add(old, upper_fused(&self.rolling_mass, slip.map(|part| -part)))
        } else {
            sub(old, full(&self.rolling_mass, slip))
        };
        let most = mul(self.rolling_resistance, total);
        let squared = dot(wanted, wanted);
        if self.rolling_resistance == 0 {
            wanted = [0; 3];
        } else if squared > mul(most, most) + 1 {
            wanted = scale(divide(most, root((squared as i128) << 16) + extra), wanted);
        }
        patch.rolling = wanted;
        self.apply_rolling(sub(wanted, old));
    }

    fn twist(&mut self, patch: &mut Patch, limit: i64) {
        let speed = dot(
            patch.normal,
            sub(self.velocities[1][1], self.velocities[0][1]),
        );
        let old = patch.twist;
        let most = mul(self.friction, limit);
        let wanted = if self.path.is_convex() {
            old - mul(patch.twist_mass, speed)
        } else {
            old + mul(-patch.twist_mass, speed)
        };
        patch.twist = wanted.clamp(-most, most);
        self.apply_twist(patch.twist - old, patch.normal);
    }

    fn slide(&mut self, patch: &mut Patch, total: i64) {
        let speeds = [0, 1].map(|axis| {
            self.speed_along(patch.tangents[axis], patch.centers) - patch.tangent_speed[axis]
        });
        let [xx, xy, yy] = patch.tangent_mass;
        let (pushes, extra) = if self.path.is_convex() {
            let row = |a: i64, b: i64| dot([a, b, 0], [speeds[0], speeds[1], 0]);
            ([row(xx, xy), row(xy, yy)], 1)
        } else {
            let row = |a: i64, b: i64| mul(a, speeds[0]) + mul(b, speeds[1]);
            ([row(xx, xy), row(xy, yy)], 0)
        };
        let old = patch.slide;
        let mut wanted = [old[0] - pushes[0], old[1] - pushes[1]];
        let most = mul(self.friction, total);
        let squared = mul(wanted[0], wanted[0]) + mul(wanted[1], wanted[1]);
        if squared > mul(most, most) {
            let factor = divide(most, root((squared as i128) << 16) + extra);
            wanted = wanted.map(|part| mul(part, factor));
        }
        patch.slide = wanted;
        self.apply_friction([wanted[0] - old[0], wanted[1] - old[1]], patch);
    }

    pub fn solve(&mut self, states: &[BodyState; 2], context: &StepContext, use_bias: bool) {
        self.read(states);
        let mut patches = std::mem::take(&mut self.patches);
        for patch in &mut patches {
            let normal = patch.normal;
            let (mut total, mut limit) = (0, 0);
            for point in &mut patch.points {
                let arms = [point.r_a, point.r_b];
                let s = self.path.separation(states, normal, point);
                let (mut bias, mut mass_scale, mut impulse_scale) = (0, 65536, 0);
                if s > 0 {
                    bias = mul(s, context.inv_h.raw());
                } else if use_bias {
                    let soft = self.softness;
                    let rate = mul(soft.mass_scale.raw(), soft.bias_rate.raw());
                    bias = mul(rate, s).max(-context.contact_speed.raw());
                    mass_scale = soft.mass_scale.raw();
                    impulse_scale = soft.impulse_scale.raw();
                }
                let speed = mul(mass_scale, self.speed_along(normal, arms)) + bias;
                let old = point.normal_impulse;
                let kept = mul(impulse_scale, old);
                let wanted = if self.path.is_convex() {
                    old - (mul(point.mass, speed) + kept)
                } else {
                    old + (mul(-point.mass, speed) - kept)
                };
                point.normal_impulse = wanted.max(0);
                if !use_bias {
                    point.total += point.normal_impulse;
                }
                total += point.normal_impulse;
                limit += mul(point.lever, point.normal_impulse);
                self.apply_normal(point.normal_impulse - old, normal, arms, self.inertias);
            }
            if use_bias {
                continue;
            }
            if self.path.is_convex() {
                self.roll(patch, total);
                self.twist(patch, limit);
            } else {
                self.twist(patch, limit);
                self.roll(patch, total);
            }
            self.slide(patch, total);
        }
        self.patches = patches;
    }

    pub fn restitute(
        &mut self,
        sims: &[BodySim; 2],
        states: &[BodyState; 2],
        context: &StepContext,
        threshold: Real,
    ) {
        self.read(states);
        let inertias = [0, 1].map(|side| {
            let q = mul_quat(states[side].delta_rotation, sims[side].transform.q);
            raw_inverse(world_inverse_inertia(q, sims[side].inv_inertia_local))
        });
        let mut patches = std::mem::take(&mut self.patches);
        for patch in &mut patches {
            let normal = patch.normal;
            for point in &mut patch.points {
                let arms = [point.r_a, point.r_b];
                let turns = arms.map(|arm| cross(arm, normal));
                let k: i64 = (0..2)
                    .map(|side| {
                        self.masses[side] + dot(turns[side], full(&inertias[side], turns[side]))
                    })
                    .sum();
                let mass = if point.mass > 0 { mass_from(k) } else { 0 };
                let squeezed = point.total - point.restitution;
                let armed =
                    self.restitution > 0 && point.approach < -threshold.raw() && squeezed > 0;
                let bias = if armed {
                    mul(self.restitution, point.approach)
                } else {
                    let s = self.path.separation(states, normal, point);
                    mul(s, context.inv_h.raw()).max(0)
                };
                let speed = self.speed_along(normal, arms);
                let push = |speed: i64| {
                    if self.path.is_convex() {
                        -mul(mass, speed)
                    } else {
                        mul(-mass, speed)
                    }
                };
                let old = point.normal_impulse;
                let mut impulse = (old + push(speed + bias)).max(0) - old;
                let approach = push(speed).max(0).min(impulse.max(0));
                if armed {
                    let allowed = mul(self.restitution, squeezed + approach) - point.restitution;
                    impulse = impulse.min(approach + allowed.max(0));
                }
                point.normal_impulse += impulse;
                point.restitution += impulse - approach;
                point.total += impulse;
                self.apply_normal(impulse, normal, arms, inertias);
            }
        }
        self.patches = patches;
    }

    pub fn stored_friction(&self, patch: usize) -> Raw3 {
        let patch = &self.patches[patch];
        let [tangent1, tangent2] = patch.tangents;
        add(
            scale(patch.slide[0], tangent1),
            scale(patch.slide[1], tangent2),
        )
    }
}
