# How one object acts on another

Research in progress. Findings so far; the offer comes last.

- Amnesia: a level object holds the name of a script function (`PlayerInteractCallback`, `PlayerLookAtCallback`, `CallbackFunc`, `ConnectionStateChangeCallback`). The engine builds the text `Function("name", "type")` and runs it: `LuxEntity.cpp`, `LuxProp.cpp`, `LuxArea_Script.cpp` in https://github.com/FrictionalGames/AmnesiaTheDarkDescent
- HPL3 moved collide callbacks from the script into settings of the area, and reloads a level script with F5: https://frictionalgames.com/?p=1355
- HPL3 saves script class members by itself; a sleep in the middle of a function could not be saved: https://frictionalgames.com/?p=1017
- Unreal: Level Blueprint for one place, Blueprint class for reuse: https://dev.epicgames.com/documentation/en-us/unreal-engine/blueprint-best-practices-in-unreal-engine
- Godot dropped VisualScript, 0.5 percent of 5,000 used it as main language: https://godotengine.org/article/godot-4-will-discontinue-visual-scripting
- O3DE turns Script Canvas graphs into Lua, and both hear the same Script Events: https://docs.o3de.org/docs/user-guide/scripting/
- Hazelight: "Avoid Blueprint Spaghetti"; whatever Blueprint can use, the script can use: https://angelscript.hazelight.se/
- Godot: a connection made in the editor breaks without a message when the function is renamed: https://www.godotengine.org/asset-library/asset/5122
- HPL3 waits inside a script by running the whole function once for each step, with the step kept in a saved object: https://oldwiki.frictionalgames.com/hpl3/game/scripting/function_reference/helper_sequences
- Epic says Unreal 6 comes without Blueprints: https://www.kitguru.net/gaming/matthew-wilson/unreal-engine-6-drops-blueprints-as-epic-doubles-down-on-ai-assisted-development/
- Agents finish the same Unreal gameplay task more often in C++ than in Blueprint, by 30.0 and 42.9 points: https://arxiv.org/pdf/2609.23142
- Rhai 1.27.0 is pure Rust, can drop floats, keeps object maps sorted, limits operations and swaps a script while running: https://rhai.rs/book/
