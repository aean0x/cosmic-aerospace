# Patch Surface Audit & Metrics

Measured against pinned COSMIC `epoch-1.12.0` upstream sources (`packaging/patches.toml`), comparing pre-minimization `dev` (`63cfb86`, 45 patches) to current `dev` (`aa39f2d` plus the exclusive-zone fixes and the OpenXplorer overlay fix, 31 patches). Zero features, visual details, or performance paths were removed. For patch descriptions and upstream PR paths see [`upstream.md`](../upstream.md); for patch upkeep rules see [`patches/AGENTS.md`](../patches/AGENTS.md).

## Before vs. after summary

| Target repo | Patches (Before -> After) | Patch lines (Before -> After) | Hunks (Before -> After) | Upstream inline `+` lines (Before -> After) | Isolated new module `+` lines |
| --- | ---: | ---: | ---: | ---: | ---: |
| `cosmic-comp` | 30 -> **12** (-60.0%) | 18,082 -> **14,338** (-20.7%) | 542 -> **283** (-47.8%) | +7,774 -> **+4,364** (-43.9%) | +6,097 (10 files) |
| `cosmic-panel` | 7 -> **4** (-42.9%) | 1,662 -> **2,771** (+66.7%) | 62 -> **105** (+69.4%) | +835 -> **+999** (+19.6%) | +395 (1 file) |
| `cosmic-workspaces` | 2 -> **3** (+50.0%) | 1,150 -> **1,682** (+46.3%) | 27 -> **49** (+81.5%) | +740 -> **+370** (-50.0%) | +547 (1 file) |
| `cosmic-apps` (`libcosmic`/`iced`) | 3 -> **7** (+133.3%) | 541 -> **1,065** (+96.9%) | 18 -> **34** (+88.9%) | +286 -> **+513** (+79.4%) | 0 |
| `cosmic-greeter` | 0 -> **1** | 0 -> **1,400** | 0 -> **33** | 0 -> **+273** | +605 (1 file) |
| `cosmic-applets` | 1 -> **1** | 100 -> **100** | 6 -> **6** | +38 -> **+38** | 0 |
| `cosmic-notifications` | 1 -> **1** | 81 -> **81** | 6 -> **6** | +31 -> **+31** | 0 |
| `smithay` | 1 -> **3** (+200.0%) | 44 -> **216** (+390.9%) | 4 -> **13** (+225.0%) | +4 -> **+78** (+1850.0%) | 0 |
| `openxplorer` | 0 -> **1** | 0 -> **281** | 0 -> **13** | 0 -> **+85** | 0 |
| **Total** | **45 -> 31 (-31.1%)** | **21,660 -> 21,035 (-2.9%)** | **665 -> 512 (-23.0%)** | **+9,708 -> +6,249 (-35.6%)** | **+7,644 (13 files)** |

Key structural wins:
- **Zero self-churn and zero fuzz:** Eliminated ~4,650 lines of patch-on-patch rewrites (4 upstream files previously needed fuzz backups). All 31 patches pass `git apply --check --whitespace=error`.
- **5 GLSL shaders externalized (500 lines removed from `cosmic-comp` patches):** `assets/shaders/aero_{glass,reflect,corner_glow,caption_glow,peek_sheet}.frag` are installed by `nix/pkgs/aero-glass-assets.nix` and loaded at runtime via `aero_config::load_shader`.
- **Hottest upstream files hollowed out into isolated modules:**
  - `cosmic-comp/src/shell/element/window.rs`: `+2,023` -> **`+732`** (-1,291L; extracted `aero_frame.rs` + `aero_shaders.rs`).
  - `cosmic-comp/src/shell/layout/floating/mod.rs`: `+737` -> **`+275`** (-462L; extracted `floating/aero_anim.rs`).
  - `cosmic-comp/src/shell/grabs/moving.rs`: `+481` -> **`+155`** (-326L; extracted `grabs/aero_snap.rs`).
  - `cosmic-comp/src/backend/render/wayland/blur_effect.rs`: `+1,111` -> **`+851`** (-260L; extracted `aero_shaders.rs`).
  - `cosmic-comp/src/backend/render/mod.rs`: `+533` -> **`+352`** (-181L; extracted `aero_shaders.rs` + `aero_layer_glass.rs`).
  - `cosmic-comp/src/wayland/handlers/xdg_shell/popup.rs`: `+136` -> **`+38`** (-98L; extracted into `aero_layer_glass.rs`).
  - `cosmic-comp/src/backend/render/shadow.rs`: `+390` -> **`+300`** (-90L; extracted popup shadow resolver + tests into `aero_shaders.rs`).
  - `cosmic-panel`: consolidated 5 upstream fixes into `0001` and isolated 395 lines into `space/aero_tray.rs` (`0002`, inline `-47.8%`).
  - `cosmic-workspaces`: reordered pure upstream rename (`0001`) ahead of Aero overview (`0002`), dropped dead rustfmt hunk, and isolated 547 lines into `src/aero.rs`.

