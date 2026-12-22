# Overnight decisions

Branch `overnight/playable-mine`. Each entry: what was chosen, why, how to reverse it.

## Blocked

- **CI on this branch.** GitHub refused the push that added this branch to `.github/workflows/ci.yml`: the OAuth token has the scopes `gist`, `read:org` and `repo`, not `workflow`. The commit was taken off the branch so the rest could be pushed. No CI run covers this branch, so nothing here is verified on GitHub's Windows and Linux runners, and no golden comes from CI. To unblock: `gh auth refresh -s workflow`, then change `branches: [main]` to `branches: [main, overnight/playable-mine]` in `ci.yml` and push.

## Environment

- **Drive D: is not connected**, and the MSVC Build Tools live there, so the default Rust toolchain cannot link. Chose the `stable-x86_64-pc-windows-gnu` toolchain, installed next to the MSVC default, plus the assembler and `dlltool` from w64devkit 2.12.1 (free, open source) in the git-ignored `work/toolchain/`. `tools/build/gnu-env.sh <command>` runs any cargo command on it. Local results tonight come from this toolchain, while CI uses MSVC. Reverse: `rustup toolchain uninstall stable-x86_64-pc-windows-gnu`, delete `work/toolchain/` and `tools/build/`.
- **The GPU in this machine is an RTX 3060, not the RTX 2050** the task names (`nvidia-smi`). Frame times are reported for the RTX 3060; the RTX 2050 stays unmeasured.
- **Another Claude session shares this checkout.** It committed the logo and icon (cbe8995, 3b88d98) to this branch before noticing the branch had changed. Those commits stay. Its exe icon work is on the local branch `exe-icon`.
