use tickora_render::MeshInstance;
use tickora_render::math::Vec3;

const RAIL_CM: f64 = 30.0;
const SLEEPER_CM: f64 = 75.0;
const WAY_CM: f64 = 25.0;
const HIP_CM: f64 = 95.0;
const SAME_NAIL_CM: f32 = 9.0;

pub type Named = (String, &'static str, Vec3);

pub struct Way {
    pub from: f64,
    pub long: f64,
}

pub fn nails(id: &str, instance: &MeshInstance) -> Vec<Named> {
    let mut found: Vec<([f32; 3], usize)> = Vec::new();
    let irons = instance.mesh.primitives.iter();
    let nailed = id.contains("_set_");
    for at in irons
        .filter(|one| nailed && one.material == "iron")
        .flat_map(|one| &one.positions)
    {
        let near = |known: &&mut ([f32; 3], usize)| {
            let away = (0..3).map(|i| (known.0[i] / known.1 as f32 - at[i]).powi(2));
            away.sum::<f32>().sqrt() < SAME_NAIL_CM
        };
        match found.iter_mut().find(near) {
            Some(known) => {
                known.0 = [0, 1, 2].map(|i| known.0[i] + at[i]);
                known.1 += 1;
            }
            None => found.push((*at, 1)),
        }
    }
    let model = instance.model();
    let placed = found.into_iter().enumerate().map(|(nail, (sum, count))| {
        let [x, y, z] = sum.map(|v| f64::from(v) / count as f64);
        let [x, y, z, _] = model.apply([x, y, z, 1.0]);
        (format!("{id}/{nail}"), "nail", [x, y, z])
    });
    placed.collect()
}

pub fn things(lamp: Vec3, way: &Way, nails: impl IntoIterator<Item = Named>) -> Vec<Named> {
    let mut things = vec![("lamp".to_string(), "spot_light", lamp)];
    things.extend(nails);
    for at in 0..(way.long / WAY_CM) as usize {
        let place = [at as f64 * WAY_CM + way.from, 0.0, HIP_CM];
        things.push((format!("way/{at}"), "way", place));
    }
    for at in 0..(way.long / SLEEPER_CM) as usize {
        for side in [-1.0, 1.0] {
            let place = [at as f64 * SLEEPER_CM + way.from, side * RAIL_CM, 4.0];
            things.push((format!("rail/{at}/{side}"), "rail", place));
        }
    }
    things
}
