# Stage 2 Mechanical Visual Validation & Tweak Runbook (`nix-pc` + `ds4.1f`)

> **STRICT STAGE BOUNDARY:** Do **not** execute Stage 2 on the laptop or during headless CI validation. Execute Stage 2 **only** on `nix-pc` inside a live hardware-accelerated COSMIC Wayland session.

---

## 1. Copy-Paste `nix-pc` Deployment & Handoff

Execute these exact commands on `nix-pc` in order.

### Step 1.1 — Clone the repository onto `nix-pc`
```bash
git clone https://github.com/aean0x/cosmic-aerospace.git ~/aerospace
cd ~/aerospace
```

### Step 1.2 — Wire into the shared multi-host NixOS flake
Add the flake input and `nix-pc` host wiring in your shared NixOS flake (`flake.nix`):
```nix
{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    aerospace.url = "github:aean0x/cosmic-aerospace";
  };

  outputs = { self, nixpkgs, aerospace, ... }: {
    nixosConfigurations.nix-pc = nixpkgs.lib.nixosSystem {
      system = "x86_64-linux";
      modules = [
        { nixpkgs.overlays = [ aerospace.overlays.default ]; }
        aerospace.nixosModules.default
        ./hosts/nix-pc/configuration.nix
        {
          programs.aerospace = {
            enable = true;
            scaleFactor = 1.0;
            panel.height = 40;
            greeter.enable = true;
          };
        }
      ];
    };
  };
}
```
If using Home Manager on `nix-pc`, also import `aerospace.homeManagerModules.default` and set `programs.aerospace.enable = true;`.

### Step 1.3 — Switch `nix-pc` and log into COSMIC
```bash
sudo nixos-rebuild switch --flake /path/to/your-nixos-config#nix-pc
```
Reboot (or restart the display manager), select the **COSMIC** session in `cosmic-greeter`, and log in.

### Step 1.4 — Hand off to `ds4.1f` on `nix-pc`
In a COSMIC terminal on `nix-pc`:
```bash
cd ~/aerospace
export OPENROUTER_API_KEY="sk-or-..."
export VISION_MODEL="deepseek/deepseek-v4.1-flash-1214"
```
Then instruct `ds4.1f` to follow **Section 2** below verbatim, step by step, without skipping or improvising.

---

## 2. Linear Mechanical Execution Procedure (`ds4.1f`)

Follow steps **1 through 7** strictly in order. Never feed full 1080p/1440p/4K screenshots directly to the vision model.

1. **Verify live Wayland session and tools:**
   ```bash
   cd ~/aerospace
   test -n "${WAYLAND_DISPLAY:-}"
   command -v grim || command -v cosmic-screenshot
   nix develop --command python3 -c "import PIL, json; print('OK')"
   ```
   Expected output: `OK` and exit code `0`.

2. **Arrange the baseline desktop fixture on `nix-pc`:**
   - Open two SSD windows side by side over a textured wallpaper (left window active/focused, right window inactive/unfocused).
   - Keep the 40px bottom Superbar visible with `aero-start`, `aero-tasks`, and `aero-show-desktop`.
   - Record optional window bounding boxes if auto-detection misses a window:
     `export STAGE2_WINDOW_RECT="x,y,w,h"` and `export STAGE2_INACTIVE_RECT="x,y,w,h"`.

3. **Run the capture + deterministic probe + per-crop `ds4.1f` validation loop:**
   ```bash
   cd ~/aerospace
   STAGE2_INTERACTIVE=1 ./scripts/stage2-visual-loop/visual-loop.sh
   ```
   For non-interactive execution (reusing pre-staged fixtures):
   ```bash
   cd ~/aerospace
   ./scripts/stage2-visual-loop/visual-loop.sh
   ```
   What the script executes automatically on each iteration `N` (`1..5`):
   - Runs `scripts/stage2-visual-loop/capture-suite.sh stage2-captures/iter-N`, producing 7 strictly `<=800x800` px crops (`caption-buttons-2x.png`, `corner-bevel-2x.png`, `titlebar-halo-2x.png`, `superbar-gloss-2x.png`, `start-orb-2x.png`, `start-menu-split.png`, `glass-reflection.png`) with 2x nearest-neighbor upscaling (`Image.Resampling.NEAREST`) on all 5 crisp detail crops.
   - Runs `scripts/stage2-visual-loop/probe-metrics.py stage2-captures/iter-N stage2-captures/iter-N/metrics.json` to measure titlebar height, border width, Superbar height, 1px bevel luminance step, active/inactive saturation delta, Laplacian blur variance ratio, and titlebar text halo boost deterministically.
   - Sends **one API request per check** in `scripts/stage2-visual-loop/RUBRIC.json` with **only that check's single zoomed crop** (`"detail": "original"`, `"max_tokens": 4096`) plus its matching `metrics.json` fields.
   - Aggregates all per-check JSON files into `stage2-captures/iter-N/summary.json` and logs any failures to `VISUAL_BUGS.md`.

