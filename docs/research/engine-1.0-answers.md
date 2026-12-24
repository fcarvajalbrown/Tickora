# Tickora 1.0: Felipe's answers

1.0 means the full basics of Unreal Engine 4, for the engine, not the demo. These answers replace older text that disagrees, such as the PRD's line against an editor.

## General

- UE4 is the list of what to have. Where Frictional's engine code already does something, take it from there.

## Editor

- Built for a person working with an agent, and as comfortable by hand as UE4.
- UE4's layout, with our own modern design. Closer to UE5's style; never UE4's cartoon look.
- Play works both inside the editor and in a separate window.
- The agent's changes appear live, and one undo list covers person and agent.
- Import of SketchUp files, as Unity does.

## Blueprints

- As powerful as UE4's: whole objects and logic, a full game without Rust.
- In 1.0: live debugging, construction scripts, reusable functions and macros, menu and HUD graphs.
- A script language comes after 1.0.
- A graph is saved as a text file that is the graph itself, with box positions in their own section. No translation to code.

## From Frictional's engine, all in 1.0

- Port its public code directly.
- Areas: climb, stick, zoom, hiding spot, no-go for monsters, checkpoint.
- Ready-made objects that only need settings: doors, drawers, levers, wheels, lamps, notes, pickups, breakables.
- Path nodes placed by hand, next to automatic path finding.
- A generic meter (fear, oxygen, battery) that drives screen effects, sounds and events.
- Inventory, item combining, notes and journal pages.
- Level changes that remember everything, and checkpoints.
- Water and swimming. Ropes and chains.
