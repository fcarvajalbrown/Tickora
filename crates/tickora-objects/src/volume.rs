use tickora_core::area::AreaBox;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_physics::Axes;
use tickora_project::{Hundredths, Object};

const STEP_CM: i32 = 30;
const STEPS: i32 = 10;
const A_LITTLE: Fx = Fx::ONE;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Volume {
    middle: Location,
    axes: Axes,
    space: AreaBox,
}

fn minus(a: Location, b: Location) -> Location {
    Location::new(a.x - b.x, a.y - b.y, a.z - b.z)
}

fn plus(a: Location, b: Location) -> Location {
    Location::new(a.x + b.x, a.y + b.y, a.z + b.z)
}

fn times(way: Location, share: Fx) -> Location {
    Location::new(way.x * share, way.y * share, way.z * share)
}

fn dot(a: Location, b: Location) -> Fx {
    a.x * b.x + a.y * b.y + a.z * b.z
}

impl Volume {
    pub fn new(object: &Object, size: [Hundredths; 3]) -> Volume {
        let [pitch, yaw, roll] = object.turn.map(Hundredths::to_fx);
        let [x, y, z] = size.map(|side| side.to_fx() / Fx::from_int(2));
        Volume::around(
            Volume::place_of(object),
            Axes::from_degrees(pitch, yaw, roll),
            Location::new(x, y, z),
        )
    }

    pub fn around(middle: Location, axes: Axes, half: Location) -> Volume {
        Volume {
            middle,
            axes,
            space: AreaBox::new(Location::new(-half.x, -half.y, -half.z), half),
        }
    }

    pub fn middle(&self) -> Location {
        self.middle
    }

    pub fn place_of(object: &Object) -> Location {
        let [x, y, z] = object.at.map(Hundredths::to_fx);
        Location::new(x, y, z)
    }

    fn inward(&self, away: Location) -> Location {
        Location::new(
            dot(away, self.axes.forward),
            dot(away, self.axes.right),
            dot(away, self.axes.up),
        )
    }

    pub fn contains(&self, at: Location) -> bool {
        self.space.contains(&self.inward(minus(at, self.middle)))
    }

    pub fn is_near(&self, at: Location, aside: Fx, [below, above]: [Fx; 2]) -> bool {
        let at = self.inward(minus(at, self.middle));
        let (low, high) = (self.space.min, self.space.max);
        let within = |at: Fx, low: Fx, high: Fx| at > low && at < high;
        within(at.x, low.x - aside, high.x + aside)
            && within(at.y, low.y - aside, high.y + aside)
            && within(at.z, low.z - below, high.z + above)
    }

    pub fn holds(&self, at: Location) -> bool {
        self.is_near(at, A_LITTLE, [A_LITTLE; 2])
    }

    pub fn meets(&self, other: &Volume) -> bool {
        self.holds(other.nearest(self.middle)) || other.holds(self.nearest(other.middle))
    }

    pub fn point(&self, inside: Location) -> Location {
        plus(self.middle, self.axes.turn(inside))
    }

    pub fn before_its_foot(&self, away: Fx) -> Location {
        let (low, high) = (self.space.min, self.space.max);
        self.point(Location::new(high.x + away, Fx::ZERO, low.z))
    }

    pub fn met_by(&self, eye: Location, gaze: Location, reach: Fx) -> Option<Location> {
        let from = self.inward(minus(eye, self.middle));
        let along = self.inward(gaze);
        let (mut near, mut far) = (Fx::ZERO, reach);
        for (from, along, low, high) in [
            (from.x, along.x, self.space.min.x, self.space.max.x),
            (from.y, along.y, self.space.min.y, self.space.max.y),
            (from.z, along.z, self.space.min.z, self.space.max.z),
        ] {
            if along == Fx::ZERO {
                if from < low || from >= high {
                    return None;
                }
                continue;
            }
            let (a, b) = ((low - from) / along, (high - from) / along);
            near = near.max(a.min(b));
            far = far.min(a.max(b));
        }
        (near <= far).then(|| plus(eye, times(gaze, near)))
    }

    fn nearest(&self, at: Location) -> Location {
        let from = self.inward(minus(at, self.middle));
        let (low, high) = (self.space.min, self.space.max);
        let held = Location::new(
            from.x.max(low.x).min(high.x),
            from.y.max(low.y).min(high.y),
            from.z.max(low.z).min(high.z),
        );
        plus(self.middle, self.axes.turn(held))
    }

    pub fn points_in_view(&self, eye: Location, gaze: Location) -> Vec<Location> {
        if self.contains(eye) {
            return vec![eye];
        }
        let met = self.met_by(eye, gaze, Fx::from_int(STEP_CM * STEPS));
        let beside = (0..=STEPS).map(|step| {
            let far = Fx::from_int(STEP_CM * step);
            self.nearest(plus(eye, times(gaze, far)))
        });
        met.into_iter().chain(beside).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tickora_project::ObjectId;

    fn at(x: i32, y: i32, z: i32) -> Location {
        Location::new(Fx::from_int(x), Fx::from_int(y), Fx::from_int(z))
    }

    fn long_box(yaw: i16) -> Volume {
        let id = ObjectId::new("trigger-a").unwrap();
        let mut object = Object::new(id, "trigger", [100, 0, 0].map(Hundredths::whole));
        object.turn = [0, yaw, 0].map(Hundredths::whole);
        Volume::new(&object, [200, 40, 100].map(Hundredths::whole))
    }

    #[test]
    fn a_turned_box_holds_what_lies_along_its_own_sides() {
        let (straight, turned) = (long_box(0), long_box(90));
        for (point, in_straight, in_turned) in [
            (at(100, 0, 0), true, true),
            (at(190, 0, 0), true, false),
            (at(100, 90, 0), false, true),
            (at(100, 0, 51), false, false),
        ] {
            assert_eq!(straight.contains(point), in_straight);
            assert_eq!(turned.contains(point), in_turned);
        }
    }

    #[test]
    fn a_view_meets_a_box_where_it_goes_in_and_within_reach() {
        let forward = at(1, 0, 0);
        let eye = at(-100, 0, 0);
        let met = |reach: i32| long_box(0).met_by(eye, forward, Fx::from_int(reach));
        assert_eq!(met(150), Some(at(0, 0, 0)));
        assert_eq!(met(99), None);
        let inside = at(100, 0, 0);
        assert_eq!(
            long_box(0).met_by(inside, forward, Fx::from_int(5)),
            Some(inside)
        );
        let beside = at(-100, 30, 0);
        assert_eq!(long_box(0).met_by(beside, forward, Fx::MAX), None);
        assert_eq!(long_box(0).met_by(eye, at(-1, 0, 0), Fx::MAX), None);
    }

    #[test]
    fn the_points_in_view_lie_on_the_box_or_are_the_eye_inside_it() {
        let forward = at(1, 0, 0);
        let points = long_box(0).points_in_view(at(-100, 50, 0), forward);
        assert!(points.contains(&at(0, 20, 0)) && points.contains(&at(200, 20, 0)));
        assert!(points.iter().all(|point| point.y == Fx::from_int(20)));
        let met = long_box(0).points_in_view(at(-100, 0, 0), forward);
        assert_eq!(met[0], at(0, 0, 0));
        let inside = at(100, 0, 0);
        assert_eq!(long_box(0).points_in_view(inside, forward), [inside]);
    }
}
