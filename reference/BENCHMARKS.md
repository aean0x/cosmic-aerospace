# Start menu performance benchmarks

Before/after measurements for the Start menu rendering overhaul on branch `perf/start-menu-full-overhaul`, compared with `origin/main` at `4627b91`.

## Test environment

| Item | Value |
|---|---|
| Host | `nix-pc` |
| CPU | AMD Ryzen 9 7900 (12 cores / 24 threads, `performance` governor) |
| GPU | NVIDIA GeForce RTX 3060 Ti 8 GiB, driver `595.112.07`, `/dev/dri/renderD129` |
| Output | Nested `1920×1080 @ 60 Hz` (vsync 16.667 ms), scale `1.0` |
| Date | 2026-12-25 |
| Baseline | `4627b91` — `aero-start` on CPU `iced_tiny_skia` + `softbuffer` wl_shm |
| After | `perf/start-menu-full-overhaul` — `aero-start` on `wgpu` |
| GPU path | Outer `weston 15.0.1 --backend=headless --renderer=gl`. Nested `cosmic-comp` and `cosmic-panel` on NVIDIA EGL/GLES. After run: `wgpu` adapter `NVIDIA GeForce RTX 3060 Ti` (Vulkan, DiscreteGpu). |
| `llvmpipe` path | Xvfb + outer weston pixman. Nested compositor on Mesa software GL (`LIBGL_ALWAYS_SOFTWARE=1`, `GALLIUM_DRIVER=llvmpipe`). After run: `wgpu` adapter `llvmpipe (LLVM 21.1.8)` (Vulkan, Cpu). |
| Backdrop | 60 FPS `mpv` video behind the menu for the static `S0` scenes |
| Build | Release, with scratch trace hooks used only for measurement (not committed) |

After GPU suite: 21:07–21:09 CET. After open suite (`S7`): 21:09–21:10 CET. After `llvmpipe` suite: 21:11–21:12 CET. After `llvmpipe` `S0d`: 21:16 CET. All after runs use the final patches, including the blur-capture GL-target fix (now in `cosmic-comp/0008`).

### Scenarios

| ID | What it measures |
|---|---|
| `S0a` | Static menu, 405×490, video behind blur |
| `S0b` | Static menu, 792×490, video behind blur |
| `S0c` | Static menu, 792×824, video behind blur |
| `S0d` | Static menu, forced 792×942 |
| `S1_500` | Slow vertical resize, 500 Hz pointer |
| `S2_500` | Medium vertical resize, 500 Hz pointer |
| `S3_500` / `S3_1000` | Snap vertical resize, 500 Hz / ~892 Hz pointer |
| `S4` | 2.5 Hz resize thrash |
| `S5a` | Slow drawer animation, height 490 |
| `S6a` | Slow drawer animation, height 824 |
| `S7a` / `S7b` | Cold open (3 cycles) / warm open (10 cycles) |

**Visual FPS** is the rate of frames whose pixels actually changed. **Client FPS** is the `aero-start` commit rate. **Client draw** is the traced client raster/draw time (the trace field is still named `tiny_skia_raster_ms` on the `wgpu` path).

The after GPU suite did not repeat `S0d`, `S1_125`, `S2_125`, `S5b`, or `S6b`. The after `llvmpipe` suite covered `S0a`, `S0c`, `S0d`, `S5a`, and `S6a` only. There is no after `llvmpipe` `S7` run.

## GPU: RTX 3060 Ti

Baseline client: `tiny_skia`. After client: `wgpu` on the RTX 3060 Ti.

