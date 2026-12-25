# Does Rhai give the same result everywhere?

Step 1 of `docs/design/objects.md`, the proof ADR 0015 asks for. The code is `crates/tickora-script`, on Rhai 1.27.0.

## Answer

**Go.** The same scripts gave the same hash in all four builds: Windows and Linux, debug and release. It holds with the settings below and not with Rhai as it comes. Three limits of the design had to be made stricter or more exact, and one thing cannot be told to the maker today: the line of a function that was stopped by a limit.

## The hash

| What ran | Windows debug | Windows release | Linux debug | Linux release |
| --- | --- | --- | --- | --- |
| 100,000 calculations, 95,477 with an answer and the rest with a mistake | same | same | same | same |
| 1,000 functions that run each other, with loops, texts, a table and waiting calls | same | same | same | same |

- The hash takes in the answer, its `Fx`, the count of operations and the full text of every mistake. When the limit was moved by one operation, the hash changed, so it does notice small differences.
- About 4 in 10 runs of a function end in a mistake, on purpose: overflow, division by zero, every limit but the one on variables, which has its own test.
- Debug here means our code without optimisation and Rhai optimised, with its checks for overflow on. The hash also holds with Rhai without optimisation (Windows only), and with another seed for Rhai's lookup tables (`tests/seed.rs`).
- Linux is WSL on the same computer. Both systems ran on one processor, a Ryzen 5 5500. GitHub has not run it yet: its checks start on `main`, and there `cargo test --workspace` takes these tests in, in debug and release on both systems.

## What could reach a result

| | Found |
| --- | --- |
| Floats | None in the language. `1.5` is a decimal, and the four operations, comparing, rounding, reading and writing of decimals have no float in their source. The power operator does its own series, and it is left out. A word that we add must not hand a float to a script; nothing stops that by itself |
| Clock | `timestamp` and `sleep` do not exist, because no package of Rhai is loaded |
| Threads | Rhai starts none |
| Unordered maps | Rhai looks functions and `switch` cases up in hash maps by a 64-bit number, without comparing the names again. Nothing goes through these maps in order, but for its store of short texts, which is switched off. Two names with one number would mix them up; that is a chance of about one in 10^19 for a pair. The seed is fixed by us, because by default it changes with every build |
| Function values | Refused. The name of a nameless function holds such a number, and a script could have read it |

## Cost

Release build on the Ryzen 5 5500 under Windows, while other builds kept half of it busy. The middle of 301 measurements, and the slowest hundredth.

| | Middle | Slowest 1% | Limit in the design |
| --- | --- | --- | --- |
| A function with three actions | 1.6 microseconds | 2.6 | 10 |
| The same with an `if` and the table | 3.0 | 5.3 | |
| Endless loop that counts, until stopped | 295 | 420 | 1,000 |
| Endless loop that runs another function | 359 | 673 | 1,000 |
| Endless loop with decimals of 28 digits | 515 | 796 | 1,000 |
| Endless loop that joins texts of 4,000 bytes | 920 | 1,374 | 1,000 |
| A tick filled to its limit by counting | 1,491 | 2,739 | |
| Making the language | 7 | 14 | |
| Reading a file with 500 functions | 10,345 | 24,258 | |

- The design says a full tick costs about 1 ms. It is 1.5 ms here, and by the numbers above about 4.6 ms if every function joins the longest texts. That is a calculation, not a measurement. A tick at 60 a second has 16.7 ms.
- The loop with long texts passes 1 ms when the computer is busy.
- A file of 500 functions takes about half a tick to read, so reading while playing can cost a frame.
- `cargo run --release -p tickora-script --example cost` measures again.

## Is everything stopped?

| | Result |
| --- | --- |
| Endless loop | Stopped after 10,000 operations in every form tried. Functions run through `run` count with it |
| Endless recursion | Stopped after 8 functions inside functions, also through `run` |
| Growing text | Stopped at 4,000 bytes, before the memory is taken |
| Growing lists and maps | Cannot be written: `[` and `#{` are refused on reading |
| Text of a script nested 20,000 deep | Refused with its line, no crash |

Two dangers were found and closed:

- **A stopped recursion could still crash the game.** With the 16 levels of the design, the worst function needed between 768 KB and 1 MB of stack in release and up to 6 MB in debug. The main thread of a Windows program often has 1 MB. With 8 levels it needs at most 512 KB, and a test runs the worst shapes on 1 MB. For debug builds the workspace now builds Rhai optimised, as it does the solver. **A project outside this workspace needs the same four lines in its `Cargo.toml`**: with Rhai unoptimised, the test still overflows the stack.
- **One operation could freeze the game.** Taking one text away from another, `a - b`, searches the whole text, and an endless loop of it took 17 to 20 ms in release and 305 ms in debug before the 10,000 operations were up. It is refused now. That needs Rhai's own shortcut for operators switched off, which makes calculating about a quarter slower; the table above has that in it.

## Settings that matter

- `Engine::new_raw` without any package. Every word is registered by us.
- Left out besides what the design lists: `try`, `catch`, `throw`, `**`, `type_of`, `this`, function values, text minus text.
- `run` costs 10 operations, so that a loop of it stops as soon as other loops.
- 32 levels of expressions. Nesting costs more than one each: 8 `if` inside each other fit, or 28 sums in a row.
- 256 variables.
- The limit on text counts bytes. A letter such as ñ takes two, so 4,000 letters is not exact.
- `internals` is needed in `language.rs` too, not only in the later `check.rs`: `run` hands on how deep it is, and Rhai has no other way to do so.

## Build time and size

| | Without | With | More |
| --- | --- | --- | --- |
| First debug build of `tickora-project` alone, then with this crate | 8.5 s | 59.1 s | 51 s |
| The same in release | 11.9 s | 52.5 s | 41 s |
| Small program in release, stripped | 1.44 MB | 3.29 MB | 1.86 MB |

One measurement each, with the processor about 60% busy, so the times are too long rather than too short. A later build compiles only this crate again. No game uses it yet, so the size of a real game was not compared. The editor does not depend on it, and its list of libraries is unchanged.

## A fault of Rhai worth offering back

A function stopped by a limit is reported without its line. Rhai knows the line. `call_script_fn` in `src/func/script.rs` then overwrites it with the place of the call (`err.set_position(pos)` for system errors), and a call from Rust has no place. Setting it only when there is none yet gave the right line in all five cases tried, in a changed copy. Nothing was sent.

With that change the message could read `levels/cellar.rhai line 7, "try_lever": was stopped after 10,000 operations`.

## Not proved

- Another processor, an ARM one, or a real Linux computer.
- The cost on a computer from the time of the GTX 1080.
- That a hash of real levels stays the same. There are no kinds or events here.
- Every script there can be. The scripts come from a seed, and the shapes that try to break it were thought up by hand.