## Per-patch metrics & fragility audit (31 patches)

| Patch | Lines | Hunks | Upstream files (`+`/`-`) | New isolated files | Fragility | Disposition |
| --- | ---: | ---: | --- | --- | --- | --- |
| `cosmic-comp/0001-upstream-layer-scale-and-minimize-order` | 116 | 6 | 4 (`+40/-14`) | — | Low | Pure upstream PR |
| `cosmic-comp/0002-upstream-x11-workarea-and-toast-clamp` | 492 | 18 | 4 (`+260/-61`) | — | Med | Pure upstream PR |
| `cosmic-comp/0003-upstream-honor-workspace-rename` | 104 | 4 | 2 (`+66/-2`) | — | Low | Pure upstream PR |
| `cosmic-comp/0004-upstream-fractional-output-and-popup-workarea` | 51 | 2 | 2 (`+24/-3`) | — | Low | Pure upstream PR |
| `cosmic-comp/0005-upstream-dragged-windows-below-top-layer` | 58 | 4 | 1 (`+26/-0`) | — | Low | Pure upstream PR |
| `cosmic-comp/0006-upstream-hold-client-buffers-until-vblank` | 121 | 11 | 2 (`+32/-5`) | — | Low | Pure upstream PR |
| `cosmic-comp/0007-upstream-workarea-on-exclusive-zone-change` | 19 | 1 | 1 (`+5/-2`) | — | Low | Pure upstream PR |
| `cosmic-comp/0008-upstream-xwayland-xcursor-theme` | 22 | 2 | 1 (`+2/-2`) | — | Low | Pure upstream PR |
| `cosmic-comp/0009-aero-glass-blur-and-shaders` | 4,535 | 61 | 10 (`+1,716/-429`) | 3 (`+1,737`) | High | Isolated module + wait on blur hook |
| `cosmic-comp/0010-aero-window-and-layer-glass-frames` | 5,508 | 105 | 14 (`+1,512/-362`) | 3 (`+2,533`) | High | Isolated module + wait on SSD/frame hook |
| `cosmic-comp/0011-aero-window-animations-and-minimize` | 2,285 | 59 | 12 (`+593/-131`) | 3 (`+998`) | Med | Isolated module + wait on anim/rect hook |
| `cosmic-comp/0012-aero-peek` | 1,027 | 10 | 4 (`+88/-27`) | 1 (`+829`) | Low | Isolated module + propose peek protocol |
| `smithay/0001-output-logical-size-ceil` | 44 | 4 | 2 (`+4/-4`) | — | Low | Pure upstream PR (`Smithay/smithay`) |
| `smithay/0002-gles-frame-rebind-target` | 25 | 1 | 1 (`+8/-0`) | — | Low | Pure upstream PR |
| `smithay/0003-rebuild-opaque-regions-on-commit` | 145 | 8 | 2 (`+66/-7`) | — | Low | Pure upstream PR |
| `cosmic-panel/0001-upstream-panel-popup-and-dmabuf-fixes` | 715 | 31 | 11 (`+321/-116`) | — | Med | Pure upstream PRs (5 fixes) |
| `cosmic-panel/0002-aero-superbar-and-tray-framing` | 999 | 34 | 12 (`+229/-73`) | 1 (`+395`) | Med | Isolated module + wait on panel hook |
| `cosmic-panel/0003-aero-exclusive-zone-height` | 233 | 12 | 1 (`+65/-50`) | — | Low | Direct panel sizing fix |
| `cosmic-panel/0004-upstream-panel-syncobj-egl-and-dmabuf-refresh` | 824 | 28 | 7 (`+384/-174`) | — | Low | Pure upstream PR |
| `cosmic-notifications/0001-honor-config-anchor` | 81 | 6 | 1 (`+31/-4`) | — | Low | Pure upstream PR |
| `cosmic-workspaces/0001-upstream-inline-workspace-rename` | 361 | 19 | 5 (`+197/-7`) | — | Low | Pure upstream PR |
| `cosmic-workspaces/0002-aero-glass-overview` | 1,217 | 26 | 5 (`+138/-288`) | 1 (`+547`) | Low | Isolated module + wait on overview tokens |
| `cosmic-workspaces/0003-upstream-lazy-vulkan-probe-intel-only` | 109 | 4 | 3 (`+35/-17`) | — | Low | Pure upstream PR |
| `cosmic-applets/0001-audio-middle-click-mute` | 100 | 6 | 1 (`+38/-11`) | — | Low | Pure upstream PR |
| `cosmic-apps/0001-libcosmic-hide-headerbar-close-when-ssd` | 10 | 1 | 1 (`+1/-0`) | — | Low | Pure upstream PR (`libcosmic`) |
| `cosmic-apps/0002-libcosmic-iced-skip-noop-present-and-damage` | 520 | 16 | 8 (`+284/-44`) | — | High | Pure upstream PR (`pop-os/iced`) |
| `cosmic-apps/0003-libcosmic-layer-live-settings-after-surface-creation` | 11 | 1 | 1 (`+1/-1`) | — | Low | Pure upstream PR (`libcosmic`) |
| `cosmic-apps/0004-libcosmic-iced-tiny-skia-image-bounds` | 141 | 5 | 2 (`+63/-11`) | — | Low | Pure upstream PR (`pop-os/iced`) |
| `cosmic-apps/0005-libcosmic-iced-wgpu-compositor-gpu-alignment` | 313 | 8 | 4 (`+128/-73`) | — | Low | Pure upstream PR (`pop-os/iced`) |
| `cosmic-apps/0006-libcosmic-applet-icon-transparent-states` | 36 | 2 | 1 (`+16/-2`) | — | Low | Pure upstream PR (`libcosmic`) |
| `cosmic-apps/0007-libcosmic-dbus-activate-present-window` | 34 | 1 | 1 (`+20/-0`) | — | Low | Pure upstream PR (`libcosmic`) |
| `cosmic-greeter/0001-aero-glass-greeter` | 1,400 | 33 | 5 (`+273/-227`) | 1 (`+605`) | Med | Isolated module + wait on greeter hooks |
| `openxplorer/0001-filemanager1-exec-path` | 281 | 13 | 3 (`+85/-48`) | — | Low | Local overlay FileManager1 path fix |

