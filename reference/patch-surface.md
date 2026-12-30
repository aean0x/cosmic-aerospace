# Patch Surface Audit & Fragility Minimization

Measured against pinned COSMIC `epoch-1.12.0` upstream sources (`packaging/patches.toml`), comparing `origin/dev` (`63cfb86`, 45 patches) to the minimized series (20 patches). Zero features, visual details, or performance paths were removed.

## Before vs. after summary

| Target repo | Patches (Before -> After) | Patch lines (Before -> After) | Hunks (Before -> After) | Upstream inline `+` lines (Before -> After) | Isolated new module `+` lines |
| --- | ---: | ---: | ---: | ---: | ---: |
| `cosmic-comp` | 30 -> **10** (-66.7%) | 18,082 -> **13,426** (-25.8%) | 542 -> **279** (-48.5%) | +7,774 -> **+3,848** (-50.5%) | +5,833 (10 files) |
| `cosmic-panel` | 7 -> **2** (-71.4%) | 1,662 -> **1,559** (-6.2%) | 62 -> **56** (-9.7%) | +835 -> **+436** (-47.8%) | +452 (1 file) |
| `cosmic-workspaces` | 2 -> **2** (0%) | 1,150 -> **1,218** (+5.9%) | 27 -> **27** (0%) | +740 -> **+270** (-63.5%) | +515 (1 file) |
| `cosmic-apps` (`libcosmic`/`iced`) | 3 -> **3** | 541 -> **541** | 18 -> **18** | +286 -> **+286** | 0 |
| `cosmic-applets` | 1 -> **1** | 100 -> **100** | 6 -> **6** | +38 -> **+38** | 0 |
| `cosmic-notifications` | 1 -> **1** | 81 -> **81** | 6 -> **6** | +31 -> **+31** | 0 |
| `smithay` | 1 -> **1** | 44 -> **44** | 4 -> **4** | +4 -> **+4** | 0 |
| **Total** | **45 -> 20 (-55.6%)** | **21,660 -> 16,969 (-21.7%)** | **665 -> 396 (-40.5%)** | **+9,708 -> +4,913 (-49.4%)** | **+6,800 (12 files)** |

Key structural wins:
- **Zero self-churn and zero fuzz:** Eliminated ~4,700 lines of patch-on-patch rewrites (previously 4 files left `.orig` fuzz backups). Every patch passes `git apply --check --whitespace=error` cleanly against `epoch-1.12.0`.
- **5 GLSL shaders externalized (500 lines removed from `cosmic-comp` patches):** `aero_glass.frag`, `aero_reflect.frag`, `aero_corner_glow.frag`, `aero_caption_glow.frag`, and `aero_peek_sheet.frag` now live in `assets/shaders/`, installed by `nix/pkgs/aero-glass-assets.nix` and `packaging/build.py` into `share/aerospace/shaders/` and loaded at runtime by `aero_config::load_shader`.
- **Hottest upstream files hollowed out into isolated modules:**
  - `cosmic-comp/src/shell/element/window.rs`: `+2,023` -> **`+732`** (-1,291L; extracted `aero_frame.rs` + `aero_shaders.rs`).
  - `cosmic-comp/src/shell/layout/floating/mod.rs`: `+737` -> **`+275`** (-462L; extracted `floating/aero_anim.rs`).
  - `cosmic-comp/src/shell/grabs/moving.rs`: `+481` -> **`+155`** (-326L; extracted `grabs/aero_snap.rs`).
  - `cosmic-comp/src/backend/render/wayland/blur_effect.rs`: `+1,111` -> **`+851`** (-260L; extracted `aero_shaders.rs`).
  - `cosmic-comp/src/backend/render/mod.rs`: `+533` -> **`+352`** (-181L; extracted `aero_shaders.rs` + `aero_layer_glass.rs`).
  - `cosmic-comp/src/wayland/handlers/xdg_shell/popup.rs`: `+136` -> **`+38`** (-98L; extracted into `aero_layer_glass.rs`).
  - `cosmic-comp/src/backend/render/shadow.rs`: `+390` -> **`+300`** (-90L; extracted popup shadow resolver + tests into `aero_shaders.rs`).
  - `cosmic-panel`: consolidated 5 upstream popup/dmabuf/focus fixes into `0001`, kept the horizontal-panel maximize guards intact for default/bench configs, and isolated 452 lines of tray hover/trim/popup helpers into `space/aero_tray.rs` (`0002`, inline upstream insertions `-47.8%`).
  - `cosmic-workspaces`: reordered pure upstream inline rename (`0001`) ahead of Aero overview (`0002`), dropped the dead rustfmt hunk, and isolated 515 lines into `src/aero.rs` (inline upstream insertions `-63.5%`).

## Per-patch audit (all 20 remaining patches)

