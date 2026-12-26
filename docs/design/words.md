# Words in other languages

Every game made with Tickora can speak several languages without Rust. One language is one text file in `languages/`. The player chooses in Settings, the change shows at once, and it is kept in `settings.txt`.

## The file

`languages/es.json`:

```json
{
  "format": "tickora-words 0",
  "name": "Español",
  "words": {
    "Settings": "Ajustes",
    "take the {1}": "tomar: {1}",
    "take the door key": "tomar la llave de la puerta",
    "The key is in the dark corner.": "La llave está en el rincón oscuro."
  }
}
```

- The name of the file is the code of the language: small letters, digits and `_`, such as `pt_br`. `name` is what the settings show.
- On the left stands the text as the game has it: in the level, in the script inside `say("...")`, in an item, in `tickora.json`, or in the engine's menus. A note has one entry for each row.
- `{1}` stands for a part that changes. The longest text that fits wins, and a text without `{1}` comes before all of them. So one line covers "take the" for all things, and another gives one thing its right article.
- A game with one language shows no *Language* in its settings.
- A game is written in English unless `tickora.json` says `"language": "es"`. That language is then the first one, and its file gives the engine's own words.

## What is missing

A text without words is shown in the first language. The first language may have a file too; without one, the text itself is shown.

The list of what is missing, such as `languages/es.json has no words for "Do not stay there."`, is in three places:

| Where | What it knows |
| --- | --- |
| The warnings of the editor, read when the project is opened | Every text of levels, items, scripts and the title |
| The terminal and `log.txt`, when the game starts | The same, and the words of the engine and of the game's own screens |
| `log.txt`, while the game is played | A text that a script puts together, the first time it is shown |

A file that cannot be read and words that lost their `{1}` are named in the first two, and letters the font does not have in the second.

## The simulation knows no language

Prompts, messages and notes stay in the first language inside the simulation, in saves and in recordings. Only the window looks up the words, when it draws. A test plays the same walk in English and Spanish and compares the hashes. The pictures an agent takes through the tool server are in the first language.

## What was looked at

| Where | What it does | Here |
| --- | --- | --- |
| Amnesia, `cLanguageFile::AddFromFile` in HPL2 | One XML file for each language, with categories and named entries. An entry that is there already is not replaced | One file for each language. No categories: the text is the name |
| Amnesia, `cLuxBase::LoadLanguage` | Loads the chosen language, then the default one, "so only missing entries are filled in" | Taken: first the chosen language, then the first one |
| Amnesia, `cLanguageFile::Translate` | An entry that is in neither gives an empty text and a warning in the log | The warning is taken. The text is shown instead of nothing |
| Amnesia, when the language changes | Only at the start of the game, from its launcher | At once, in the settings |
| `fluent`, Rust | Names, plurals, genders, a file format of its own | Not taken: every text would need a name, and the maker a new format. It can stand behind `Words` later if plurals are needed |
| `gettext`, and `rust-i18n` | The original text as the key; words built into the program at compile time | The key is taken from gettext. Building the words in would need Rust for each change |

Our own code is about 260 lines without its tests in `crates/tickora-app/src/words.rs` and 260 in `crates/tickora-project/src/language_file.rs`.

## Choices left open for Felipe

Each is built as recommended.

| Choice | Options | Built, and why | Amnesia | To undo |
| --- | --- | --- | --- | --- |
| What names a text | The text itself; its place, such as `attic/note-42aa/title`, as `levels.md` planned; a name the maker invents | The text. One rule serves menus, scripts, items and notes, and a level can still be read. A corrected original is named as missing, so no old translation stays behind. The price: two equal texts cannot differ, and a corrected comma asks for the entry again | Names | A name works today: write `letter.old` in the level and give it words in `en.json` and `es.json`. Places need a lookup in `level.rs` of the game |
| Where the engine's words stand | In the game's file; in files of the engine | In the game's file, so a new language is one file and a maker can change any word. The price: a new word of the engine is missing in old games, and is named | Two files, one for the menus and one for the game | Load a second file in `project_languages` |
| The language of a first start | The first language; the one of the computer | The first one, as in the mine | The one its configuration names | `Chosen::language` in `settings.rs` |
| When it changes | At once; after a restart | At once | After a restart | `Chosen::turn` |
| The place of *Language* | Last in Settings; first | Last | In the launcher | The order of `SETTINGS` in the game's `src/screens.rs` |
| Who the Spanish speaks to | "tú"; "usted" | "tú", as in the mine | | `templates/starter/languages/es.json` |

## Later jobs

**Other letters.** The baked font, `crates/tickora-app/assets/type.bin`, has the letters of English and Spanish. `Face::has` tells which, and a missing one is drawn as `?`. What the font job needs:

- a font that is read at run time, and which font a language uses, as a new member of its file;
- Chinese, Japanese and Korean break lines without spaces: `wrapped` in `sheet.rs` breaks only at spaces;
- Arabic runs from right to left and joins its letters: `Face::width` and `Face::draw` place one letter after the other;
- `slot` and `captured` in `words.rs` work with any letters.

**Subtitles.** The words of a voice are texts like any other: the text of the line is the key, and `Words::of` gives its words when it is drawn. They belong in the level or in a file beside the sound, never in `languages/` alone, so that the first language is complete without a file. Then add the setting to `SHOWN_TO_THE_PLAYER` in `language_file.rs`, and a missing one is named like the rest. `voice` of a note is not heard yet and has no subtitle.

**Not built.** The editor has no table of words and reads the language files only when a project is opened. The labels of meters are not asked for, because the starter does not draw them. Plurals have no rule of their own.

**Not measured.** To list what is missing, a game with more than one language reads all its levels once more when it starts. A large game should measure it, and could then do it only in a debug build.
