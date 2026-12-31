use serde_json::{Value, json};
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_level::minds::{LEGEND, lines};
use tickora_play::minds::{CreatureMind, Hidden, NoiseMade, Watcher, percent};
use tickora_render::Lines;

use crate::host::Host;
use crate::tools::{Args, only, tool, typed};

pub(crate) const MINDS: &str = "minds";
const ALL: &str = "all";
const NOT_TOLD: &str = "this host does not tell what its creatures sense and plan";

pub(crate) fn definition() -> Value {
    tool(
        "tickora_creatures",
        "Read what the creatures of the live simulation sense and plan, without stepping it: for each one what it does and why in plain words, the place it goes to and the way there, whether it has the player in sight, by which light and how much it has noticed, what it heard last, from where and how loud, and where it last saw or heard the player. noises are those of the last second, with how far the best ears hear them. Places are [x, y, z] in centimetres, and way holds its corners. creature is the id or the name of one; without it all are told. tells is false for a host that does not tell this. minds of tickora_screenshot draws the same over a picture.",
        json!({ "creature": { "type": "string" } }),
        &[],
    )
}

fn place(at: Location) -> Value {
    json!([at.x, at.y, at.z].map(whole))
}

fn whole(part: Fx) -> i64 {
    part.to_f64().round() as i64
}

fn noise(made: &NoiseMade, ticks_ago: u64) -> Value {
    json!({
        "at": place(made.at),
        "by": made.by.name(),
        "loudness_percent": percent(made.loudness),
        "carries_cm": whole(made.carries_cm),
        "ticks_ago": ticks_ago,
    })
}

fn corners(mind: &CreatureMind) -> Vec<Location> {
    let way = |from: Location, to: Location| (to.x - from.x, to.y - from.y, to.z - from.z);
    let mut corners: Vec<Location> = Vec::new();
    let mut before = mind.at;
    for (index, at) in mind.way.iter().enumerate() {
        let goes_on = mind.way.get(index + 1).is_some_and(|next| {
            let same = way(before, *at) == way(*at, *next);
            same && index > 0
        });
        if !goes_on {
            corners.push(*at);
        }
        before = *at;
    }
    corners
}

fn told(watcher: &Watcher, mind: &CreatureMind) -> Value {
    let sight = &mind.sight;
    let rows = watcher.tells(mind).into_iter();
    let rows: Vec<String> = rows
        .map(|(what, words)| format!("{what}: {words}"))
        .collect();
    let heard = watcher.last_heard(&mind.id);
    let known = watcher.last_known(&mind.id);
    json!({
        "id": mind.id,
        "name": mind.name,
        "at": place(mind.at),
        "asleep": mind.is_asleep,
        "does": mind.does,
        "why": mind.why,
        "goes_to": mind.goes_to.map(place),
        "way": corners(mind).into_iter().map(place).collect::<Vec<_>>(),
        "way_cm": whole(mind.way_cm()),
        "is_cut_off": mind.is_cut_off,
        "sight": {
            "sees_the_player": sight.hidden.is_none(),
            "why_not": sight.hidden.map(Hidden::why),
            "noticed_percent": sight.notices_percent,
            "away_cm": whole(sight.away_cm),
            "reach_cm": sight.reach_cm,
            "player_is_lit": sight.is_lit,
            "lit_by": sight.lights,
        },
        "heard_last": heard.map(|(tick, made)| noise(&made, watcher.ticks_since(tick))),
        "player_last_known": known.map(|known| json!({
            "at": place(known.at),
            "how": known.how.name(),
            "ticks_ago": watcher.ticks_since(known.tick),
        })),
        "leaves_alone": mind.leaves_alone,
        "text": rows.join("\n"),
    })
}

fn unknown(watcher: &Watcher, creature: &str) -> String {
    let minds = watcher.minds.iter().flatten();
    let known: Vec<&str> = minds.map(CreatureMind::title).collect();
    if known.is_empty() {
        return format!("no creature {creature:?}: there is none in this level now");
    }
    format!("no creature {creature:?}; here are {}", known.join(", "))
}

pub(crate) fn read(host: &dyn Host, args: &Args) -> Result<Value, String> {
    only(args, &["creature"])?;
    let creature: Option<String> = typed(args, "creature")?;
    let watched = host.watched();
    let tells = watched.is_some();
    let watcher = watched.unwrap_or_default();
    let minds: Vec<&CreatureMind> = match &creature {
        Some(_) if !tells => return Err(NOT_TOLD.to_string()),
        Some(creature) => {
            let mind = watcher.mind(creature);
            vec![mind.ok_or_else(|| unknown(&watcher, creature))?]
        }
        None => watcher.minds.iter().flatten().collect(),
    };
    let noises = watcher.noises();
    let noises = noises.map(|(tick, made)| noise(made, watcher.ticks_since(*tick)));
    Ok(json!({
        "tick": host.tick(),
        "state_hash": host.state_hash().to_string(),
        "tells": tells,
        "creatures": minds.into_iter().map(|mind| told(&watcher, mind)).collect::<Vec<_>>(),
        "noises": noises.collect::<Vec<_>>(),
    }))
}

pub(crate) fn drawn(host: &dyn Host, whose: &str) -> Result<Vec<Lines>, String> {
    let watcher = host.watched().ok_or(NOT_TOLD)?;
    if whose == ALL {
        return Ok(lines(&watcher, None));
    }
    if watcher.mind(whose).is_none() {
        return Err(unknown(&watcher, whose));
    }
    Ok(lines(&watcher, Some(whose)))
}

pub(crate) fn legend(drawn: &[Lines]) -> Value {
    let used = LEGEND
        .into_iter()
        .filter(|(color, _)| drawn.iter().any(|set| set.color == *color));
    let rows = used.map(
        |([red, green, blue, _], means)| json!({ "color": [red, green, blue], "means": means }),
    );
    rows.collect()
}
