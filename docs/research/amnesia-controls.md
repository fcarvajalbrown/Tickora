# How Amnesia lets players change their controls

Read in Frictional's public source of Amnesia: The Dark Descent: [LuxMainMenu_KeyConfig.cpp](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/amnesia/src/game/LuxMainMenu_KeyConfig.cpp), [LuxInputHandler.cpp](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/amnesia/src/game/LuxInputHandler.cpp) and [LuxMainMenu_Options.cpp](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/amnesia/src/game/LuxMainMenu_Options.cpp).

- **The page is in the game's menu,** opened from the options. It has three categories: movement, actions and misc.
- **Each action takes two inputs,** a primary and a secondary one, from the keyboard, the mouse or the controller.
- **Controller buttons, the direction pad and sticks can be changed there too.** Only leaning cannot be put on a controller.
- **An input used twice turns red** in both places, and so does an action with no input. The page also has a warning about invalid input.
- **A button brings the defaults back,** after a question.
- **Default controller layout:** left stick walks, left trigger runs, right trigger leans, A jumps, B crouches, X is the lantern, Y the journal, Back the inventory, left shoulder attacks, right shoulder interacts, Start leaves.
- **Sticks count as pushed from 0.25** where the page sets them.
- **Settings beside it:** mouse sensitivity, inverted and smoothed mouse, and a sensitivity for looking with the controller.

Not covered: Amnesia: The Bunker runs on HPL3, whose source is not public. Player guides describe two fixed controller layouts there.
