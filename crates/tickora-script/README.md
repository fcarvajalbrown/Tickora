# tickora-script

The script language of objects: Rhai, cut down until the same script gives the same result on every machine. ADR 0015 is the decision, `docs/design/objects.md` the plan, and `docs/research/rhai-proof.md` what was measured. It holds the language, its numbers and its limits, and `check`, which reads the scripts of a level before play and tells every mistake with file, line and object.

```rust
use tickora_script::{Language, rhai::Dynamic};

let mut language = Language::new(|engine| {
    engine.register_fn("say", |text: &str| println!("{text}"));
});
let functions = language.read("levels/cellar.rhai", "fn greet(me, who) { say(\"It is locked.\"); 3.0 / 2 }");
assert_eq!(functions.unwrap(), ["greet"]);

language.begin_tick();
let answer = language.run("greet", Dynamic::UNIT, Dynamic::UNIT).unwrap();
assert_eq!(answer.to_string(), "1.5");
```

`rows` reads a function as a list of steps and writes it back, and leaves alone what a list cannot say. `wiring` changes what happens to an object, line and function together, for the editor and for agents, and keeps a script pointing at an object that gets another name.

Numbers are whole or decimal, never floats. `number` turns them into `Hundredths` and `Fx` with the rounding of a level file. All limits are in `limits` and are the same in debug and release. A new word that costs more than a few operations has to be paid for, as `run` is.

- `cargo test -p tickora-script` runs 100,000 calculations and 1,000 functions and compares one hash. Changing the version of Rhai or a limit changes that hash and makes old recordings invalid.
- `cargo run --release -p tickora-script --example cost` measures what functions and endless loops cost.

The functions of a file may need up to 512 KB of stack. A project outside this workspace has to build Rhai optimised in its dev profile too, as the `Cargo.toml` at the root does, or a hostile script can overflow the stack of a debug build.
