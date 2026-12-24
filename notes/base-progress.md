# Progress of the base work

## Item 1: a person's own models and sounds

What it does: `docs/design/own-files.md`. Choices for Felipe: `notes/overnight-decisions.md`, "Your own models and sounds".

Commands, from the worktree, with `CARGO_TARGET_DIR=C:/Projects/Tickora/target/verify`, `CARGO_INCREMENTAL=0`:

```
bash tools/build/gnu-env.sh cargo test --release -j 3 -p tickora-audio -p tickora-render -p tickora-assets
bash tools/build/gnu-env.sh cargo test --release -j 3 -p tickora-level -p tickora-project -p tickora-mcp -p tickora-editor
bash tools/build/gnu-env.sh cargo run --release -p tickora-new -- own-files-trial --path work/own-files
```

The trial with real files is in `C:/Projects/Tickora/work/scratch/own-files/trial`: `cargo run --release --bin own-files-trial-mcp -- doctor`, and the scenario `scenarios/own.json` for the picture.

Open:

- The sound of MP3 and OGG has not been compared between Windows and Linux.
- Starting gets slower with big files. On a machine busy with other builds, a run of the trial took 14 to 30 seconds, and 6 to 31 without the added models and sounds (six runs each, middle values about 17 and 10). Five minutes of music alone made no difference that could be told from the noise. Measure again on a quiet machine, and a debug build too, which was not timed.
- Every file in the folders is loaded, used by a level or not.

Next step: time `AssetSet::load_what_works` on the trial's `assets` folder with nothing else running; if pictures are the cost, load only what the levels name or decode on several threads.