| Patch | Lines | Hunks | Upstream files (`+`/`-`) | New isolated files | Fragility | Disposition |
| --- | ---: | ---: | --- | --- | --- | --- |
| `cosmic-comp/0001-upstream-layer-scale-and-minimize-order` | 116 | 6 | 4 (`+40/-14`) | — | Low | Pure upstream PR |
| `cosmic-comp/0002-upstream-x11-workarea-and-toast-clamp` | 493 | 18 | 4 (`+261/-61`) | — | Med | Pure upstream PR |
| `cosmic-comp/0003-upstream-honor-workspace-rename` | 56 | 3 | 2 (`+25/-2`) | — | Low | Pure upstream PR |
| `cosmic-comp/0004-upstream-fractional-output-and-popup-workarea` | 51 | 2 | 2 (`+24/-3`) | — | Low | Pure upstream PR |
| `cosmic-comp/0005-upstream-dragged-windows-below-top-layer` | 58 | 4 | 1 (`+26/-0`) | — | Low | Pure upstream PR |
| `cosmic-comp/0006-upstream-hold-client-buffers-until-vblank` | 121 | 11 | 2 (`+32/-5`) | — | Low | Pure upstream PR |
| `cosmic-comp/0007-aero-glass-blur-and-shaders` | 4,059 | 61 | 10 (`+1,413/-398`) | 3 (`+1,617`) | High | Isolated module + wait on blur hook |
| `cosmic-comp/0008-aero-window-and-layer-glass-frames` | 5,145 | 104 | 11 (`+1,340/-349`) | 3 (`+2,389`) | High | Isolated module + wait on SSD/frame hook |
| `cosmic-comp/0009-aero-window-animations-and-minimize` | 2,300 | 60 | 12 (`+599/-131`) | 3 (`+998`) | Med | Isolated module + wait on anim/rect hook |
| `cosmic-comp/0010-aero-peek` | 1,027 | 10 | 4 (`+88/-27`) | 1 (`+829`) | Low | Isolated module + propose peek protocol |
| `smithay/0001-output-logical-size-ceil` | 44 | 4 | 2 (`+4/-4`) | — | Low | Pure upstream PR (`Smithay/smithay`) |
| `cosmic-panel/0001-upstream-panel-popup-and-dmabuf-fixes` | 512 | 23 | 10 (`+208/-87`) | — | Med | Pure upstream PRs (5 fixes) |
| `cosmic-panel/0002-aero-superbar-and-tray-framing` | 1,047 | 33 | 11 (`+228/-73`) | 1 (`+452`) | Med | Isolated module + wait on panel hook |
| `cosmic-notifications/0001-honor-config-anchor` | 81 | 6 | 1 (`+31/-4`) | — | Low | Pure upstream PR |
| `cosmic-workspaces/0001-upstream-inline-workspace-rename` | 361 | 19 | 5 (`+197/-7`) | — | Low | Pure upstream PR |
| `cosmic-workspaces/0002-aero-glass-overview` | 857 | 8 | 2 (`+73/-174`) | 1 (`+515`) | Low | Isolated module + wait on overview tokens |
| `cosmic-applets/0001-audio-middle-click-mute` | 100 | 6 | 2 (`+38/-11`) | — | Low | Pure upstream PR |
| `cosmic-apps/0001-libcosmic-hide-headerbar-close-when-ssd` | 10 | 1 | 1 (`+1/-0`) | — | Low | Pure upstream PR (`libcosmic`) |
| `cosmic-apps/0002-libcosmic-iced-skip-noop-present-and-damage` | 520 | 16 | 8 (`+284/-44`) | — | High | Pure upstream PR (`pop-os/iced`) |
| `cosmic-apps/0003-libcosmic-layer-live-settings-after-surface-creation` | 11 | 1 | 1 (`+1/-1`) | — | Low | Pure upstream PR (`libcosmic`) |

## Ranked general-purpose upstream PR pitches

Ordered by patch surface retired per general-purpose upstream feature (framed for all COSMIC users, zero Aero specifics):

1. **Direct bug-fix & protocol-completion wave (13 patches retired immediately, -2,400L, -118 hunks):**
   - `cosmic-comp`: `0001`–`0006` (KMS explicit-sync buffer lifetime on NVIDIA, fractional-scale ceiling + popup workarea, XWayland `_NET_WORKAREA`, layer fractional scale, `zcosmic_workspace_handle_v2::rename`, drag z-order) + GL target restore and hollow shadow cutout from `0007`.
   - `smithay`: `0001` (fractional logical output size ceiling).
   - `cosmic-panel`: `0001` (5 fixes: inverted `blur_hook`, decoupled `dirty_popup` + frame-0 skip, dmabuf v4 default feedback, popup keyboard focus preservation, EGL popup surface recreation).
   - `cosmic-notifications/0001`, `cosmic-workspaces/0001`, `cosmic-applets/0001`, `cosmic-apps/0001`–`0003`.
2. **Composable blur post-process & layer-surface effect stage (`cosmic-comp` — retires `0007` + layer-frame half of `0008`, ~5,000L):**
   - Allow loading optional GLSL fragment post-process shaders from `$XDG_DATA_DIRS` (matching `assets/shaders/`), pass per-surface state uniforms (`active`, `maximized`, `alpha`, `window_rect`), expose grow-only blur FBO pooling, and add config-driven layer-shell popup shadows/framing.
3. **Configurable SSD decoration metrics, per-app decoration policy & outer-frame extents (`cosmic-comp` — retires window-frame half of `0008`, ~4,000L):**
   - Expose configurable SSD border/titlebar extents (`SsdMargins`), custom caption button rendering/hover hooks, per-app-ID SSD/CSD rules in `decoration.rs`, and `CosmicMapped::outer_frame_extents()` so tiling/snapping/shadows respect compositor-drawn rims without patching `window.rs` or `tiling/mod.rs`.
4. **Configurable window animation curves, panel-relative minimize rects & toplevel-peek protocol (`cosmic-comp` — retires `0009` + `0010`, ~3,300L):**
   - Add config-driven open/close/minimize/snap animation durations/easings, fix panel-relative coordinate composition in `toplevel_management::minimize_rectangle`, and define a `cosmic-toplevel-peek` protocol for desktop/window preview ghosting.
5. **Panel glass pass-through, edge bevels, tray hover hooks & compositor-delegated popup framing (`cosmic-panel` — retires `0002`, ~1,024L):**
   - Allow transparent compositor-glass panel fills, configurable edge bevels, per-applet tray hover framing, and a panel setting to delegate depth-1 popup framing/corner-radius policy to `cosmic-comp`.