## Ranked upstream retirement impact

Ordered by patch surface retired per general-purpose upstream capability:

1. **Direct bug-fix & protocol wave (retires 19 of 25 patches, -2,779L, -134 hunks):** `cosmic-comp/0001`–`0008`, `smithay/0001`, `cosmic-panel/0001`, `cosmic-panel/0003`, `cosmic-notifications/0001`, `cosmic-workspaces/0001`, `cosmic-applets/0001`, `cosmic-apps/0001`–`0004`, `cosmic-apps/0007` (plus GL target restore and hollow shadow cutout from `cosmic-comp/0009`).
2. **Pluggable blur post-process shader & layer-effect stage (`cosmic-comp`, retires `0009` + layer-frame part of `0010`, ~5,000L):** Disk-loaded GLSL post-process shaders from `$XDG_DATA_DIRS`, per-surface state uniforms, grow-only blur FBO pooling, and config-driven layer-popup framing/shadows.
3. **Configurable SSD metrics, per-app decoration policy & `CosmicMapped::outer_frame_extents()` (`cosmic-comp`, retires window-frame part of `0010`, ~4,000L):** Theme-configured border/titlebar extents, caption render/hover hooks, per-app SSD/CSD rules, and outer-frame-aware tiling/snapping.
4. **Configurable window animation curves, panel-relative minimize rects & toplevel-peek protocol (`cosmic-comp`, retires `0011` + `0012`, ~3,300L):** Config-driven open/close/minimize/snap presets, panel-relative `minimize_rectangle` composition, and a `cosmic-toplevel-peek` protocol.
5. **Panel glass pass-through, edge bevels, tray hover hooks & compositor-delegated popup framing (`cosmic-panel`, retires `0002` + `0003`, ~1,219L):** Transparent compositor-glass bar mode, bevel tokens, per-cell tray hover chrome, delegated depth-1 popup framing, and full-height exclusive zones.
