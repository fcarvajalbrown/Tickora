# Open questions for Felipe

Choices agents made without you, checked against the code. Within a section, the first ones are what people notice most or what costs most to change later. "Built" is what the code does today.

Where a choice lives on a branch that is not merged yet, the entry says so. "Log" means `notes/overnight-decisions.md`.

Left out, because you are being asked now: the lantern's beam or round light, the menu languages of the mine, saving in the mine, and the look of its creature.

## 1. The mine as a demo

### 1.0 Which creature hunts you in the mine?

**Answered by Felipe:** all three, for different purposes. The Hide is a small enemy, like a bat, that jumps out and startles. The others hunt with an AI like that of Alien: Isolation. The Mare is the final boss in a dreamlike ending, like the ending of Amnesia: The Bunker.

Pictures: `work/trees/creatures/work/creatures/creatures.png`. Open them in paint.net when asking.

- **a. The Blind Mare.** A starved pit horse. From afar it is only a horse. Weak: head-on it shows little more than a pale face.
- **b. The Stooper.** Tall, pale, no eyes, holding the roof timbers. Reads best in the dark. Weak: a familiar kind of monster.
- **c. The Hide.** A living skin that crawls on the roof. The strangest. Weak: looks like a bat when it crawls.
- **Built:** all three, behind a switch, on `overnight/creatures`. The game still shows the old one.
- **Recommended:** a. It belongs to a mine that had pit horses, and few games have it.
- **Source:** `notes/creatures.md` on that branch.

### 1.1 Calling the lift: may the player walk away while it comes?

You had asked for a 20 to 30 second wait at the lift. An agent changed it.

- **a. Ring and go.** Ring the bell, the cage takes about 14 seconds, and you can hide and come back.
- **b. Stay beside it.** 25 seconds of winding, and it stops if you leave. More tension, and harder.
- **Built:** a.
- **Recommended:** a. It gives a choice between hiding and waiting. The log says it made the mine easier; other numbers can win that back.
- **Source:** log, "Rules" and "Wave 2, package F: events".

### 1.2 Once the lift has arrived, does it need the generator to take you out?

You decided that the lift needs power. An agent made one exception.

- **a. No.** The power only brings the cage. After that you can leave in the dark.
- **b. Yes.** The generator must still run when you step in, so you may have to go back for fuel.
- **Built:** a.
- **Recommended:** a. Otherwise the last fuel can bring the lift and still leave you stuck, with no hint why.
- **Source:** log, "Wave 2, package F: events".

### 1.3 What happens when you run under a cracked roof?

- **a. It can kill.** A written warning and a groan come first. If you run, it falls 1.5 seconds later, and you die if you are still under it.
- **b. It only blocks the way.** Nobody dies, but the tunnel closes.
- **c. It can kill, with no written warning.** Only the groan and the sign on the wall tell you.
- **Built:** a.
- **Recommended:** a. The danger is real and the player was told, so the death feels fair.
- **Source:** log, "Wave 2, package F: events"; `docs/design/phase-9-playable-mine.md`, "Rules".

### 1.4 How often must the player wind the lantern?

- **a. Often.** 40 seconds of light, then about 4 seconds of noisy winding.
- **b. Seldom.** Two or three minutes of light. Calmer, and light stops being a worry.
- **Built:** a.
- **Recommended:** a, until you have played it. The noise of winding is one of the main risks, and no person has tried the number.
- **Source:** log, "Rules".

### 1.5 Is the yard above ground a safe place?

- **a. Safe, with a time limit.** The creature never comes up. After three and a half minutes the entrance falls and the run ends.
- **b. Safe for ever.** You can wait there as long as you like.
- **c. Not safe.** If you wait too long, the creature comes up.
- **Built:** a.
- **Recommended:** a. The yard teaches the controls in peace, and nobody can hide there for good. Option c needs new work for the creature above ground.
- **Source:** log, "Wave 0: the way in" and "Wave 2, package F: events".

### 1.6 Should chalk marks show the way to the lift?

- **a. Gallery numbers and arrows.** 49 marks point along the shortest way that avoids weak roofs.
- **b. Numbers only.** The player learns the map alone.
- **Built:** a.
- **Recommended:** a. It is a short demo, and a stranger who gets lost closes it.
- **Source:** log, "Dressing and lettering"; `docs/research/chiflon-plan.md`, "Open questions".

