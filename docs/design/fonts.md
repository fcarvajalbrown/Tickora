# Fonts, subtitles and text size

A game made with Tickora uses any TTF or OTF font, shows the words of its voices, and lets the player enlarge the text. No build step and no Python.

## A font

Put the file in `fonts/` of the game and name it in `tickora.json`:

```json
{
  "format": "tickora-project 0",
  "name": "The House",
  "font": "fonts/House.ttf"
}
```

- The font writes everything on screen: title, menus, notes, prompts, subtitles.
- A letter it does not have comes from the built-in font, on the same baseline. A letter that neither has is a `?`.
- A file that is missing or is no font is named in the terminal and in `log.txt`, and the built-in font is used.
- A letter in `languages/` that neither font has is named there too.
- A letter with its accent as a second character (`A` and U+030A) is not joined. Write the single character, `Å`.
- The package takes `.ttf`, `.otf` and `.txt` files of `fonts/` along, so the licence of the font can lie beside it.

## Subtitles and captions

A placed `sound` has two settings for them:

| Setting | Default | Meaning |
| --- | --- | --- |
| `subtitle` | empty | What the player reads while it plays |
| `speech` | yes | Whether somebody speaks. Off is a sound |

The text is shown only where the sound is heard, so within its `reach`. A sound that loops is read for its first 5 seconds. At most three are shown at once, speech first. The text is translated like any other: it stands on the left side of `languages/es.json`, and is named when its words are missing.

*Subtitles* in the settings has three values:

| Value | Shows |
| --- | --- |
| Off | Nothing |
| Speech (default) | What is said |
| Speech and sounds | Sounds too. Text that describes a sound appears only for a player who chose this |

Not covered: the `voice` of a note is not heard yet, and the sounds of doors, items and creatures carry no text.

## Text size

*Text size* in the settings goes from 100% to 160% in four steps, and works at once in menus, notes, prompts, messages and subtitles. The step moves up the 14 sizes the font is drawn in, so each one is visibly larger. 100% is the size from before.

- A page that would no longer fit takes the largest size that does, never smaller than 100%.
- The settings, the controls and long lists scroll, with a bar at the left. The mouse wheel moves them too.
- Every prompt, notice, message and subtitle has the same dark plate behind it, which grows with the text. White letters on it keep a contrast of at least 4.5 to 1 over any ground, and the dim ones of a notice 3 to 1.
- A note gets a wider sheet and scrolls. A long prompt or message takes several rows, and texts that would meet move apart.
- The title and other texts of one row still become smaller when they do not fit, as before.

At 3840x2160 the largest drawn size, 100 pixels, is already in use for the body text, so only the smaller texts grow there.

The coal mine has its own pages and does not have these settings. It looks as it did.

## How it works

`Font` (`font.rs`) has 14 faces, from 11 to 100 pixels. The built-in one is read from `type.bin`. A face of a font file is empty at first: the first time a letter is needed, `outlines.rs` draws its outline into coverage, and keeps it as the same rectangles the built-in font is made of. So the renderer did not change. The pictures of letters are kept until the program ends, and the same file is read once.

`Letters` is a font with a text size. `Canvas` carries it, and `Metrics` gives the sizes for it.

## What was looked at

| Where | What it does | Here |
| --- | --- | --- |
| HPL2, `cSDLFontData::CreateFromBitmapFile` | Bitmap fonts: a `.fnt` file with pictures, made with another tool | Not taken: it is the build step we want to lose |
| HPL2, `cSDLFontData::CreateFromFontFile` | Would read a TTF; its body is commented out and it returns false | |
| HPL2, `iFontData::GetLength` | A letter that is missing is skipped | The built-in font fills the gap |
| Amnesia, `cLuxBase` | Loads another font file when the game is in Chinese | One font for all languages; see the choices |
| HPL2, `iFontData::GetWordWrapRows` | Breaks a row at spaces, and between full-width Chinese letters | The second is a later job |
| Amnesia, `cLuxEffect_PlayVoice` | A voice carries a text, drawn in rows at the foot of the screen while it plays | Taken |
| Amnesia, `cLuxMessageHandler` | `ShowSubtitles`, on, and `ShowEffectSubtitles`, off | Taken, as one setting with three values |
| Amnesia, the options menu | No setting for the size of text was found | Ours |

