use crate::number::Hundredths;

pub fn on_the_grid(at: [Hundredths; 3], step_cm: f64) -> Option<[Hundredths; 3]> {
    let nearest = |part: Hundredths| {
        let steps = (part.to_f64() / step_cm).round();
        Hundredths::nearest(steps * step_cm)
    };
    let [x, y, z] = at.map(nearest);
    Some([x?, y?, z?])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(place: [f64; 3]) -> [Hundredths; 3] {
        place.map(|part| Hundredths::nearest(part).unwrap())
    }

    #[test]
    fn a_place_goes_to_the_nearest_step_and_stays_there() {
        let snapped = on_the_grid(at([104.9, -26.0, 5.2]), 10.0).unwrap();
        assert_eq!(snapped, at([100.0, -30.0, 10.0]));
        assert_eq!(on_the_grid(snapped, 10.0), Some(snapped));
        let half = on_the_grid(at([1.3, 0.0, 0.0]), 0.5);
        assert_eq!(half, Some(at([1.5, 0.0, 0.0])));
        assert_eq!(on_the_grid(at([1000.0; 3]), f64::MIN_POSITIVE), None);
    }
}
