use serde_json::Value;

use super::mtl;
use super::words::Lines;

const MOST_LINKS: usize = 512;

pub fn links_of(ending: &str, bytes: &[u8]) -> Vec<String> {
    let mut links = match ending {
        "obj" => materials_of(bytes),
        "mtl" => pictures_of(bytes),
        "gltf" => files_of(bytes),
        _ => Vec::new(),
    };
    for link in &mut links {
        *link = link.replace('\\', "/");
        while let Some(rest) = link.strip_prefix("./") {
            *link = rest.to_string();
        }
    }
    links.sort();
    links.dedup();
    links.truncate(MOST_LINKS);
    links
}

fn materials_of(bytes: &[u8]) -> Vec<String> {
    let lines = Lines::of(bytes).map(|(_, line)| line);
    let named = lines.filter_map(|line| {
        let rest = line.trim_start().strip_prefix("mtllib")?;
        let name = rest.trim().trim_matches('"');
        (rest.starts_with(char::is_whitespace) && !name.is_empty()).then(|| name.to_string())
    });
    named.take(MOST_LINKS).collect()
}

fn pictures_of(bytes: &[u8]) -> Vec<String> {
    let looks = mtl::read(bytes).into_iter();
    let pictures = looks.flat_map(|(_, look)| {
        [
            look.color_picture,
            look.bumps_picture,
            look.glow_picture,
            look.holes_picture,
        ]
    });
    pictures.flatten().collect()
}

fn files_of(bytes: &[u8]) -> Vec<String> {
    let Ok(document) = serde_json::from_slice::<Value>(bytes) else {
        return Vec::new();
    };
    let named = ["buffers", "images"].into_iter().flat_map(|list| {
        let list = document[list].as_array();
        list.into_iter().flatten()
    });
    let named = named.filter_map(|one| one["uri"].as_str());
    let files = named.filter(|uri| !uri.starts_with("data:"));
    let files = files.filter_map(|uri| {
        let file = percent_encoding::percent_decode_str(uri).decode_utf8();
        file.ok().map(|file| file.into_owned())
    });
    files.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_a_model_needs_are_found_in_it() {
        let obj = b"mtllib .\\my wood.mtl\nmtllibs no\nf 1 2 3\n";
        assert_eq!(links_of("obj", obj), ["my wood.mtl"]);
        let mtl = b"newmtl a\nmap_Kd -s 1 1 1 a.png\nmap_Bump b.png\nnewmtl b\nmap_Kd a.png\n";
        assert_eq!(links_of("mtl", mtl), ["a.png", "b.png"]);
        let gltf = br#"{"buffers": [{"uri": "a%20b.bin"}, {"uri": "data:x"}], "images": [{"uri": "c.png"}, {}]}"#;
        assert_eq!(links_of("gltf", gltf), ["a b.bin", "c.png"]);
        assert!(links_of("gltf", b"[").is_empty() && links_of("glb", obj).is_empty());
    }
}
