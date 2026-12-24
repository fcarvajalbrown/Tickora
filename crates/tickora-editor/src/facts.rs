use tickora_render::GraphicsDevice;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const COMMIT: &str = env!("TICKORA_COMMIT");
pub const RUST: &str = env!("TICKORA_RUST");
pub const MAKER: &str = "Felipe Carvajal, Br\u{f8}wn Marc\u{f3} Studios";
pub const REPOSITORY: &str = "https://github.com/fcarvajalbrown/Tickora";
pub const REPORT: &str = "https://github.com/fcarvajalbrown/Tickora/issues";
pub const LICENCE: &str =
    "GPL-3.0, or the small studio licence, or a paid one. LICENSING.md says which one fits.";
pub const LIBRARIES: &str = include_str!("libraries.txt");

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    pub card: String,
    pub driver: String,
    pub system: String,
}

fn or_unknown(text: String) -> String {
    let text = text.trim();
    if text.is_empty() {
        "unknown".to_string()
    } else {
        text.to_string()
    }
}

impl Facts {
    pub fn new(graphics: Option<&GraphicsDevice>) -> Facts {
        let card = graphics.map(|graphics| graphics.adapter().get_info());
        let system = os_info::get();
        Facts {
            card: or_unknown(
                card.as_ref()
                    .map_or_else(String::new, |card| card.name.clone()),
            ),
            driver: or_unknown(card.map_or_else(String::new, |card| {
                format!("{} {} ({})", card.driver, card.driver_info, card.backend)
            })),
            system: or_unknown(format!("{system}, {}", std::env::consts::ARCH)),
        }
    }

    pub fn lines(&self) -> [(&'static str, String); 6] {
        [
            ("Version", VERSION.to_string()),
            ("Commit", COMMIT.to_string()),
            ("Rust", RUST.to_string()),
            ("Graphics card", self.card.clone()),
            ("Driver", self.driver.clone()),
            ("System", self.system.clone()),
        ]
    }

    pub fn text(&self) -> String {
        let lines = self.lines().into_iter();
        let lines = lines.map(|(name, value)| format!("{name}: {value}\n"));
        std::iter::once("Tickora Editor\n".to_string())
            .chain(lines)
            .collect()
    }
}

pub fn libraries() -> impl Iterator<Item = (&'static str, &'static str)> {
    LIBRARIES.lines().filter_map(|line| line.split_once('|'))
}
