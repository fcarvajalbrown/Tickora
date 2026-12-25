#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    English,
    Spanish,
}

impl Language {
    pub const ALL: [Language; 2] = [Language::English, Language::Spanish];

    pub fn name(self) -> &'static str {
        match self {
            Language::English => "English",
            Language::Spanish => "Espa\u{f1}ol",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::Spanish => "es",
        }
    }

    pub fn from_code(code: &str) -> Option<Language> {
        Language::ALL
            .into_iter()
            .find(|language| language.code() == code)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Words {
    pub english: &'static str,
    pub spanish: &'static str,
}

impl Words {
    pub const fn new(english: &'static str, spanish: &'static str) -> Words {
        Words { english, spanish }
    }

    pub const fn same(both: &'static str) -> Words {
        Words::new(both, both)
    }

    pub fn within(self, language: Language) -> &'static str {
        match language {
            Language::English => self.english,
            Language::Spanish => self.spanish,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ending {
    pub title: Words,
    pub lines: [Words; 2],
}

pub const SHE_FELL: Ending = Ending {
    title: Words::new("THE MORNING IS YOURS", "LA MAÑANA ES TUYA"),
    lines: [
        Words::new(
            "She went down with the gangway, into the black water.",
            "Ella cayó con la pasarela, al agua negra.",
        ),
        Words::new(
            "Your lantern hangs on its hook. You did not hang it there.",
            "Tu lámpara cuelga de su gancho. Tú no la colgaste ahí.",
        ),
    ],
};

pub const SHE_FOLLOWED: Ending = Ending {
    title: Words::new("SHE CAME UP WITH YOU", "ELLA SUBIÓ CONTIGO"),
    lines: [
        Words::new(
            "You left her below, listening.",
            "La dejaste abajo, escuchando.",
        ),
        Words::new(
            "The halter is empty, and the tracks are still wet.",
            "El cabestro está vacío y las huellas siguen mojadas.",
        ),
    ],
};

impl Ending {
    pub fn of(beast_fell: bool) -> Ending {
        if beast_fell { SHE_FELL } else { SHE_FOLLOWED }
    }
}
