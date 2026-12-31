use crate::surface::{
    GLASS_CLEAR, GLASS_ROUGH, LAYERS, MOST_BUMPS, MOST_GLOW_STRENGTH, MOST_REPEATS, SMOOTHNESS,
    is_known_member,
};

pub const LEAST_REPEATS: f64 = 0.01;
pub const MOST_CELLS: u32 = 64;
const MOST_POOLS: f64 = 4.0;
const NUMBERS: [&str; 5] = ["solid", "cut_out", "decal", GLASS, MIRROR];
const SURFACES: [&str; 4] = ["solid", "cut_out", GLASS, MIRROR];
const GLASS: &str = "glass";
const MIRROR: &str = "mirror";
const LAYERED: [&str; 1] = ["layers"];
const STAIN: [&str; 1] = ["decal"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Takes {
    Number { least: f64, most: f64 },
    Count { least: u32, most: u32 },
    Colour,
    Choice(&'static [&'static str]),
    Picture,
    Material,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Usual {
    Nothing,
    Number(f64),
    Colour([f64; 3]),
    Word(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Member {
    pub name: &'static str,
    pub part: Option<usize>,
    pub label: &'static str,
    pub group: &'static str,
    pub takes: Takes,
    pub usual: Usual,
    pub drawn: &'static [&'static str],
    pub help: &'static str,
}

const SURFACE: &str = "Surface";
const PICTURES: &str = "Pictures";
const GLOW: &str = "Glow";
const HOLES: &str = "Holes";
const IN_LAYERS: &str = "Layers";
const AS_A_STAIN: &str = "Stain";
const AS_GLASS: &str = "Glass";

const fn number(name: &'static str, label: &'static str, most: f64, usual: f64) -> Member {
    Member {
        name,
        part: None,
        label,
        group: SURFACE,
        takes: Takes::Number { least: 0.0, most },
        usual: Usual::Number(usual),
        drawn: &NUMBERS,
        help: "",
    }
}

const fn picture(name: &'static str, label: &'static str) -> Member {
    Member {
        group: PICTURES,
        takes: Takes::Picture,
        usual: Usual::Nothing,
        ..number(name, label, 1.0, 0.0)
    }
}

const fn layer(part: usize, label: &'static str) -> Member {
    Member {
        part: Some(part),
        group: IN_LAYERS,
        takes: Takes::Material,
        usual: Usual::Nothing,
        drawn: &LAYERED,
        help: "The material shown where the corners of the mesh are painted in this colour",
        ..number("layers", label, 1.0, 0.0)
    }
}

const fn repeats(part: usize, label: &'static str) -> Member {
    Member {
        part: Some(part),
        group: IN_LAYERS,
        takes: Takes::Number {
            least: LEAST_REPEATS,
            most: MOST_REPEATS,
        },
        drawn: &LAYERED,
        help: "How often the pictures of this layer repeat on the mesh",
        ..number("repeats", label, 1.0, 1.0)
    }
}

const fn cells(part: usize, label: &'static str) -> Member {
    Member {
        part: Some(part),
        group: AS_A_STAIN,
        takes: Takes::Count {
            least: 1,
            most: MOST_CELLS,
        },
        drawn: &STAIN,
        help: "How many stains the picture holds side by side",
        ..number("cells", label, 1.0, 1.0)
    }
}

const MEMBERS: [Member; 32] = [
    Member {
        takes: Takes::Choice(&["solid", "cut_out", "layers", "decal", GLASS, MIRROR]),
        usual: Usual::Word("solid"),
        drawn: &[],
        help: "Solid; cut out, with holes where the colour picture is clear; three layers mixed by the colours painted on the mesh; a stain laid on other surfaces; glass that shows what is behind it; or a mirror, on a flat side",
        ..number("drawn", "Drawn As", 1.0, 0.0)
    },
    Member {
        takes: Takes::Colour,
        usual: Usual::Colour([1.0; 3]),
        help: "Multiplies the colour picture; white leaves it as it is",
        ..number("color", "Color", 1.0, 0.0)
    },
    Member {
        drawn: &["solid", "cut_out", "decal"],
        help: "0 is anything that is not metal, 1 is bare metal",
        ..number("metal", "Metal", 1.0, 0.0)
    },
    Member {
        help: "0 is polished, 1 is chalk",
        ..number("rough", "Roughness", 1.0, 0.8)
    },
    Member {
        help: "Highlight of what is not metal; 0.5 is the usual one",
        ..number("shine", "Shine", 1.0, 0.5)
    },
    Member {
        drawn: &SURFACES,
        help: "How much the colours painted on the corners of the mesh count",
        ..number("paint", "Painted Colors", 1.0, 1.0)
    },
    Member {
        help: "Colour, and where it is clear for holes and stains. Without one, the picture in textures with the name of the material is used, or the model's own",
        ..picture("color_picture", "Color Picture")
    },
    Member {
        help: "Shaded corners in red, roughness in green, metal in blue. Green and blue multiply the two numbers",
        ..picture("surface_picture", "Surface Picture")
    },
    Member {
        group: PICTURES,
        help: "How much the red of the surface picture darkens the light of the room",
        ..number("corners", "Dark Corners", 1.0, 1.0)
    },
    Member {
        help: "A normal map: bumps that catch the light",
        ..picture("bumps_picture", "Bumps Picture")
    },
    Member {
        group: PICTURES,
        help: "How strong the bumps are where this material is a stain or a layer of another. Drawn alone they are always at 1",
        ..number("bumps", "Bumps", MOST_BUMPS, 1.0)
    },
    Member {
        group: GLOW,
        takes: Takes::Colour,
        usual: Usual::Colour([0.0; 3]),
        help: "Light it gives off to the eye; it does not light the room. White when there is a glow picture",
        ..number("glow", "Glow", 1.0, 0.0)
    },
    Member {
        group: GLOW,
        help: "Multiplies the glow",
        ..number("glow_strength", "Glow Strength", MOST_GLOW_STRENGTH, 1.0)
    },
    Member {
        group: GLOW,
        help: "Where it glows",
        ..picture("glow_picture", "Glow Picture")
    },
    Member {
        group: HOLES,
        drawn: &["cut_out"],
        help: "Where the colour picture is less solid than this, there is a hole",
        ..number("cut_at", "Cut At", 1.0, 0.5)
    },
    Member {
        group: AS_GLASS,
        drawn: &[GLASS, MIRROR],
        help: "How much is seen through each side of it, or in it when it is a mirror; 0 shows only its dirt. Where the colour picture is clear, the glass is clean",
        ..number("clear", "Clear", 1.0, GLASS_CLEAR)
    },
    Member {
        group: AS_GLASS,
        drawn: &[GLASS],
        help: "How far its bumps and its curve shift what is behind it",
        ..number("bend", "Bend", 1.0, 0.0)
    },
    layer(0, "Red Layer"),
    layer(1, "Green Layer"),
    layer(2, "Blue Layer"),
    Member {
        group: IN_LAYERS,
        drawn: &LAYERED,
        help: "How wide the layers fade into each other; 0 is a hard edge",
        ..number("smoothness", "Smoothness", 1.0, SMOOTHNESS as f64)
    },
    repeats(0, "Red Repeats"),
    repeats(1, "Green Repeats"),
    repeats(2, "Blue Repeats"),
    Member {
        group: IN_LAYERS,
        drawn: &LAYERED,
        help: "How much water stands in the low places of the third layer",
        ..number("pools", "Pools", MOST_POOLS, 0.0)
    },
    Member {
        drawn: &["solid", "cut_out", "layers"],
        help: "How much of the room is mirrored in it",
        ..number("mirror", "Mirror", 1.0, 0.0)
    },
    Member {
        group: AS_A_STAIN,
        takes: Takes::Choice(&["darkens", "covers"]),
        usual: Usual::Word("darkens"),
        drawn: &STAIN,
        help: "Darkens what is under it, as soot does, or covers it, as paint does",
        ..number("paints", "Paints", 1.0, 0.0)
    },
    Member {
        group: AS_A_STAIN,
        drawn: &STAIN,
        help: "How much of the wall it hides",
        ..number("opacity", "Opacity", 1.0, 1.0)
    },
    cells(0, "Columns"),
    cells(1, "Rows"),
    Member {
        drawn: &[],
        help: "",
        ..number("format", "", 1.0, 0.0)
    },
    Member {
        drawn: &[],
        help: "",
        ..number("version", "", 1.0, 0.0)
    },
];

pub fn members() -> impl Iterator<Item = &'static Member> {
    MEMBERS
        .iter()
        .filter(|member| !member.label.is_empty() && is_known_member(member.name))
}

pub fn is_described(name: &str) -> bool {
    MEMBERS.iter().any(|member| member.name == name)
}

impl Member {
    pub fn key(&self) -> String {
        match self.part {
            Some(part) => format!("{}.{part}", self.name),
            None => self.name.to_string(),
        }
    }

    pub fn of_key(key: &str) -> Option<&'static Member> {
        members().find(|member| member.key() == key)
    }

    pub fn parts(&self) -> usize {
        match (self.part, self.name) {
            (None, _) => 1,
            (Some(_), "cells") => 2,
            (Some(_), _) => LAYERS,
        }
    }

    pub fn usual_in(&self, drawn: &str) -> Usual {
        match (self.name, drawn) {
            ("rough", GLASS | MIRROR) => Usual::Number(GLASS_ROUGH),
            _ => self.usual,
        }
    }

    pub fn is_seen(&self, drawn: &str) -> bool {
        self.drawn.is_empty() || self.drawn.contains(&drawn)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surface::{KEPT_MEMBERS, MaterialFile, known_members};

    fn file(member: &str) -> String {
        format!("{{\"format\":\"tickora-material\",\"version\":0,{member}}}")
    }

    #[test]
    fn everything_a_file_can_hold_is_described_or_only_kept() {
        for name in known_members() {
            let told = is_described(name) || KEPT_MEMBERS.contains(&name);
            assert!(told, "{name} needs a line in MEMBERS");
        }
        for name in [
            "drawn", "rough", "cut_at", "layers", "cells", "clear", "bend",
        ] {
            assert!(members().any(|member| member.name == name), "{name}");
        }
    }

    #[test]
    fn the_reader_takes_both_ends_of_every_number_and_nothing_beyond() {
        for member in members().filter(|member| member.part.is_none()) {
            let Takes::Number { least, most } = member.takes else {
                continue;
            };
            let read = |number: f64| {
                let own = format!("\"{}\":{number}", member.name);
                MaterialFile::parse(&file(&format!("\"drawn\":\"decal\",{own}")))
            };
            assert!(read(least).is_ok(), "{}", member.name);
            assert!(read(most).is_ok(), "{}", member.name);
            assert!(read(most + 0.5).is_err(), "{}", member.name);
        }
    }

    #[test]
    fn what_is_usual_is_what_the_reader_takes_when_nothing_is_said() {
        let rough = Member::of_key("rough").unwrap();
        for drawn in ["solid", GLASS, MIRROR] {
            let read = MaterialFile::parse(&file(&format!("\"drawn\":\"{drawn}\",\"shine\":0.5")));
            let read = f64::from(read.unwrap().material().rough);
            let Usual::Number(usual) = rough.usual_in(drawn) else {
                panic!("a roughness is a number");
            };
            assert!((read - usual).abs() < 1e-6, "{drawn}: {read} and {usual}");
        }
    }

    #[test]
    fn every_key_leads_back_to_its_line() {
        for member in members() {
            assert_eq!(Member::of_key(&member.key()), Some(member));
        }
        assert_eq!(Member::of_key("layers"), None);
        assert_eq!(Member::of_key("layers.1").unwrap().label, "Green Layer");
    }
}
