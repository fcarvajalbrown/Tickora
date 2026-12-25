# 0015: Objects run functions, written as scripts or drawn as graphs

- Status: Accepted. Supersedes the point of 0009 that a script language comes after 1.0
- Date: 2026-12-25
- Deciders: Felipe Carvajal Brown

## Context

A maker has to say what happens in a level, such as "when the player enters here, put out that lamp". In Amnesia each object names a function of the level's script. Unreal 5 has Blueprints, which Epic leaves out of Unreal 6. Felipe asked for a hybrid of Blueprints and a script on each object. The research is in `docs/research/object-scripts.md`.

## Decision

An object names the function to run when something happens to it. A function is either script text or a graph. Both have the same events and actions, and each can run the other. One does not turn into the other. The script language is Rhai. Scripts come first, in 0.18.0, and graphs join in 0.20.0.

## Consequences

- Levels can do things before the graph editor exists.
- The script language moves from after 1.0 to before it.
- The rest of 0009 stays: a Blueprint is a text file that is the graph itself, and it is not translated to code.
- That Rhai gives the same result on Windows and Linux without floats has to be proved before anything is built on it.

## Alternatives considered

- Graphs only, with script boxes inside them: closest to Unreal 5, but nothing works before the graph editor does.
- One function with two views, script and graph: needs a language of our own and the most work, and none of the engines looked at does it.
