# The memory corruption in the renderer

`many_renderers` and `shared_device` in `crates/tickora-render` sometimes ended with `0xc0000374`, heap corruption, in debug builds on the graphics card. The cause is found and shown in a program of 100 lines without Tickora or wgpu. Our renderer no longer triggers it.

## The cause

The fault is in Windows' own debug layer for Direct3D 12, `D3D12SDKLayers.dll` (10.0.19041.5794 on this PC). Its `SetName` is not safe when two threads name the same object.

1. Windows gives a process one Direct3D 12 device for each card. Six renderers that each "open a device" get the same one.
2. On one device, equal root signatures (wgpu calls them pipeline layouts) are one and the same object, not copies.
3. wgpu names every pipeline layout with its label, through `SetName`.
4. The debug layer keeps the name in a string and replaces it with no lock. A new object is called "Unnamed Object"; a longer label needs new memory, so the old memory is freed. Two threads at once free it twice. The heap is then broken, and the process dies there or at some later allocation.

The call in our code is `Renderer::on_device`, which makes the layout "tickora shadow maps". Every renderer makes the same one.

wgpu turns the debug layer on in builds with debug assertions, and only there. It also needs Windows' optional "Graphics Tools".

### Evidence

- **Crash dumps.** Windows had kept some; `tools/crash_stack` reads them. Several stop in `free`, called by the string of `SetName`, called by our thread. The others stop at an unrelated allocation, as expected after earlier damage. In the two dumps examined for it, the name being set has 19 characters. "tickora shadow maps" is our only layout label of that length.
- **The debug layer decides it.** With `WGPU_VALIDATION=0`: 0 bad of 106 runs of the two tests. With it, in the same period: 13 of 121.
- **A bare program,** `tools/d3d12_name_race`, in C++ with nothing but Direct3D 12. It prints that two requests give one device and that two equal root signatures are one object. Then six threads name fresh root signatures:

| Mode | Bad runs |
| --- | --- |
| Named by all threads at once | 8 of 8 |
| Not named | 0 of 10 |
| Named, with a lock around the naming | 0 of 10 |
| Named, debug layer off | 0 of 7 |

### What it is not

- One wgpu instance for all threads does not help: 2 of 33 bad.
- Shaders without debug information do not help: 1 of 23 bad.
- Our own code has no `unsafe`; the workspace forbids it.

## A second fault, found on the way