| Scenario | Comp FPS before → after | Client FPS before → after | Visual FPS before → after | Client draw p50/p95 ms before → after | `aero-start` CPU % before → after | Stale commits % before → after |
|---|---:|---:|---:|---:|---:|---:|
| `S0a` | 60.00 → 60.00 | 2.00 → 0.00 | 0.00 → 0.00 | 0.00 / 0.00 → — | 0.2 → 0.0 | 100 → — |
| `S0b` | 60.00 → 59.90 | 2.00 → 0.00 | 0.00 → 0.00 | 0.00 / 0.00 → — | 0.2 → 0.0 | 100 → — |
| `S0c` | 60.00 → 60.00 | 2.00 → 0.00 | 0.00 → 0.00 | 0.00 / 0.00 → — | 0.1 → 0.0 | 100 → — |
| `S1_500` | 59.94 → 59.94 | 30.17 → 30.33 | 29.61 → 30.06 | 8.67 / 10.51 → 0.20 / 0.30 | 34.6 → 5.2 | 1.8 → 0.9 |
| `S2_500` | 59.17 → 59.33 | 30.83 → 31.00 | 4.17 → 28.83 | 0.00 / 14.54 → 0.20 / 0.29 | 23.3 → 6.2 | 86.5 → 7.0 |
| `S3_500` | 59.37 → 59.37 | 33.85 → 35.41 | 0.00 → 27.60 | 0.00 / 14.06 → 0.18 / 0.33 | 45.8 → 8.9 | 100 → 22.1 |
| `S3_1000` | 58.33 → 58.33 | 33.33 → 37.50 | 0.00 → 29.17 | 0.00 / 7.03 → 0.16 / 0.33 | 12.5 → 4.2 | 100 → 22.2 |
| `S4` | 60.00 → 60.00 | 30.00 → 30.00 | 9.33 → 29.67 | 7.66 / 29.56 → 0.20 / 0.30 | 37.0 → 5.0 | 68.9 → 1.1 |
| `S5a` | 50.62 → 55.03 | 21.06 → 25.11 | 10.80 → 19.35 | 5.34 / 20.91 → 0.31 / 1.08 | 61.6 → 9.7 | 48.7 → 23.0 |
| `S6a` | 52.00 → 55.25 | 21.07 → 25.00 | 10.20 → 19.20 | 7.27 / 45.02 → 0.33 / 2.08 | 40.2 → 11.3 | 51.6 → 23.2 |
| `S7a_cold` | 28.18 → 15.06 | 5.98 → 4.82 | 0.85 → 0.30 | 1.68 / 11.73 → 0.22 / 8.72 | 5.1 → 3.0 | 85.7 → 93.8 |
| `S7b_warm` | 41.12 → 24.19 | 8.36 → 7.58 | 2.23 → 0.00 | 1.76 / 11.92 → 0.21 / 5.14 | 10.8 → 9.0 | 73.3 → 100 |

Baseline static `S0` client commits of 2.00 Hz were the search-field cursor blink. After the overhaul those idle commits are gone, so static client FPS is 0.

`S7` window FPS is low because the window includes the closed idle gaps between opens. Open latency is the useful `S7` number:

| Open latency (median) | Baseline | After |
|---|---:|---:|
| Cold, open → first `aero-start` present | 98.4 ms | 105.9 ms |
| Warm, open → first `aero-start` present | 101.5 ms | 102.4 ms |
| Cold, open → first compositor popup stage | 259.5 ms | 123.7 ms |
| Warm, open → first compositor popup stage | 267.6 ms | 117.3 ms |

Max-size drop-shadow artifact frames in the after GPU suite: **0** in every listed scenario. Blur framebuffer reallocations during the after GPU drag and drawer scenarios: **0**.

## `llvmpipe` software fallback

Baseline client: `tiny_skia`. After client: `wgpu` on the `llvmpipe` Vulkan CPU adapter. Compositor and panel stay on Mesa software GL.

| Scenario | Comp FPS before → after | Client FPS before → after | Visual FPS before → after | Dropped frames % before → after | Client draw p50/p95 ms before → after | CPU % aero / panel / comp before → after |
|---|---:|---:|---:|---:|---:|---:|
| `S0a` | 45.10 → 46.30 | 2.00 → 0.00 | 0.00 → 0.00 | 1.33 → 0.87 | 0.00 / 0.00 → — | 0.1 / 2.9 / 428 → 0.0 / 0.2 / 381 |
| `S0c` | 40.10 → 41.90 | 2.00 → 0.00 | 0.00 → 0.00 | 32.00 → 4.07 | 0.00 / 0.00 → — | 0.2 / 3.3 / 709 → 0.0 / 0.1 / 645 |
| `S0d` | 37.90 → 36.20 | 2.00 → 0.00 | 0.00 → 0.00 | 99.74 → 83.66 | 0.00 / 0.00 → — | 0.2 / 3.2 / 734 → 0.0 / 0.5 / 618 |
| `S5a` | 20.51 → 20.82 | 19.02 → 19.10 | 10.93 → 13.13 | 88.33 → 94.81 | 5.90 / 21.26 → 2.06 / 3.25 | 78.8 / 32.7 / 198 → 52.8 / 20.3 / 130 |
| `S6a` | 19.54 → 20.54 | 16.97 → 19.08 | 9.40 → 13.21 | 96.90 → 96.97 | 14.10 / 49.32 → 2.44 / 4.59 | 98.6 / 30.9 / 261 → 76.2 / 20.3 / 170 |