### 1.7 When is the story set, and does the game say so?

- **a. Loosely the time of Lillo's story, no year shown.** A winter morning before dawn, lanterns, no plastic helmets.
- **b. A year on the sign.** Clearer, but 1884 and 1976, the dates considered, clash with the older look and the mine's closing in 1997.
- **Built:** a.
- **Recommended:** a. Nothing in the game then claims to be a record of a real day.
- **Source:** log, "El Chiflón del Diablo plan"; `docs/research/chiflon-plan.md`, "Open questions".

### 1.8 Can the player use a falling roof against the creature?

- **a. It steps aside.** The rubble can block its way, but never hurts it.
- **b. It is stunned for some seconds.** A reward for a risky trick.
- **c. It dies.** Then the rest of the mine holds no danger.
- **Built:** a.
- **Recommended:** a for the demo. Option b is a good idea for the full game, but needs new balance runs.
- **Source:** log, "Wave 2, package F: events".

### 1.9 Does slow walking make a sound the creature can hear?

- **a. Yes, a small one,** heard from under 4 metres.
- **b. No.** You can walk right behind it for free.
- **Built:** a. Your brief did not ask for it.
- **Recommended:** a. Being close should feel dangerous.
- **Source:** log, "Design".

### 1.10 Should the player be able to widen the view?

- **a. No setting.** The angle of view is fixed.
- **b. A slider in the settings.** Many first-person games have one, and a narrow view makes some people sick.
- **Built:** a.
- **Recommended:** b. You want the demo to let the player switch things. The arms must be checked at wide angles.
- **Source:** log, "Menus, light and fog".

### 1.11 Which letters should menus and on-screen text use?

- **a. A worn typewriter, Special Elite.** It fits an old mine.
- **b. Barlow Condensed,** the letters of the Tickora logo. Cleaner and easier to read small.
- **c. The typewriter in the mine, a plain one in new games.** Each game keeps its own character.
- **Built:** a, and every new game gets the typewriter too.
- **Recommended:** c. The typewriter suits the mine, but would make every Tickora game look alike.
- **Source:** log, "Menus, light and fog" and "tickora-app".

### 1.12 How much must a new tool help before it stays in the mine?

You said a tool that does not help goes. The number was an agent's.

- **a. At least 3 more wins in 100 games** for one of the bots, or clearly fewer chases or dead ends.
- **b. Any gain the bots can measure.** More tools stay, some hardly noticed.
- **c. You decide after playing,** with the bots' numbers beside you.
- **Built:** a, as the written rule for the pickaxe, props and coal lumps. The hand crank stays in any case.
- **Recommended:** a. The rule is set before the result is known, so nobody can bend it.
- **Source:** `docs/research/bot-playtests.md`, "The decision".

### 1.13 Do the timber props stay?

**Answered by Felipe:** keep them, then play with them.

The player can carry a prop and set it under a cracked roof so that it does not fall. Bots played with and without them on the finished map, 1,500 games each.

- **a. Keep them.** The creature hunts the player 10 to 12% less. Wins hardly change: 2 to 3 more games in 100. They also show objects that are carried and placed.
- **b. Remove them.** They miss the rule of 3 more wins in 100, and a bot that tries them at random wins 11 in 100 fewer.
- **Built:** a.
- **Recommended:** a, until you have played with them. The demo is there to show what the engine does.
- **Source:** log, "Timber props"; `docs/research/mine-tools-test.md`.

### 1.14 Are the pickaxe and the thrown coal gone for good?

**Answered by Felipe:** both stay out.

Both were on your list of tools. Both were built, tested by bots and taken out.

- **a. Gone.** The pickaxe helped no bot, and the careful one won 9 in 100 fewer with it. The coal helped only a bot made to throw it.
- **b. Bring one or both back** with another purpose.
- **Built:** a. The general engine parts for breaking a wall and throwing stay, with their tests.
- **Recommended:** a.
- **Source:** `docs/research/mine-tools-test.md`. Undo: revert `eafda72`, then `3afa3e6`.

### 1.15 Is the softer creature right?

The bot that plays most like a person won 21 in 100 games. The creature now hunts a little slower, sees a lit player from 15 metres instead of 24, and roams less directly towards the player in the dark.

