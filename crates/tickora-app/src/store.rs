use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::str::FromStr;

use tickora_core::save::file::write_beside_without_waiting;

pub trait Stored: Default {
    fn to_text(&self) -> String;

    fn read(&mut self, name: &str, value: &str) -> bool;

    fn fill_in(&mut self, _was_read: &[&str]) {}

    fn parse(text: &str) -> (Self, Vec<String>) {
        let mut settings = Self::default();
        let mut messages = Vec::new();
        let mut was_read = Vec::new();
        for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
            let read = line
                .split_once('=')
                .filter(|(name, value)| settings.read(name.trim(), value.trim()));
            match read {
                Some((name, _)) => was_read.push(name.trim()),
                None => messages.push(format!("settings: ignored the line {line:?}")),
            }
        }
        settings.fill_in(&was_read);
        (settings, messages)
    }
}

pub fn load<S: Stored>(path: &Path) -> (S, Vec<String>) {
    let shown = path.display();
    match fs::read_to_string(path) {
        Ok(text) => S::parse(&text),
        Err(error) if error.kind() == ErrorKind::NotFound => (
            S::default(),
            vec![format!("settings: no {shown} yet, using the defaults")],
        ),
        Err(error) => (
            S::default(),
            vec![format!(
                "settings: cannot read {shown}, using the defaults: {error}"
            )],
        ),
    }
}

pub fn save(path: &Path, settings: &impl Stored) -> Result<(), String> {
    path.parent()
        .map_or(Ok(()), fs::create_dir_all)
        .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    write_beside_without_waiting(path, settings.to_text().as_bytes())
}

pub fn within<T: FromStr + PartialOrd>(text: &str, low: T, high: T, into: &mut T) -> bool {
    let found = text
        .parse::<T>()
        .ok()
        .filter(|value| *value >= low && *value <= high);
    found.map(|value| *into = value).is_some()
}

pub fn listed<T: FromStr + PartialEq + Copy>(text: &str, values: &[T], into: &mut T) -> bool {
    let found = text.parse().ok().filter(|value| values.contains(value));
    found.map(|value| *into = value).is_some()
}

pub fn flag(text: &str, into: &mut bool) -> bool {
    text.parse().map(|value| *into = value).is_ok()
}

pub fn turned<T: Copy + PartialEq>(values: &[T], current: T, direction: i32) -> T {
    let at = values.iter().position(|&value| value == current);
    let next = at.map_or(0, |at| at as i32 + direction);
    values[next.rem_euclid(values.len() as i32) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    struct Few {
        volume: u32,
        limit: u32,
        inverted: bool,
    }

    impl Stored for Few {
        fn to_text(&self) -> String {
            format!(
                "volume={}\nlimit={}\ninverted={}\n",
                self.volume, self.limit, self.inverted
            )
        }

        fn read(&mut self, name: &str, value: &str) -> bool {
            match name {
                "volume" => within(value, 0, 10, &mut self.volume),
                "limit" => listed(value, &[0, 30, 60], &mut self.limit),
                "inverted" => flag(value, &mut self.inverted),
                _ => false,
            }
        }
    }

    #[test]
    fn any_settings_round_trip_and_bad_lines_keep_the_default() {
        let directory =
            std::env::temp_dir().join(format!("tickora-app-store-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        let path = directory.join("deep").join("settings.txt");
        assert_eq!(load::<Few>(&path).1.len(), 1);
        let few = Few {
            volume: 4,
            limit: 60,
            inverted: true,
        };
        save(&path, &few).unwrap();
        assert_eq!(load(&path), (few, Vec::new()));
        fs::write(&path, "volume=11\nlimit=31\ninverted=true\nodd\n").unwrap();
        let (read, messages) = load::<Few>(&path);
        assert_eq!(
            read,
            Few {
                inverted: true,
                ..Few::default()
            }
        );
        assert_eq!(messages.len(), 3);
        fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn turning_wraps_and_an_unknown_value_starts_at_the_first() {
        assert_eq!(turned(&[1, 2, 3], 3, 1), 1);
        assert_eq!(turned(&[1, 2, 3], 1, -1), 3);
        assert_eq!(turned(&[1, 2, 3], 9, 1), 1);
    }
}