4. **Check convergence output:**
   ```bash
   jq '{iteration, weighted_score, min_weighted_score, blockers, max_blockers, converged, failed_ids: [.failed_checks[].failure_id]}' \
     stage2-captures/iter-1/summary.json
   ```
   - **PASS / STOP CONDITION:** `weighted_score >= 90` **AND** `blockers == 0` (`converged == true`). Stop immediately and report success.

5. **If `converged == false`, inspect each `failure_id` in `summary.json`:**
   - Look up the exact `failure_id` in **Section 3 (Tweak Lookup Table)**.
   - Apply **only** the single mapped tweak within its safe adjustment range and direction.
   - Execute the exact hot-reload or rebuild command from that row.

6. **Re-run the next iteration:**
   - Press Enter in `visual-loop.sh` (or re-run `./scripts/stage2-visual-loop/visual-loop.sh`) and re-check `summary.json`.
   - Maximum iterations: `MAX_ITERS=5`.

7. **Mandatory stop condition on unmapped or exhausted failures:**

> **HARD STOP GUARDRAIL:** If you hit any failure outside this Tweak Lookup Table, or if a failure persists after exhausting its safe adjustment range, log it in `VISUAL_BUGS.md` with the failing crop path and `metrics.json` excerpt and **STOP** — do not invent workarounds, do not rewrite shaders or architecture, and do not guess.

---

## 3. Explicit Tweak Lookup Table

Every check ID in `scripts/stage2-visual-loop/RUBRIC.json` maps 1:1 to a row below.