- **a. Keep it softer.** That bot now wins 46 in 100, inside your 4 to 7 of 10.
- **b. Go back to the harder one.**
- **Built:** a.
- **Recommended:** a, then judge it by playing. No person's game has been compared with that bot.
- **Source:** log, last section on the mine's bots. Undo: three numbers in `crates/tickora-mine/src/monster.rs`.

### 1.16 Should running stay almost always deadly?

A bot that hurries wins about 3 games in 100, because a running step is heard 24 metres away.

- **a. Keep it.** Running is the last resort.
- **b. Make running quieter,** so that a hurried player has a chance.
- **Built:** a.
- **Recommended:** a, until you have played it.
- **Source:** `docs/playtests.md`.

## 2. The editor

### 2.1 Which toolkit draws the editor's windows, buttons and panels?

- **a. egui.** Free, works with our graphics today, and most parts exist. It can look like a tool more than a product.
- **b. Slint.** Better design tools, but its link to our graphics is marked unstable, and we would write the movable panels ourselves.
- **c. Our own.** Exactly our look, after years of work on text boxes and menus.
- **Built:** a. The more panels exist, the dearer a change becomes.
- **Recommended:** a. Everything you have seen runs on it, and only one part of the code depends on it.
- **Source:** `docs/design/editor.md`, "Decisions for Felipe"; log, "Editor, for Felipe to confirm".

### 2.3 You select five lamps and change the brightness. Which ones change?

- **a. Only the last one you clicked.** The panel says so.
- **b. All five, as in Unreal.**
- **Built:** a.
- **Recommended:** b. Unreal is your list of what to have, and changing lamps one by one is slow.
- **Source:** log, "Editor, for Felipe to confirm", selecting several objects.

### 2.4 How should the mouse move the 3D view at first?

- **a. As in Unreal.** Right button and W, A, S, D to fly, middle button to slide.
- **b. As in Blender.** Middle button to turn, with Shift to slide.
- **Built:** a, on `overnight/editor-view`. Both exist, and you can switch.
- **Recommended:** a. The rest of the editor follows Unreal's keys.
- **Source:** log in `editor-view`, mouse in the 3D view and direction of panning.

### 2.5 Which key stops the game when you play inside the editor?

- **a. Shift+Esc.** Esc alone still opens the game's own pause.
- **b. Esc, as in Unreal.** Quicker, but you could not test the game's pause with it.
- **Built:** a, on `overnight/editor` and `overnight/editor-view`.
- **Recommended:** a. Our games pause with Esc, and that has to be tested too.
- **Source:** log in `editor`, key that stops Play.

### 2.6 How should a dark level look when you open it, and should the editor remember?

- **a. Dark, as in the game.** One button shows it fully lit. The editor forgets that button, the grid and the step sizes each time it closes.
- **b. Fully lit.** You see everything at once, but not the mood.
- **c. Dark the first time, then as you left it.**
- **Built:** a.
- **Recommended:** c. You keep the honest first picture and do not set the same buttons every day.
- **Source:** log, "Editor, for Felipe to confirm", dark levels; `notes/editor-progress.md`, "Open".

### 2.7 Should the toolbar show words or only icons?

- **a. Icons only.** The name and key appear when the mouse rests on one, as in Unreal 5.
- **b. Icons with words.** Easier for a beginner, but it takes more room.
- **Built:** a. A few buttons, such as Lit, keep their words.
- **Recommended:** a. It is close to the style you chose, and every button explains itself.
- **Source:** log in `editor`, words in the toolbar.

### 2.8 What happens to programs you started in the editor's terminal?

- **a. They end with the terminal.** Hiding the panel leaves them running. Closing the tab or the editor ends them, also those with their own window.
- **b. They go on after the editor closes.** Nothing is cut off, but forgotten programs pile up.
- **Built:** a, on `overnight/editor-terminal`. It asks first when something still runs.
- **Recommended:** a. You do not want leftover programs eating the processor.
- **Source:** log in `editor-terminal`, "Terminal panel of the editor".

### 2.9 May an agent start a new project without asking you?

- **a. Yes, in a folder that has no project yet.** Nothing is written before a save.
- **b. No, it asks each time.**
- **Built:** a.
- **Recommended:** a. It cannot touch a project that exists, so there is nothing to lose.
- **Source:** log, "Editor, for Felipe to confirm", new project by the agent.

### 2.10 Where do you change the fog and general light of a level?