| Library | What it is | Decision |
| --- | --- | --- |
| HarfBuzz with FreeType, C | The standard pair for shaping and drawing | Not taken: two C libraries to build on each system, where Rust versions exist |
| `skrifa`, from Google's fontations | Reads TTF and OTF, variable fonts too, and gives outlines | **Used.** It was already in our lock file through the editor, and shares its reader with `harfrust` |
| `ab_glyph_rasterizer` | Turns outlines into coverage; no dependencies | **Used**, already in the lock file |
| `ab_glyph`, `fontdue` | Read and draw, without shaping | `skrifa` does the reading and leads on to shaping |
| `swash` | Outlines, shaping and drawing in one | Would add a second reader beside the one the editor has |
| `cosmic-text` | Whole paragraphs with shaping, right to left and font search | More than the pages need today: it brings its own layout and cache. Worth another look when Arabic is built |
| `rustybuzz` | A port of HarfBuzz | Its repository is archived |
| `harfrust` | The port of HarfBuzz that is kept up | For the later job, already in the lock file |

Our own code is the outline to rectangles (`outlines.rs`, about 200 lines without tests), because no library makes the rectangles our overlay draws.

## Cost

Measured by `what_letters_cost` in `sizes.rs`, in release on a GitHub runner, for a full note at 1920x1080:

| Font | Text size | First time | Each frame after | Rectangles |
| --- | --- | --- | --- | --- |
| Built in | 100% | 0.67 ms | 0.19 ms | 44,750 |
| Built in | 160% | 0.21 ms | 0.15 ms | 33,468 |
| Inter | 100% | 0.59 ms | 0.13 ms | 20,486 |
| Inter | 160% | 0.84 ms | 0.13 ms | 19,472 |

- Reading the file takes 3.6 ms, once. A clean font makes half the rectangles of the built-in one, whose edges are rough.
- One picture of a letter takes about 2.4 kB on average over all sizes. All 1,113 letters of Inter up to U+04FF in all 14 sizes are 37 MB and 0.2 s; a game that uses 100 letters in 4 sizes keeps about 1 MB.
- The time of the graphics card is not measured. It draws the same kind of rectangles as before.

## What other scripts still need

| Script | Works | Missing |
| --- | --- | --- |
| Latin, Greek, Cyrillic | All of it, with single characters | Kerning |
| Chinese, Japanese | Letters are drawn when first needed, so a font with thousands costs only those in use | Rows break only at spaces: `wrapped` in `sheet.rs` has to break between two letters, and not before a closing mark. A font for one language, as a member of its file, because one font seldom has all |
| Korean | Rows break at spaces, as they should | A font for one language |
| Arabic, Hebrew | The letters | Joining (`harfrust`), and right to left (`unicode-bidi`). Both belong in `Face::placed`, the one place that puts letters one after the other: it would take glyph numbers and offsets from the shaper. Then `Drawn` keeps pictures by glyph number, and the menus start at the right |

These letters have many small parts, so many rectangles. If a full page of them costs too much, the overlay needs a texture of letters in place of rectangles.

## Choices left open for Felipe

Each is built as recommended.

| Choice | Options | Built, and why | Amnesia | To undo |
| --- | --- | --- | --- | --- |
| Which libraries | `skrifa` with `ab_glyph_rasterizer`; `cosmic-text`; `fontdue` | The first: nothing new in the lock file, and shaping can follow | Bitmap fonts | `outlines.rs` is the only file that knows them |
| How many fonts a game names | One; one for titles and one for text; one for each language | One, the simplest. The built-in font fills gaps | One, and another for Chinese | A member in the language file, given to `Chosen::with_font` |
| What *Subtitles* is at first | Speech; off | Speech | On, and off for sounds | `Subtitles::default` |
| How the setting looks | One with three values; two switches | One | Two switches | `Field::Subtitles` |
| What a loop shows | 5 seconds; all the time; nothing | 5 seconds, so no text stays on the screen | Loops carry no text | `TICKS_A_LOOP_IS_READ` in `sound.rs` of `tickora-objects` |
| What is behind words over the picture | A dark plate; only a shadow | A plate, for subtitles, prompts and messages alike, readable on a bright wall | Plain white letters | `BEHIND_WORDS` in `tickora-app/src/paint.rs` |
| The largest text | 160%; 200% | 160%: at 1280x720 larger letters leave three or four rows on a page | None found | `TEXT_SIZES` in `settings.rs` |
| Whether the mine gets it | Not now; now | Not now: its pictures must stay as they are | | |

