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
