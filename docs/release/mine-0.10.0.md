# The first download: El Chiflón del Diablo, 0.10.0

Papers for the first public download of the coal mine. Felipe tags, releases and uploads. No command on this page was run while writing it.

`(C)` after a file means its line is counted on `origin/overnight/creatures` at 5135736, which has been merged since. All other lines are on `overnight/merge` at 91cd4cf, and may have moved. Choices still open are in `notes/overnight-decisions.md`, "The mine's first download".

## 1. What blocks the release

### No person has played or heard it

- Nobody has played the mine in its window (`ROADMAP.md`, 0.9.0). Bots and tests have played it, and its pictures were looked at.
- Nobody has played against or listened to the hunter (the Stooper), the bat-like Hide or the Mare (`notes/creatures.md`, "What each still needs" (C); `notes/run-state.md:28`).
- Nobody has played either ending (`notes/creatures.md:111` (C)).
- Nobody has tried the shutter in play (`notes/creatures.md:125` and `:136` (C)).
- Nobody has tried a real controller (`notes/run-state.md:41`).
- Nobody has run it on a GTX 1080 (`docs/design/creatures.md:241`).
- How long a person needs is unknown. The bots' times are not a person's.

### Ours to do, in this order

| # | What | Evidence |
| --- | --- | --- |
| 1 | **Done.** Build and test the last text changes and the pause screen at 320x240 | GitHub's run 52260258420, all jobs green; it runs `every_screen_stays_inside_every_frame_with_separate_targets` |
| 2 | **Done.** Run the debug tests on Windows and Linux with the shutter | the same run |
| 3 | **Done.** Audit and merge `overnight/creatures`: both endings, two languages, shutter, the mine's controller keys | `notes/run-state.md`, "Running" |
| 4 | **Done.** Let the dream be opened directly, for testing: `coal-mine.exe --start dream` | `starts` in `crates/coal-mine/src/play.rs` |
| 5 | Done: the frame time with the lantern out, as a beam and as a glow, in `docs/design/mine-speed.md` | `notes/creatures.md:133` (C) |
| 6 | **Done.** Run the package workflow for the first time | `.github/workflows/package.yml`; `ROADMAP.md`, 0.10.0 |
| 7 | **Done.** Replace the pictures of the old creature, which is no longer in the game | `assets/brand/press/screens/creature.jpg` and `creature-tunnel.jpg`, `specs/brand.json:39` and `:40` |
| 8 | **Done.** Bring the press fact sheet up to date: version, "one creature", the editor | `assets/brand/press/fact-sheet.md:7` and "Facts to check against" |
| 9 | **Done.** Fill the gaps in CHANGELOG "Unreleased": the three creatures, the dream, both endings, the two languages, the shutter, the mine's controller keys, saved games and skeletons had no entry | `CHANGELOG.md`, "Unreleased" |
| 10 | Move the version from 0.7.0 to 0.10.0, after Felipe's yes. The archive takes its name from it | `Cargo.toml:7`, `tools/package/package.py`, `package` |
| 11 | **Done.** The way for the new walls into the game and the zip, and a check that counts them | `docs/packaging.md`, "The kit of the coal mine" |
| 12 | **Done.** The first start: a picture at once, the whole screen, the language asked once, quality by the card | `docs/design/app-crate.md`, "Loading"; `CHANGELOG.md` |
| 13 | **Done.** The X and Alt+F4 ask in a run, and the first screen says that the game does not save | `close` in `crates/coal-mine/src/play.rs` |
| 14 | **Done.** The credits name every maker | `CREDITS` in `crates/coal-mine/src/screens.rs`, held against the lists by a test |
| 15 | After Felipe accepts the look: copy the accepted kit into `assets/gen/mine_kit`, bake its light, record the 14 stored pictures of the mine again, commit once | ADR 0028; `docs/design/mine-standard.md`, "Next step" |