- **a. On the first line of the object list,** called World.
- **b. In a panel of its own, World Settings, as in Unreal.**
- **Built:** a.
- **Recommended:** a. It is always in sight and saves a sixth panel.
- **Source:** log, "Editor, for Felipe to confirm", settings of the level.

## 3. The new-game starter

Includes the rules every new game will get from physics.

### 3.1 If a thrown brick knocks over a pile of cans, whose noise is it?

- **a. All of it is the player's.** The creature comes for every can that falls.
- **b. Only the brick is.** The cans are heard, but the creature ignores them.
- **Built:** nothing yet; a is the written plan.
- **Recommended:** a. It makes throwing things a real way to lure the creature.
- **Source:** `docs/design/physics.md`, "Noise from impacts"; log, "Physics design".

### 3.2 How should tiny things such as a key or a battery fall and roll?

The physics cannot give a cube of 4 cm or less a shape, and one of 10 cm turns wrongly. The C code it comes from has the same limit.

- **a. Give small things a simpler or larger hidden shape.** The physics stays equal to the code we compare it with.
- **b. Make the physics itself more exact.** Small things get their true shape, but we lose part of that comparison.
- **Built:** neither. The limit was left as it is.
- **Recommended:** a. The comparison with the C code is how we find faults, and nobody sees the hidden shape of a key.
- **Source:** log, "Physics after steps 7 to 17"; `notes/solver-progress.md`, "Open".

### 3.3 How does a level maker get a hanging bulb that flickers?

- **a. By itself.** Any spot light that points straight down gets a bulb and flickers.
- **b. With a setting on the lamp.** You choose the bulb and the flicker for each one.
- **Built:** a, in the starter's level files on `overnight/editor`. The editor does not show the bulb.
- **Recommended:** b. A hidden rule surprises people, and lamps with settings are already on the approved list.
- **Source:** log in `editor`, bulb and flicker.

## 4. The engine's picture and sound

### 4.1 Should the picture use every pixel of a large screen?

- **a. No, at most 2048 pixels wide.** On a 2560 or 4K screen the picture is stretched and a little soft.
- **b. Yes, up to what the graphics card allows.** Sharper and slower, so weaker cards need a setting to lower it.
- **Built:** a, in games and in the editor.
- **Recommended:** b, with that setting. Your speed goal is for 1920x1080, which does not change.
- **Source:** `docs/design/editor.md`, "One graphics device for both"; `docs/research/engine-verdict.md`, charge 13.

### 4.2 How do we stop a lamp from shining through a wall?

You chose shadows from spot lights only, as Frictional does. Round lights therefore leak into the next room.

- **a. Leave it.** The level maker moves or shortens the lamp.
- **b. A box around the lamp that its light cannot leave,** as Frictional does.
- **Built:** a.
- **Recommended:** b. It follows Frictional, and a horror room with stray light looks broken.
- **Source:** `docs/design/phase-8-shadows-specular.md`, "Out of scope"; `docs/research/engine-verdict.md`, charge 14.

### 4.3 How should a new game look before anyone changes a setting?

- **a. Plain.** Surfaces show hard square pixels, and bloom, film grain and contact shadows are off.
- **b. Like the mine.** Smooth surfaces and the horror effects on, each with a switch.
- **Built:** a. The mine switches them on for itself.
- **Recommended:** b for the starter only. It is the first thing people see, and the engine's own test pictures stay as they are.
- **Source:** `docs/design/phase-8-normal-maps-filtering.md`, "Choices"; `docs/design/phase-8-air.md`, "Opt-in"; log, "Ambient occlusion (SSAO)".

## 5. Tools and packaging

### 5.1 Where do players find their saves and settings?

- **a. In a Tickora folder, one folder for each game.** On Windows it stays on that PC.
- **b. In a folder with the game's or studio's name.** Players know the game, not the engine.
- **Built:** a.
- **Recommended:** b. A player looks for the name of the game. It must be settled before the first download, because moving it later loses saves.
- **Source:** log, "Packaging".

### 5.2 Should a Windows download hold one program or two with the same name?

- **a. Two.** `coal-mine.exe` is the game, `coal-mine.com` is for people who type commands. Windows can show both under one name.
- **b. One.** Nothing to confuse. Typed commands show their answer in a small window.
- **Built:** a. A text file explains it.
- **Recommended:** b for games. Players only double-click; the second file can stay in the tools for developers.
- **Source:** log, "Packaging".

