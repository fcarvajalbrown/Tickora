# How long Tickora takes to build

Clean builds: nothing compiled before, the crates already downloaded. The time is the median of the runs. `-j` is how many compilers may run at once. Where a processor is named, the build saw only that many of its cores and threads, with all of the memory and cache, so a real processor of that size is somewhat slower. Later builds only compile what changed.

Measure your own computer with nothing else running. It goes on where it stopped:

```
python tools/build/build_times.py
```

## AMD Ryzen 5 5500

6 cores, 12 threads, 32 GB of memory, Windows 10, Rust 1.96.1 (`x86_64-pc-windows-gnu`), commit `d285340ef`.

| Build | Processor | `-j` | Median | Fastest to slowest | Runs | Disk |
| --- | --- | --- | --- | --- | --- | --- |
| The coal mine | 2 cores, 4 threads | 4 | 3 min 59 s | 3 min 59 s to 4 min 00 s | 2 | 0.9 GB |
| The coal mine | 6 cores, 6 threads | 6 | 2 min 08 s | 2 min 07 s to 2 min 09 s | 2 | 0.9 GB |
| The coal mine | 4 cores, 8 threads | 8 | 2 min 22 s | 2 min 17 s to 2 min 26 s | 2 | 0.9 GB |
| The coal mine | 6 cores, 12 threads | 12 | 2 min 16 s | 2 min 11 s to 2 min 21 s | 2 | 0.9 GB |
| The editor | 2 cores, 4 threads | 4 | 8 min 06 s | 7 min 58 s to 8 min 14 s | 2 | 1.4 GB |
| The editor | 6 cores, 6 threads | 6 | 4 min 27 s | 4 min 20 s to 4 min 34 s | 2 | 1.4 GB |
| The editor | 4 cores, 8 threads | 8 | 4 min 34 s | 4 min 32 s to 4 min 37 s | 2 | 1.4 GB |
| The editor | 6 cores, 12 threads | 12 | 3 min 37 s | 3 min 34 s to 3 min 40 s | 2 | 1.4 GB |