Decided by Felipe: only the zip built on GitHub blocks 0.10.0. The crash folder, pack files, encryption and the copied engine are 0.27.0 in `ROADMAP.md`. The download has one program with the game's name, no `.com` beside the `.exe`, and a settings folder with the game's name; both are built (`docs/packaging.md`). Whether the tool server stays in the player's zip is a question of its own and still open. It goes to itch.io and GitHub, Windows first. It waits until the mine looks close to Amnesia: The Bunker (`ROADMAP.md`, 0.8.0).

### Only Felipe can do

1. Play the mine from the lamp room to an ending in the window, with headphones, once in each language.
2. Play with a real controller.
3. Settled: the settings folder carries the game's name, and there is one program.
4. Answer the open choices of this release.
5. Find five strangers, hand them the archive and watch or ask.
6. Find a person with a GTX 1080. `ROADMAP.md` wants it in 0.9.0 and at the latest before 0.16.0 ends, so it need not stop this release. Until then the page says the card is untried.
7. Record the clip, tag, release, upload and make the page public.

### What only a real window shows

For Felipe, ten minutes, with the Windows zip of a `package` run on GitHub. Everything here is tested without a window only. Before row 1 rename the folder `%LOCALAPPDATA%\El Chiflón del Diablo`, so that the game takes it for a first start.

| # | What he does | What would be wrong |
| --- | --- | --- |
| 1 | Double click `coal-mine.exe` and watch until the menu comes | A white or empty black window before the title, or a line under it that stands still so long that the game seems dead |
| 2 | Look at the whole screen at that first start | A small window, the wrong monitor, a blurred picture or a bar at an edge |
| 3 | Choose the language with the arrows and Enter, then close and start again; with the folder renamed anew, once with the mouse and once with a controller | A way that does not choose, or a question that comes again |
| 4 | Read the title screen in Spanish, as if for the first time | The line "Un juego corto. No se guarda." is overlooked, or stands in the way |
| 5 | In a run press Alt+F4 and answer No, then press it twice; in a window do the same with the X, and with "Close window" in the taskbar while the game is minimised | The game ends at the first press, the mouse stays caught, or the question stays unseen |
| 6 | Press Alt+Tab and come back, once while it loads and once in a run | It hangs, stays black, does not pause, or the mouse is lost |
| 7 | Open Credits in the menu | Rows that touch, are cut, or are too small to read |
| 8 | Once the new walls are in, start it again and count the seconds; about 12 are expected | The old walls, much longer than 12 seconds, or "not responding" in the title of the window |

## 2. From now to the uploaded file

Every command here is **not run**. Run them in Git Bash, from the repository's root. Steps 1 to 3 wait until Felipe stops playing. On Windows without the Visual Studio tools, put `bash tools/build/gnu-env.sh` in front of `cargo` and `python` commands that build.

### Ours

1. **Close the checks of the last branch,** in `work/trees/creatures`.
   ```
   bash tools/build/gnu-env.sh cargo test -p coal-mine -j 2
   bash tools/build/gnu-env.sh cargo test --workspace -j 2
   ```
   Worked when both end with no failure. Then the Linux check of the same crates with `tools/build/linux-check.sh`, as `notes/creatures.md` lists.
2. **Merge it and see GitHub green.**
   ```
   cd work/trees/merge
   git merge --no-ff origin/overnight/creatures
   git push origin overnight/merge
   git push origin overnight/merge:overnight/playable-mine
   gh run list --workflow ci.yml --branch overnight/playable-mine --limit 1
   ```
   GitHub tests `main` and `overnight/playable-mine`, not `overnight/merge`. Worked when all jobs say success.
3. **Make a build for Felipe to play.**
   ```
   bash tools/build/gnu-env.sh python -I tools/package/package.py crates/coal-mine -j 2 --out work/release/trial
   python -I tools/package/smoke.py work/release/trial/coal-mine-0.7.0-windows-x86_64.zip
   ```
   Worked when the first prints a file, its size and a sha256, and the second ends with `passed`. The name still says 0.7.0 because the version has not moved.