wgpu 30 keeps compiled shaders for each device and hands the same `ID3DBlob` to several threads. The blob's reference count in `d3dcompiler_47.dll` is not atomic; I read the instructions in this PC's copy (10.0.19041.7811). Two threads that build pipelines from the same shader on one device can free it while it is in use. This is [wgpu issue 10547](https://github.com/gfx-rs/wgpu/issues/10547), repaired in wgpu 31.0.0 and not in 30.0.2. It does not depend on the debug layer, so **it can happen in release builds**.

We were open to it in one place. `Renderer::on_device` held the device's frame lock, but `Renderer::offscreen` built its pipelines, from the same shaders, with no lock. The editor does both on one device from two threads: the 3D view, and the thread that draws small pictures. I have not seen this fault crash Tickora; that it was possible comes from reading the code.

wgpu 31 is not open to us yet: `egui-wgpu` 0.38.1 needs wgpu 30.

## The repair

One lock for the whole process, `ONE_BUILD_AT_A_TIME` in `renderer/device.rs`. It is held while a device is opened and while pipelines and their layouts are built: in `on_device`, `offscreen`, the window's painter, and the shadow, occlusion and ground pipelines made when first needed. It is always the last lock taken, so it cannot wait in a circle with the frame lock.

**This is an avoidance.** The faults stay in Windows and in wgpu 30. It closes both for everything Tickora builds. It does not cover a program that takes `GraphicsDevice::device()` and builds its own pipelines on several threads. Such a program can use `GraphicsDevice::build`, which holds the lock.

**egui was missed at first.** It builds its own pipelines and gives its layouts the same names in every window. One window is safe, but the editor's hidden windows, of which a test program opens several at once, share those layouts as our renderers shared theirs. The test `content` of the editor died of it once with the first repair in place. `Screenless::new` now builds egui's pipelines through `GraphicsDevice::build`. `crates/tickora-editor/tests/windows_at_once.rs` opens four editors at the same moment, 40 times. In turns on this PC, debug, graphics card: 21 bad of 96 runs before, 0 of 72 after.

`tests/built_at_once.rs` is new. It warms four devices and then builds renderers at the same moment, 40 times.

## Rates

Graphics card, dx12, debug, RTX 3060, driver 621.40, Windows 10 19045. Two to four copies ran side by side while other builds used the processor. Before and after took turns.

| Test | Before | After |
| --- | --- | --- |
| `shared_device` | 10 bad of 70 | 0 of 81 |
| `many_renderers` | 10 bad of 190 | 0 of 95 |
| `built_at_once` | 9 bad of 27 | 0 of 18 |

At the old rates, chance alone would give these three clean results about 4 times in a million, 6 in a thousand and 7 in ten thousand.

Other settings, all but one after the repair:

| Setting | Result |
| --- | --- |
| Release, graphics card | `many_renderers` 0 bad of 12, `shared_device` 0 of 6. Release was not run before the repair, so this only shows that nothing new broke |
| Debug, `TICKORA_ADAPTER=software` | `built_at_once` 0 bad of 3. `many_renderers` 5 of 5 and `shared_device` 5 of 5 crash with `0xc0000005`, another fault; `shared_device` did so in 4 of 4 before the repair too |

No separate series was run on a quiet PC: 11 early runs one at a time gave 1 bad.

Vulkan was not run: on Windows the engine asks wgpu for dx12 only.

The old rate moved a lot between batches, from 0 of 24 to 1 of 2, so a few clean runs prove nothing. Use `tools/crash_rate` and `built_at_once`.

## Pictures and speed

- All 18 scenarios pass in release on the card, with their stored pictures.
- The mine at 1920x1080, `--headless --measure 8`, RTX 3060, four runs each in turns, other builds running: medians of 2.89 to 3.52 ms before and 2.74 to 3.38 ms after. No cost can be seen. None was expected: the lock is taken only when a pipeline is made, not in every frame.
- Loading took 3.35 to 3.52 s before and 3.13 to 3.75 s after, no clear difference.
- Renderers built on several threads now wait for each other. That slows only programs that open several at once, such as tests.

## Who could meet it

- **A player: no**, for the first fault. A released game has no debug layer and one renderer. The second fault needs two threads building on one device, which a game does not do.
- **Someone using the editor: yes, in principle.** In release, only the second fault, in the moment the 3D view and the small pictures both build their pipelines. Never seen, now closed.
- **Someone writing a game or the engine: yes.** Debug tests that open several renderers in one process.

## Not known

- **Software drawing (WARP) still crashes on this PC in debug,** with `0xc0000005`, every time in the two old tests. Windows fails to make a command allocator, and the debug layer then reads a null pointer while cleaning up. Why it fails is not known. Three older dumps have the same stack. The lock does not address it; `notes/editor-progress.md` already says that WARP is not usable here.
- **Crashes inside `d3d10warp.dll`**, also in Windows' older reports of `many_renderers`, look like [wgpu issue 11159](https://github.com/gfx-rs/wgpu/issues/11159), which is open.
- Whether a newer Windows repairs `SetName`. I found no report of it. wgpu 31.0.1 still names layouts the same way. Nothing was sent to anybody.
- Whether the second fault ever crashed Tickora. Page heap would show it, but it needs administrator rights and was not used. In an administrator PowerShell, with `gflags` from the Windows debugging tools (not found on this PC): `gflags /p /enable shared_device-<hash>.exe /full`, and `/disable` to undo it.

## Next step

Merge `overnight/render-crash`. Then find why making a command allocator fails on software drawing: run `many_renderers` in debug with `TICKORA_ADAPTER=software` and read the dump with `tools/crash_stack`.