### 5.3 Whose money counts for the free small studio licence?

You chose the free licence. Its details were filled in for you.

- **a. The studio, every connected company and the publisher, together under 200,000 dollars a year.**
- **b. Only the studio itself.** Simpler to understand, but a large publisher could use a tiny studio to stay free.
- **Built:** a.
- **Recommended:** a. You wanted large companies to pay.
- **Source:** log, "Licence"; `LICENSE-SMALL-STUDIO.md`, section 1.

### 5.4 Must small studios say that their game is made with Tickora?

- **a. Yes,** in the credits or in a file beside the game.
- **b. No, it is only a request.**
- **Built:** a.
- **Recommended:** a. It costs them one line, and every game then brings people to the project.
- **Source:** log, "Licence"; `LICENSE-SMALL-STUDIO.md`, section 5.

### 5.5 May people use the starter's files without naming anyone?

- **a. Yes, freely.** They can change and sell them without a credit. The engine keeps its own licence.
- **b. Yes, with a credit** for the starter's files too.
- **Built:** a.
- **Recommended:** a. A template is there to be copied, and the engine already asks for a credit.
- **Source:** log, "Starter game and tickora-new"; `LICENSING.md`.

### 5.6 Should games have sound on Linux when somebody builds them from the code?

- **a. Only if they ask for it.** Without an extra option the game is silent.
- **b. Always.** They must install one system package first, or the build stops.
- **Built:** a. Finished downloads for Linux are built with sound.
- **Recommended:** b for games, with a clear message. A silent horror game looks broken.
- **Source:** log, "Design", window and sound libraries; `README.md`.

## 6. Code structure

### 6.1 Should the mine stay in the public repository?

- **a. Public to read, not to reuse.** People can study, build and play it. All rights are yours.
- **b. Public and free to reuse,** as an example for others.
- **c. A private repository** once it grows into a game for sale.
- **Built:** a.
- **Recommended:** a now, and c if the mine becomes the paid game. Today it is the best proof of what the engine does.
- **Source:** log, "Design", where the demo lives, and "Licence".

### 6.2 Is the editor one program for all games, or is it built into each game?

- **a. Built into each game written in Rust.** It knows that game's rules and can play it. It opens other projects but cannot play them, and the first build is slow.
- **b. One program that starts each game separately.** One editor for everything, but showing the running game and its state in the panels is much harder.
- **Built:** a, on `overnight/editor`. Projects without Rust are planned to use one ready-made editor.
- **Recommended:** a. Playing inside the editor, which you chose, depends on it.
- **Source:** `docs/design/editor.md`, "Crates and who owns what"; log in `editor`, how a game gets its editor.

### 6.3 In which format are levels and projects written?

- **a. JSON.** Every tool and agent reads it. It allows no notes inside.
- **b. TOML or RON.** They allow notes and read more easily when short, but long lists of objects get clumsy and fewer tools know them.
- **Built:** a, marked as version 0.
- **Recommended:** a. Agents and people rarely edit it by hand, and changing it after 1.0.0 means converting every project.
- **Source:** `docs/design/editor.md`, "The project on disk"; log in `editor`, where the colours and sizes live.

## 7. Details to accept together

No real alternative, or one that nobody would miss. Say "all fine", or name the numbers you want to talk about.

**The mine**

1. Esc pauses, and so does leaving the window. Restarting and quitting ask first.
2. Being caught turns the view to the creature for about a second before the end screen.
3. A can is poured only when all of it fits. With a can and the generator in reach, Use takes the can.
4. A can gives 60 seconds of power, the generator starts with 20 and holds 180.
5. The generator burns nothing until the player has gone down once.
6. Taking the lantern lights it and opens the door.
7. The entrance never kills. A player under it is carried through before it falls.
8. The key hints show at the start, and those of the lantern for 13 seconds after taking it.
9. The generator's tone sinks as the fuel runs out.
10. Six Spanish signs: two for the winch area, three to the lift, one that warns of falls.
11. The graphics presets are Low, Medium, High and Epic, as in Unreal. Contact shadows are on only in Epic.
12. The mine always starts in the normal view, never in a debug view.
13. Ceiling lamps stay flush with the roof, or the beams would hide them.
14. Small debris is drawn within 9 m, wooden covers within 18 m, simple wall shapes beyond 8 m.
15. What walls, the arch or the roof hide is not drawn, nor is the creature when it cannot be seen.
16. The mine's files may take 16 MB in the repository, and four sounds are stored at a lower rate.
17. The numbers inside the bots, such as delay, sight and the shares of a million runs, may be tuned by agents.