### Felipe

4. **Play it.** Unpack the zip, open `coal-mine.exe`, wear headphones. Then replay the session without a window:
   ```
   .\coal-mine --replay <name>.tkil
   ```
   Worked when an ending was reached and the last line of the replay says `match`. The names of the sessions are in the `sessions` folder of the game's data folder.
5. **Play it again with a controller and in Spanish** (Settings, Display, Language). Worked when no step needed the keyboard and no text was cut.
6. **Give the same zip to five strangers.** Ask each: did it start, where did you stop, did you know what to do, did you hear it before you saw it, how long did you play. Proposed limit: all five can start it, none crashes or gets stuck, and three find out by themselves how to call the lift.
7. **Say yes to the number and the open choices.**

### Ours, after that yes

8. **Repair what steps 4 to 6 found,** then repeat step 2.
9. **Move the version and close the changelog.** The number is in every file that the first command finds.
   ```
   git grep -l 'version = "0.7.0"' -- '*.toml' | xargs sed -i 's/version = "0\.7\.0"/version = "0.10.0"/'
   cargo metadata --format-version 1 --offline > /dev/null
   git grep -n 'version = "0.7.0"' -- '*.toml'
   git diff --stat
   ```
   Worked when the third command prints nothing and `git diff --stat` shows those files and `Cargo.lock`. Put section 6 of this page into `CHANGELOG.md` with its two link lines, bring `ROADMAP.md` in line, and commit as `chore(release): 0.10.0 the mine as a download`.
10. **Bring it to `main`** as in step 2, then `git push origin overnight/merge:main` once CI is green. Worked when CI on `main` is green for that commit.
11. **Build the archives on GitHub.** The workflow makes no tag and no release.
    ```
    gh workflow run package.yml --ref main
    gh run list --workflow package.yml --limit 1
    gh run watch <run id> --exit-status
    gh run download <run id> --dir work/release/0.10.0
    ```
    Worked when both build jobs and all three smoke jobs pass, and `work/release/0.10.0/games-Windows/coal-mine-0.10.0-windows-x86_64.zip` exists.
12. **Check the file that will go out.**
    ```
    python -I tools/package/smoke.py work/release/0.10.0/games-Windows/coal-mine-0.10.0-windows-x86_64.zip
    sha256sum work/release/0.10.0/games-Windows/coal-mine-0.10.0-windows-x86_64.zip
    git rev-parse --short=12 origin/main
    ```
    Worked when the smoke test ends with `passed` and `revision` in the zip's `package.json` equals the last line, with no `-changed` after it.
13. **Make the pictures and the page text final** (sections 3 and 4).

### Felipe, the release

14. **Open that zip once more on a PC that never had the game,** downloaded through a browser. It is not signed, so [Windows shows "Windows protected your PC"](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation) and the player has to choose "Run anyway". The same page says that Smart App Control on Windows 11 can block unsigned files. Worked when the game opens with sound.
15. **Tag.** Earlier versions have annotated tags with a message of this form.
    ```
    git tag -a v0.10.0 -m "0.10.0: the mine as a download" <commit of step 12>
    git push origin v0.10.0
    git ls-remote --tags origin v0.10.0
    ```
    Worked when the last command prints the tag.
