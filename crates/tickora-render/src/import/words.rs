use std::borrow::Cow;

pub(super) struct Lines<'a> {
    rest: &'a [u8],
    line: usize,
}

impl<'a> Lines<'a> {
    pub fn of(bytes: &'a [u8]) -> Lines<'a> {
        Lines {
            rest: bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes),
            line: 0,
        }
    }

    fn one(&mut self) -> Option<&'a [u8]> {
        if self.rest.is_empty() {
            return None;
        }
        self.line += 1;
        let is_end = |byte: &u8| matches!(byte, b'\n' | b'\r');
        let end = self.rest.iter().position(is_end);
        let end = end.unwrap_or(self.rest.len());
        let (line, rest) = self.rest.split_at(end);
        let ending = if rest.starts_with(b"\r\n") { 2 } else { 1 };
        self.rest = rest.get(ending..).unwrap_or_default();
        Some(line)
    }
}

impl<'a> Iterator for Lines<'a> {
    type Item = (usize, Cow<'a, str>);

    fn next(&mut self) -> Option<Self::Item> {
        let first = self.one()?;
        let at = self.line;
        let Some(mut part) = first.trim_ascii_end().strip_suffix(b"\\") else {
            return Some((at, String::from_utf8_lossy(first)));
        };
        let mut whole = Vec::new();
        loop {
            whole.extend(part);
            whole.push(b' ');
            let Some(next) = self.one() else {
                break;
            };
            match next.trim_ascii_end().strip_suffix(b"\\") {
                Some(more) => part = more,
                None => {
                    whole.extend(next);
                    break;
                }
            }
        }
        Some((at, Cow::Owned(String::from_utf8_lossy(&whole).into_owned())))
    }
}

pub(super) fn number(word: &str) -> Option<f32> {
    let read = word.parse::<f32>().ok();
    let read = read.or_else(|| word.replacen(',', ".", 1).parse().ok());
    read.filter(|number| number.is_finite())
}

pub(super) fn numbers(text: &str) -> Vec<f32> {
    text.split_whitespace().map_while(number).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_end_is_read_and_a_line_can_go_on_in_the_next() {
        let lines = Lines::of(b"\xEF\xBB\xBFa\r\nb\rc\n\nf 1 \\\r\n2 \\\n3\nz\\");
        let found: Vec<(usize, String)> = lines
            .map(|(line, text)| (line, text.split_whitespace().collect::<Vec<_>>().join(" ")))
            .collect();
        let wanted = [
            (1, "a"),
            (2, "b"),
            (3, "c"),
            (4, ""),
            (5, "f 1 2 3"),
            (8, "z"),
        ];
        assert_eq!(found, wanted.map(|(line, text)| (line, text.to_string())));
    }

    #[test]
    fn a_number_is_read_in_every_usual_way_and_is_finite() {
        assert_eq!(numbers("1 -2.5e-1 +3 0,5 .5"), [1.0, -0.25, 3.0, 0.5, 0.5]);
        for bad in ["nan", "inf", "1e99", "", "x", "1.2.3"] {
            assert_eq!(number(bad), None, "{bad}");
        }
    }
}