## Key findings

- On the RTX 3060 Ti, `aero-start` binds the discrete NVIDIA Vulkan adapter. Client draw time collapses: `S6a` p95 goes from 45.02 ms to 2.08 ms, and `aero-start` CPU on `S5a` goes from 61.6% to 9.7%.
- The medium and snap resize freezes are gone. Visual FPS rises from 4.17 to 28.83 (`S2_500`), from 0.00 to 27.60 (`S3_500`), from 0.00 to 29.17 (`S3_1000`), and from 9.33 to 29.67 (`S4`).
- Slow drawer animations improve, but stay under 30 visual FPS: `S5a` 10.80 → 19.35, `S6a` 10.20 → 19.20. Client commit intervals on drags still sit near 33.3 ms, about 30 Hz.
- Open-to-first-popup-stage latency drops from about 260–268 ms to about 117–124 ms, which matches removal of the 150 ms blur-wait caused by the inverted panel `blur_hook`. First client present stays close to baseline (about 98–102 ms → 102–106 ms).
- Idle cursor-blink commits disappear, so a static open menu no longer commits at 2 Hz.
- On `llvmpipe`, client draw cost also falls (`S6a` p95 49.32 → 4.59 ms), and drawer visual FPS rises only modestly (10.93 → 13.13 and 9.40 → 13.21). The software path remains compositor-bound: drawer compositor rate stays near 20 FPS, and static `S0d` still drops most frames (83.7%, down from 99.7%).
- The design goal of a locked 60 visual FPS through drawer and resize animation is not met. The remaining ceiling is the ~30 Hz client/panel commit cadence, plus the software compositor on `llvmpipe`.

## Taskbar hover underglow

Isolated nested `Xvfb` (`1280x800`) + `cosmic-comp` winit + patched `cosmic-panel`, with `aero-tasks` CPU sampled from `/proc/<pid>/task/*/schedstat` (earlier jiffy rows from `/proc/<pid>/stat`). Scenarios: six pinned-only tasks (no previews) or four labeled running apps. Phases: stationary entry warm-up (`150-180 ms`), leave cool-down (`150-180 ms`), and 120 Hz pointer sweep across the task strip. Temporary trace counters (removed before commit) measured view/update and glow-cache time.

| Build | Pinned warm-up / cool-down | Pinned sweep | Four-app warm-up / cool-down | Four-app sweep |
|---|---:|---:|---:|---:|
| `0e127c1` (window::frames, uncapped) | 83–89% / 83–88% | 18–26% | — | — |
| Frame-paced `HOVER_FRAME_MS = 16`, wgpu | 16.6% / 5.5% | 8.0% | — | — |
| `cae8dd1` tiny-skia partial damage (jiffies) | 5.5–11% / 5.5–11% | 4–7% | 5.5–11% warm | — |
| `cae8dd1` tiny-skia baseline (schedstat) | 4.9% / 6.1% | 6.0% | 5.2% / 6.5% | 6.6% |
| Static opacity + adaptive fade (schedstat) | 1.9–2.1% / 1.9% | 3.3–3.5% | 3.6–4.0% / 4.5–4.9% | 6.2–6.5% |

The uncapped `window::frames()` subscription ran at up to ~5000 redraws/s (138–312 ticks per 50 ms) in the nested panel-hosted applet because frame callbacks were not vblank-throttled. The bounded timer and coalesced pointer track removed that spin. Further profiling showed static radiance image cache misses cost ~0.04 ms each, while view construction was ~20–24% of hover CPU and iced render/diff the rest. Caching one static radiance image per cursor x and animating widget opacity removes per-progress image generation; running stationary fade-only ticks at 30 Hz while keeping pointer tracking at 60 Hz halved warm-up/cool-down CPU and left sweep tracking cadence unchanged. The active tile's corner glow/overglow layer stays under the hover overlay; a pre-fix capture showed the hover layer replacing it.