**The editor**

18. 1,000 steps can be undone.
19. The panel layout is kept for each person, not in the project.
20. The view starts where the player starts, or outside when there is no start.
21. A button that cannot be used is grey and says why.
22. Rotations read roll, pitch, yaw, as in Unreal.
23. A typed number outside its limits is refused, a dragged one stops at the limit.
24. Closing, or opening another level, asks about unsaved work.
25. Undoing a step made in another level shows that level.
26. Moving steps by 10 cm, turning by 10 degrees and sizing by a quarter, until you change it.
27. A copy lands one step beside the first, or where you drag it with Alt.
28. A model dropped into the view rests on the surface and is not turned to the wall.
29. The ground grid and the icons of lamps and areas are shown until you hide them.
30. F jumps to the object without turning the view.
31. Hiding an object is only for the editor and ends when it closes.
32. Save Level As leaves the old file as it was.
33. Copy and paste travel as text, in the format of a level.
34. Names are changed in the settings panel, not in the list.
35. The file browser shows models, pictures, sounds and levels, and counts the rest.
36. Small pictures are kept in the project's `work` folder, outside git.
37. The last 20 plays are kept.
38. During play the game takes the mouse after a click.
39. Inter for text, JetBrains Mono for the terminal, Phosphor for icons, system fonts for other scripts.
40. Handles for moving things are our own code.
41. The system's own window chooses folders.
42. The toolbar uses a second row in narrow windows.
43. In the terminal, right click opens a menu, Ctrl+C copies when text is selected, Shift+Enter makes a new line.
44. The terminal's cursor does not blink, and a tab takes the title its program gives.
45. The terminal uses the alacritty library and brings Microsoft's newer console for Windows 10.

**The starter and physics**

46. The oil lamp starts with 40 of 60 seconds, and one flask fills it.
47. The creature sees the player by any lamp, so a moved lamp takes its danger along.
48. The empty room has a plain light and no fog, and is a second level of the starter.
49. The starter's tests check who wins and which sounds play, not exact numbers.
50. Steps up to 30 cm are climbed, slopes up to 45 degrees hold, things up to 35 kg can be lifted.
51. A door let go almost shut closes by itself.
52. The physics counts in metres inside, games in centimetres.
53. A speed limit was made safer than in the C code it comes from.
54. The tool that compares our physics with the C code is kept.

**Picture and sound**

55. Fog, areas and effects cost nothing in scenes that do not use them.
56. At most 8 fog areas at a time, as boxes that cannot be turned.
57. Where areas overlap, the more important one wins, and brightness changes in an even fade.
58. Bounced light is worked out in advance, comes only from fixed lamps, and is the same file on Windows and Linux.
59. Contact shadows are not smoothed over time, and their strength goes up to 4.
60. Still models stay on the graphics card, up to 512 MB, and 1 GB for the others.
61. Textures are loaded before play, so nothing stutters later. The window opens about 0.2 seconds later.
62. Rock muffles a sound more the longer the way round is.

**Tools, packaging and code**

63. A finished game saves in the player's folder, a test build in `work`. Old files are read and not moved.
64. An error shows in a message box, drawn by what the system already has.
65. The Windows download needs no extra installation. The Linux one is built on Ubuntu 22.04.
66. Every download holds all licence texts.
67. The GPL is version 3 only. A studio that grows keeps its released games and has 90 days for the rest. Nobody may offer Tickora as their own engine.
68. The itch.io pictures carry the game's name, not the engine's.
69. On GitHub, the topics `amnesia`, `hpl3` and `model-context-protocol` go. This is proposed, not done.
70. The mesh check fails models with fans or needles, with two named exceptions. The code that cuts faces is ours (`overnight/topology`).
71. The agent's tools are built in a folder of their own, so they never block a build of the game.
72. One Rust interface with ready answers for most things starts a game. Each game keeps its own pause, menu drawing and numbers.
73. A recorded session says when its level has changed and still plays.
74. A game that names a wrong start stops with an error.
75. The editor and the games stay on wgpu 30 until egui moves.

## 8. Dropped

Already decided by you or overtaken by later work, so not asked. One line each, 40 in all.

