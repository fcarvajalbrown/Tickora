# Vim keeps an old size after a resize

`a_full_screen_program_resized_ten_times_looks_like_a_fresh_one` in `crates/tickora-editor/tests/terminal.rs` failed now and then on Windows. The cause is found: msys, the layer under Git Bash, sometimes does not tell its programs that the terminal has a new size. Our terminal and both console hosts do their part. The test now tells that case apart and still fails on a fault of ours.

## What the failed run showed

Vim was neither gone nor out of raw mode. The `^[` spread over the screen is vim's own display of a pending key, 11 columns from the right edge of the width it believes in. When that width is not the real one, the line wraps and leaves `^` and `[` behind. The failures made here have the same marks.

## The cause

1. The console gets the new size and queues an event about it.
2. Msys reads that event, compares the console's size with the last size it has kept, and sends SIGWINCH only if they differ (`cons_master_thread` and `send_winch_maybe`).
3. That kept size is shared by every msys program on the terminal, and other calls refresh it too, among them each question for the size (`TIOCGWINSZ`) and some for the cursor (`fillin`).
4. If such a call comes between the resize and step 2, the sizes are equal and no signal is sent. Vim asks for its size only after a signal, so it keeps the old one, whatever keys it gets, until the next resize.

Steps 2 and 3 are read in [console.cc of Cygwin's 3.6 branch](https://github.com/cygwin/cygwin/blob/cygwin-3_6-branch/winsup/cygwin/fhandler/console.cc); the runtime on this PC is msys 3.6.5, and I assume it has the same code. Step 4 is measured below. Which call it is inside vim is a guess: the drawing that follows the resize before fits, as vim is always exactly one size behind.

## Measured

All on this PC, Windows 10.0.19045, with `crates/tickora-editor/examples/resize_probe.rs` counted by `tools/crash_rate`. "Shipped" is our `conpty.dll` and `OpenConsole.exe`; "Windows" is the system's own host. Other builds ran on the PC at the same time, so compare rates only inside one table.

Ten resizes 40 ms apart, 16 runs side by side:

| Program | Shipped | Windows |
| --- | --- | --- |
| Vim ends with the wrong size | 9 of 160 | 6 of 160 |
| A plain Windows program misses the last size event | 0 of 160 | 0 of 160 |

With 4 side by side vim failed in 0 of 40. In all 15 failures vim answered commands, said 110x20, and `stty size` in the same terminal said 97x23.

Vim's own log, in the failures of another 320 runs (8): no resize arrives after the last one, for 8 seconds with a key every second, and each resize that vim did handle also read a size. So vim does not drop it. In every failure where the probe tried it on a vim that still answered, one more resize repaired the picture.

The mechanism without vim: `tools/terminal_resize/signals.pl` waits for SIGWINCH, and a second process on the same terminal either spins or asks for the size without pause. One resize, 2 runs side by side, the two kinds in turn:

| Second process | Signal never came, not even after three keys |
| --- | --- |
| Spins | 0 of 120 |
| Asks for the size | 50 of 80 (24 of 46 shipped, 26 of 34 Windows) |

How the resizes are spaced, vim, shipped host, 16 side by side:

| Resizes | Wrong size |
| --- | --- |
| Ten, 100 ms apart | 2 of 160 |
| Ten, 250 ms apart | 0 of 160 |
| Three, 1 s apart | 0 of 160 |
| One, at the moment vim appears | 44 of 160 |
| One, 2 s after vim appears | 0 of 160 |
| Ten, 60 ms apart as the editor sends them, vim 1.5 s old | 4 of 160 |
| The same with 3 side by side | 0 of 100 |

### Ruled out

- Our console host: Windows' own fails as well.
- `session.rs` and our copy of alacritty_terminal: the console has the last size each time, and a plain Windows program always got its event.
- Vim: its log above.
- The answers our terminal sends to a program's questions, and the order of the two resizes in `Session::resize`: not varied one by one. The console had the right size in each failure and the perl program fails without asking anything, so neither is needed for the fault.

### Not explained

One run of vim alone, one resize as it appeared, gave no answer to the last command within 10 seconds and was not repaired by a resize. It happened once, in 36 runs, while the PC was very busy. The first version of `signals.pl` also got some signals only after a key; it used Perl's delayed signals, and with immediate ones this did not come back.

## The test

When vim's picture is not the fresh one after 60 seconds, as long as before, on Windows only, the test demands three things: our screen has the last size, the console has it (`stty size`), and vim does not. Then it resizes once more and waits for the same picture as before; nothing is skipped or compared more loosely. `a_windows_program_is_told_the_last_of_ten_sizes` is new and holds our own part without msys.

| Test, 16 side by side, in turn | Failed |
| --- | --- |
| Before | 5 of 160 |
| After, waiting 15 s before the check | 0 of 160 |

The test with 15 s ran another 528 times, also 16 side by side. In 10 of them msys had not told vim; the test proved it and the next resize gave the right picture. One run failed: vim knew its size after 15 s and still showed another picture. The test did not print the pictures then, so the reason is not known; a vim that hears late is my guess, and the old test would have waited 45 s longer. The test waits the full 60 s again and prints both pictures if this returns. The next 400 of those runs did not show it.

Two faults put into `Session::resize` on purpose, the last size kept from the console and kept from our screen, both still fail the test.

### The cursor that differed

The test also failed with equal pictures and only the cursor different. The cause was in the test. It compared both screens whole, cursor included, and when they were equal it read both again and judged that second reading. Vim hides its cursor each time it draws. A freshly opened vim, watched on GitHub's Windows, does so again and again in its first 50 ms or so, without changing a letter, and shows the cursor for 0.2 to 1 ms between. The comparison fell into such a gap and the second reading did not: `left: Some(line 0, column 4)`, `right: None`. The three failures that ran alone ended after 1.54 to 1.57 s, before the first Escape round could end (2.4 s), so it was the first comparison, right after vim opened. The watching itself, 32 openings, did not catch that moment; it did see equal screens part by the cursor alone 29 times after an Escape.

The test now judges the two screens it compared, and takes no picture in which the fresh vim hides its cursor. The cursor is still compared, and must be there. Nobody is harmed by this in the editor: the cursor came back in each of the 32 watched pairs, and vim asks for it to be hidden.

Release builds on four of GitHub's Windows machines, one run after another, run 52019917691:

| Test | Alone | With the whole file |
| --- | --- | --- |
| Before | 3 of 240 failed | 1 of 120 failed |
| After | 0 of 240 | 0 of 120 |

In the runs after the change msys had not told vim the last size in 95 of 240 alone and 43 of 120 with the whole file, from 4 to 44 of 60 on one machine. That is far more than on this PC, and the test proved it and repaired it by one more resize each time.

## Can somebody meet it?

Yes, with vim, less and other msys programs in Git Bash, in any Windows terminal, mostly on a busy PC or when the resize comes as the program starts. The next resize repairs it. Programs made for Windows get every event, as measured with one. I take Claude Code to be such a program, but did not test it.

The editor could send one more real resize when a pull ends. That is not built; see `notes/overnight-decisions.md`.

## Run it again

Build the example, then:

```
python tools/build/with_ctrl_c.py python tools/crash_rate/crash_rate.py --runs 160 --at-once 16 --limit 300 -- C:/full/path/resize_probe.exe OUT
```

Add `program=events` or `program=signals neighbour=asks sizes=97x23 settle=500` for the other two. To use Windows' own host, put a folder named `conpty.dll` beside a copy of the program.
