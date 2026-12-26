# 0020: Graphs run in our own small runner, and a free library draws them

- Status: Accepted
- Date: 2026-12-26
- Deciders: Felipe Carvajal Brown

## Context

Objects run functions, written as scripts or drawn as graphs (ADR 0015), and a graph is a text file (ADR 0009). What runs a graph, and what draws its boxes and wires in the editor, was open. Amnesia has no drawn graphs, only text scripts.

## Decision

A graph is a text file beside its level. A small runner of our own runs it. The library `egui-snarl` draws the boxes and wires.

## Consequences

- Agents and Git can read a graph.
- If the library is no longer kept up, only the drawing is replaced.
- The box that is running can be shown live.

## Alternatives considered

- Write the drawing ourselves too: full control of the look, but weeks of work that already exists.
- Turn each graph into a text script: only one thing runs, but the live view is harder, and errors point to text the maker never wrote.