1. Generator silent to the creature: you decided that it hears it.
2. The creature's way back through light: confirmed by you.
3. A winch held for 25 seconds, its loudness and its sounds: replaced by the bell. The change itself is question 1.1.
4. The creature's speed, sight and patrol numbers: tuned again on `overnight/mine-tools` for your 40 to 70%.
5. The creature that hardly patrols: it now lurks near the generator's hum, same branch.
6. The dead end without fuel: the hand crank, which you asked for.
7. Different tiles for drips and puddles: joined.
8. The placeholder cart: replaced.
9. The 6 m limit when looking up or down: gone from the code.
10. A goal of 60 frames a second: you set 30.
11. Contact shadows in the mine: you chose strength 3 with a switch.
12. The redesigned coal creature: being asked now in another form.
13. The README without a writing pass: done again with your approval.
14. The line under the name: chosen by you.
15. Saying that agents help: approved by you.
16. An archive that claims no licence: you chose the licence.
17. Undo and picking code taken from Frictional's editor: rewritten as our own.
18. The old filter for spot shadows: rewritten as our own.
19. Our own physics or a ready one: ADR 0007.
20. Going on with the port after step 18: answered by you.
21. The eight-sided column for the player: replaced by a capsule.
22. Only boxes, or up to eight joined, as moving things: the port has more shapes.
23. Overlap limits from the first prototype: replaced by the comparison with the C code.
24. Standing only on things of 5 kg or more: gone from the design.
25. Jumping, climbing and leaning: confirmed by you.
26. When the mine takes up physics: only when you say so, ADR 0013.
27. Games find the engine on this PC: confirmed by you.
28. The starter's creature and light: confirmed by you.
29. Loose files or files inside the program: you chose an `.exe` plus pack files.
30. Rust 1.96: ADR 0008.
31. Play inside the editor and in its own window: ADR 0005.
32. One file for each level: ADR 0006.
33. An agent undoes only its own last step: ADR 0005.
34. The first levels, and what New Project offers: decided by you.
35. The look of the editor: Ash, chosen by you, with the others in Preferences.
36. A save that refuses when another program changed the file: a backup of both sides is on the approved list.
37. A level changed while the game runs: your 1.0 answers ask for it at once.
38. Walking on floor models, and letters or objects in one level: placed objects and physics replace both.
39. Which demo becomes the game: you said later.
40. The four questions at the end of the bot research: answered by you.

## 9. Not collected

- **Other branches have choices of their own:** `overnight/mine-tools` (generator noise, crank, pickaxe, props, coal lumps) and `overnight/pitch-mine` (12 entries). They were outside the sources for this list.
- **These wait for pictures or for you to play:** brightness and fog of each room in the mine, bounced light in the mine, and how walking, doors and holding things feel.

## 6a. The Relief, only if it becomes the game

Its choices are in `notes/overnight-decisions.md` on `overnight/pitch-lighthouse`, in its sections on The Relief, each marked open with its options. Ask them only if Felipe picks the lighthouse. First the ones a player feels most: what being caught costs, when he turns merciful, who comes on the last night, how the rail is taught, hints before or after the first time caught.

## 6b. Controllers

**Answered by Felipe:** on a controller the player chooses among fixed layouts. Keys and mouse buttons can all be changed. The other rows on controllers are in `notes/overnight-decisions.md` on `overnight/base`, "Controllers and changing keys", and are still open.

More answers: the stick walks at any speed; the page to change controls is part of the engine and every game gets it; button names follow the device last touched; `gilrs` reads the controllers, and what we improve in it goes back to its project.

Found afterwards in Amnesia's source (`docs/research/amnesia-controls.md`): The Dark Descent lets the player change controller buttons too. The question on fixed layouts named only The Bunker, so it is asked again.

**Answered by Felipe, replacing the fixed layouts:** both. The player starts from ready-made layouts and can change any button afterwards.

## 7a. Objects that do something

From `docs/design/objects.md`. Nothing is built.

### 7.0 How does a maker make one object act on another without code?

**Answered by Felipe:** scripts and graphs together, ADR 0015.

An architecture answer: it gets a decision record.

- **a. Links stored in the level file (recommended).** "When the player enters here, put out that lamp." Blueprints later use the same names, so levels stay as they are. The names of events can never change after a release.
- **b. Wait for Blueprints.** One system in place of two, but no working level without Rust until 0.20.0.
- **c. A script name on each object, as in Amnesia's editor.** The most freedom, and every small thing needs code.

