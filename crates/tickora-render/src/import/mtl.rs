use super::words::{Lines, number, numbers};

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Look {
    pub color: Option<[f32; 3]>,
    pub glow: Option<[f32; 3]>,
    pub gloss: Option<f32>,
    pub rough: Option<f32>,
    pub metal: Option<f32>,
    pub clear: Option<f32>,
    pub color_picture: Option<String>,
    pub bumps_picture: Option<String>,
    pub bumps_strength: Option<f32>,
    pub glow_picture: Option<String>,
    pub holes_picture: Option<String>,
    pub unused: Vec<&'static str>,
}

fn is_option_with(word: &str) -> Option<(usize, usize)> {
    Some(match word {
        "-blendu" | "-blendv" | "-bm" | "-boost" | "-cc" | "-clamp" | "-imfchan" | "-texres"
        | "-type" => (1, 1),
        "-mm" => (2, 2),
        "-o" | "-s" | "-t" => (1, 3),
        _ => return None,
    })
}

fn first_word(text: &str) -> (&str, &str) {
    let text = text.trim_start();
    let end = text.find(char::is_whitespace).unwrap_or(text.len());
    text.split_at(end)
}

struct Picture {
    file: String,
    strength: Option<f32>,
    is_moved: bool,
}

fn picture(mut rest: &str) -> Option<Picture> {
    let mut strength = None;
    let mut is_moved = false;
    loop {
        let (word, after) = first_word(rest);
        let Some((least, most)) = is_option_with(word) else {
            break;
        };
        is_moved |= matches!(word, "-o" | "-s" | "-t");
        rest = after;
        for at in 0..most {
            let (value, after) = first_word(rest);
            if at >= least && number(value).is_none() {
                break;
            }
            if word == "-bm" {
                strength = number(value);
            }
            rest = after;
        }
    }
    let file = rest.trim().trim_matches('"').to_string();
    (!file.is_empty()).then_some(Picture {
        file,
        strength,
        is_moved,
    })
}

impl Look {
    fn unused(&mut self, what: &'static str) {
        if !self.unused.contains(&what) {
            self.unused.push(what);
        }
    }

    fn picture(&mut self, rest: &str) -> Option<Picture> {
        let picture = picture(rest)?;
        if picture.is_moved {
            self.unused("the size and shift of its pictures");
        }
        Some(picture)
    }

    fn take(&mut self, word: &str, rest: &str) {
        let one = || number(first_word(rest).0);
        let three = || {
            let found = numbers(rest);
            match found[..] {
                [red, green, blue, ..] => Some([red, green, blue]),
                [gray] => Some([gray; 3]),
                _ => None,
            }
        };
        match word {
            "kd" => self.color = three().or(self.color),
            "ke" => self.glow = three().or(self.glow),
            "ns" => self.gloss = one().or(self.gloss),
            "pr" => self.rough = one().or(self.rough),
            "pm" => self.metal = one().or(self.metal),
            "d" => self.clear = one().or(self.clear),
            "tr" => self.clear = one().map(|part| 1.0 - part).or(self.clear),
            "map_kd" => self.color_picture = self.picture(rest).map(|it| it.file),
            "map_ke" => self.glow_picture = self.picture(rest).map(|it| it.file),
            "map_d" => self.holes_picture = self.picture(rest).map(|it| it.file),
            "map_bump" | "bump" | "norm" | "map_kn" => {
                let found = self.picture(rest);
                self.bumps_strength = found.as_ref().and_then(|it| it.strength);
                self.bumps_picture = found.map(|it| it.file);
            }
            "map_pr" => self.unused("its picture of roughness"),
            "map_pm" | "refl" | "map_refl" => self.unused("its picture of metal"),
            "map_ks" | "map_ns" => self.unused("its picture of shine"),
            "disp" | "map_disp" => self.unused("its picture of height"),
            _ => {}
        }
    }
}

pub(super) fn read(bytes: &[u8]) -> Vec<(String, Look)> {
    let mut looks: Vec<(String, Look)> = Vec::new();
    for (_, line) in Lines::of(bytes) {
        let (word, rest) = first_word(&line);
        let word = word.to_ascii_lowercase();
        if word == "newmtl" {
            looks.push((rest.trim().to_string(), Look::default()));
        } else if let Some((_, look)) = looks.last_mut() {
            look.take(&word, rest);
        }
    }
    looks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_material_is_read_with_the_options_before_its_pictures() {
        let text = b"newmtl old wood\r\nKd 0.5 0.25 1\r\nmap_Kd -s 1 1 1 -o 0 0 my wood.png\r\nmap_Bump -bm 0.5 \"bumps.png\"\r\nd 0.5\nnewmtl b\nKd x\nTr 0.25\nmap_Pr r.png\n";
        let looks = read(text);
        let [(first, wood), (second, plain)] = &looks[..] else {
            panic!("{looks:?}");
        };
        assert_eq!((first.as_str(), second.as_str()), ("old wood", "b"));
        assert_eq!(wood.color, Some([0.5, 0.25, 1.0]));
        assert_eq!(wood.color_picture.as_deref(), Some("my wood.png"));
        assert_eq!(wood.bumps_picture.as_deref(), Some("bumps.png"));
        assert_eq!(
            (wood.bumps_strength, wood.clear, wood.unused.len()),
            (Some(0.5), Some(0.5), 1)
        );
        assert_eq!((plain.color, plain.clear), (None, Some(0.75)));
        assert_eq!(plain.unused, ["its picture of roughness"]);
    }
}
