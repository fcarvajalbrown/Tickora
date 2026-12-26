# Build tools

## `night_builds.py`: the first builds, while nobody is at the computer

```
python tools/build/night_builds.py
```

It runs the steps of `night_builds.json` one at a time: first the final code, then the joined branch in the order of `docs/design/joining.md` there, then the Python tools. It has not run yet.

- It waits until no game runs and mouse and keyboard rested for 10 minutes, so also for the 10 minutes after you start it. When a game starts or someone comes back, it stops its own step within seconds and begins that step again later. The computer does not go to sleep meanwhile.
- `--dry-run` says what would run now, `--list` prints every step for PowerShell, `--only NAME,NAME` runs those again, `--again` repeats what failed. The same command without options goes on where it stopped.
- A step runs only on the code of the commit written in `night_builds.json`; documents may differ. After new code: `--take-heads`, then `--dry-run`.
- Results with time, cores and memory are in `work/night-builds/results.jsonl` of the main folder, the table in `summary.txt`, the full output in `logs`. These times are not of clean builds; `build_times.py` measures those.
- It deletes nothing. When disk or memory is short, the step is left out and the table says what is missing.
- Do not click into its window: Windows halts a program while its text is selected.
- Not in it: Linux, Blender bakes, frame times, `pitch-mine`, and the stain pictures, whose `--fetch` writes to `specs/`.