| Failure ID (`RUBRIC.json`) | Exact File Path | Exact Constant / Uniform / RON Key / CSS Property | Safe Adjustment Range & Direction | Exact Hot-Reload or Rebuild Command |
| :--- | :--- | :--- | :--- | :--- |
| `caption_buttons` | `patches/cosmic-comp/0002-win7-ssd-glass-frame-and-captions.patch` (patches `src/shell/element/aero_decorations.rs`) | `button_h` (`20.0`), button widths (`29.0` Min, `27.0` Max/Restore, `49.0` Close), `side_inset` (`8` normal / `4` max), Close red gradient alpha (`0.95..0.99`) | `button_h`: `18.0..22.0` (increase if glyphs clip); Close width: `46.0..52.0`; `side_inset`: `6..10` normal / `2..6` max; Close alpha: `0.90..1.00` | `./scripts/stage1-validate.sh && sudo nixos-rebuild switch --flake /path/to/your-nixos-config#nix-pc` (then re-login COSMIC) |
| `corner_bevel_and_frame` | `patches/cosmic-comp/0002-win7-ssd-glass-frame-and-captions.patch` (patches `src/shell/element/window.rs` & `src/backend/render/mod.rs`) | `FRAME_BORDER` (`8`), corner radius `(6.0 * scale)`, outer dark bevel / inner white specular stroke alphas in `window.rs` bevel rings | `FRAME_BORDER`: `7..9`; corner radius: `5.0..7.0`; increase inner white highlight alpha (`+0.05..+0.20`, cap `0.90`) or outer dark alpha (`+0.05..+0.20`, cap `0.85`) if `bevel_luminance_step.delta_luma < 0.22` | `./scripts/stage1-validate.sh && sudo nixos-rebuild switch --flake /path/to/your-nixos-config#nix-pc` (then re-login COSMIC) |
| `titlebar_halo_and_font` | `patches/cosmic-comp/0002-win7-ssd-glass-frame-and-captions.patch` (patches `src/shell/element/window.rs` & `src/shell/element/aero_decorations.rs`) and `~/.config/cosmic/com.system76.CosmicComp/v1/decoration_preference` | `SSD_HEIGHT` (`30`), `SSD_HEIGHT_MAXIMIZED` (`22`), `TitleGlowCanvas` glow alpha multiplier (`0.34 * glow_mult`), `decoration_preference` (`ServerSide`) | `SSD_HEIGHT`: `29..31`; `SSD_HEIGHT_MAXIMIZED`: `21..23`; raise `TitleGlowCanvas` alpha (`0.34 -> 0.45..0.60`) if `titlebar_text_halo.halo_luma_boost < 0.08`; ensure `decoration_preference` is `ServerSide` if double titlebars appear | Hot-reload RON: `printf 'ServerSide\n' > ~/.config/cosmic/com.system76.CosmicComp/v1/decoration_preference`; patch change: `./scripts/stage1-validate.sh && sudo nixos-rebuild switch --flake /path/to/your-nixos-config#nix-pc` |
| `superbar_gloss_bevel` | `~/.config/cosmic/com.system76.CosmicPanel.Panel/v1/{size,opacity,border_width}` and `patches/cosmic-panel/0001-win7-superbar-gloss-background.patch` (patches `cosmic-panel-bin/src/iced/elements/background.rs`) | RON `size` (`Custom(40)`), `opacity` (`0.85`), `border_width` (`1.0`); patch `offset: 0.50` horizon stop & `inner_specular` / `outer_dark` RGBA | RON `size`: `Custom(38)..Custom(42)` (target `40`); `opacity`: `0.70..0.92` (lower for more blur, raise for stronger gloss contrast); `border_width`: `1.0` (do not set `0.0`); `inner_specular` alpha: `0.35..0.65` | Hot-reload RON: edit `~/.config/cosmic/com.system76.CosmicPanel.Panel/v1/{size,opacity,border_width}` then `systemctl --user restart cosmic-panel.service` (or `pkill -USR1 cosmic-panel`); patch change: `./scripts/stage1-validate.sh && sudo nixos-rebuild switch --flake /path/to/your-nixos-config#nix-pc` |
| `start_orb` | `crates/aero-start/src/{orb,app}.rs` and `~/.config/cosmic/com.system76.CosmicPanel.Panel/v1/padding_override` | Orb image dimensions from `PanelMetrics::for_height` (`40.0` standard / `30.0` small), `orbs/orb-*.png` sprite lookup via `AERO_GLASS_ASSETS_DIR`, RON `padding_override` (`Some(0)`) | Orb size: `36.0..40.0` (reduce to `38.0` if top/bottom clips inside 40px panel); keep `padding_override` at `Some(0)` | Hot-reload RON: `printf 'Some(0)\n' > ~/.config/cosmic/com.system76.CosmicPanel.Panel/v1/padding_override`; crate edit: `./scripts/stage1-validate.sh && sudo nixos-rebuild switch --flake /path/to/your-nixos-config#nix-pc` |
| `start_menu_split` | `crates/aero-start/src/{config,theme}.rs` and `crates/aero-start/src/view/{mod,sidebar,categories,results,search_bar}.rs` | Persisted `popup_width` (`480..=1100`, default `700`), `popup_height` (`420..=920`, default `490`), `sidebar_width` (`48..=182`, icon-only `<= 76`, default `182`), `AERO_CORNER_GLOW_INTENSITY` (`0.62`), `AeroPalette::resolve` (`glass_overlay_stops`, `#F1F4FA` Col 2 frost & search well) | Sidebar width: `48..=182`; popup width: `480..=1100`; popup height: `420..=920`; glass overlay stops come from `aero_common::dwm::glass_overlay_stops` | Crate edit: `./scripts/stage1-validate.sh && sudo nixos-rebuild switch --flake /path/to/your-nixos-config#nix-pc` |
| `glass_color_and_reflection` | `~/.config/cosmic/com.aerospace.AeroGlass/v1/{hue,saturation,brightness,intensity,reflection_intensity,translate_reflection,enable_corner_glow,noise}` | RON keys `hue` (`204.0`), `saturation` (`46.0`), `brightness` (`76.0`), `intensity` (`50`), `reflection_intensity` (`75`), `translate_reflection` (`true`), `enable_corner_glow` (`true`), `noise` (`0.015`) | `hue`: `198.0..212.0`; `saturation`: `35.0..65.0` (raise if `active_vs_inactive_desaturation.delta_saturation < 0.05`); `brightness`: `68.0..84.0`; `intensity`: `35..80`; `reflection_intensity`: `55..95` (raise if diagonal sheen is faint); `noise`: `0.008..0.025` | **Zero-rebuild live hot-reload** (via `cosmic-comp` `theme.rs` watcher): `printf '85\n' > ~/.config/cosmic/com.aerospace.AeroGlass/v1/reflection_intensity` (takes effect immediately; sync final values back into `nix/modules/nixos.nix` / `home-manager.nix`) |

---

## 4. Exact Convergence & Artifact Checklist

- `stage2-captures/iter-N/capture-manifest.json` exists and every crop is `<= 800x800` px.
- `stage2-captures/iter-N/metrics.json` exists with `all_crops_within_800x800 == true`.
- `stage2-captures/iter-N/summary.json` exists with `weighted_score >= 90` and `blockers == 0` (`converged == true`).
- If stopped by the Hard Stop Guardrail, `VISUAL_BUGS.md` contains the failing check ID, crop path, and `metrics.json` excerpt.
