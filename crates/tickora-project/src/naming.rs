use tickora_core::path::AssetPath;

use crate::described::plain;
use crate::item_file::item_file;
use crate::meter_file::meter_file;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Named {
    Item,
    Meter,
}

impl Named {
    pub const ALL: [Named; 2] = [Named::Item, Named::Meter];

    pub fn word(self) -> &'static str {
        match self {
            Named::Item => "item",
            Named::Meter => "meter",
        }
    }

    pub fn by_word(word: &str) -> Option<Named> {
        Named::ALL.into_iter().find(|it| it.word() == word)
    }

    pub fn file(self, name: &str) -> Result<AssetPath, String> {
        AssetPath::new(&match self {
            Named::Item => item_file(name),
            Named::Meter => meter_file(name),
        })
    }

    pub fn new_file(self, name: &str) -> Result<AssetPath, String> {
        let name = plain(&format!("the name of the {}", self.word()), name)?;
        self.file(&name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_the_file_and_nothing_leads_out_of_the_folder() {
        for named in Named::ALL {
            assert_eq!(Named::by_word(named.word()), Some(named));
            for bad in ["", "Wet Rag", "../rag", "a/b"] {
                assert!(named.new_file(bad).is_err(), "{bad:?}");
            }
        }
        let file = Named::Item.new_file("wet_rag").unwrap();
        assert_eq!(file.as_str(), "items/wet_rag.item.json");
    }
}