### 7.1 How does the player open a door?

**Answered by Felipe:** "Depends on the game design. Some might need keys, others don't." So the engine does not choose: how a door opens, and whether it needs a key, are settings the maker gives each door.

- **A key press first, dragging by hand once doors have real hinges (recommended).** You get doors that work soon. Later the player pulls them with the mouse as in Amnesia, and your levels stay the same.
- **Only ever a key press.** Less to build, but one of the things people know Amnesia for is missing.
- **Dragging from the start.** Nothing is done twice, but no level can use a door until physics step 31.

### 7.2 What does the creature do at a locked door?

**Answered by Felipe:** it stops, unless the maker sets that door to break.

- **It stops, unless the maker sets that door to break (recommended).** A locked door is safe by default, and you choose the doors that are not. Player guides describe both kinds in The Bunker.
- **It always breaks doors in the end.** More fear, but no safe room anywhere.
- **It never breaks them.** Simplest and fair, and easy for a player to abuse.

### 7.3 Does the world stop while the player reads a note?

**Answered by Felipe:** each game chooses. It is a project setting, and both ways are tested. In the source of Amnesia: The Dark Descent, opening the journal switches the updater to the journal and pauses the voices.

- **It stops (recommended).** Nobody dies while reading your story, and slow readers are not punished.
- **It goes on.** More tension, and long notes become dangerous. We could not find out what The Bunker does.
- **Each project chooses.** One more setting, and both ways to test for good.

### 7.4 How is a key used?

**Answered by Felipe:** by itself. With the key in the pocket, using the door unlocks it.

- **By itself: with the key in the pocket, using the door unlocks it (recommended).** It works before there is an inventory, and nobody searches a list with a monster behind them.
- **The player takes it out and uses it on the door, as in Amnesia: The Dark Descent.** Closer to that game and allows wrong keys, but has to wait for the inventory of 0.19.0.

### 7.5 How often can the player save at a save place?

**Answered by Felipe:** no limit by default, and the maker can set a number.

- **As often as they like, and the maker can set a number (recommended).** Kind to a first game, and a strict one is a single setting away.
- **A few times by default.** Each save becomes a choice, but a new project may frustrate the first person who tries it.

### 7.6 What happens to the letter map of the cellar?

**Answered by Felipe:** asked in plainer words, he answered: "What kind of engine lets you decide levels with a text file wtf". Taken as: no letters at all. The starter's cellar is built from placed pieces, as in Amnesia, once the creature finds its way without the drawing. Told to him in the chat, so he can correct it.

- **Walls and floor stay letters; everything that works becomes a placed object (recommended).** The creature needs the letters to find its way until physics step 33.
- **No letters at all, once step 33 is there.** The first level people open is then built just as they would build theirs. More work, and the cellar is redone twice.

### 7.7 When does an exit lead to another level?

- **Later, with the work on several levels (recommended).** The exit wins the game now and gains a "next level" setting then. No level has to change.
- **In this work.** Games of several levels sooner, but remembering every level needs saving finished first, and it delays the doors and keys.

## 8. Placed objects after ADR 0015

Eight questions, with options, a recommendation and what Amnesia does, are in `docs/design/objects.md`, "Open questions for Felipe". None is answered. The first needed are 1 and 5 (before step 3), then 2 (step 15), 6 and 7 (step 16).

## 9. Improvements to offer to other projects

Contribution rules read; nothing was sent.

- **9.1 Rhai, the lost line of a stopped function.** Its repository has no `CONTRIBUTING.md` and no rule about AI help; its `AGENTS.md` addresses coding agents and asks for small changes, `cargo fmt --all` and `cargo test`. No report or fix of the same fault was found. Options: offer it, leave it. Recommended: offer it, after he reads the text.
- **9.2 wgpu, the race of names on pipeline layouts in Direct3D 12.** No report of it was found. Its `CONTRIBUTING.md` allows code made with AI, but the author has to understand it, the pull request form asks how AI was used, and descriptions have to be written by the person. So he would write the description himself and say that AI helped. Options: a pull request on those terms; an issue in his own words with `tools/d3d12_name_race` as proof; leave it. Recommended: the issue, which needs a few sentences from him and no promise to defend a change in wgpu.
