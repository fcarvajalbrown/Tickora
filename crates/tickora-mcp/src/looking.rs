use std::collections::BTreeSet;
use std::path::Path;

use serde_json::{Value, json};
use tickora_assets::Folder;
use tickora_collision::{SOLID, outline};
use tickora_level::outlines::{CATCHES, HEARS, SEES_DARK, SEES_LIT, TRIGGER, senses, volumes};
use tickora_level::shading::EDGES;
use tickora_level::{Lens, LevelView, Shading, Source, corners};
use tickora_project::{Level, Object, ObjectId};
use tickora_render::{
    Camera, Display, Effect, EffectCost, Inspector, Lines, PerspectiveCamera, Renderer, ViewMode,
};

use crate::several::named_in;
use crate::shot::{self, Capture, Shot};
use crate::tools::{Args, typed};

pub(crate) const KEYS: [&str; 4] = ["outlines", "look_at", "hide", "culled_from"];
pub(crate) const VIEW_MODE: &str = "view_mode";
const PLACED: [&str; 2] = ["location", "camera"];
const SHAPE_FROM_CM: f64 = 60.0;
const PLACE_FROM_CM: f64 = 200.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outlined {
    Collision,
    Triggers,
    Senses,
}

#[derive(Default)]
pub(crate) struct Drawn {
    lines: Vec<Lines>,
    legend: Vec<([u8; 3], String)>,
    pub warnings: Vec<String>,
}

pub(crate) struct Looking {
    shading: Shading,
    outlines: Vec<Outlined>,
    look_at: Vec<ObjectId>,
    hide: BTreeSet<ObjectId>,
    culled_from: Option<PerspectiveCamera>,
}

pub(crate) struct Looked {
    pub capture: Capture,
    cost: Option<EffectCost>,
}

impl Outlined {
    const ALL: [Outlined; 3] = [Outlined::Collision, Outlined::Triggers, Outlined::Senses];

    fn name(self) -> &'static str {
        match self {
            Outlined::Collision => "collision",
            Outlined::Triggers => "triggers",
            Outlined::Senses => "senses",
        }
    }

    fn named(name: &str) -> Result<Outlined, String> {
        let mut all = Outlined::ALL.into_iter();
        all.find(|it| it.name() == name).ok_or_else(|| {
            let known = Outlined::ALL.map(Outlined::name).join(", ");
            format!("outlines are {known}, found {name:?}")
        })
    }
}

fn shading_names() -> Vec<&'static str> {
    Shading::offered().map(Shading::name).collect()
}

pub(crate) fn properties() -> Vec<(&'static str, Value)> {
    let ids = |about: &str| {
        json!({
            "type": "array", "items": { "type": "string" }, "description": about,
        })
    };
    vec![
        (
            VIEW_MODE,
            json!({
                "type": "string", "enum": shading_names(), "default": Shading::default().name(),
                "description": "The views of the editor: lit_wireframe adds the edges of the triangles, triangles colours each object by how many it has, light_only shows the light on grey surfaces, culling shows what the engine skips, cost how often a pixel is drawn.",
            }),
        ),
        (
            KEYS[0],
            json!({
                "type": "array",
                "items": { "type": "string", "enum": Outlined::ALL.map(Outlined::name) },
                "description": "Lines over the picture: what is solid, areas and triggers, how far each creature sees and hears.",
            }),
        ),
        (
            KEYS[1],
            ids(
                "Stand where all of these objects are in the picture, as Go To does. Goes with rotation and fov, not with location or camera. A wall between can hide them.",
            ),
        ),
        (
            KEYS[2],
            ids(
                "Leave these objects out of this picture only, such as a ceiling. The person's view stays as it is.",
            ),
        ),
        (
            KEYS[3],
            json!({ "type": "string", "description": "With culling: the camera string whose view decides what is skipped. Default: the camera of the picture." }),
        ),
    ]
}

fn ids_from(level: &Level, args: &Args, key: &str) -> Result<Vec<ObjectId>, String> {
    let ids: Vec<String> = typed(args, key)?.unwrap_or_default();
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let objects = named_in(level, &ids).map_err(|why| format!("{key}: {why}"))?;
    Ok(objects.iter().map(|object| object.id().clone()).collect())
}

pub(crate) fn plain_args(args: &Args) -> Result<(Shading, Args), String> {
    let name: Option<String> = typed(args, VIEW_MODE)?;
    let shading = match name.as_deref() {
        None => Shading::default(),
        Some(name) => Shading::named(name).ok_or_else(|| {
            format!(
                "unknown view_mode {name:?}; expected one of {}",
                shading_names().join(", ")
            )
        })?,
    };
    let mut plain = args.clone();
    plain.retain(|key, _| !KEYS.contains(&key.as_str()));
    if name.is_some() {
        plain.insert(VIEW_MODE.to_string(), json!(shading.view_mode().name()));
    }
    Ok((shading, plain))
}

impl Looking {
    pub fn from(level: &Level, args: &Args, shading: Shading) -> Result<Looking, String> {
        let names: Vec<String> = typed(args, "outlines")?.unwrap_or_default();
        let outlines = names.iter().map(|name| Outlined::named(name));
        let look_at = ids_from(level, args, "look_at")?;
        let placed = PLACED.iter().find(|key| args.contains_key(**key));
        if let (false, Some(key)) = (look_at.is_empty(), placed) {
            return Err(format!("give look_at or {key}, not both"));
        }
        let culled_from: Option<String> = typed(args, "culled_from")?;
        let culled_from = match culled_from.map(|it| it.parse::<Camera>()).transpose()? {
            None => None,
            Some(_) if shading != Shading::Culling => {
                return Err("culled_from goes with view_mode \"culling\"".to_string());
            }
            Some(Camera::Perspective(camera)) => Some(camera),
            Some(Camera::Top(_)) => {
                return Err("culled_from needs a perspective camera".to_string());
            }
        };
        Ok(Looking {
            shading,
            outlines: outlines.collect::<Result<_, _>>()?,
            hide: ids_from(level, args, "hide")?.into_iter().collect(),
            look_at,
            culled_from,
        })
    }