16. **Make the page on itch.io.** Dashboard, "Create new game", the text of section 3, cover, pictures, clip, "No payments". A new page [starts private](https://itch.io/docs/creators/getting-started). Worked when "Save & view page" shows it.
17. **Upload.** In the browser, or with [butler](https://itch.io/docs/butler/pushing.html):
    ```
    butler login
    butler push work/release/0.10.0/games-Windows/coal-mine-0.10.0-windows-x86_64.zip <user>/<page>:windows --userversion 0.10.0
    ```
    Worked when the page lists the Windows file with version 0.10.0. The page itself is still private.
18. **Make the GitHub release as a draft, read it, publish it.** Save the 0.10.0 section of the changelog as `work/release/notes.md`, with each paragraph and each point on one unbroken line.
    ```
    gh release create v0.10.0 --verify-tag --draft --prerelease --title "0.10.0: the mine as a download" --notes-file work/release/notes.md work/release/0.10.0/games-Windows/coal-mine-0.10.0-windows-x86_64.zip
    gh release view v0.10.0
    gh release edit v0.10.0 --draft=false
    ```
    Worked when the release page offers the zip.
19. **Set the itch.io page to Public.** Worked when a browser that is not signed in can download the file, the game opens, and `package.json` in it holds the revision from step 12. Do not compare the sha256 there: itch.io may pack the files again. GitHub's copy must have the same sha256.
20. **Link the page** from the README and the repository's website field. Worked when both links open it.

If a bad fault appears after the upload: set the page back to private, repair it, and release 0.10.1. Never replace the file behind 0.10.0.

## 3. The text of the page

A draft. Which writing pass runs over it is open, and nobody has checked it against a played game. Text in `[brackets]` depends on a step above and is taken out or filled in before publishing.

### English

**Title:** El Chiflón del Diablo

**Short line:** Go down a dark coal mine, start the generator and ring for the lift. Something down there hears you.

**Description:**

El Chiflón del Diablo is a short first-person horror game set in a coal mine.

You take a lamp and walk down. The way in falls shut behind you. The way out is a lift, and it needs power. Find cans of fuel, start the generator and ring for the cage. Without fuel you can still bring it down by hand, but that is slow and loud.

Something hunts you down there. It hears your steps, the crank of your lamp and the generator when it starts. It also feels light. Open the lamp's shutter and it glows all round, which helps you see the place and shows you from every side. Close it and you have a narrow beam that shows you only to what it lights. Or put the lamp out and stand still.

Some roofs are cracked, so do not run under them. A timber prop holds one up. Knock a prop out and the roof comes down.

The mine has two endings.

Things to know before you start:

- This is a demo and it does not save. If you leave, the run is lost. If you die in the mine, you start again from the lamp room. If you die in the last part, you start that part again.
- Menus, prompts and endings are in English or Spanish. The game asks at the first start, and Settings, Display changes it. The signs in the mine are in Spanish.
- Quality, brightness, volume and mouse speed are in the settings. The Engine tab shows the picture without light or as a wireframe.
- There is a real Chiflón del Diablo, in Lota, Chile. The tunnels and the story here are invented.

The game is made with Tickora, an engine that is still being built. Its visual editor is not ready yet, and this download does not have it. The code is at https://github.com/fcarvajalbrown/Tickora

If something breaks, write a comment here with what you were doing. The game also writes a file called log.txt in `%LOCALAPPDATA%\El Chiflón del Diablo`.

**Controls:**

| Keyboard and mouse | [Controller] | What it does |
| --- | --- | --- |
| W A S D | [Left stick] | Walk |
| Mouse | [Right stick] | Look |
| Shift | [LT] | Run, which is loud |
| F | [X] | Lamp on or off |
| Q or right mouse button | [LB] | Shutter: glow or beam |
| Hold R | [Hold Y] | Wind the lamp, which is loud |
| E | [A or RB] | Take, pour, start, stop, ring |
| Hold E | [Hold RB] | Turn a crank |
| Esc | [Menu] | Pause |

**What your PC needs:**

- Windows 10 or newer, 64-bit.
- A graphics card with a DirectX 12 driver.
- `[About 160 MB of free space. Measure again with the new walls.]`
- We want it to run on a GTX 1080. Nobody has tried it on one yet. The game picks its first quality by the kind of card. If it is slow, lower Quality or Resolution scale in the settings.

Unpack the whole zip, then open coal-mine.exe. Windows may say "Windows protected your PC", because the program is not signed. `[Choose "More info", then "Run anyway".]`

**Content warning:** Darkness and tight spaces. A creature that chases and kills you. Sudden scares and loud sounds. A starved horse. Falling, drowning and being crushed. Lights that flicker.

**Credits:**

- A game by Felipe Carvajal Brown, Brøwn Marcó Studios
- Engine: Tickora
- Recorded sounds: Joseph Sardin, BigSoundBank. Other sounds were made for the game
- Textures: Rob Tuytel, Rico Cilliers, Dario Barresi, colormass and Amal Kumar, from Poly Haven
- Stains: Joost Vanhoutte, Texture Ninja
- Models: Rajil Jose Macatangay, Rahul Chaudhary, Dennis Halbeck, Blemonade, Dylan Guzman and James Ray Cock, from Poly Haven, and MakeHuman
- Typeface: Special Elite, by Astigmatic
- Mixing: Keel

### Español de Chile

**Título:** El Chiflón del Diablo

**Frase corta:** Baja a una mina de carbón a oscuras, enciende el generador y llama a la jaula. Algo te escucha allá abajo.

**Descripción:**

El Chiflón del Diablo es un juego corto de terror en primera persona, dentro de una mina de carbón.

Tomas una lámpara y bajas. La entrada se derrumba detrás de ti. Para salir está la jaula, el ascensor de la mina, y necesita energía. Busca bidones de combustible, enciende el generador y llámala con la campana. Si no te queda combustible, igual puedes bajarla a mano, pero es lento y mete ruido.

Algo te caza ahí abajo. Escucha tus pasos, la cuerda de tu lámpara y el generador cuando parte. También siente la luz. Si abres la pantalla de la lámpara, alumbra todo alrededor: ves mejor el lugar, pero te ven de todos lados. Si la cierras, queda un haz angosto que solo te muestra a lo que alumbra. O puedes apagarla y quedarte quieto.

Hay techos agrietados, así que no corras debajo. Un puntal de madera los sostiene. Si botas el puntal, el techo se viene abajo.

La mina tiene dos finales.

Antes de empezar:

- Es una demo y no guarda la partida. Si sales, la pierdes. Si mueres en la mina, empiezas de nuevo en la lamparería. Si mueres en la última parte, vuelves al comienzo de esa parte.
- Los menús, avisos y finales están en español o inglés. El juego pregunta la primera vez, y después se cambia en Ajustes, Pantalla. Los letreros de la mina están en español.
- En los ajustes puedes cambiar la calidad, el brillo, el volumen y la velocidad del mouse. La pestaña Motor muestra la imagen sin luz o en alambre.
- El Chiflón del Diablo existe y está en Lota. Los túneles y la historia del juego son inventados.

El juego está hecho con Tickora, un motor que todavía se está construyendo. Su editor visual aún no está listo y no viene en esta descarga. El código está en https://github.com/fcarvajalbrown/Tickora

Si algo falla, deja un comentario aquí y cuenta qué estabas haciendo. El juego también escribe un archivo log.txt en `%LOCALAPPDATA%\El Chiflón del Diablo`.

**Controles:**

| Teclado y mouse | [Control] | Qué hace |
| --- | --- | --- |
| W A S D | [Palanca izquierda] | Caminar |
| Mouse | [Palanca derecha] | Mirar |
| Shift | [LT] | Correr, hace ruido |
| F | [X] | Encender o apagar la lámpara |
| Q o clic derecho | [LB] | Pantalla: halo o haz |
| Mantener R | [Mantener Y] | Dar cuerda a la lámpara, hace ruido |
| E | [A o RB] | Tomar, echar, encender, apagar, llamar |
| Mantener E | [Mantener RB] | Girar una manivela |
| Esc | [Menu] | Pausa |

**Qué necesita tu PC:**

- Windows 10 o más nuevo, de 64 bits.
- Una tarjeta gráfica con controlador DirectX 12.
- `[Unos 160 MB de espacio libre. Medir de nuevo con los muros nuevos.]`
- Queremos que funcione en una GTX 1080. Nadie la ha probado todavía en esa tarjeta. El juego elige la primera calidad según el tipo de tarjeta. Si anda lento, baja la calidad o la escala de resolución en los ajustes.

Descomprime el zip completo y abre coal-mine.exe. Puede que Windows avise que protegió tu PC, porque el programa no está firmado. `[Elige "Más información" y después "Ejecutar de todas formas".]`

**Advertencia de contenido:** Oscuridad y espacios estrechos. Una criatura que te persigue y te mata. Sustos repentinos y sonidos fuertes. Un caballo famélico. Caídas, ahogo y aplastamiento. Luces que parpadean.

**Créditos:**

- Un juego de Felipe Carvajal Brown, Brøwn Marcó Studios
- Motor: Tickora
- Sonidos grabados: Joseph Sardin, BigSoundBank. Los demás se hicieron para el juego
- Texturas: Rob Tuytel, Rico Cilliers, Dario Barresi, colormass y Amal Kumar, de Poly Haven
- Manchas: Joost Vanhoutte, Texture Ninja
- Modelos: Rajil Jose Macatangay, Rahul Chaudhary, Dennis Halbeck, Blemonade, Dylan Guzman y James Ray Cock, de Poly Haven, y MakeHuman
- Tipografía: Special Elite, de Astigmatic
- Mezcla: Keel

### Where each statement comes from

- Rules, falls, generator, crank, props: `docs/design/phase-9-playable-mine.md`, "Rules".
- What the hunter hears and feels, the last part and its restart: `docs/design/creatures.md` (C).
- Controls: `crates/coal-mine/src/screens.rs:29` and `input.rs` (C). Endings: `crates/tickora-mine/src/words.rs` (C).
- The question for the language: `Page::Language` in `crates/coal-mine/src/menu.rs`. The first quality: `fitting` in `graphics.rs`. Credits: `CREDITS` in `screens.rs` and `assets/gen/mine/CREDITS.md`.
- Needs: `tools/package/package.py`, `readme`. The place and what is invented: `docs/research/chiflon-plan.md:188`.
- The button names in Windows' warning were not all read in a source; read them off the screen in step 14.

## 4. Pictures and clip

itch.io asks for [three to five pictures and a cover of 630x500](https://itch.io/docs/creators/getting-started). Take all of them again at 1920x1080 from the build that goes out. No picture shows the Mare or an ending, so the last part stays a surprise.

| # | Picture | Why | What there is today |
| --- | --- | --- | --- |
| 1 | The beam finds the hunter at the end of a gallery | The whole game in one frame | `work/trees/creatures/work/shots/endings/shutter/corridor_lamp.png`, 1280x720. The best one; take it larger |
| 2 | The same gallery with the shutter open | Shows the choice between glow and beam | `corridor_glow.png` in the same folder, 1280x720 |
| 3 | The mouth of the mine with its painted sign | Says where you are | `assets/brand/press/screens/mine-mouth.jpg`, 1920x1080 |
| 4 | The hand reaching for the generator | Shows what you do | `assets/brand/press/screens/generator.jpg`, 1920x1080, with the lamp of today |
| 5 | A gallery with the lamps on | Shows what power gives you | `assets/brand/press/screens/gallery.jpg`, 1920x1080, with the lamp of today |

- **Cover and banner exist:** `assets/brand/promo/itch-cover.png` (630x500) and `itch-banner.png` (960x300). Both were looked at and show nothing that has left the game. Building them again takes in the new pictures.
- **The hunter close up:** `creature-tunnel.jpg` in the beam and `creature.jpg` in the glow, 1920x1080, posed. They can stand in for pictures 1 and 2 until those are taken larger.
- **Do not use** `starter-game.jpg`, which is another game.
- **For Tickora's own pages:** `engine-wireframe.jpg`. It names the graphics card it was drawn on, so take that line out of view first.

Commands, not run, after building the examples:

```
target/release/examples/mine_shot --out work/release/shots --size 1920x1080 corridor_beam <row> <column> <yaw> -4 lamp <monster row> <monster column>
target/release/examples/screens 1080 work/release/shots/en en
target/release/examples/screens 1080 work/release/shots/es es
```

The four numbers of picture 1 were not written down with it; its maker has to look them up or find the view again.

### The clip, 30 seconds

Real play with the game's own sound, no music laid over it, no text but the title.

| Seconds | What is seen |
| --- | --- |
| 0 to 4 | The lamp room: the hand takes a lamp and the door opens |
| 4 to 8 | Down the stair, and the way in falls shut |
| 8 to 13 | The glow in a gallery, then the shutter closes to a beam |
| 13 to 17 | Fuel goes in, the generator starts, the lamps come on |
| 17 to 23 | The beam finds the hunter far off. The lamp goes out. Steps are heard |
| 23 to 28 | The bell, the cage on its way, a run, a roof coming down |
| 28 to 30 | Black, then the title |

No clip exists, and no tool in the repository records one. Felipe records his own play with a screen recorder in step 5. The other way is a new tool that draws a saved session frame by frame and joins it with its sound; the engine can already replay a session, draw any tick and write the sound. Upload the clip to a video site and put its link in the page's field for a video. That field is known from users' posts only and was not seen.

## 5. Where to put it

**Recommended: itch.io first, with the same zip on GitHub Releases.** A player finds a page there with pictures, a warning, comments and one download button. Small horror games of this kind did the same. Nothing has to be paid, and updates go up with one command. GitHub Releases keeps the version beside its code and reaches the people who look at the engine, but its page is made for programmers.

| | itch.io | GitHub Releases | Steam |
| --- | --- | --- | --- |
| Fee | [None to publish](https://itch.io/docs/creators/faq). The share of a sale is [10% unless changed, from 0 to 100%](https://itch.io/docs/creators/payments); with ["No payments"](https://itch.io/docs/creators/pricing) there is no sale | None found on the page read | [100 USD for each app](https://partner.steamgames.com/doc/gettingstarted/appfee), given back after 1,000 USD of income |
| File size | [30 GB unpacked with butler](https://itch.io/docs/butler/pushing.html). The browser has a [lower limit without a number](https://itch.io/docs/creators/getting-started) | [Under 2 GiB a file, no limit on the total or on traffic](https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases) | Not looked up |
| Updates from the command line | [`butler push`](https://itch.io/docs/butler/pushing.html) | [`gh release create`](https://cli.github.com/manual/gh_release_create) | Not looked up |
| Catch | A form asks about generative AI; see the open choices | No page for players | [A demo hangs on a base game, and both page and build are reviewed](https://partner.steamgames.com/doc/store/application/demos). There is no base game yet |

The Windows archive of GitHub's run 52301794330, made from e2ea1dd7, is 115.92 MB and 158.81 MB unpacked, 81.42 of them the program for coding agents; the new walls are not in it. That is far below every limit. Game Jolt was looked at too: its limits and upload tool could not be confirmed, so it is left out.

What others did:

- **Frictional, 2006:** a small tech demo called Penumbra showed their engine. It was liked, and [became the full game Overture](https://en.wikipedia.org/wiki/Penumbra:_Overture). It was offered [on Frictional's own site](https://gog.com/forum/the_penumbra_collection/penumbra_demos). This is the closest case to the mine and Tickora.
- **Frictional, 2010:** a demo of Amnesia: The Dark Descent was out [five days before the game](http://worthplaying.com/article/2010/9/3/demo/76660-amnesia-the-dark-descent-demo-available-now/).
- **Frictional, 2023:** a demo of Amnesia: The Bunker came out [on Steam two weeks before the game](https://worthplaying.com/article/2023/5/23/news/137332-amnesia-the-bunker-playable-pc-demo-available-now/).
- **Fears to Fathom:** its first episode is [on itch.io at a price the player names](https://rayll.itch.io/fears-to-fathom), and the page sends players to the next episode on Steam.
- **How Fish Is Made,** by the makers of Mouthwashing: [a download on itch.io](https://kasuraga.itch.io/how-fish-is-made), also on Steam.

itch.io also asks to [mark only the systems the game was tested on](https://itch.io/docs/creators/quality-guidelines). That is why this page offers Windows alone at first.

## 6. The number and the changelog

0.10.0 follows 0.7.0. The versions 0.8.0 and 0.9.0 were never tagged. This one holds the finished part of their work, and their open steps move on. The middle number rises because features were added. The next repair is 0.10.1.

A draft for `CHANGELOG.md`, to go in at step 9 of section 2. It is shorter than "Unreleased" on purpose: it names what a player or a maker of games would notice. Internal steps stay in git. The date is added on the day of the release.

```markdown
## [0.10.0]

The first download: El Chiflón del Diablo, a short first-person horror game in a coal mine, made with Tickora. The engine also gained a starter game, physics, saved games, controllers and loading of your own models and sounds. An early visual editor is in the source code. It is not ready and not in the download.

### Added

For players:

- El Chiflón del Diablo for 64-bit Windows: take a lamp, go down, bring power to the lift and get out. No saved games in this demo; leaving a run asks first.
- A hunter that comes to noise and feels light, and learns from what you get away with.
- A small creature on the roof that startles you and puts your lamp out.
- A last part after the lift, with a different layout in each game, and two endings.
- A lamp to wind by hand, with a shutter: a glow all round or a narrow beam.
- A generator that burns limited fuel, a lift called with a bell, and a hand crank for when the fuel is gone.
- Cracked roofs that fall when you run under them, and timber props to hold them up or knock out.
- Menus, prompts and endings in English and Spanish.
- A first start that fills the screen, asks for your language and sets the quality by your card.
- Pictures as large as your screen, with a resolution scale.
- Settings for graphics, brightness, sound and mouse, and an engine page with unlit and wireframe views.
- Play with a controller.

For makers of games:

- `cargo run -p tickora-new -- <name>` writes a small horror game of your own, with a window, sound, tests and a tool server (`docs/making-a-game.md`).
- Your own models, pictures and sounds load from the game's folder: GLB, glTF, PNG, JPEG, WAV, OGG, MP3 and FLAC (`docs/design/own-files.md`).
- Physics with a walking player: steps, slopes, jumping, crouching and solid models (`docs/design/physics.md`). The game `rooms` shows it. The mine does not use it yet.
- Saved games in the starter (`docs/design/saving.md`).
- Controllers and a page on which the player changes every key, in the starter.
- Creatures with skeletons and blended movements, and parts for hunters, falling roofs, cranks and lifts in `tickora-play`.
- Normal maps, fog, bloom, film grain, contact shadows and softer lamp shadows, each with a switch.
- `tools/package/package.py` packs a game into one archive for Windows or Linux (`docs/packaging.md`).
- Bots that play a game many times and report wins, deaths and dead ends (`docs/playtests.md`).
- The tool server edits levels, saves sessions and draws the game's text over its pictures (`docs/mcp.md`).

### Changed

- Building Tickora needs Rust 1.96 or newer.
- A release build keeps settings and sessions in a folder with the game's name in the player's data folder. What older builds kept in `Tickora/<game>` is copied there once, and files in `work/` are still found.
- The mine and its tool server have programs of their own, `coal-mine` and `tickora-mine-mcp`.
- Sessions saved before this version do not replay to the same result.

### Fixed

- A game in a window no longer stops for a moment every 10 seconds to write its recording.
- Several renderers made at the same moment no longer corrupt memory.
- The first picture of a first-person game without arguments is what the player sees, not an empty view from above.

[Unreleased]: https://github.com/fcarvajalbrown/Tickora/compare/v0.10.0...HEAD
[0.10.0]: https://github.com/fcarvajalbrown/Tickora/compare/v0.7.0...v0.10.0
```

Before it goes in: "Play with a controller" stays only if step 5 passed, and the folder in "Changed" follows Felipe's answer to question 5.1.