    pub fn without_hidden<'a>(&'a self, source: Source<'a>) -> Source<'a> {
        Source {
            hidden: &self.hide,
            ..source
        }
    }

    pub fn facing(
        &self,
        source: Source,
        shot: &Shot,
        asked: &PerspectiveCamera,
    ) -> Option<Result<PerspectiveCamera, String>> {
        if self.look_at.is_empty() {
            return None;
        }
        let others = source.level.objects().map(Object::id);
        let others = others.filter(|id| !self.look_at.contains(id));
        let others: BTreeSet<ObjectId> = others.cloned().collect();
        let mut chosen = self.look_at.iter().filter_map(|id| source.level.object(id));
        let closest = if chosen.any(|object| corners(object, source).is_some()) {
            SHAPE_FROM_CM
        } else {
            PLACE_FROM_CM
        };
        let wanted = Source {
            hidden: &others,
            ..source
        };
        let size = [shot.width, shot.height];
        let lens = Lens::framing(wanted, asked.rotation, asked.fov, size, closest);
        Some(lens.map(|lens| lens.camera))
    }

    pub fn drawn(&self, source: Source, assets: &Path) -> Drawn {
        let mut drawn = Drawn {
            legend: self.shading.legend(),
            ..Drawn::default()
        };
        let has = |outlined| self.outlines.contains(&outlined);
        if has(Outlined::Collision) {
            match Folder::open(assets) {
                Ok(folder) => {
                    let solid = outline(source.level, source.kinds, &folder);
                    drawn.lines.push(solid.lines);
                    let left_out = solid.left_out.into_iter();
                    let told = left_out.map(|it| format!("not outlined as solid: {it}"));
                    drawn.warnings.extend(told);
                }
                Err(error) => drawn.warnings.push(error.to_string()),
            }
            drawn.says(SOLID, "Solid");
        }
        if has(Outlined::Triggers) {
            drawn.lines.push(volumes(source));
            drawn.says(TRIGGER, "Areas and triggers");
        }
        if has(Outlined::Senses) {
            drawn.lines.extend(senses(source));
            drawn.says(SEES_LIT, "Sees a player in the light");
            drawn.says(SEES_DARK, "Sees a player in the dark");
            drawn.says(HEARS, "Hears the loudest noise");
            drawn.says(CATCHES, "Catches");
        }
        drawn
    }

    pub fn capture(&self, view: &LevelView, shot: &Shot, drawn: &Drawn) -> Result<Looked, String> {
        let scene = view.scene();
        let is_plain = matches!(
            self.shading,
            Shading::Lit | Shading::Unlit | Shading::Wireframe
        );
        if is_plain && drawn.lines.is_empty() {
            let capture = shot::capture_scene(scene, shot)?;
            return Ok(Looked {
                capture,
                cost: None,
            });
        }
        let renderer = shot::renderer()?;
        let camera = shot.view.perspective(&scene.camera)?;
        let seen_from = self.culled_from.unwrap_or(camera);
        let size = (shot.width, shot.height);
        let painted = self.shading.painted(scene, &seen_from, size);
        let mut target = renderer.offscreen(shot.width, shot.height)?;
        renderer.draw3(
            &mut target,
            painted.as_ref().unwrap_or(scene),
            &camera,
            self.shading.view_mode(),
            &shot.display,
            &[],
        )?;
        let mut inspector = Inspector::new(renderer.graphics());
        let mut cost = None;
        match self.shading {
            Shading::Cost => {
                cost = measured(renderer, view, &camera, size)?;
                inspector.layers(&target, scene, &camera);
            }
            Shading::LitWireframe => inspector.edges(&target, scene, &camera, EDGES),
            _ => {}
        }
        inspector.lines(&target, scene, &camera, &drawn.lines);
        let image = renderer.read_offscreen(&target)?;
        let capture = shot::captured_scene(renderer, image, scene, camera, shot)?;
        Ok(Looked { capture, cost })
    }

    pub fn describe(&self, looked: &Looked, drawn: &Drawn, structured: &mut Value) {
        structured[VIEW_MODE] = json!(self.shading.name());
        let legend = drawn.legend.iter();
        let legend = legend.map(|(color, means)| json!({ "color": color, "means": means }));
        structured["legend"] = legend.collect();
        if self.shading == Shading::Cost {
            structured["milliseconds"] = looked.cost.map_or(Value::Null, |cost| {
                let spent = Effect::ALL.map(|effect| {
                    let time = json!(cost.milliseconds(effect));
                    (effect.name().to_string(), time)
                });
                Value::Object(spent.into_iter().collect())
            });
        }
    }
}

impl Drawn {
    fn says(&mut self, [red, green, blue, _]: [u8; 4], words: &str) {
        self.legend.push(([red, green, blue], words.to_string()));
    }
}

fn measured(
    renderer: &Renderer,
    view: &LevelView,
    camera: &PerspectiveCamera,
    (width, height): (u32, u32),
) -> Result<Option<EffectCost>, String> {
    let mut timed = renderer.offscreen(width, height)?;
    renderer.time_effects(&mut timed)?;
    let display = Display::default();
    renderer.draw3(
        &mut timed,
        view.scene(),
        camera,
        ViewMode::Lit,
        &display,
        &[],
    )?;
    Ok(timed.cost().effects)
}
