# Changelog — R&S Studio by rinphetamin

## v1.2.3 (2026-12-31) — Native GPU Soft-Reset, Eviction Thrash Fix, Achievements Wiring, Bundled Mod-Core, F-Row Hotkey Protection & F9/F10 Sync

- **Unified F9 & F10 Opacity (`0%–100%`, 5% Steps) (`larp-game`, `overlay.rs`, `studio_perf.rs`, `minibar.rs`, `studio_ui.rs`, `panels/studio/menu.rs`, `i18n_vi.rs`, `vi.ts`):**
  - Applies `panel_opacity` (`Overlay & F10 opacity` / `Độ trong suốt bảng F9 & F10`) to both the F9 overlay (full HUD + minibar) and the F10 in-game menu (including Color Studio).
  - Expands choices to 21 steps from `0%` to `100%` in `5%` increments (default `80%`), removes hidden `20%`/`190`/`215` alpha floors, and eliminates F10 triple alpha stacking so `0%` leaves the background completely transparent while keeping text, selection bars, and 1px borders legible for live color grading.
  - Exposes `panel_opacity` as a live-preview interactive slider in Native F10 and invalidates `BackdropCache` + off-present paint tick immediately on change.
- **DLSS 5 12 GB+ VRAM Guardrail & Re-Enable Fix (`neural.rs`, `hooks.rs`, `settings/mod.rs`, `larp-game`, `i18n_vi.rs`, `vi.ts`):**
  - Classifies `≥ 11 GiB` physical GPUs (e.g. RTX 4070 SUPER 11,997 MiB) as `large_card` even when Windows shrinks the dynamic DXGI budget below `10 GiB`, preventing premature `384 MiB` reserve + `roomy` deadlocks.
  - Separates WDDM eviction (`EVICTION_STREAK_LIMIT = 6`) from slow-frame stalls (`SLOW_STREAK_LIMIT = 12`) with accurate logs and adds a 5-second grace window after live graphics / `Frame Warp` / soft-reset changes so brief transitions never kick DLSS 5 off for 60s.
  - Clears guardrail cooldown immediately on explicit user re-enable (`Off → On`, `F3`, lowering `NR resolution`, changing `NR preset`, or F10 `Reset GPU / FG`) and surfaces rate-limited in-game toast notices showing exact VRAM headroom + guidance (`NR Scale 75%/50%` or `Force on`).
  - Aligns Classic & Native `neural_rendering` description text and Vietnamese localization.
- **Native GPU Soft-Reset & Eviction Thrash Fix (`hooks.rs`, `textures.rs`, `space.rs`, `screen_streamline.rs`, `screen.rs`, `tickhold.rs`, `settings/mod.rs`, `neural.rs`, `panels/studio/menu.rs`):**
  - Eliminates the 5-second `MakeResident` WDDM thrash loop that triggered `DXGI_ERROR_DEVICE_HUNG (0x887A0006)` on tight VRAM: enforces free VRAM headroom (`max(512 MiB, strayed + 256 MiB)`), adds exponential backoff (`15s → 30s → 60s`, resetting only after `strayed` drops by `≥ 64 MiB`), restricts texture reclaim to drawn render targets (`≤ 128` objects / `512 MiB`), and caps space heap reclaim at `128` heaps (`128 MiB`).
  - Adds automatic safe soft GPU/FG reset (purge idle heaps + `make_room()` via `Submission::still` + Streamline FG re-arm + `tickhold::reset()`) on live graphics/DLSS/NR/PT/FG setting changes and `≥ 512 MiB` resize bursts — matching the pause-map `V` reset without leaving the world.
  - Adds a manual **Reset GPU / FG** (`Flush now`) button directly above **Exit Game** on the F10 Native PC tab.
  - Adds a rate-limited `DLSS 5 VRAM Warning` notice when `neural_rendering = force on` runs over budget or with `≥ 384 MiB` evicted for `30+` consecutive frames (keeps `force on` unlocked).
- **End-to-End Achievements (`Thành tựu`) Wiring (`config.rs`, `process.rs`, `types.ts`, `trophies.ts`, `main.ts`, `vi.ts`):**
  - Enables `trophies = true` (`LARP_ACHIEVEMENTS=1`) by default and persists/emits `LARP_ACHIEVEMENT_TOASTS`, `LARP_ACHIEVEMENT_SIZE`, `LARP_ACHIEVEMENT_PLACE` (all 6 screen corners), `LARP_ACHIEVEMENT_VOLUME` (`0`/`25`/`50`/`85`), and `LARP_ACHIEVEMENT_PROGRESS`.
  - Connects the Trophies page Customize drawer, preview screen, chime playback, toggle switches, and complete Vietnamese translations.
- **Bundled MIT-Licensed VISE + ViceHook Mod-Core (`scripts/build-release.ps1`, `.gitignore`, `updater.rs`):**
  - Packages all 24 clean MIT VISE + ViceHook mod-core entries (15 root/sub files including `scripts/lib/` & `licenses/{VISE,vicehook}.txt` + 9 `native/` mirror entries) into `rs-studio-win64.zip` via gitignored `mod-core/` (`-ModCoreDir`) with per-entry SHA-256 verification.
- **F-Row Hotkey Protection & Menyoo Conflict Fix (`menyoo.rs`, `process.rs`, `panels/mod.rs`, `window.rs`, `settings/mod.rs`, `mnk.rs`, `main.ts`, `vi.ts`):**
  - Fixes `window.rs` ignoring `first_person_key = off` on `F7` and gates single F-key hotkeys (`F3`, `F5`, `F6`, `F7`, `F8`, `F9`, `F10`, `F11`, `F12`) in both Native and Classic on unmodified presses (`!Ctrl && !Alt && !Shift`) so chords like `Ctrl+F7` and `Shift+F6` never hijack R&S Studio toggles.
  - Remaps Menyoo DX12 colliding hotkeys (`open_key` → **`Insert` (`45`)**, `waypoint_key` → **`Home` (`36`)**, `detached_cam_hotkey` → **`End` (`35`)**) on install and on Play launch while preserving non-colliding user choices.
- **Hide Real FPS in F9 & Sync Post-FG FPS + FG Multiplier in F10 (`studio_perf.rs`, `minibar.rs`, `perf.rs`, `facts.rs`, `studio_ui.rs`):**
  - Removes the secondary `real` (`thực`) FPS sub-line in F9 Full/Simple and collapses the minibar to a single post-FG `FPS` readout.
  - Publishes live post-FG FPS and measured FG multiplier from the F9 sampler (`LATEST_SHOWN_FPS`, `LATEST_FG_MULT`) and propagates OptiScaler XeFG multiplier (`LARP_OPTISCALER_XEFG_MULT`) through `facts.rs` so the F10 top bar and FG pill match F9 (`XeSS FG 6x` + post-FG FPS instead of stale `DLSS FG 2x` + real FPS).
- **Taskbar Icon Fix (`program.rs`, `icon.rs`, `window.rs`, `system/mod.rs`, `native/apps/game/src/main.rs`, `native/apps/game/build.rs`, `apps/larp/build.rs`, `lifecycle.rs`):**
  - Embeds a 3-level Win32 PE `RT_ICON` + `RT_GROUP_ICON` resource tree directly inside `.pcdata` of generated `native\rinphetamin.exe` (multi-size `16–128` 32bpp bottom-up DIB from `MicrosoftGame.config` logos with R&S Studio `icon.ico` fallback) without adding extra PE sections, and notifies Explorer via `SHChangeNotify(SHCNE_UPDATEITEM)`.
  - Embeds `launcher/src-tauri/icons/icon.ico` directly into both `rinphetamin.exe` and `rinphetamin-native.exe` via pure-Rust Win32 `.res` linker inputs (zero new dependencies).
  - Hooks `RegisterClassExA` to populate `hIcon`/`hIconSm`, adds `WS_EX_APPWINDOW` to the borderless game window, prioritizes `LoadImageW` (PE resource ID `1`) and `CreateIconFromResourceEx` with bottom-up DIB fallback, applies icons before & after `ShowWindow` plus on `TaskbarCreated`, logs `WM_GETICON`/`GCLP_HICON*` readback, and applies the embedded PE icon in Classic mode (`lifecycle.rs`).
- **Same-Tag Hotfix Auto-Detect (`updater.rs`, `types.ts`, `main.ts`, `vi.ts`):**
  - Compares `RSSTUDIO_BUILD_ID` (`<12hex>-<14digits>`) extracted from release notes (newest valid ID, ignoring SHA-256 hashes; fallback to asset `updated_at` `≥ 1h` newer) when local and remote tags match, surfacing a dedicated **Hotfix Available** banner/modal for 1-click SHA-256-verified in-place replacement on subsequent hotfixes.
- **Full Vietnamese Setting Descriptions (`vi.ts`):**
  - Translates all 81 remaining English setting labels and descriptions (`aspect_ratio`, `supersampling`, `Stretch`, `HDR & FX`, `Ray Tracing`, `Audio`, `Overlay`, and controller chord hints).
- **FG 4× / 6× Ghosting Warning (`main.ts`, `settings.rs`):**
  - Adds OptGuard and settings-audit warnings (`fg_4x_ghosting` and updated `optiscaler_high_mult_latency`) warning that 4×/6× Frame Generation can cause ghosting and added latency on systems unable to sustain high base FPS.

## v1.2.2 (2026-12-30) — DLSS 5 Force On, XeSS + OptiScaler 6× Auto-Adopt/Fallback, Heavy RT/VRAM Optimizer & Classic Log Cleanup

- **DLSS 5 `force on` ("Bắt buộc bật") End-to-End (`larp-game`, `neural.rs`, `nr.rs`, `settings/mod.rs`, `settings.rs`, `main.ts`):**
  - Adds `NR_FORCE = "force on"` across both Native and Classic settings tables and parses `"2" | "force" | "force on"`.
  - Adds `FORCED` override and `ask_force()` in Native (`neural.rs`) and Classic (`nr.rs`) to clear pause state and bypass VRAM guardrails when explicitly requested.
  - Updates launcher `isNrEnabled()` checks, F3 toggle, and OptGuard warnings so `force on` clearly warns that VRAM safety protection is disabled.
- **XeSS + OptiScaler 6× Auto-Adopt, 1-Click Foreign Backup/Restore & Fallback (`optiscaler_xefg.rs`, `process.rs`, `main.rs`, `main.ts`):**
  - Auto-adopts older unmarked OptiScaler `dxgi.dll` files (verifying OptiScaler markers) while preserving non-OptiScaler foreign DLLs.
  - Adds `inspect_status`, `backup_foreign_and_install` (`dxgi.dll.rs-backup`), and `restore_foreign_backup` IPC commands plus inline status bar and `"optiscaler-warning"` event toast.
  - Falls back to `MFGUnlocker` (RTX 40) or SM86 FG (RTX 30) whenever OptiScaler is not armed instead of silently clamping to DLSS 2×.
  - Removes stale `(OptiScaler needs DLSS)` label and `2×` clamp when OptiScaler XeFG is enabled, and auto-enables `frame_generation = 2x` when toggling `optiscalerXefg` on.
- **Heavy RT / Ultrawide VRAM Optimization & Windows Developer Mode Check (`settings.rs`, `pcsetup.rs`, `main.rs`, `main.ts`):**
  - Tunes 8 GB (`frame_generation` capped at `2x`, `path_tracing`/`standalone_rtao`/`full_reflections` off) and 12 GB high-res (`full_reflections = off`, `texture_streaming_quality = medium`, `upscaler_mode = quality`, `rtFarObjects = false`).
  - Adds `optiscaler_blocked_dxgi`, `heavy_full_reflections`, `heavy_rt_far_objects`, and `classic_8gb_texture_detail_full` warnings plus a 1-click **"Optimize heavy RT/Upscale (1-click)"** banner on the Play page (with `settings.ini` backup).
  - Adds a **Windows Developer Mode** diagnostic card in the Optimize tab with a 1-click link to `ms-settings:developers`.
- **Classic Fallback Unknown-Key Log Cleanup (`crates/larp-hle/src/settings.rs`, `mnk.rs`):**
  - Downgrades 60+ known Native-only/legacy `settings.ini` keys and 4 retired `bindings.ini` keys from `WARN` to `DEBUG` in Classic fallback mode.

## v1.2.1 (2026-12-30) — XeSS + OptiScaler 6×, DLSS 5 12 GB Stability, Live 2-Way F10 Sync & UI/i18n Polish

- **OptiScaler + `dlssg-to-xefg` (2×–6×) & XeSS Frame Gen Routing (`generate.rs`, `optiscaler_xefg.rs`, `process.rs`, `runtimes.rs`, `unlock.rs`, `support.rs`):**
  - Routes `frame_generator = xess` through Streamline DLSS-G inside the native engine when OptiScaler is active (works live when toggled in F10) and preserves `Dx12Upscaler=xess` when Ray Reconstruction is off.
  - Auto-adopts unmarked R&S Studio/Tequila `OptiScaler.ini` and byte-identical managed DLLs while continuing to preserve foreign player-owned `dxgi.dll`.
  - Stops exporting `LARP_OPTISCALER_XEFG=1` when runtime sync fails, surfaces exact warnings in `launcher.log` and Settings (`optiscaler_missing_runtimes`), includes `optiscaler` and `dlssg-to-xefg` in bulk install when enabled (while excluding `mfg`), logs the active `dxgi.dll` path in `rinphetamin-native.log`, and appends the `OptiScaler.log` tail to `support-bundle.txt`.
- **DLSS 5 (`neural_rendering`) 12 GB VRAM & Ultrawide Budget Fixes (`neural.rs`, `frames.rs`, `process.rs`):**
  - Adds realistic `nvngx_dlssnr.dll` model VRAM to `needs()` (~830 MiB at 3440×1440 instead of only ~57 MiB bridge textures).
  - Switches eviction-spiral detection to `frames::latest()` (reacts immediately to 260–444 ms stalls masked by the 90-frame median), cuts spiral threshold from 15/10 frames down to **4 frames**, and adds a **60 s cooldown** (`EVICTION_COOLDOWN`).
  - Tightens high-res (`≥3440×1440` / 4K) `stream_budget` caps for **12 GB** (`4608/512` → **`3584/256 MiB`**, freeing 1.28 GiB VRAM) and **8 GB** (`2600` → **`2048 MiB`**, preventing PCIe RAM spill slowdowns).
- **Live 2-Way F10 ↔ Launcher Sync, 3-Choice Conflict Modal, Full VI i18n & Layout Fix (`main.ts`, `rinphetamin-ui.css`, `vi.ts`, `controls.ts`, `settings/mod.rs`, `panels/f1`):**
  - Fixes narrow 1-column text wrapping in Settings rows via flex wrap and stacked wide segmented controls.
  - Completes 220+ Vietnamese translations and clarifies `Preset PS5 Pro` (applied on `Series X`).
  - Upgrades `OptGuardModal` to 3-choice conflict resolution (`path_tracing ↔ standalone_rtao`, `neural_rendering ↔ path_tracing`, `optiscalerXefg ↔ xemfgStandalone/useMfgUnlocker`) and syncs `settings.ini` live between Launcher and F10 every 500 ms.
- **Accurate Telemetry Engine Detection (`telemetry.rs`):**
  - Labels Classic fallback sessions (`larp_gpu::host` without `rinphetamin_pc::`) as `Classic (fallback)` even when startup fallback headers scroll out of the log tail.

## v1.2.0 (2026-12-30) — R&S Color Studio, 12-Tab Settings & Ctrl+K, Corona Fix, 5-Engine Neo-Graphite Matte UI, Auto-Sync Việt hóa v3.0.1 & Smart Warnings

- **R&S Color Studio (Lightroom & DaVinci) + `NCG Trắng Sáng` + `yellow_filter` Fix (`color_studio.rs`, `color-studio.ts`, `main.ts`, `vi.ts`, `i18n_vi.rs`):**
  - Full live cinematic color grading pipeline in linear space before RenoDX HDR (zero tinting of HUD, minimap, F9/F10, or Menyoo): Exposure/Contrast/Highlights/Shadows/Whites/Blacks/Temp/Tint/Vibrance/Saturation/Skin Protect, DaVinci 3-Way Wheels (Lift/Gamma/Gain), Split Toning, Filmic Curve (Pivot/Toe/Shoulder), Clarity/Halation/Film Grain/Vignette, Split Wipe preview, and custom JSON import/export presets.
  - Adds **`NCG Trắng Sáng`** preset (clean neutral white look inspired by VODKA/NCG, automatically setting `yellow_filter = 0%`). Selecting `NVE Crystal` or `Natural` also neutralizes `yellow_filter = 0%`; selecting `default` restores it.
  - Clarifies `Yellow filter` across Launcher (`vi.ts`), F10 overlay (`i18n_vi.rs`), and both game settings tables (`0%` = remove yellow tint completely, `100%` = vanilla yellow).
- **5-Engine Neo-Graphite Matte UI v2.0 & 1:1 Overlays Kit (`theme.css`, `rinphetamin-ui.css`, `splash.ts`, `minibar.rs`, `trophy.rs`, `canvas.rs`, `studio_perf.rs`, `studio_ui.rs`):**
  - Unifies all 5 engines and 24 UI surfaces to Neo-Graphite Matte v2.0 (`audit-design-system.ps1`: **0 violations**).
  - Ports the full 1:1 `rs-studio-overlays-kit.html` design to in-game overlays (F9 Performance Panel, F10 Settings Menu, Minibar, Trophy Toast, Concept A Intro Splash with Replay Intro).
  - Fixes Home Hero `•••` overlap (moves Color Studio into sidebar + `•••` menu), cleans CPU HUD naming, fixes Quick Setup VRAM meter race, and tunes 12 GB+ High/Ultra presets (`texture_streaming_quality = high`, `upscaler_sharpening = 0.4`).
- **12-Tab Settings Parity, `Ctrl+K` Search & Debug Tab (`settings.rs`, `main.ts`, `debug_vars.rs`):**
  - Synchronizes 66+ Native INI fields and 7 `LaunchOptions` across 12 dedicated tabs with instant `Ctrl+K` search and a live `LARP_*` / `RS_*` / `RSSTUDIO_*` Debug variable editor.
- **Corona Size/Intensity Controls & Issue #129 Dynamic Lens-Flare Fix:**
  - Adds live corona size and intensity controls plus dynamic lens-flare scaling to prevent oversized streetlamp/headlight halos.
- **OptiScaler Compatibility, 8 GB Ultrawide Protection & 6 Non-Blocking Smart Warnings (`settings.rs`, `main.rs`, `main.ts`):**
  - Restores DLSS/RR/PT compatibility under OptiScaler.
  - Optimizes 8 GB GPU defaults at `≥2560×1080` (`stream_budget = 2400 MiB`, `2200 MiB` at `≥3440×1440`, `FG = 2x` max default, `upscaler_sharpening = 0.3`).
  - Adds 6 non-blocking inline warnings without hard-locking user choices: `vram_8gb_fg3x_uw`, `optiscaler_high_mult_latency`, `pt_full_high_fg_latency`, `nr_plus_pt_heavy`, `ram_16gb_vram_spill`, and `yellow_filter_overrides_preset`.
- **Auto-Sync Việt hóa `v3.0.1` (`viethoa.rs`, `updater.rs`, `main.ts`):**
  - Distinguishes outdated complete packs (`updateAvailable = true`, `Có bản mới` / `Update VietHoa`) from genuinely broken/missing files (`repair = true`).
  - Automatically updates existing VietHoa installations silently on startup via `sync_viethoa_if_outdated` (never installs for users who didn't opt in, preserves Disabled state, skips custom `LARP_VIETHOA_DIR`, atomic backup/rollback).
  - Opens `updater.rs` release allowlist strictly for `packages/viethoa/*` for offline All-in-One updates.
  - Rebuilt `rinphetamin-VietHoa.dll` (`PRIMARY`) with session ID logging.
- **Core Stability, Crash Diagnostics & Clean Telemetry (`process.rs`, `telemetry.rs`, `safety`):**
  - Guards Menyoo/DXGI/stray-EXE conflicts, fixes `settings.rs` `rewrite()`, isolates W7 DXGI budget samples, and fixes PT H0b age bit-shift.
  - Detects `dstorage: request failed: zlib` corrupted game archives (naming the exact `.rpf`, e.g. `data.rpf`) and third-party overlay sampler conflicts (`pipelines are not kept ... had samplers before`).
  - Filters stale `crashes.log` entries from prior sessions by UNIX timestamp and tightens `latest_launcher_session_start()` marker matching.

## v1.1.0 (2026-12-30) — Việt hóa v3.0 (GenZ / Đường phố), 1-Click Menyoo DX12, Built-in Zero-Overhead ReShade Presets & v0.8.3-rc2 Upgrades

- **Việt hóa GenZ / Đường phố v3.0 (`RSStudio-VietHoa-v3.0.zip` & All-in-One `rs-studio-win64-viethoa.zip`):**
  - Integrates the v3.0 Vietnamese localization (`491,246` replaced lines across `data.dtx`, `shared_minigame000.dtx`, `story000.dtx` + updated `.gfx` font package, zero tag/placeholder errors) with 1-click auto-download/upgrade from `v1.1.0-viethoa` and `PRIMARY` `rinphetamin-VietHoa.dll`.
- **1-Click Menyoo DX12 Integration (`launcher/src-tauri/src/menyoo.rs`, `launcher/src/main.ts`):**
  - Adds sidebar `#top-menyoo-pill`, Mods `renderMenyooCard()`, Easy Mode install button, and automatic download/SHA-256 verification from `v1.1.0-menyoo` (`RSStudio-Menyoo-v4.3.2.zip`).
  - Automatically migrates legacy `mods\dxgi.dll` to conflict-free `mods\MenyooDX12.dll` (avoiding Streamline/DLSS-G `0x887A002B` conflicts).
- **Built-in Zero-Overhead ReShade In-Game Color Presets (`screen.hlsl`, `screen_texel.dxil`, `screen_streamline.rs`, `menu.rs`, `main.ts`):**
  - Single-pass pure-ALU grading fused into `screen.hlsl` before HUD composition (0 extra render targets/VRAM, zero tinting of HUD/minimap/F9/F10/Menyoo, SDR & HDR10/RenoDX compatible).
  - 10 curated color presets (`default`, `natural`, `photoreal_vip`, `vice_sunset`, `nve_crystal`, `quantv_vivid`, `cinema_kodak`, `cyber_night`, etc.) + `25%`–`125%` strength selector with live F10 preview (top of `HDR & FX`) and visual swatch picker in Launcher `Settings → Graphics`.
  - Streamline DLSS-G direct-tag bypass guard keeps active color grading visible when Frame Generation is enabled.
- **Tequila `v0.8.3-rc2` Compatible Upgrades (keeping R&S Studio fixed Neo-Graphite launcher & top-bar F10 signature overlay):**
  - **Runtimes (15 packages):** adds optional `optiscaler`, `dlssg-to-xefg` (2×–6× Intel XeSS MFG for RTX 20/30), and `virage` (benchmark harness); adds `optiscalerXefg`, `optiscalerXefgMultiplier`, and `xemfgStandalone` controls.
  - **Native Core & W6 PSO Quarantine Fix:** fixes `compiled.rs::put()` so freshly recompiled valid PSOs are removed from `render.pipelines.quarantine` instead of staying permanently quarantined; adds `memory_free()` / `ROOMY` check, `dlss_nr` `nr_preset`/`nr_style`, `fast_startup` support, and `rinphetamin-input` fast-startup reset fixes.
  - **F10 Read-Only Mods Page:** adds `mods/installed.rs` and `panels/studio/mods_page.rs` (6-tab top-bar layout: `Picture`, `HDR & FX`, `Untested`, `Controls`, `Mods`, `Native`) with `vi.json` localization.
  - **Launcher Pages & Backend:** adds **Marketplace** (browse/install/update mods from configured sources with `larp-modman` `catalog`/`compat` and `MOD-CATALOG.md`), **Trophies** (54-trophy tracker from `achievements.json`), **Debug** tab (`LARP_*` / `RS_*` live editor), **Reset all** with **Undo reset**, and `audio_outputs` / `reset_all_settings` IPCs.

## v1.0.0 (2026-12-30) — R&S Studio 1.0 Official (4 GB Native Core, Non-Destructive Core Lock, SM86 INT8 FG, Wave 1/2 + X1–X4, AAA Neo-Graphite UI)

- **Non-Destructive Core Lock & Live Setting Warnings (`launcher/src-tauri/src/{settings.rs, main.rs, process.rs}`, `launcher/src/{main.ts, types.ts}`):**
  - Stops silently overwriting user quality/upscaler/FG choices at launch; keeps hardware-tuned initial defaults and repairs only hard-crash mismatches (`async_compute_enabled`, `frame_warp` + FG, DLSS on non-RTX).
  - Adds `audit_settings_warnings` IPC + live non-blocking amber warning banners/toasts across Simple & Advanced modes whenever a user raises settings above their GPU tier.
  - **Allows SM86 INT8 DLSS Frame Generation on RTX 30 (`LARP_DLSS_INT8_FG=1`, `unlock::makes_most()`).**
- **Dedicated 4 GB Native Core, Resize Reclaim & DLSS 5 Protection (`limit.rs`, `card.rs`, `files_card.rs`, `space.rs`, `textures.rs`, `hooks.rs`, `neural.rs`):**
  - Adds 4 GB VRAM native tuning (`FOUR_CARDS <= 4608 MiB`, `FREE_4GB = 256 MiB`, compact `4/8 MiB` file-texture heaps, `spare: 8 / low: 128` space reserve, `LARP_PC_VRAM_4GB_OPT=0` rollback).
  - Fixes permanent FPS drops after live upscale/resolution spikes via `purge_idle_now()` + `MakeResident` recovery on live RT/DS/large committed resources and active local space heaps (`LARP_PC_RESIZE_RECLAIM=0` rollback).
  - Balances WDDM residency priority (`HIGH` on NR buffers, demoting pure compute UAV scratch while NR is active) and adds sustained eviction-spiral auto-pause in `neural.rs`.
- **RC2 Wave 1 + Wave 2 + Post-Stable Opt-Ins (`mod_reaper.rs`, `compiled.rs`, `pipelines.rs`, `ultra.rs`, `views.rs`, `pt/*`, `host_cache.rs`, `xegtao.rs`, `fsr.rs`, `fsrfg_swap.rs`):**
  - **W7/W7b** budget hysteresis (`3` samples, `±64 MiB` band at `8192/10240 MiB`, `LARP_PC_VRAM_HYSTERESIS=0` rollback).
  - **Reaper** off-thread COM drop (`pc-d3d12-drop`, flushed before `card::again` and teardown, `LARP_PC_DEFER_DROP=0` rollback).
  - **W6** device/driver-keyed pipeline quarantine (`render.pipelines.quarantine`, hit/miss/incompatible/quarantined telemetry, `LARP_PC_PIPELINE_QUARANTINE=0` rollback).
  - **H4** reflection tile-list separation (`with_own_tiles` + `half_grid_traced`, `LARP_RT_OWN_TILES=0` rollback), **H0a** out-of-range `fallback_sampler` clamp (`LARP_PC_SAMPLER_CLAMP=0` rollback) + one-time `R32_UINT` stride log, **H0b/H3** `kept_age` + `MakeSteadyBlockSequence` / `SequenceStart` (`pt_reuse_spatial`, `pt_contact_ao`, `pt_sun_shadow` recompiled via DXC `-WX`).
  - **X1** opt-in RAM static texture cache (`LARP_PC_HOST_CACHE=auto|MiB`, default OFF), **X2** opt-in Intel XeGTAO compute AO (`LARP_PC_XEGTAO=1`, default OFF, mutual-exclusion + 5% frame-time guard), **X3** FSR provider VRAM summary, **X4** opt-in AMD FSR swap chain (`LARP_FSR_SWAP_CHAIN=1`, default OFF).
  - Structured telemetry: one-time `rs_diag_init:` banner and ~15 s `perf_digest:` summary line (`fps`, `gen_fps`, `p50`, `p99`, `vram`, `shared`, `strayed`, `pressure`, `w7`, `reclaim`, `reaper`, `w6`, `host_cache`, `fsr`, `nr`, `rr`).
- **AAA Neo-Graphite UI/UX Redesign & Overlay Polish (`theme.css`, `rinphetamin-ui.css`, `splash.ts`, `main.ts`, `locales/rinphetamin/*.ts`, `overlay/{theme.rs, studio_ui.rs}`):**
  - Collapsible Left Sidebar (`244px/72px`) + Right Full-Bleed Stage with subtle reticles, Sunset active rail & Play CTA accent, matte Neo-Graphite Concept A splash, Replay Intro button, 15-locale sync, and F10 active-override advisor hints.
- **Preserves RC1 & Core v0.8.1 Foundation:**
  - Experimental Path Tracing (`Off`/`Lite`/`Full`), Standalone RTAO, 124 optimized shaders, RenoDX HDR, DLSS 5 (`F3` live toggle), TrueKeys support, 1-click `game_scarlett_master.exe` Auto-Fix, 6 mod-transfer fixes (`migrate.rs`), PRs `#209`/`#241`/`#207`, `RSStudio-VietHoa v2.2` (`x86-64` baseline).

### Earlier v1.0.0 Notes (2026-12-28) — Native Core v0.8.1, Path Tracing, 124 Optimized Shaders, RenoDX HDR, DLSS 5 Fix & TrueKeys

- **Synced Engine / Native / Shader Core to Upstream `v0.8.1` (GPL-3.0-or-later):**
  - **Experimental Path Tracing (`Off` / `Lite` / `Full`):** native ReSTIR reservoir, temporal/spatial reuse, radiance cache (`Sun`/`Indirect`/`Guide` lanes; requires Native PC + DLSS Ray Reconstruction + DXR 1.1).
  - **Standalone RTAO & Sharper Textures:** opt-in ray-traced ambient occlusion when Path Tracing is off, and screen-resolution texture loading for Native PC.
  - **124 Optimized Native GPU Shaders (`native_overrides` + 135 new shader sources):** shorter DXIL programs drawing the exact same picture with lower GPU cost, plus 659 additional precompiled pipelines in `.github/native-pipelines.gz`.
  - **RenoDX HDR:** selectable alongside HDR10 (`Off` / `HDR10` / `RenoDX HDR`, with `licenses/RenoDX-LICENSE.txt` bundled in releases).
  - **DLSS 5 Four-Knob Tuning + `F3` Live Toggle** (Intensity, Local Structure, Local Tone, Skin Structure) & **Yellow Filter** (`0–100%` live in F10).
  - **Resilient Shader Preparation (`broken.rs` + `filling.rs`):** driver-compiler crashes on one pipeline no longer halt Prepare Shaders; memory-capped preparation; keeps R&S Studio's `effective_threads <= 16` cap and strict NVIDIA `.nvph` cleanup.
  - **VRAM Fragmentation & Eviction Recovery:** `1 MiB` buffer heaps, batched texture releases, PDH `MOVED OUT` tracking & fetch-back, shorter `8 ms` rewritten-texture waits, safer RT input copies, and enlarged engine pools (`3,000` objects / `60,000` named things).
  - **Early AMD Radeon & Intel Arc Native Support:** plus Classic **AMD Foliage Fix (RX 6000)** (`LARP_KILLS_GO_ON=all`), **Sharp Sun & Night Shadows** (`LARP_SHADOW_FIX=1`), **Far RT Reflections** (`LARP_RT_FAR_OBJECTS=1`, off by default), **Steady Indirect Light** (`LARP_STEADY_INDIRECT_LIGHT`, off by default), **Fog Filter** (`LARP_FOG_FILTER`), **Ray Reconstruction `Force on` & Presets (`D`/`E`/`F`)**.
- **Applied 3 Upstream Open PRs:**
  - **PR `#209` (`larp-loader/src/stacks.rs`):** enumerate only the game's own threads instead of all system threads via Toolhelp (eliminates ~5s stutter).
  - **PR `#241` (`rinphetamin-pc/src/engine/steady_areas.rs`):** keep script-named viewpoints active between frames (fixes 0.4s VRR flicker).
  - **PR `#207` (`rinphetamin-pc/src/render/{records.rs, views.rs}`):** `may_be_raw_shader` inline pre-filter on descriptor hot path.
- **DLSS 5 Mid-Game Dropout Fix (RTX 4070 SUPER / 12 GB+):**
  - Updated `Room::pressure()` in `native/crates/rinphetamin-pc/src/render/neural.rs` so `>= 10 GiB` DXGI-budget cards use `reserve = 128 MiB` (not `384 MiB`), `STRAINED = 30` frames, `FAR_OVER = 512 MiB`, and do not stay blocked after menu/cutscene idle drops when real headroom remains (`used + need + 256 MiB <= budget`).
  - Added `neural_rendering_style`, `neural_rendering_local_tone`, and `neural_rendering_auto_mask` to `anothers_key()` to silence log spam.
- **TrueKeys Support (Native + Launcher):**
  - Ports `apply_truekeys_compat` (`LARP_MOUSE_RAW_THREAD=0` when TrueKeys stands in for `amd_fidelityfx_loader_xbox.dll` in the game folder) and `bindings.rs` `[TrueKeys]` / `extra_lines` preservation.
- **Baseline `x86-64` VietHoa DLL (`0xC000001D` Xeon E5 v2 Fix):**
  - Added `viethoa-dll/.cargo/config.toml` pinning `-C target-cpu=x86-64` and rebuilt `rinphetamin_viethoa.dll` with zero BMI2 `mulx` instructions.
- **Diagnostics & Preserved R&S Studio Fixes:**
  - Added `0xC000001D` (non-AVX2/BMI2 CPU & VietHoa DLL hint) and `expected PE32+, found Pe32` (wrong 32-bit game dump) diagnostics in `process.rs`.
  - Preserved all R&S Studio fixes: `Space::arena()` `2 GiB` boundary crossing (fixed `from` heap-relative index bug + `own > 0` test), EPYC 2-FPS `placement.rs`, rising-edge controller prompt fix, DLSS-G `Flow::transitions()`, `STAYS_AWAY_MS = 90s` RR anti-ping-pong, false DLSS FG fallback guard, F10 live disk-stamp sync, `F12` branding, `LARP_RESIDENCY_TITLE_HEAP`, `LARP_ANISO_ALL`, and Easy/Pro Launcher UX.

## v0.9.12 (2026-12-28) — Embedded Full Pipeline List (~116k Shaders) & Game-Folder Guard Diagnostics

- **Embedded Full Pipeline List (`rinphetamin.exe` via `-PipelineList`):** bundles the carried `render.pipelines` list (`VICPSOS1`, ~113.4k graphics pipelines alongside the 2,699 compute pipelines) directly inside `rinphetamin.exe` so fresh installs pre-compile the full ~116,000 pipeline set before play instead of stalling 10–83s compiling live in-game (fixing severe first-run hitches and `0xCFFFFFFF` hangs observed on fresh RTX 4050 / RTX 2060 installs).
- **Release Safeguard (`scripts/build-release.ps1`):** refuses Fat-LTO release builds without `-PipelineList` (or `RSSTUDIO_NATIVE_LIST`) unless `-AllowNoPipelineList` is explicitly passed.
- **Actionable Game-Folder Guard Errors (`launcher/src-tauri/src/viethoa.rs`, `mods.rs`):** includes the detected game folder path and instructs users to move the entire `rs-studio-win64` folder outside (never move `game_scarlett_master.exe` alone).

## v0.9.11 (2026-12-28) — EPYC/VM 2 FPS Fix, DLSS 5 12 GB & F10 Persistence, Home Transfer Modal (VODKA/LMB), VISF `mods.ini` Zip Installer & Controller Prompt Fix

- **EPYC / VM & Multi-CCX 2 FPS Fix (`native/crates/rinphetamin-pc/src/engine/placement.rs`):** requires the first L3 cache domain to contain at least 12 fast logical processors before enabling split placement, preventing VM/EPYC topologies (1-thread or 4-thread L3 domains) from pinning the entire game (`game="0"`) to a single CPU core (`2.4 FPS` → full multi-core speed).
- **DLSS 5 (Neural Rendering) on 12 GB & F10 Read-Only Persistence (`launcher/src-tauri/src/settings.rs`, `native/crates/rinphetamin-pc/src/settings/mod.rs`, `menu.rs`):** stops `core_lock` from forcing `neural_rendering = off` on `VramTier::Gb12` GPUs (e.g., RTX 4070 / 4070 SUPER / 3080 Ti); clears Read-Only attributes and falls back to direct write on `PermissionDenied` (`os error 5`) when saving `settings.ini`; stops `Menu::keep()` from rolling back live RAM settings when only disk persistence fails.
- **Controller Prompt Flicker Fix (`rinphetamin-input`, `larp-hle`):** edge-triggers prompt switching with a real-keyboard VK allowlist (`is_prompt_keyboard_vk`) and `focused()` guard so releasing a controller button no longer snaps button icons back to KB/M.
- **Road Material Normal Gradients Default-ON (`crates/larp-shader/src/emit/by_hash.rs`):** enables `LARP_ROAD_GRADIENTS` by default (`env_switch_on`; `=0`/`off`/`false` opts out) to fix dark/blocky asphalt normal artifacts under divergent branches.
- **`VISF-VISE-Port` & Root `mods.ini` Zip Installer (`launcher/src-tauri/src/mods.rs`, `migrate.rs`):** installs root-level runtime configs (`mods.ini`, `intimacy-keys.ini`, `intimacy-positions.ini`, `vise.ini`) directly to `<root>\` (merging existing `mods.ini` keys instead of overwriting) and mirrors `mods.ini` into `native\mods.ini` for Native PC runs.
- **Home-Screen Transfer Data & Mods Modal (`migrate.rs`, `main.rs`, `main.ts`, `rinphetamin-ui.css`, `vi.ts`):** adds a prominent **Transfer Data & Mods** button right on the Home screen (visible in both **Simple** and **Advanced** modes) opening a centered modal supporting **VODKA** and **LMB (`larp-more-better`)**.
- **F12 Screenshot Branding (`native/crates/rinphetamin-pc/src/screenshot.rs`):** saves F12 screenshots as `RSStudio_<timestamp>.png` and routes `"pictures"` to `Pictures\R&SStudio` (keeping backward compatibility for legacy `screenshot_folder = rsstudio`).
- **PC Name in Telemetry Reports (`launcher/src-tauri/src/telemetry.rs`):** includes the machine hostname (`COMPUTERNAME`/`HOSTNAME`) in the Discord embed title, `Tên PC` field, ZIP filename, and `support-bundle.txt` while continuing to redact user profile paths (`<USER>`) and secrets.

## v0.9.10 (2026-12-28) — 4–6 GB QHD+ Resolution Guards, GTX Legacy Routing, Settings Reset Fix & Accurate Crash Diagnostics

- **4 GB & 6 GB Resolution / Upscaler / `texture_detail` Guards (RTX 4050 6 GB `2560×1600` Checkerboard Road Fix):** adds `safe_resolution_for_vram()` (`settings.rs`, `process.rs`) clamping 6 GB GPUs above `1920×1200` to `1920×1200` (16:10) / `1920×1080` and 4 GB GPUs above `1600×900` to `1440×900` (16:10) / `1280×720` under `core_lock`; heals `texture_detail` from `full` to `1 level down` without overriding `2 levels down`; clamps 6 GB upscaling to `ultra performance` at `≥ 2560×1440` and `performance` below; updates Simple-mode `resolutionForAspect` (`controls.ts`) and adds `< 7 GiB` Opt-Guard warnings (`main.ts`, `vi.ts`).
- **Settings Reset & Legacy `settings.ini` Warning Fixes:** fixes `main.ts` auto-profile overwrite condition (`!config.initialProfileApplied && !config.hardwareProfile && Object.keys(values).length < 5`) so user edits persist across launches; adds 11 legacy/launcher keys (`full_reflections`, `perf_overlay`, `overlay_opacity`, `frame_pacing`, `texture_sharpness`, `anisotropic_filtering`, `neural_rendering_*`) to `anothers_key()` (`native/crates/larp-game/src/settings.rs`).
- **Accurate Crash & Environment Diagnostics (`process.rs`, `vi.ts`):** fixes `Shader Model 6.6 / 0x887A0004` false positive triggered by benign Classic `narrowed Enhanced Barriers` startup lines; adds `DXGI_ERROR_ACCESS_DENIED (0x887A002B)` / `mods\dxgi.dll` conflict detection, `Application Hang (0xCFFFFFFF)`, HAGS-off tip, and only mentions `MFG-Unlocker` when actually loaded; translates all new warnings and diagnostics to Vietnamese.
- **GTX Legacy Routing & Callout:** keeps GTX GPUs on `Classic` + `prepare_mode = balanced` under `core_lock` (`process.rs`, `main.ts`) instead of forcing full ~87k-pipeline compilation, and adds a Play-tab callout linking directly to **R&S Studio Legacy (GTX Edition)**.
- **Native PC Stability (`space.rs`, `memory.rs`, `screen.rs`, `screen_streamline.rs`):** relaxes `Space::arena()` to safely cross `2 GiB` window boundaries with `also_before` mapping and power-of-two alignment in `memory::frames()`; handles partial/already-decommitted ranges in `memory::empty()` with `VirtualQuery` + rate-limited error logging; pre-warms both present PSOs, settles queues on real DLSS-G mode transitions via `Flow::transitions()`, keeps DLSS-G active under F9/F10 menus by default (`LARP_MENU_FG_PAUSE=1` opts in), and tests `Flow::transitions()` directly.

## v0.9.9 (2026-12-28) — 4 GB & 8 GB Ultrawide VRAM Guards, RTX 40/50 Stability & Telemetry Accuracy

- **Dedicated 4 GB VRAM Tier (`VramTier::Gb4`):** separates 4 GB cards (`< 5 GiB`, e.g., RTX 3050 4 GB Laptop) from 6 GB with `stream_budget = 1024 MiB`, `kept_mips_mb = 32 MiB`, `texture_quality = low`, `upscaler_mode = ultra performance`, and `draw_scale = 70%` (`settings.rs`, `process.rs`).
- **8 GB Ultrawide (`≥ 3440×1440` / 4K) Anti-Spill Guards:** stops `0 MiB` texture-on-card PCIe spill observed on RTX 5060 8 GB `3440×1440` logs by clamping `stream_budget <= 2600 MiB`, `texture_quality = medium`, `upscaler_mode = performance`, and `frame_generation <= 3x` (`settings.rs`, `process.rs`); updates Simple-mode `resolutionForAspect` (`controls.ts`) so `≤ 8 GB` picking `21:9` defaults to **`2560×1080`**, and adds Opt-Guard warnings (`main.ts`, `vi.ts`) when choosing `3440×1440` / 4K, Balanced/Quality upscaling, `4×` FG, or HDR on `≤ 8 GB`.
- **RTX 40/50 & GTX Stability Fixes:** loads `MFGUnlocker.dll` on RTX 40 **only** when `frame_generation` is `3x` or `4x` (fixes RTX 4080 SUPER `2×` `0x887A0005` crash); restricts SM86 `dlssg_sm86.dll` (`DLSS INT8`) strictly to **RTX 30 (Ampere)** (blocking RTX 20/40/50/GTX unless `LARP_DLSS_INT8_FORCE=1`); routes NVIDIA GTX GPUs cleanly to `FSR` + `Classic` even under `core_lock == true` (`settings.rs`, `process.rs`, `main.ts`).
- **False DLSS FG Fallback Fix & FFI Cleanup:** adds `Stands::failed()` in `native/crates/rinphetamin-pc/src/render/generate.rs` so `screen.rs` calling `generate::asked()` before `dlss::ready()` no longer logs false `DLSS unavailable ... falling back to XeSS` warnings or latches `FELL_BACK = true`; unifies `VirtualAlloc` FFI signature in `record_room.rs`.
- **Accurate Fallback Telemetry & Docs Fix:** adds `smart_launcher_excerpt` (150 head + 450 tail) and `detect_actual_engine` (`Classic (fallback)`) in `telemetry.rs`, and fixes the broken GitHub `[licenses/](licenses/)` link in `ATTRIBUTION.md`.

## v0.9.8 (2026-12-28) — Live DXGI VRAM Budget Fix & PCIe Texture-Spill Elimination

- **Live DXGI VRAM Budget (No Dual Subtraction):** removed static `card_budget` caps (`4096` / `6656` / `8704` / `10240`) across all 6 VRAM tiers in `settings.rs` and `process.rs` (and auto-cleared legacy static caps inside `config.rs::repair_values()` when `core_lock == true`) so the renderer always tracks the live Windows DXGI budget.
- **No Premature 12 GB+ System-RAM Texture Spill:** disabled Smart Texture Spill (`LARP_RRB=0`) by default on **12 GB+ GPUs** while keeping auto-enabled `LARP_RRB=1` on **≤ 10 GB GPUs** (`rows.rs`, `extra.rs`, `card.rs`, `process.rs`). Verified on RTX 3080 Ti (`3440×1440`): `0 MiB` of heaps beside the card and G-Buffer pass dropped from `18.23–56.70 ms` back to `3.93–5.13 ms` (frame times recovered from `80–163 ms` / 6–12 FPS to `48.47 ms` median / 20.6 real FPS, 42–46 FPS FG).
- **Right-Sized Spill Cushions & Fast Recovery:** re-tuned `limit.rs::spill_at()` against real DXGI budget (`max(room / 8, 640 MiB)` for `≤ 6.5 GiB`, `512 MiB` for `≤ 9.5 GiB`, `384 MiB` for `> 9.5 GiB`) and lowered `files_card.rs::COMFORT` from `512 MiB` to `192 MiB` so transiently spilled textures promptly return to VRAM instead of staying trapped in System RAM.

## v0.9.7 (2026-12-28) — Easy/Advanced Mode, Core Optimization Lock, 6-Tier VRAM Tuning, Win10 ReBAR CVV & Native PC Stability Fixes

### Easy / Advanced Launcher UI & 1-Click Play Auto-Setup (`main.ts`, `rinphetamin-ui.css`, `types.ts`)
- **Global `Simple | Advanced` Mode (`homeMode`):** **Simple** mode presents large, streamlined controls on Home (System & VRAM gauge, Ready Presets, Screen Size & Aspect Ratio, Graphics Quality, Smoothness & FPS, Mods & VietHoa) plus only **Mods** and **Console** tabs; **Advanced** reveals all tabs and raw tuning controls.
- **1-Click Pre-Play Auto-Setup Inside Play:** clicking **Play** automatically checks/installs missing core runtimes, applies Native PC & optimal GPU/VRAM settings, and finishes full shader preparation with a clear 3-step live progress bar before launching.
- **Full 16-Language Sync (`locales/rinphetamin/*.ts`):** synced all 59 new `v0.9.7` strings across all 15 non-English locale files with zero duplicate keys, and removed personal preview paths and leftover runtime brand strings from `vi.ts`.

### Windows 10 ReBAR, Core Optimization Lock & 6-Tier VRAM Tuning (`cvv.rs`, `card.rs`, `limit.rs`, `rows.rs`, `settings.rs`, `process.rs`)
- **Windows 10 ReBAR via NVAPI CVV & Non-ReBAR Native PC:** enables NVAPI CVV probing by default when `GPUUploadHeapSupported` is unavailable (fixes `cvv::MAKES.set` guard), drops the hard `in_place` block in `apps/larp/src/native/card.rs`, and enables Smart Texture Spill (`LARP_RRB=1`) by default with a `max(room / 8, 768 MiB)` cushion on cards `≤ 9 GiB`.
- **Core Optimization Lock (`core_lock = true`):** enforces Native PC, `lazy_pipelines = false`, `lighting_split = on`, `async_bvh_builds = on`, `rcas_tiled = true`, `aniso_all = true`, `keep_mod_job_hooks = true`, and safe VRAM ceilings across all tiers; auto-heals dirty/legacy `settings.ini` keys with `settings-old.ini` backup (Dev/Pro unlock available at bottom of Settings with red warning dialog).
- **Surgical 6-Tier VRAM Matrix (6 / 8 / 10 / 12 / 16 / 24+ GB):** adds live DXGI VRAM estimate display, caps `rt_ultra = off` and `raw_shadows ≤ sun` on `< 14 GiB` GPUs, clamps `upscaler_mode ≤ quality` at `≥ 3440×1440` on `≤ 12 GB`, and keeps telemetry default at `standard` (`LARP_PC_RENDER_TIMES=1`).

### Performance Regressions, GPU Stability & Diagnostics (`start.rs`, `programs.rs`, `files_card.rs`, `space.rs`, `rr.rs`, `neural.rs`, `generate.rs`, `policy.rs`, `support.rs`)
- **RTX 40/50 Guards (`MFGUnlocker` & `DLSS INT8`):** restricts `MFGUnlocker.dll` strictly to **RTX 40 (Ada)** (RTX 50 Blackwell uses native driver 4× MFG), and blocks `dlssg_sm86.dll` (`DLSS INT8`) on **RTX 40/50** (overrideable via `LARP_DLSS_INT8_FORCE=1`).
- **Prewarm Touch VRAM Recovery (~240–330 MiB):** disables `touch_pipeline_states()` by default when `prepared == true` or GPU `≤ 14 GiB` (`LARP_PC_RENDER_PREWARM_TOUCH` overrides) and caps pre-touch at `1,500` PSOs.
- **Texture/Tile Heap Sizing & Anti-Ping-Pong:** restores `32 MiB` normal texture heaps and `all / 16` / `full = 6` compaction on `≥ 10 GB` GPUs (`16 MiB` on 6–8 GB), scales buffer tile heaps (`4 MiB` ≥ 14 GiB / `2 MiB` ≥ 9.5 GiB / `1 MiB` 6–8 GB), and enforces a `120 s` cooldown + `≥ 1,200 MiB` free VRAM headroom before re-enabling Ray Reconstruction or Neural Rendering.
- **Frame Warp Guard & FG Auto-Fallback:** disables `frame_warp` automatically whenever Frame Generation is ON (with Opt-Guard warning), and falls back `DLSS → XeSS → FSR` whenever `DLSS.offers()` fails (both Auto and explicit DLSS).
- **Source-Tree Detection, Anonymizer & Crash Diagnostics:** requires `.larp-root` AND (`Cargo.toml` or `.git`) before flagging a source tree; scopes `<USER>` redaction strictly to user-profile path segments (never mangling `"PC renderer:"`); adds clear diagnostics for `Out of VRAM (0x887A0006)`, `Unknown file magic / BLAKE3 mismatch`, and `Shader Model 6.6 (0x887A0004)`; cleans leftover runtime brand strings (`host.rs`, `shader_replace.rs`, `theirs.rs`, `unlock.rs`, `process.rs`); downgrades harmless console-controller log from `ERROR` to `DEBUG`.

## v0.9.6 (2026-12-27) — Default Anti-Bottleneck Auto-Setup, 16-Language Optimization Guard & Complete Diagnostic Telemetry

### Default Anti-Bottleneck Optimization & First-Run Auto-Setup
- **Auto-Applied GPU/VRAM Optimal Profile on First Run (`main.ts`, `config.rs`):** fresh installations with an empty `settings.ini` now automatically apply the hardware-matched optimal profile (`initialProfileApplied`) for the detected GPU and VRAM tier (without ever overwriting an existing user `settings.ini`).
- **One-Time Legacy Config Upgrade (`config.rs`, `settings.rs`):** configs upgraded from older versions are reviewed once (`optimizations_reviewed`) and migrated to the verified anti-bottleneck defaults — **Native PC**, **Full shader preparation**, **Lighting Split**, **Async BVH Builds**, **Tile-Aware RCAS**, **16× Anisotropic Filtering**, **Alpha-Tested Sun Leaf Shadows**, **Keep CPU Optimizations with Mods**, **Lazy Pipelines Off**, **Allow Tearing On**, **VSync Off**, **CPU Profile Auto**, and GPU-safe **MFG-Unlocker** (enabled only on RTX 40/50). Subsequent manual changes are preserved across reloads.
- **Aligned Hardware Profiles (`settings.rs`):** `low`, `medium`, `ps5_pro`, and `ultra` profiles now consistently enforce `aniso_all = true`, `keep_mod_job_hooks = true`, `lazy_pipelines = false`, `prepare_mode = "full"`, and promote `lighting_split` / `async_bvh_builds` from `auto` to `on`.

### 16-Language Optimization Downgrade Warning Modal (`main.ts`, `rinphetamin-ui.css`, `locales/rinphetamin/`)
- **Centered Guard Dialog (25 Critical Settings):** turning off or downgrading key CPU/GPU/VRAM optimizations (such as switching Native PC to Classic, disabling Mod CPU Optimizations / Lighting Split / Async BVH / Tiled RCAS / 16× Aniso / Reflex / Upscaler, enabling Lazy Pipelines / VSync, setting Shader Prep to Fast, switching to Series S on 12 GB+ GPUs, or enabling DLSS 5 Neural Rendering / Native DLAA on <14 GB VRAM) opens a prominent warning explaining the exact performance impact, with a large **Revert to Optimal Setting** button and a subtle **Keep my custom setting anyway** option below it.
- **Full 16-Language Localization:** complete translations across all 15 non-English locale packs (`vi`, `zh-CN`, `zh-TW`, `ru`, `ja`, `ko`, `es`, `pt-BR`, `pt-PT`, `fr`, `de`, `it`, `pl`, `tr`, `ar`) plus English.

### Localized Post-Session / Crash Log Report & Complete Diagnostics (`main.ts`, `telemetry.rs`, `support.rs`)
- **Fully Translated Experience & Privacy Modal:** fixes unescaped angle-bracket text splitting so the entire post-session/crash Log Report modal and HTTP/network errors translate accurately in all 16 languages, adds a 4-option quick session experience rating (**Smooth**, **Playable**, **Lag / Stutter**, **Bug / Crash**), clearly explains how logs help upgrade future gameplay, and displays a green **100% Private** shield guarantee confirming zero personal data exposure.
- **Full `settings.ini` Inclusion & Latest GPU Timing Priority (`telemetry.rs`, `support.rs`):** the anonymized diagnostic `.zip` now attaches sanitized `settings.ini` alongside `support-bundle.txt`, `native-session.log`, `native-pipelines.log`, `frame-times.log`, `crashes.log`, and `launcher-session.log`, and `support-bundle.txt` now prioritizes the newest active `rinphetamin-native.log` over older `-previous` logs in **Performance & GPU Timing**.

## v0.9.5 (2026-12-27) — Integrated VISE + ViceHook Mod Core, Exact Windows Defender Diagnostics & Universal Mod Pack Installer

### Full Modding Core Out of the Box
- **Bundled Complete VISE 1.0.0 + ViceHook 0.33.0 + Luau Standard Library:** fresh archives now ship with `vise_core.dll`, `xinput1_4.dll`, `vise.ini`, `profiles/{1.0.2.1,natives.1.0.2.1}.json`, `plugins/vise-{luau,textures,vfs}.asi` (mirrored for both Classic and Native PC), `mods/ViceHook.dll` + `mods/ViceHook.ini`, all 50 VISE Luau helper modules under `scripts/lib/`, and MIT license files (`licenses/VISE.txt`, `licenses/vicehook.txt`, `licenses/Luau.txt`). Users can drop `.dll`, `.asi`, `.luau`, `.dgtex`, or VFS stream mods immediately with zero extra setup.
- **Exact Missing-File & Windows Defender Alert (`mods.rs`, `main.ts`):** checks every required VISE and ViceHook core file individually; if Windows Defender or antivirus quarantines any file during extraction, the **Mods** tab and nav badge immediately name the exact missing file(s) (e.g., `Thiếu xinput1_4.dll — kiểm tra Windows Defender`) and provide 1-click **Restore missing files / Download & restore mod core** (SHA-256 verified), **Open Windows Security**, **Copy exclusion path**, and **Open install folder** buttons. User-disabled `mods\disabled\ViceHook.dll` is shown cleanly as *Disabled* instead of *Missing*.
- **Universal Mod `.zip` Installer (`mods.rs`):** handles nested wrapper folders (such as `ModName-1.0/bin/plugins/...`, `payload/editor/plugins/...`, `scripts/...`, `mods/stream/...`), routes `plugins/*.asi` and `mods/*.asi` to their proper hosts with automatic Classic+Native PE `SizeOfImage` patching, and skips bundled `.exe` setup wrappers and `tools/` directories.
- **Auto-Updater Mod-Core Support (`updater.rs`):** safely ships/restores VISE & ViceHook core files during updates while preserving user-customized `vise.ini`, `ViceHook.ini`, and intentionally disabled `mods/disabled/ViceHook.dll`.

### Mandatory Session Logging & 1-Click Developer Log Report Modal (`telemetry.rs`, `process.rs`, `config.rs`, `main.ts`)
- **Mandatory Performance & Crash Telemetry (`config.rs`, `process.rs`):** defaults and enforces `perfTelemetry = "standard"` (upgrading legacy `"off"` profiles automatically while retaining `"detailed"` option) so every session records `frame-times.log`, GPU pass timings, and hitch root causes; rotates `launcher.log` automatically at `10 MiB` (`launcher-prev.log`) to prevent multi-session disk bloat.
- **Centered Post-Session & Crash Log Report Popup (`main.ts`, `rinphetamin-ui.css`, `vi.ts`):** automatically opens a prominent centered dialog after every finished play session or crash/unexpected exit (plus a manual **Send Logs to Dev** button in the **Console** tab) with an optional user note input and a 1-click **Send Logs to Developer** button.
- **Compact Anonymized Diagnostic `.zip` Uploader (`telemetry.rs`):** extracts only the current session, redacts all Windows usernames, personal paths (`<USER>`), and secrets (`<REDACTED>`), compresses `support-bundle.txt` + smart-filtered native session/pipeline/crash/frame-time logs into a single `.zip` hard-capped under `7.5 MiB` (typically 150 KB – 1.2 MB), and submits it with an FPS/GPU/VRAM/crash summary straight to the developer channel while saving a local copy in `logs\rs-studio-report-latest.zip`.

### Thorough First-Run Shader Compilation & Zero-Lag Opening Pre-Warm (`apps/larp/src/native/`, `rinphetamin-pc/src/render/`, `launcher/`)
- **Fixed `Sheet` Shared-Memory ABI Mismatch & NVIDIA `.nvph` Cleanup (`apps/larp/src/native/prepare.rs`, `rinphetamin-pc/src/render/prepare.rs`):** aligned the 7-word `Far` layout (`far: [AtomicU32; 7]`, compile-time `offset_of!` assertions on both sides) so `native-prepare` reliably receives `whole = true`, writes both `ready-*.bin` (`HPCDONE5`) and `native\prepared.txt`, deletes NVIDIA's temporary multi-GB `.nvph` DXCache files after compilation (eliminating the ~2 s freeze and ~3.6 GB RAM waste on first play), and handles cancel signals cleanly without mid-flush termination.
- **Unconditional Secondary Compute Shader Pre-Compilation (`prepare.rs`, `raw_shadows.rs`):** `native-prepare` now always compiles every DLSS Ray Reconstruction (`raw::forms()`) and Raw Sun/Lamp Shadow (`raw_shadows::all()`) compute shader present in `render.pack` before play so gameplay never stalls compiling them live.
- **Synchronous Hot-PSO Pre-Hydration & First-Bind Pre-Touch Before Frame 1 (`start.rs`, `programs.rs`, `waiting.rs`):** before opening the game window (`LARP_PC_RENDER_PREWARM`, default ON), Native PC now wakes the driver compiler, hydrates up to 75% of the PSO budget (`drawn.bin` + top `often.bin` hot intro/world pipelines + secondary compute shaders) across all pipeline worker threads at full concurrency (`hurry(true)`), and runs a single-threaded first `SetPipelineState` pre-touch on a throwaway unexecuted DIRECT command list (`LARP_PC_RENDER_PREWARM_TOUCH`, default ON) with live progress in the Launcher drawer — eliminating first-run opening-scene shader stutter on fresh PCs.
- **No Premature Skip & Full Native `Prepare Shaders` Button (`window.rs`, `native.rs`, `process.rs`, `config.rs`, `main.ts`, `vi.ts`):** hides the premature **Play now** bypass button during mandatory shader/pipeline compilation by default (overridable via `LARP_ALLOW_PLAY_NOW=1`; **Cancel** stays available and saves progress), defaults Classic `prepare_mode` to `"full"` (`--pipelines`), wires the **Prepare Shaders / Biên dịch Shader** button in Native PC mode to run `rinphetamin.exe native-prepare-all <game_exe>` (full `render.pack` + 100% pipeline compilation + verification with live Launcher progress drawer), and updates the carried pipeline list to **103,834** known pipelines.

### Engine Memory, Non-Resizable BAR, DLSS FG Stability & PGO Upgrades *(selective GPL-3.0-or-later ports)*
- **Hot TitleHeap VRAM Residency & ~1.7 GB Native PC VRAM Reduction (`residency.rs`, `host.rs`, `space.rs`, `files_card.rs`, `files.rs`, `pool.rs`, `views.rs`, `card.rs`, `hooks.rs`):**
  - Pins both card-local and CPU-mapped ~174 MiB `TitleHeap` buffers at `D3D12_RESIDENCY_PRIORITY_HIGH` (`LARP_RESIDENCY_TITLE_HEAP`, default ON) so WDDM does not evict hot shader buffers to system RAM on tight 6/8/12 GB cards.
  - Shrinks Native PC dynamic heaps from `4 MiB` → `1 MiB` (preserving WDDM submission latency), reduces spare reserve from `48 MiB` → `32 MiB` when VRAM is short, cuts normal texture heap chunks from `32 MiB` → `16 MiB` with tighter short-VRAM compaction (`all / 32`, `full = 7/8`), reduces unused kept-texture caps to `128 / 256 / 512 MiB` (`LARP_KEPT_MIPS_MB` / `LARP_KEPT_TEXTURES_MB`), trims frame material-constant pool overhead (`46 MiB` → `14 MiB`) and constant copy rings (`32 MiB` → `8 MiB`), and adds `LARP_PRETEND_BUDGET_MB` + `-space.txt` diagnostics.
- **Native PC Without Resizable BAR (`twins.rs`, `space.rs`, `cached.rs`, `mapper.rs`, `views.rs`, `card.rs`, `cvv.rs`):**
  - Removes the hard Resizable BAR refusal in Native PC so DXR 1.1 + Mesh Shader + Enhanced Barriers GPUs without Resizable BAR (or on older Windows builds, or with `LARP_RESIZABLE_BAR=off`) now run **Native PC** instead of falling back to Classic.
  - Allocates title heaps in fast `D3D12_HEAP_TYPE_DEFAULT` VRAM paired with write-back L0 system-RAM twins (`Twins`), coalescing dirty byte ranges and copying them on a dedicated Copy queue before graphics/compute execution, while preserving zero-copy `GPU_UPLOAD` and NvAPI CVV in-place paths when Resizable BAR is available.
- **NVIDIA DLSS Frame Generation First-Bind Crash Fix (`pipeline/host.rs`, `draw.rs`, `pipeline/make/prebind.rs`):**
  - Upgrades `FirstBind` from 64 per-PSO stripes to **256 sorted shader-hash stripes** (`FirstBindLock::Shaders`, default on NVIDIA; `LARP_PSO_FIRST_BIND_LOCK=0|pso|all`), preventing concurrent first `SetPipelineState` calls across different PSOs sharing the same shader hash (`nvwgf2umx.dll + 0x444` / `0xC0000409`) without the 100 ms hitch of global serialization, and zero locking overhead after first bind.
- **LLVM Profile-Guided Optimization (PGO) Build Pipeline (`list/thin.rs`, `apps/larp/{Cargo.toml,build.rs,src/run.rs}`, `scripts/build-release.ps1`, `scripts/pgo-merge.ps1`):**
  - Marks `thin::Recording::run_inner` and `thin::translate` `#[inline(never)]` to prevent LLVM PGO cloning hangs, switches PGO counter flushing to `--cfg pgo_flush` (preserving release symbol hashes across training/optimized builds), and adds `-PgoGenerateDir`, `-PgoProfile`, and `scripts/pgo-merge.ps1` alongside Fat-LTO.

### 6 GB, 8 GB & 10 GB VRAM Anti-Overflow Guards
- **Dedicated 6 GB & 8 GB VRAM Guards (`settings.rs`, `main.ts`):** closes the remaining VRAM overflow gaps on entry/mid-range GPUs across all 4 hardware profiles (`low`, `medium`, `ps5_pro`, `ultra`):
  - **6 GB VRAM (`< 7 GiB`, e.g., RTX 2060 / 3050 / 3060 Laptop 6 GB):** enforces `series-s` console pool, caps `stream_budget = 2048 MiB` (fixing the previous `3600 MiB` override on `low`), `kept_mips_mb = 128 MiB`, `texture_policy = vram`, `texture_streaming_quality = low`, `medium` texture caps, `vehicle_hd_count = 0`, `water_reflection = 256×128`, and `upscaler_mode = performance`.
  - **8 GB VRAM (`7–9.3 GiB`, e.g., RTX 3060 Ti / 3070 / 4060 8 GB):** keeps `series-s` console pool across profiles, tightens `stream_budget` (`3072 / 3400 / 3600 MiB`) and `kept_mips_mb` (`192 / 256 MiB`), caps `ped`/`vehicle` textures at `high`, `vehicle_hd_count = 1`, `texture_streaming_quality = low`, disables `rt_dynamic_shadows` and `map_msaa`, and adds a 1-click **Apply safe VRAM preset** warning banner on the Play tab when manual overrides risk spilling into shared system RAM.
  - **10 GB VRAM (`9.3–11 GiB`, e.g., RTX 3080 10 GB):** caps `medium` and `ps5_pro` at `stream_budget = 4096 MiB` and `kept_mips_mb = 256 MiB`.

## v0.9.4 (2026-12-27) — Native PC Engine Default, Async BVH Compute Queue, 12 GB VRAM Guard, Live F10 Sync & 1-Click Setup

### Engine & Performance (Verified on Live Hardware)
- **Native PC Engine Enabled by Default:** new installs start directly on the **Native PC Renderer** with verified visual & frame-pacing optimizations pre-enabled (`cpuProfile = auto`, `anisoAll = true`, `rcasTiled = true`, `sunLeafShadows = true`, `rawShadows = sun`, `lightingSplit = on`, `asyncBvhBuilds = on`, `keepModJobHooks = true`).
- **Decoupled Async BVH Compute Queue (`render/submit.rs`, `render/recorder.rs`):** offloads BVH build cards (`cards[BESIDE]`) onto a dedicated `D3D12_COMMAND_LIST_TYPE_COMPUTE` queue independent of `LARP_ASYNC_COMPUTE=0` — verified 90–98% GPU overlap with zero synchronization errors while preserving Ampere/Turing Ray Reconstruction throughput on the graphics queue.
- **Zero-Alloc Hot Paths & Frame Timing Fixes (`render/clock.rs`, `render/files_card.rs`, `render/samplers.rs`):** replaced quadratic `clock::match_up` with an $O((C+S)\log C + K)$ sweep (eliminating 24 ms telemetry spikes), added `RwLock<HashMap>` caching for `Card::alloc_info()`, and logged `LARP_ANISO` / `LARP_ANISO_ALL` state at startup.
- **12 GB VRAM Anti-Overflow Guard (`settings.rs`):** automatically tunes `PS5 Pro` and `Ultra` presets on 11–14 GiB cards (`bvh_quality = high`, `stream_budget = 4608 MiB`, bounded kept-mip budget, `texture_policy = vram`) to prevent VRAM spill into shared system RAM and 10 FPS stalls.
- **Bi-Directional Live Sync Launcher ↔ In-Game F10 (`settings/mod.rs`, `main.ts`):** edits in the Launcher save atomically to `data\7952987A\settings.ini` and hot-reload inside the running game within 1 second (deferring restart-only switches cleanly to pending state), while in-game `F10` changes sync back to the Launcher live every 2 seconds and on window focus.

### Launcher UX & Diagnostics
- **PS5 Pro Studio UI Polish & Logic Audit:** refined `ps5pro` Carbon Obsidian design system with unified frosted-glass controls, solid PlayStation Cobalt accents, crisp typography across Vietnamese & 15 other locales, real Tauri v2 drag-and-drop mod installation on the Mods tab, symmetric Play Hub cards, clean Keybinds editing, translated Console empty states, and strict RTX 20/30 `MFGUnlocker.dll` prompt guard.
- **1-Click Optimize & Core Setup (`Tối ưu & Cài đủ lõi`) on the Play Hub:** installs all missing official core runtimes in one click, applies the optimal GPU/VRAM profile, enables Native PC + verified perf/visual optimizations, and clears stale `nr-session.lock` files.
- **Prominent Pre-Game & Shader Progress Tracker:** high-contrast stage bar right below the Play button showing live stage milestones, crisp spinner, progress bar, elapsed timer, and clear status so users always know pre-game compilation is actively running.
- **Centered Update Popup Modal:** displays a prominent matte obsidian update dialog with a large solid-white **Update Now** button and a subtle **Later** option underneath alongside the top-bar badge and inline update banner.
- **Stability & Mod Guards:** 1-click unlock for stale `%LOCALAPPDATA%\LARP\nr-session.lock`, 1-click detection/disable for conflicting graphics proxy mods (`dxgi.dll`, `d3d12.dll`, `nvngx_dlss*.dll`, `sl.interposer.dll`), `keepModJobHooks` toggle in Mods tab, and `RSStudio-VietHoa` offline package layout fixed in the Vietnamese All-in-One archive.

## v0.9.3 (2026-12-27) — RTX 20/30 Frame Gen Performance Fix, CPU Profile Preservation & Full Fat-LTO Native Build

- **GPU-Generation-Aware Frame Generation & `MFGUnlocker.dll` Guard (`settings.rs`, `process.rs`, `main.ts`):**
  - Automatically detects NVIDIA GPU architecture (RTX 20/30 Turing & Ampere vs RTX 40/50 Ada & Blackwell).
  - On **RTX 20 / RTX 30** (no hardware Optical Flow Accelerator for DLSS-G): presets and *Apply Best RTX Setup* now select **`frame_generator = xess`** (Intel XeSS 1.3.1 Frame Generation 2×) and set **`useMfgUnlocker = false`**.
  - Added a hard runtime guard in `process.rs` so **`MFGUnlocker.dll` is never injected on RTX 20/30, AMD, Intel, or when XeSS/FSR Frame Generation is selected** — eliminating the Ampere/Turing `Present` stall (`3–5 ms` → `24–29 ms`), `+1.3 GiB` VRAM overhead, and 50% FPS drop on RTX 30-series GPUs.
  - **RTX 40 / RTX 50** GPUs continue using native DLSS Frame Generation (`2×–4×` with `MFGUnlocker.dll` on RTX 40).
- **Preserve User CPU Profile (`settings.rs`):** clicking hardware presets (`Low` / `Medium` / `PS5 Pro` / `Ultra`) no longer overwrites the player's chosen `cpuProfile` (such as `hybrid` on Intel P+E CPUs like `i9-12900K` / `i7-14700K`).
- **Full `fat` LTO + Single Codegen Unit Native Build:** `rinphetamin_native.dll`, `rinphetamin-native.exe`, and `rinphetamin.exe` are now compiled with whole-program `CARGO_PROFILE_RELEASE_LTO=fat` and `CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1` (`target-cpu=x86-64-v3`) for maximum CPU frame-time parity.

## v0.9.2 (2026-12-27) — Native Compiler Auto-Retry (`0xc0000409`) & Shader Toolkit (Rebuild / Fix / Overwrite)

- **Native Pipeline Compiler Auto-Retry & Thread Cap (`prepare.rs`):** caps automatic precompile worker threads at 16 on 24–32 thread CPUs (such as `i7-14700K` / `i9-14900K`) and automatically retries up to 3 times with stepped-down threads if `nvgpucomp64.dll` crashes mid-batch (`0xc0000409`), resuming cleanly from pipelines already saved on disk so precompilation finishes outside the game.
- **Shader Toolkit (Làm lại Shader / Fix Shader / Ghi đè Shader):** added 1-click **Rebuild Shaders**, **Fix Shaders**, and **Overwrite Shaders…** buttons in both the **Play** tab quick menu (`•••`) and **PC Setup → Shader Toolkit**, supporting `.zip`, folder, `.dxil`, `render.pack`, `render.pipelines`, and pipeline cache overwrites while preserving saves, settings, and mods.
- **12 GB VRAM Guard:** added a clear warning when **DLSS 5 Neural Rendering** is enabled on GPUs under 15.5 GiB VRAM to prevent VRAM spill and `DXGI_ERROR_DEVICE_HUNG (0x887A0006)`.

## v0.9.1 (2026-12-27) — Native PC Pack Builder (`native-pack`), Carried Pipeline List & Live Telemetry Sync

- **Native PC Renderer First-Run Fixed (`--features native-pack`):** `rinphetamin.exe` is now built with `native-pack` enabled and embeds `rinphetamin_native.dll`, `rinphetamin-native.exe`, `D3D12Core.dll` (Agility SDK 1.620.2), and the carried pipeline-hash list (`render.pipelines`), allowing fresh PCs without an existing `native\render.pack` to generate it cleanly from their own game files instead of falling back to Classic mode.
- **Play Telemetry Bar Live Sync:** fixed stale runtime missing counter on the Play tab (`#play-facts`) after installing runtimes from the Runtimes tab, and renamed the Vietnamese telemetry label to `Thư viện lõi` for clarity.
- **Native Progress & Diagnostics Branding:** updated native builder window title and error strings to `R&S Studio` / `rinphetamin.exe`.

## v0.9.0 (2026-12-27) — 1-Click Auto-Download Việt hóa, Fixed Auto-Updater, Support Modal & Typography Polish

- **1-Click Online Auto-Download Việt hóa:** clicking **Download & Install** (*Tải & cài*) automatically fetches `RSStudio-VietHoa-v2.1.zip` from GitHub Releases, verifies its SHA-256 digest, extracts `packages\viethoa\`, and installs into `mods\` at load position #1—even on the lightweight Standard Edition.
- **Self-Updating Auto-Updater Fixed (`updater.rs`):** updated release extraction and self-replacement allowlists to `rinphetamin-launcher.exe`, `rinphetamin.exe`, `README.vi.md`, and `native/*` so 1-click updates from `v0.9.0` onward upgrade cleanly and preserve saves, mods, and native caches.
- **Top Bar & Support Modal:** pixel-centered Discord (`https://discord.gg/nmjyD93DR`) and Theme toggle buttons, replaced static avatar pill with an interactive **Support / Ủng hộ** dialog (PayPal `paypal.me/rinnin`, MoMo, and offline VietinBank VietQR card with copyable account details).
- **Upscaled Typography:** increased and balanced font sizes across top bar, squircle tiles, hero, activity cards, Settings, PC Setup, Runtimes, Mods, and Console.

## v0.8.0 (2026-12-26) — PS5 Pro Game Hub UI, 3D Flip-Zoom-Spin Intro, Multi-Language F10 & 1-Click Việt hóa

Forked from **R&S Studio v0.7.1** (GPL-3.0-or-later). Full upstream history is preserved below.

### Launcher (R&S Studio Redesign — Phương án E)
- **PS5 Pro Game Hub + Activity Cards layout:** completely redesigned desktop launcher featuring read-only artwork loading from the player's own game directory (`xbs_splash.png` / `xbs_logo_480.png`) with bundled PS5 Pro fallback art, 4 live Activity Cards, and a clean bottom quick-settings drawer.
- **3D Flip-Zoom-Spin logo intro:** smooth `1080°` animated chrome emblem intro with orbital rings and flare transition.
- **Hardware Profiles:** tuned presets for Entry (8–10 GB VRAM), Balanced/Mid (12 GB VRAM), and High-End/Max (16 GB+ VRAM) systems alongside Series S / Series X / PS5 Pro console profiles.
- **6 Launcher Languages + Synchronized In-Game F10 Overlay:** full translations (`vi`, `en`, `zh`, `ru`, `es`, `fr`) synchronized directly between the launcher and the F10 in-game settings overlay (no mixed bilingual labels).
- **1-Click Community Việt hóa Manager (`viethoa-dll/`):** toggle, install, or uninstall the optional `RSStudio-VietHoa` v2.1 localization pack directly from the **Mods** tab without modifying the game folder.
- **Mod Loader Compatibility:** clean VODKA-compatible VISE/ASI/VFS loader core (`xinput1_4.dll`, `vise_core.dll`, `vise-luau.asi`, `vise-textures.asi`, `vise-vfs.asi`) with zero bundled personal gameplay mods.
- **Data Migration & Rich Presence:** migrate saves and settings from VODKA or LMB, plus native Discord Rich Presence showing *Grand Theft Auto VI* activity.

### Packaging & Hygiene
- **Clean portable release:** `rs-studio-win64.zip` includes only clean distributable binaries, shader replacements, licenses, and documentation—never game-derived files (`render.pack`, `render.pipelines`, `native\rinphetamin.exe`), personal saves/configs/logs, or proprietary NVIDIA/AMD/Intel runtime DLLs.
- **Separate optional localization pack:** `RSStudio-VietHoa-v2.1.zip` is packaged separately from the core release and excluded from the Git source tree.

---

# Upstream Changelog — R&S Studio

## v0.7.1 (2026-12-26) — Native PC version: the update brings all its files

**Your shaders are kept:** nothing is rebuilt when you come from 0.6.0 or 0.7.0.

### Fixed
- **Native version: the automatic exposure waits for its measurement to be reset**, as the classic version already did. This may help with the white glare some players get in Series S mode, but that is not confirmed.
- **The native version's files now come with the update.** The updater of 0.6.0 left the `native` folder out, and the launcher then said **Files missing**. `rinphetamin.exe` now carries every file the native version needs, its Direct3D 12 component included, and puts them in place when you turn it on.
- **The native version showed "v0.6.0"** in the performance overlay and in the F1 menu. It was only the label.
- **Native version: the Ray Reconstruction preset (D, E, F) is now saved** and used again at the next start. The PS5 Pro and Series S/X presets put it back to Auto.
- **DualSense: the phone and menu sounds play on your main output again** (#44, by SPIN0ZAi). They went to the controller's speaker by default. **DualSense Speaker** in Settings → Keybinds sends them there again; it is off once for everybody.

### Launcher
- **Keyboard and mouse**, in Settings → Keybinds: turn it off to play with a controller only. From the next start the game ignores both, and the cursor stays free for other apps.
- **Aspect ratio**, in Settings → Graphics (after VODKA): 16:9, 16:10, 21:9, 32:9, 3:2 or 4:3. It sets Resolution to the largest size of that shape that fits your screen. With **Window mode** on Windowed you get an ultrawide window on a 16:9 screen.
- **14 more resolutions**, 1920x800, 2560x1080, 3840x1600 and 5120x1440 among them, grouped by shape in the list.
- **Hide Pipeline Banner** (#4), in Settings → Graphics: hides the "Compiling pipelines" bar. The pipelines are still made in the background.
- **When the native version does not start, the launcher says why** next to "playing the classic one", instead of leaving the reason in `rinphetamin.log`.
- **PC Setup** no longer reports files as missing when R&S Studio makes them itself at the first start.

## v0.7.0 (2026-12-26) — Native PC version (experimental), faster textures, new launcher

**Your shaders are kept:** nothing is rebuilt when you come from 0.6.0. The classic version stays the default.

Figures below were measured on one PC (RTX 4080 SUPER, Core i5-14600KF, 32 GB, 3440×1440) with VIrage. The gain depends on your PC and on the place.

### Experimental: Native PC renderer (off by default)
- **A native Windows version of the game, made on your PC from your own copy.** Turn it on with **Experimental: Native PC renderer**, in Play or in Settings → Game & Paths. If it cannot start, the classic version starts instead and says why.
- **More FPS in the city:** 42.1 FPS against 30.0 for the classic version over about 35 minutes of laps (26 of 26 laps each), P99 frame time 28.8 ms against 39.8 ms, and no hitch over 100 ms in either.
- **The first start prepares it once.** It can take half an hour or more. The progress is shown in the Play tab, with **Play now** as soon as the game can start and **Cancel**. R&S Studio comes with a list of 83,596 pipelines, so they are built before you play instead of during the game.
- **Works with** DLSS, Ray Reconstruction, Frame Generation 2× (and 3×/4× on RTX 40 with `MFGUnlocker.dll`), 4K HDR, ultrawide, screen effect switches and `.asi` mods.
- **Same saves, settings, keys and mods** as the classic version. Options that have no effect there are dimmed and explained.

### New
- **FPS caps above 60 without Frame Generation** (by CubanLegend, after VODKA): 80, 100, 120, 144 and 240 in the launcher and in F10. The game itself used to stop at 60. How far it goes depends on your PC and on the scene: in the city the processor or the graphics card is often the limit before the cap is.
- **Shader progress** (by Katkat95): the first start shows how many pipelines are made each second and about how long is left.
- **Frame Gen Camera** setting: Real (default) or Projection, to try if generated frames look wrong on your PC.

### Smoother
- **Textures arrive faster (#19):** more loading threads on hybrid Intel processors, more texture upgrades per frame when video memory is free (20, 10 or 5), and a limit of 48 MB per frame so that they do not cause hitches.
- **Uploads are sent ahead of the frame on NVIDIA.** `LARP_PRELUDE_UPLOADS=0` goes back to the old way.
- **Behind menus and black screens,** the graphics card is kept awake by a thread that adapts, instead of fixed waits.
- **Frame Generation 3× and 4× on RTX 40** are paced like 2×.
- **DLSS neural rendering** waits longer before it tries again after a slowdown (from VODKA 0.9.2).

### Fixed
- **Mods** (by Ememas07) load once the game is mapped and ready, instead of before it.
- **Ultrawide pause map** (by moistman7): the icons on the map keep their right shape instead of being stretched sideways.
- **Ray Reconstruction** gets the right camera direction.
- **Launcher** (by Katkat95): the top bar no longer overlaps in narrow windows, number fields are wide enough for their numbers, and the French update texts are complete.

### Launcher
- **Redesigned** in its four themes (Vice, Obsidian, Paper and Ink), with a cleaner Play page and Settings.
- **3D chrome intro** of about 3 seconds. Click or press a key to skip it; About plays it again.
- **Nothing runs behind the game:** animations, timers and checks stop while you play.
- **Clearer help:** shows whether `MFGUnlocker.dll` is there for 3×/4× on RTX 40, and explains crashes in `nvgpucomp64.dll`.
- **All 14 translations** have the new texts.

### Known limitations / not tested
- Wheels can still flicker in generated frames (#3).
- The input lag of Frame Generation 4× was not measured on screen.
- Reports on 8 GB cards (#38, #39) and on PCs with two graphics cards (#37) are still open.
- We did not test this build on RTX 50 or low-memory cards. AMD and Intel cards are not supported.
- The native version can use more or less video memory than the classic one, depending on the PC.
- In French, the title "Ready to play" stays in English.

### Credits
Thanks to **VIrage-bench**, **TrustNo1** (Darner), **skuza** / **skuzadev** (VODKA up to 0.9.2), **larp-more-better** (LMB up to 0.8.1), **CoinTosser** (Hustler), **MochaMishu** (LarpSandwich Native), **WaterFB** (PadLights), **Ememas07**, **CubanLegend**, **Katkat95**, and **moistman7**. See [ATTRIBUTION.md](ATTRIBUTION.md).

## v0.6.0 (2026-12-23) — Max Ray Tracing, smoother play, less input lag, DualSense

**Your shaders are rebuilt once:** the shader translator changed. The first start takes longer, later starts are fast again.

**If you use a preset, press it again once:** Series X and PS5 Pro have changed.

Most of what is below was measured or tried on one PC (RTX 4080 SUPER, Intel i5-14600KF, 32 GB). If something is not better for you, send a Support Bundle from the launcher.

### New
- **Max Ray Tracing, sharper reflections (Beer RR by larp-more-better):** DLSS Ray Reconstruction gets the raw reflection rays instead of reflections the game has already blurred. Water, wet roads, glass and car paint keep more detail, and car windows and paint crawl with less noise while the camera turns. It needs DLSS with Ray Reconstruction and takes effect at the next start. In the launcher: Settings → Graphics. In game: F10. Off by default; the PS5 Pro preset turns it on for cards with 12 GB or more. It uses more video memory than Ray Reconstruction alone, so watch the memory line in F9 on a card with 8 GB.
- **PS5 Pro preset:** Max Ray Tracing is on in it for cards with 12 GB or more. And it changes graphics options only now: frame generation, the FPS limit, Reflex, the view, draw distance, crowds and traffic, screen effects, sharpening and the overlay stay as you set them.
- **DualSense haptics (by Ememas07)** over USB and Bluetooth, with the strength and the engine feel of the PS5 version. The **controller's speaker** plays phone calls, the police radio and interface sounds, with or without the cable. With headphones in the controller they stay on your normal sound output. Each has its own volume.
- **Light bar and controller lights (by Ememas07):** the light bar no longer turns off or stays on one colour after switching windows, and DualSense and Xbox / other controllers have separate settings. RGB lights of other controllers such as GameSir work too (PadLights by WaterFB). Your own can be added in `PadLights.ini`.
- **Photo Mode pictures** are saved to `Pictures\Grand Theft Auto VI`, with HDR on too.
- **Discord Rich Presence:** friends see that you are playing and what you are doing. It is on by default: Settings → Game & Paths → Discord Rich Presence turns it off.
- **Portuguese (Portugal)** in the launcher, beside Portuguese (Brazil).

### Smoother
- **Fewer stutters:** upscaler features, ray tracing passes and texture heaps are made ahead of time instead of in the middle of play, and F10 no longer holds the picture while it is painted.
- **Far fewer stutters after the pause menu and after black screens:** the graphics card fell asleep there and took a quarter of a second to wake up. It now stays awake, for up to three minutes. In our test five to six slow frames after every return are gone, about one is left.
- **Less input lag with Frame Generation 2x** where the graphics card is the limit: the game no longer works ahead of it. In our test the delay went from about 65 to 53 ms.
- **Textures and objects are read in the order the game needs them.** The ones it waits for no longer stand behind ones it can do without.
- **Less work for the graphics card:** 50 new and about 100 revised hand-written shaders for lighting, sun shadows, fog, clouds and ray tracing.
- **Less video memory:** heaps that are no longer needed are given back, small textures and buffers share heaps, and old render targets go before a quality change makes the new ones. Trimming on 12 GB cards no longer has gaps.
- **Intel P+E processors:** the launcher's "Intel P+E cores" profile records on eight threads instead of five. In a busy city scene this gave 36 instead of 31 fps on an i5-14600KF.
- **RTX 20 and 30 cards:** DLSS uses model K by default instead of M, which costs these cards 14 to 24% of their FPS in press tests, and more memory. M can still be chosen in the launcher (DLSS Render Preset).
- **PCs short of memory:** the game no longer stops for a moment to give memory back.
- **Faster loading:** the game's code is prepared on several threads and the waits while a save loads are shorter.

### Fixed — picture
- **Draw distance really moves objects.** Until now the setting changed the grass and nothing else, because the game put its own distance back. Above 100% things far away keep their detail for longer and cost more processor time, below 100% a slow processor gets some FPS back.
- **Tree quality above Medium no longer makes trees vanish.** Trees far away keep their leaves for longer instead. It takes effect at the next start.
- **Series S mode, much less noise:** textures no longer show stripes and dots that change with every frame. The console sharpens its textures by hand, far too much for DLSS, FSR and XeSS, so that is left out with them.
- **Shadows:** no more shimmering edge of the sun's shadow (most visible behind moving cars), and no more dark, flickering blocks in the shadows of lamps.
- **People in the PS5 Pro and Series X presets:** skin and clothes were one step less sharp than on the console.
- **Interface smeared in generated frames:** DLSS Frame Generation is now told where the interface is (not yet in HDR at 4K).
- **Black dots:** a broken pixel in the picture given to DLSS is filled from the pixels around it. FSR and XeSS now get the same cleaned picture.
- **Layers of dirt or paint** that showed through where they are painted over.
- **HDR that Windows or the screen refuses:** the game now draws for SDR instead of showing wrong colours, and F10 says why.

### Fixed — freezes and crashes
- **The game standing still for good** when it leaves one of its own locks taken: the lock is given back, and the log says which one it was.
- **"Precompiling shaders" that never ends:** the game goes on when a graphics driver stands still for too long there. It never happened on our PC, so tell us if you still see it.
- **Crash when a script reads something that no longer exists,** reported with older saves: the game goes on instead. Tell us if you still see it.
- **Crashes during missions** when the game looks for something that is not there, and when the processor is overloaded.
- **Streaming when Windows is short of memory:** a failed read is tried again instead of being given up.
- **Weather stuck after a mission or a script.**
- **After a crash of the graphics driver** the next start writes down what the card was doing, for the Support Bundle.

### Fixed — F9 panel and alerts
- **No more false alarms:** "VRAM FULL", "LOW MEMORY" and "CPU BOUND" now show only when they are true and last.
- **F11 dismisses an alert everywhere:** the bar at the top and the red block in F9 both go, for the rest of the session.

### Fixed — controls, saves and launcher
- Quick presses on a controller are kept when a frame is slow, and PlayStation controllers are read while rumble is being sent.
- Mouse wheel notches no longer run together, and turning the wheel back works at once.
- Changing one key in F10 no longer moves others, and a bad line in `bindings.ini` no longer turns the keyboard and mouse off.
- The mouse comes back at full rate after an overlay such as NVIDIA's (Alt+Z) is closed.
- Saving no longer fails while a virus scanner or a sync client looks at the new files, or while DLSS 5 is on.
- A launcher setting this version does not know no longer blocks Save and Play.
- The launcher's window buttons are inside the window in every language (in French and German, among others, the close button was cut off), and the window no longer stands still while settings are being saved.

### Known issues
- Changing the DLSS mode in F10 can hold the game for one to three seconds.
- Memory use still grows in long sessions. On a card with 8 GB the frame rate can stay lower once the memory was full, until the next start.
- Frame Generation 4x still has more input lag than 2x.
- A few new launcher options are in English in some languages.

### Credits
Thanks to **Ememas07** for the DualSense, light, photo and Discord work, to **larp-more-better** for Beer RR and the DualSense audio code, to **WaterFB** for PadLights, and to **skuza** and **skuzadev** (VODKA) for fixes adapted from v0.9.0 and v0.9.1. See [ATTRIBUTION.md](ATTRIBUTION.md).

## v0.5.2 (2026-12-21) — Less grain and flicker, fewer freezes

**No shader rebuild:** the shader translator is the same as in 0.5.1, so your shader cache is kept. Only the two local shadow shaders below are rebuilt, in a fraction of a second.

### Fixed
- **Grainy shadows on and around characters:** the local shadow denoisers summed nine samples without averaging them, so the packed shadow value overflowed. Shadows from street lamps, car lights and other local lights are clean again.
- **Lighting, car and texture flicker with Frame Generation or when VRAM is full:** stale cached descriptors are no longer reused mid-draw, constant buffers are never read past their end, swapped textures are no longer sampled from their old copy, and views still in use are kept when VRAM pressure rises suddenly (notably on 8 GB cards). The lighting split (`LARP_P11_SPLIT`) is now opt-in.
- **Phone selfie preview stayed black:** texture readbacks now keep the bytes they do not copy and honor the destination position and the source mip size.
- **Streaming freezes and RAM growth in long sessions:** the cache of texture shapes is bounded and frees evicted entries outside its lock, and large DirectStorage decompressions are accounted for and retried after freeing optional cache copies when RAM runs short.
- **Missing or broken ground when VRAM runs out:** shared texture memory keeps each tile at its place across holes and repeated pages.
- **Wrong VRAM figures in the F9 overlay:** shared memory spill, retained pipelines, overlay buffers, descriptor and query heaps, and the DLSS, Ray Reconstruction and Frame Warp scratch memory are now counted. Cold texture trimming also keeps running when Windows lowers the VRAM budget.

## v0.5.1 (2026-12-20) — Update fix, fewer gunfight stutters, rebalanced console presets, sharper cars

**No shader rebuild:** the shaders and the shader translator are the same as in 0.5.0, so your shader cache is kept.

### Fixed
- **Stutters in gunfights and busy streets:** the per-frame GPU heap pass now runs on several CPU threads, repeated copies are skipped and streaming work is spread more evenly (by recompdev). In our gunfight test the worst frames went from about 280 ms to 45-55 ms, with less VRAM used.
- **Black photos from the in-game phone:** the photo was read back with the wrong row layout. Photos you take and send now show the picture.
- **PS5 Pro preset turned HDR off:** it now keeps your HDR, HDR calibration, gamma and display mode as they are.
- **"Unsupported shader pack entry" when updating from 0.4.3:** the 0.4.3 updater refused the new `shader-replace/raw/` folder, so the whole update. The raw Ray Reconstruction shadow programs are now built into `rinphetamin.exe`, and the updater skips a shader folder it does not know instead of failing.
- **Series S, Series X and PS5 Pro presets rebalanced:** switching console now adjusts the graphics to match (your previous `settings.ini` is backed up; ↺ restores it).
- **Blurry or blocky car liveries and faces up close:** profiles started on Series S, whose texture pool is 3977 MiB instead of 6236. PCs with a 12 GB or larger card now start on Series X, and older profiles on Series S move to Series X once on such cards. 8-10 GB cards keep Series S.
- **Freezes on PCs short of RAM:** the driver shader cache is trimmed once when RAM runs short again, not every 30 s (each trim made the next pipeline compilations reload it).

## v0.5.0 (2026-12-20) — Smoother, lighter on the CPU, cleaner launcher, launcher in 14 languages

Built on v0.4.3, with VODKA v0.8.0/v0.8.1 and larp-more-better v0.7.0 work adapted in. Not every fix below has been confirmed in game yet: if one is still there for you, send a screenshot and a Support Bundle from the launcher.

**Your shaders and pipelines will be rebuilt once:** the shader translator and the shader cache identity changed.

### Fixed — smoothness and streaming
- **Stutters (frame hitches), worst while the world streams in:** deferred command-list translation ("thin") is now off by default. In a warm-cache A/B it removed every `thin_wait` hitch (29.8 to 11.9 hitches per minute) with the same average FPS. `LARP_DEFER_LISTS=1` turns it back on.
- **Distant building lights loading late in a plane or a fast car:** background streaming reads at normal I/O priority and night pipelines are kept in memory. `LARP_DSTORAGE_LOW_IO_PRIO=1` and `LARP_COLD_PSO_EVICT=1` bring the old behaviour back.
- **Road textures loading late when driving fast:** urgent DirectStorage requests go first and redundant streaming work is skipped during bursts.
- **Textures stuck half-loaded:** a streamed texture whose read failed or finished partly is read again and repaired, and in-flight streaming slots are no longer reused before DirectStorage is done with them.
- **FPS drop when aiming with a scope or binoculars:** CPU fence waits no longer settle every frame in flight.
- **Low physical RAM:** the driver shader cache is trimmed again every 30 s while RAM pressure lasts.

### Fixed — visuals
- **Black squares / blotches in the sky and with DLSS below Native:** the ray-tile sort shaders now wait for the whole group before their wave scan (larp-more-better v0.7.0). `LARP_F1_FAST_SCAN=0` restores the v0.4.3 behaviour.
- **Flickering object textures on RTX 50 cards:** constants read at a computed offset are no longer promoted to root constants, which had no bounds check. `LARP_PROMOTED_CBV_BOUNDS=0` turns the guard off.
- **Moving light on trees and grass at night:** distant street lamps are sampled as cube arrays again, and the GI probe spacing no longer stays stuck at the Ultra value after switching to High. A Global Illumination change in F10 now applies at the next start.
- **Reflections, sampler sharpness and the RT fallback:** filtering and sharpness fixes, and lamp and decal shader rules corrected.
- **Ray tracing shaders** no longer read hit data of a ray that hit nothing (VODKA v0.8.0), and terrain texture indices are clamped.
- **GPU barrier ordering:** some merged barriers could drop a wait the game asked for (possible flicker or corruption); they no longer do.
- **Weather stuck on one cycle:** the weather fix (larp-more-better v0.7.0) is now on by default. `LARP_WEATHER_FIX=0` or the launcher toggle turns it off.

### Fixed — stability and frame generation
- **Crash or 30 s hang while working out at the gym:** the dynamic descriptor heap no longer fragments, and DLSS Frame Generation never presents without its depth and motion inputs.
- **XeSS Frame Generation:** starts on NVIDIA and AMD, falls back to FSR FG when Intel's proxy fails, presents without tearing (`LARP_XESS_ALLOW_TEARING=1` restores tearing), and now gets correct XeLL frame markers and frame times, so it paces like DLSS FG.
- **Opening the phone paused DLSS 5** for 300 frames on 16 GB cards.
- **Overlay and mod windows** (Discord, Steam, etc.) are no longer taken for the game window (VODKA v0.8.0).
- **Ultrawide:** the patch is applied before any hook runs, so it no longer races with image loading.
- **GPU crashes** now write one DRED report to the log, so Support Bundles explain them.
- **Map:** keyboard navigation works again.

### Improved — CPU and performance
- **Intel CPUs (and any CPU without SSE4a):** an instruction the game runs every frame (`insertq`) raised thousands of exceptions a second; it is now patched to native code where it first runs (VODKA v0.8.0 / larp-more-better v0.7.0). `LARP_PATCH_INSERTQ=0` turns it off.
- **Thread placement:** spin loops calibrated for Intel 12th gen and later, Intel and Ryzen placement tuned, and on Ryzen with two CCDs (e.g. 9950X3D) frame threads stay on the V-Cache CCD.
- **Reflex** pacing adapts to CPU load (`LARP_REFLEX_CPU_SLEEP=always/never` overrides it).
- **Fewer CPU stalls:** the global table lock is now per block (VODKA v0.8.0), native command lists close on the recording worker, and idle join and audio work is skipped.
- **Audio:** tiled reverb, parallel audio, faster SILK and XMA decoding, faster BC7 (VODKA v0.8.0 / larp-more-better v0.7.0).
- **GPU:** about thirty replacement shaders tuned one by one, translator optimisations, cheaper DLSS input cleaning (one pass instead of two).

### Improved — VRAM
- **8 GB and 12 GB cards and long sessions:** VODKA v0.8.0/v0.8.1 memory changes, smaller ray tracing slabs on cards under 10 GB, idle Ray Reconstruction guides and frame generation copies released, idle texture memory and unused pipelines released (`LARP_VRAM_TRIM=0` turns it off).
- **Launcher:** Auto ultrawide estimates VRAM at the native resolution, and F9 shows fractional VRAM.

### New look
- **Cleaner launcher and overlay:** new panels in the launcher and in game, with a new frame-time graph in F9.
- **F9 and F10 redesigned:** a quieter, minimal F9, pipeline bar and alerts; F10 in the same style, now usable with the mouse, plus an F9 opacity setting.
- **Cleaner type and no outlines:** Unbounded display type for headings, tabs and big numbers; outlines and rims removed everywhere.
- **New launcher background art.**

### Launcher
- **Share settings:** Export saves your graphics settings and launch options to one file, Import loads a friend's. Resolution, HDR calibration, folders and owned content stay on each PC, and your current settings are backed up first (Restore Previous brings the graphics back).
- **PS5 Pro preset** now sits beside Series S / Series X on the Play page, lights up while it is applied, and has a one-click restore.
- **Languages:** a Language option in Appearance with 14 languages plus Auto (system language). In-game F9/F10 stays in English for now.
- **Updates:** the version check survives GitHub rate limits, and downloads are verified.
- **Portable mode** (`rsstudio-portable.txt` beside the launcher, VODKA portable markers recognised too), safer DLL loading, hardened PS5 Pro preset.
- **Shader cache:** profiles imported from VODKA no longer write R&S Studio's shaders into VODKA's own cache folder, and the cache identity follows the effective settings (VODKA v0.8.1).

### Controllers
- **DualSense:** speaker peak limiter and live controller lighting.

### Opt-in, off by default
- Raw sun and lamp shadows for Ray Reconstruction (`LARP_RAW_SHADOWS=1`) and the RR guide decode fix (`LARP_RR_GUIDE_DECODE=1`), adapted from NEAT v0.2.0; submit-ahead worker (`LARP_SUBMIT_AHEAD=1`), RenoDX HDR hook (`LARP_RENODX=1`), offline achievements.

### Known issues
- Some tiled cloud / sky rectangles can still appear: the same issue is open upstream in VODKA.
- ASI mods turn off the job-system CPU hooks (as in 0.4.3), so a little more CPU use with mods.

### Credits
Thanks to **Devcloud**, **saintsrfb**, **Dark**, **Wr250r**, **exotxmarzog** & **Aces** for testing the 0.5.0 builds, to **skuza** (VODKA) for fixes adapted from VODKA v0.8.0/v0.8.1, to **larp-more-better** for its v0.7.0 fixes, to **NEAT** (clemthohere) for the Ray Reconstruction raw shadows, to **sov87** for the weather fix, and to every contributor in [ATTRIBUTION.md](ATTRIBUTION.md).

## v0.4.3 (2026-12-19) — T-pose fix, DLSS 5 back, black squares fix

0.4.2 said the NPC A-pose was fixed and it was not fully. This fix was tested in game by players before release.

**Updating from 0.4.2, 0.4.1 or 0.4.0: your shaders and pipelines do NOT need to be rebuilt.**

### Fixed
- **T-pose / A-pose characters:** heap prerecording (`LARP_HEAP_AHEAD`) is now off by default. It recorded descriptor refreshes ahead of the frame, so a skeleton the game wrote afterwards was shown one frame late, in its bind pose. This also fixes the split-second A-pose when putting on a hat or glasses. `LARP_HEAP_AHEAD=1` turns it back on.
- **DLSS 5 (neural rendering) paused itself:** with DLSS Frame Generation and the MFG Unlocker both active, the openNR route paused DLSS 5 on RTX 40 cards, so it never ran. It now keeps running. Set `LARP_NR_DIRECT_LEGACY=0` to get the old pause back if your card misbehaves with that combination.
- **DLSS 5 turned off every other launch:** closing the game normally ended the process without clearing the DLSS 5 session marker, so the next launch thought the game had crashed and disabled DLSS 5 for that run ("Previous NR session was interrupted"). A normal close now clears it.
- **Black squares with DLSS below Native, and in the sky:** DLSS now reads cleaned copies of the colour and motion-vector inputs. Invalid values (NaN / infinity) there were kept in DLSS's history and grew into black blotches. Not confirmed in game yet: if you still see them, send a screenshot and a Support Bundle. `LARP_DLSS_SANITIZE=0` turns the cleaning off.
- **ASI mods stopped working since 0.4.0:** the job-system CPU hooks added in 0.4.0 (from larp-more-better) clash with most ASI mods. When mods are loaded from `mods\`, they are now turned off, so the mods work again; players without mods keep them. Expect a little more CPU use with mods. `LARP_MODS_KEEP_JOB_HOOKS=1` keeps them on.

### Improved
- **Support Bundle:** it now describes the last game session instead of the last 300 lines of the log, which often covered only a menu. It lists the session's key lines (version, GPU, settings and setting changes, how the game ended), every warning and error once with its count, then the last 300 lines without the periodic counters. It is still anonymized.
- **Launcher picks the right engine:** extracting a new release into a new folder and starting its launcher kept running the `rinphetamin.exe` of the old folder. When the engine beside the launcher is from the same release and the saved one is not, the launcher now switches to it.
- **CPU Profile Auto on large Intel P+E CPUs (24+ threads, e.g. Core Ultra 9 275HX, i9-13900K):** Auto now picks 8 Subrender Workers with Async Compute Off, as for AMD X3D. A tester gained 3-4 base FPS with it. Smaller Intel hybrids keep 5 workers with Async Compute On. Custom settings are not touched.

### Credits
- Thanks to **Yol**, **Mj** and **Toxik** for testing the T-pose fix in game before release, and to **Devcloud** for tracking down the ASI mod clash.

## v0.4.2 (2026-12-19) — NPC flicker fix, calmer CPU after an update

**Updating from 0.4.1 or 0.4.0: your shaders and pipelines do NOT need to be rebuilt.** The first start after updating takes a little longer on the loading screen while R&S Studio re-indexes the pipelines already on disk. That happens once.

### Fixed
- **NPC flicker and see-through A-pose characters:** 0.4.1 stopped building most quad-mask pipeline variants at startup (about 560 instead of about 13,700). Those variants draw the game's dithered fades, such as people spawning in. Without them, a fading-in NPC, still in its bind pose and meant to be almost invisible, was drawn fully opaque for a frame, and DLSS / frame generation smeared it into a ghost. Startup builds them again as in 0.4.0. A fade that is nearly invisible is also no longer drawn whole while its variant is still being made: it draws no pixel, and its animated vertices are still computed.
- **CPU at 100% during the first session after an update:** 0.4.1 lifted the in-play pipeline compile cap whenever the backlog was large, which also happened in the open world. The cap is now lifted only on menus and loading screens, and two workers compile in the open world as in 0.4.0.

## v0.4.1 (2026-12-19) — ragdoll A-pose fix, lighter pipeline loading, two experimental launcher tools

**Updating from 0.4.0: your shaders and pipelines do NOT need to be rebuilt.** Existing caches stay valid and nothing is recompiled. The first start after updating takes a little longer on the loading screen (a few minutes) while R&S Studio re-indexes the pipelines already on disk. That is expected and happens once; later starts are as fast as before.

### Fixed
- **One-frame A-pose on ragdolls and skinned characters:** the sharded global-table lock (on by default in 0.4.0) could let a table rewrite land while a draw was reading it, so a draw bound an empty entry for one frame and the body snapped to its bind pose. Rewrites are fully serialized again; sharding is opt-in with `LARP_LOCK_SHARD=1`.
- **Heavy CPU/RAM use while pipelines load:** the in-play compile cap is lifted while the backlog is large (2048 or more), startup quad variants are only built when prewarm asks for them or they were drawn before, and the driver cache is trimmed as soon as physical RAM pressure starts.
- **Quad prewarm** now defaults on only from 40 GiB of RAM (existing configs are reviewed once).
- **DualSense speaker** is off unless `LARP_DS_SPEAKER=1`.

### Launcher & overlay
- **DLSS:** the default Super Resolution preset is labelled `Default (M)`.
- **F9 / F10 overlays restyled:** cleaner cards, one accent colour for metrics, a smaller compact F9 view (FPS, GPU, VRAM, 1 % low; a warning line only under memory pressure) with the other stats and the VRAM pool breakdown in the Full view.
- **CPU Profile (experimental):** Auto / AMD X3D / Intel P+E cores / Safe / Custom. A profile sets Subrender Workers and Async Compute at launch (X3D: 8 workers, async off; Intel P+E and Safe: 5 workers, async on). Auto detects hybrid cores and X3D parts and says what it found. Custom, the default, keeps your manual values. Values are still being tuned with tester feedback.
- **Copy Support Bundle (experimental):** a button in the Console tab copies an anonymized report (version and build id, CPU, GPU, VRAM, RAM, OS, launcher settings, `LARP_*` values, last 300 lines of the launcher log) and saves it to `logs\support-bundle.txt`. Your user folder and user name become `<USER>`, personal paths are cut down to file names, and tokens, passwords and webhook URLs are removed.
- `rsstudio-portable.txt` next to the launcher marks a portable install.

### Credits
- The CPU Profile and Support Bundle ideas come from a friend of the project. Thank you!

## v0.4.0 (2026-12-18) — visuals, smoothness, multi-GPU/8–12 GB VRAM & redesigned launcher

### Launcher & in-game overlay
- **Redesigned desktop launcher (`1280×720` centered 16:9):** unified dark interface with custom artwork backdrop, sliding segmented controls, uppercase display headings, Fluxer + Buy Me a Coffee links, and a skippable 2-second signature intro on startup.
- **New R&S Studio F9 performance HUD & pipeline progress card:** off-present glassmorphism F9 telemetry overlay and matching top pipeline compilation card.
- **F10 settings menu polish:** fixed 4K FPS drop and 2 Hz synchronous redraws while the menu is open, and paused DLSS Frame Generation while the F10 menu is visible to prevent UI smearing under FG 2×/3×.

### Visual & shadow fixes
- **Removed breakable-glass vanishing artifacts:** retired an unverified breakable-glass replacement shader that caused car windows and taillights to disappear at certain angles.
- **Transparency & reflections under DLSS SR/RR:** combined the title transparency mask into DLSS SR/RR to eliminate perforated glass flicker, and wired live pre-DLSS `mip_bias` sampler rewriting for sharper textures.
- **Artifacts, sky & TAA fixes:** resolved translucent rectangle artifacts on horizon/edges, ported native ray-tile sorting fixes to eliminate black sky squares even without shader replacements, fixed TAA2 full-tile flicker voting, and wired pre-UI hudless output for FSR Frame Generation.
- **Shadow & visual safety defaults:** added built-in clamps against broken `[untested]` toggles (screen-space shadow clipping, VRS 2×2 coarse shading artifacts, flickering tree tessellation, unclamped volumetric raymarch under DLSS, and RT shadow/foliage bounds) and cleaned up the **PS5 Pro preset** (including automatic medium texture streaming under 14 GiB VRAM).

### Performance, smoothness & multi-CPU threading
- **Restored R&S Studio 0.2 smoothness defaults:** hybrid P/E-core thread scheduling (`HybridAuto`), spin-then-yield lock contention handling, tuned thin command-list workers, and `LARP_SUBMIT_AHEAD` opt-in.
- **Smarter CPU scaling:** automatically expands recording workers to 8 on 16+ logical thread CPUs (with synchronized async-compute safety) while keeping 5 workers on 6-core CPUs, unified DirectStorage/mip pool sizing, and LP-E core exclusion.
- **Lower CPU overhead:** lock-free 64 KiB radix page table for shadow buffer lookups, fast-path skip in `card_before` when no card work is pending, one-shot post-warmup NVIDIA DXCache trim, and measured NVIDIA Wave32 native-f16 shader pairs.
- **Frame pacing & VSync:** fixed double frame-capping under Reflex, unified FSR FG / XeFG frame-cap handling, wired unfocused window FPS limiting, and added whole-refresh VSync support.

### VRAM (8–12 GB) & multi-GPU support
- **8–12 GB VRAM stability:** restored `100%` default draw distance (still configurable), stopped crediting texheap holes as free VRAM below 15 GiB, added bounded single-retry OOM commit give-back, refusal parking, tighter 8–10 GB streaming and bind-pool caps, copy-slab parity, and `< 9.5 GiB` Ray Reconstruction deferral under FG/recovery.
- **AMD & Intel Arc gating:** properly gated NVIDIA-only and Wave32 shader replacements, tune tables, and parallel BLAS/background-work paths by GPU vendor, added native AMD `LARP_ALIAS_TILED=1` opt-in, and added a `LARP_SHADER_REPLACE=0` kill switch.

### Stability & crash protection
- **Stability guards:** added freed child-entity null-vtable crash guard, record-set capacity truncation guard, always-on RT Ultra safety guards, and WDDM paging-stall watchdog lease.
- **Barrier & submission safety:** flushed pending enhanced barriers before indirect clamp and DLSS mask dispatches, kept experimental barrier/heap fast paths opt-in, and reset unsubmitted FSR-FG overlay upload flags cleanly.

### Credits
- Built on upstream **VODKA** (`skuza-oss/vodka`, GPL-3.0-or-later) with selected fixes and guards adapted from **larp-more-better (LMB)** and community contributors. See [ATTRIBUTION.md](ATTRIBUTION.md) for details.

## v0.3.0 (2026-12-16) — smoother frame times, lower memory, DLSS FG cap fix

Full list of changes: `RELEASE_NOTES_FULL.md` (shipped next to this file in the release notes folder).

### Fixed
- **DLSS Frame Generation capped at 60 fps:** the Reflex frame limit (taken from the flip clock) applied to the *output* rate, so FG ×4 showed 60 fps from 15 rendered fps and ×3 from 20. The limit now stands down while DLSS FG is active, a limit given under FG is re-applied when FG turns off, and Reflex marker-based pacing is not used under FG (`crates/larp-gpu/src/reflex.rs`, `crates/larp-gpu/src/streamline.rs`).
- Foliage derivatives, split-lighting mirrors, water init, shadow atlas, Wave32 and several shader fixes; blue artifacts from pool heaps; RTV/DSV drop guard; dispatch size clamp (65535).

### Changed defaults
- **`LARP_KEEP_GRAPHICS_PIPELINES=drawn`** replaces `all` from v0.3.0-pre: pipelines are kept for the whole run once drawn; the others are released after compiling. `all` and `base` still work and keep extras only while RAM (`LARP_KEEP_MIN_FREE_MB`) and VRAM have room.
- Tiled pool heaps no longer keep a minimum reserve (`9948c3a`).
- Submission fast paths on: `SUBMIT_AHEAD`, `HEAP_DIRECT`, `OBJECT_DIRECT`, `TWIN_SCOPED`, `IA_DEDUP`.
- Idle trims: Card heaps after 12 s, two spare Upload heaps, compaction at 65 % with a 256 MiB cap (512 MiB kept above 10 GiB).
- CPU detile is the default; `SUBRENDER_WORKERS=auto`; quad variant waits are bounded (4 ms).

### Performance and memory (five work waves, W1–W5)
- Submission, streaming, memory, pacing and DirectStorage work; see the full notes for each change.
- `prepare-shaders` about 92–114 s instead of about 612 s, with a shader cache keyed on vendor, device and driver.
- DualSense: 16–32 ms less input lag, 250 Hz polling.
- Launcher: DLSS 5 NR, Reflex 2 Frame Warp, mip bias modes, prepare mode, `LARP_DATA_DIR`, About section with credits; the version shows 0.3.0.

### Measured
One machine: RTX 4080 16 GB, i9-12900K, native 4K, hardware RT, 150 % draw distance, no upscaler, no frame generation. Before = engine sync point `2c8612f`, after = `9948c3a`.
- Drive route: stutters 220 → 109; frame-time jitter 17.21 → 14.66 ms; **worst frame 55 → 98.9 ms (worse)**.
- Gunfight route: median 34.4 → 37.1 fps; 1 % lows 23.5 → 26.5; p95 jitter 13.97 → 5.64 ms; stutters 185 → 103; **0.1 % lows 19.5 → 17.6 (worse)**.
- Steady route: median 37.95 → 38.8 fps; VRAM 12,434 → 11,949 MiB; **1 % lows 33.4 → 30.3, 0.1 % lows 24.1 → 20.0, stutters 11 → 23 (worse)**.
- 0 crashes over 4 runs.

### Not measured
8–10 GB cards, ultrawide with DLSS/FG, DLSS 5 NR, Frame Warp, a physical DualSense and the interior flicker fixes were covered by unit tests only. The FG cap fix was checked in game on one machine.

## v0.3.0-pre (pre-0.3.0, 2026-12-15) — 150% draw distance, pipelines kept in RAM, recovered 0.2 fixes

**Pre-release.** Some issues are expected on this build; the next patches are already in progress.
Many fixes first shipped in R&S Studio 0.2 have since been adopted by VODKA upstream; this version brings them back in through the upstream engine work, alongside R&S Studio's own changes.
No A/B comparison against R&S Studio 0.2.0 has been run on this exact build yet.

### New R&S Studio defaults
All of these were opt-in switches before; they are now on unless you turn them off.
- **Draw distance 150%** (`draw_scale`): the launcher and the engine default to 150%; `100%` is the title's own distance.
- **Compiled pipelines kept in RAM** (`LARP_KEEP_GRAPHICS_PIPELINES=all`), behind a free-RAM guard: retention pauses below **4 GiB** free (`LARP_KEEP_MIN_FREE_MB`, minimum 2048). `LARP_KEEP_GRAPHICS_PIPELINES=0` turns it off (recommended on 16 GB).
- **Quad shader variants waited for** instead of drawing the fallback (`LARP_QUAD_VARIANT_WAIT=0` restores the fallback).
- **Texture address cache** (`LARP_TEXTURE_AT_CACHE=0` turns it off).
- **Indirect headroom 1** (`LARP_INDIRECT_HEADROOM`, `0..=3`): twice the engine's indirect budget per list.
- **Thin-list quantum 1** (`LARP_THIN_QUANTUM`, `1..=64`) (`a6e2c8c`).
- No longer read by the engine (remove them from your scripts): `LARP_KEEP_WORLD_LOAD`, `LARP_KEEP_DRAWN_PIPELINES`, `LARP_PIPELINE_WAIT_MS`, `LARP_RR_KEEP_SR`.

### New in R&S Studio
- **Rain fix:** card-side padded SRV/CBV copies are synchronized with enhanced barriers (`e0555b4`, `688db7c`).
- **Mods manager:** `rinphetamin-mods` CLI and a **Mods** tab in the launcher (`docs/mods.md`).
- **Mip streaming policy** (`7066fae`..`3bc5e11`).
- **Frame Warp** (experimental, adapted from tomk134's patch, `7006092`): **off by default**, `frame_warp = on` enables it, warp capped at 1.9°. It needs NVIDIA's `nvngx_latewarp.dll`, which R&S Studio does **not** ship (`docs/frame-warp.md`).
- `LARP_HEAP_DIRECT` is opt-in (off) (`66b6286`).
- Launcher: experimental engine options (`279de66`), sunset overlay palette (`f389f15`).
- Pipeline manifest: runtime-only variables no longer invalidate the cache (`d325618`).
- Diagnostics (opt-in): `LARP_CULL_TRACE`, `LARP_QUAD_PREWARM`.

### From upstream VODKA (including fixes that started in R&S Studio 0.2)
- Promoted resource bindings, ray tracing lifetime fixes, VRAM and memory work and the compute-list barrier fix (`4087c3d`).
  - Promoted tables (`LARP_PROMOTE_TABLE_SRVS`, `LARP_PROMOTE_SAMPLERS`, `LARP_PROMOTE_TABLE_UAVS`) are **on by default again, as upstream** (`0` turns each off). R&S Studio had turned them off (`c0f7983`); on our test machine that cost frame rate and 1% lows.
- `d351f25`:
  - the RTX 40 dark 16×16 tile fix (sun shaders on unpromoted bindings);
  - promoted-binding cache fixes;
  - on-demand translator priority;
  - faster BCPack and detile streaming;
  - audio and `shader-replace/` hardening.
  - Its per-core worker default caps R&S Studio's `auto` (8 on 16+ threads, 6 on 6-core CPUs).

### Kept from R&S Studio
- Frame pacing and workers.
- Sun tiles on by default and VODKA #1850 hair shadows.
- RT parallel builds and batch copies.
- DirectStorage prefetch, mip heap index, automatic mip cache.
- G-buffer preload and frame timing.
- The launcher, now with promoted-shader sidecars in `shader-replace/`.

### From the R&S Studio 0.2.0 waves branch (nerofrizzy, GPL-3.0, authors kept)
- **On:**
  - `LARP_LIST_TYPE_GUARD` (async compute 0x887A0001);
  - `LARP_POOL_PACK` / `LARP_UHD_PACK` (multi-order alias packing, R11G11B10 kept apart);
  - `LARP_OBJECT_DEDUP`;
  - `LARP_COMPACT_TABLES`;
  - `LARP_LEGACY_MUL_FAST`.
- **Off:** `LARP_FENCE_PATHS`, `LARP_PASS_METADATA`.

## v0.3.0 release candidate (2026-12-14, not published) — Whiskey selections, better 1% lows

Everything below is included in the v0.3.0-pre above, except where later upstream work replaced it.


### Upstream
- **Upstream VODKA** engine changes merged into R&S Studio (`43b8031`), keeping R&S Studio's own fixes.
- More **upstream VODKA** engine changes merged (`e8b9775`): particle visibility, shader preparation, stability, Radeon fixes and the replay tools. R&S Studio's frame pacing, RT batch copies and indexed mip heap lookup are kept. Upstream's adoption of the Whiskey sun-tile fix replaces ours, **kept on by default** (upstream ships it opt-in).
- **VODKA PR #1850** (unmerged upstream): the shadow-mask sampling body stays wave-local on Wave32 for the three hair/shadow-mask passes (`6cd1ff5`, `LARP_LOCAL_WAVE_BODY=0` to disable).

### Selected from Whiskey (credits and original commit IDs kept)
- **16×16 squares in sunlight fixed:** sun tile pack overflow (Whiskey f0df676, `6acd1c6`, `LARP_SUN_TILE_PACK=0` to disable).
- **`LARP_SUBRENDER_WORKERS=auto`** now works end to end (launcher `8248f61`, engine `0c1b084`): 5 workers while the title's async compute runs, all 8 when it is off.
- **Updater journal** (Whiskey cbdcd0f, `d0347ef`): an interrupted update is rolled back on the next start.
- **Worker count:** profiles carried over from 0.2.0 (which saved 8 workers by default) move to Auto once when async compute is on, because 8 workers silently turned the game's async compute off (`cc06618`). Every launch with that combination is now flagged in the log.
- **Device-loss reports** (Whiskey f676dde, `80eeecd`): the launcher keeps the DXGI removal code and no longer guesses "out of VRAM" on 0xC0000409.
- **`LARP_PRELOAD_GBUFFER`** (Whiskey Cove, `009b5d4`), **opt-in**: preloads pipelines measured stalling first draws on camera cuts. On a fresh-cache traversal R&S Studio had no in-world first-draw stall to remove, so it stays off.
- Not taken: the Whiskey 0.1.1 translator/ABI block (63 default-on switches) — no significant gain on our machine and a worse tail.

### Correctness audit (BuildWatch)
- **Async compute barriers:** barriers on the game's async compute queue used the wrong layout numbers (inherited from upstream): resources could be handed over in the wrong state, or with access the layout forbids. Fixed against the SDK values, with a test (`bc0a224`).
- Release builds report incomplete frames: dropped draws (including two paths that were not counted), RT instances without a structure, waits a present passed unmet (`fdd591d`). All zero in the benchmark runs.
- The Frame Generation readout no longer estimates generated frames after a re-arm; only frames actually presented count.

### Settings
- **Hair:** the white translucent shell on hair comes from RT sun shadows at `medium` and above. Recommended `rt_directional_shadows=low` (with `rt_local_shadows=low`, `local_shadow_quality=high`).

### Measured on the release candidate (not re-measured on this pre-release) (RTX 4080 SUPER, i5-14600KF, 3440×1440, DLSS Q + RR + FG, RT sun `medium`, aligned ABBA, 2 runs each)
| Build | Mean FPS | p99 | 1% low |
|---|---:|---:|---:|
| VODKA (upstream) | 33.3 | 42.5 ms | 24.1 |
| **R&S Studio 0.3.0** | **33.6** | **35.3 ms** | **28.4** |
| Whiskey-based reference | 34.4 | 42.5 ms | 23.6 |

Means are within run-to-run spread; the gain is in the tail (smoother frame pacing).

### Tools
- `LARP_FRAME_TIMES=<file>` writes every present interval (`827511d`).

### Known issues
- Title assertion `0x80000003` at `+0x31f50` during startup and a DLSS-G crash at exit: also present on upstream VODKA.
- `rt_local_shadows` above `low` still shows 8×8 blocks around local lights (investigation paused).

---

## v0.2.0 (2026-12-12) — Maxed-Out Visuals, Grain-Free RT & Zero-Stutter Engine Overhaul

### Upstream Sync & Core Foundation
- Synced with the latest **[skuza-oss/vodka](https://github.com/skuza-oss/vodka)** & `larp` engine improvements (which also integrated 15 of R&S Studio `v0.1.0`'s original patches upstream):
  - **GPU BC detiling**, **direct VRAM writes**, **warm manifest** fast restarts, and **DXIL shedding** (`v0.6.0`).
  - **Zoom / ADS stutter elimination** (`dstorage/inflate_cache.rs`, separated `MIP_VERSIONS` / `mips_changed` in `descriptor/stage.rs`, async residency `residency.rs`, `ownedslab::shadow_buffer`, `d3d12ma`, upload arena & heap growth tuning) (`v0.6.1`–`v0.6.2`).
  - **Usable startup menu during pipeline compilation** (`#756`/`#781`) and **16 px DLSS render-target alignment fix** eliminating reflection striping (`#807`) (`v0.6.3`).
  - Retired broken volumetric shader `6697dff15287e544.compute.dxil`, faster `prepare-shaders` (`#690`), live KBM binding reload, and `dstorage`/`texevents` hardening.

### Exclusive R&S Studio `v0.2.0` Visual Fidelity & Ray Tracing Fixes (Maxed-Out Visuals)
- **Eliminated 8 px grainy local RT shadow columns (`larp#3958`):** Fixed DXC `-O3` ballot sinking in all 4 local-shadow compute replacement shaders (`002e93a6cc2aa355`, `0e64f14fae060d04`, `96ccb14ef981fd85`, `dbdbf36298727135.compute.hlsl`), freshly compiled via DXC into `shader-replace/`.
- **Eliminated 16x16 NVIDIA Wave32 RT shadow blocks (`vodka#468`):** Added `WaveWide` compiler pass in `larp-shader` (`by_hash/whole.rs`, `idle_lds_reads.rs`) for `2620618869072a85` and `eb9a057a81d18c42`.
- **Vectorized RT shadow ray traversal (`larp#3765`):** Vectorized `Load2/Load3/Load4`, hoisted `records`/`palette` shifts, and added `RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES` in `shaders/replace/trace_shadow_rays.hlsli`.
- **Fixed double `mip_bias` & startup texture sharpness (`vodka#672`):** Removed duplicate `mip_bias` application in `sampler.rs`, added `stable` mode, and wired `mip_bias.rs` to read `dlss::render_ratio()` from the very first sampler at boot.

### Exclusive R&S Studio `v0.2.0` Stutter Elimination, CPU & Memory Optimizations
- **Zero-Hitch Cutscene & Fade Transitions (`rr.rs`, `dlss.rs`):**
  - Restored configurable **`LARP_RR_FRESH_FRAMES`** with a safe default of **`30`** (`1..=600`) so black-screen fades do not force spurious `RR -> SR -> RR` switches.
  - Fixed `prewarm_sr()` in `dlss.rs` to prewarm the DLSS SR feature on the **first** Ray Reconstruction feature creation (instead of only `dispatch == 1`), removing first-fallback transition hitches.
- **CPU Submission & RT Scheduling (`vodka#669`, `vodka#693`, `vodka#641`, `vodka#678`, `vodka#695`):**
  - Zero-copy `O(N log N)` overlap tracking in `heapfeed.rs` and `outside_ranges` in `shadow.rs`.
  - Consolidated `Host::list_wait` to wait only on the highest compute fence; early relay stop + submission buffer reuse (`host.rs`).
  - Enabled **`LARP_THIN_LARGEST_FIRST=1`** (largest-first command-list scheduling) and **`LARP_RT_BATCH_COPIES=1`** (small RT mesh copy batching) by default (opt-out with `=0`), plus lazy RT compaction on compatible refits.
  - Target skipping & resolved G-buffer probe retirement (`dlss.rs`, `draw.rs`, `rr/gbuffer.rs`).
- **Pipeline Workers, Replay & Memory Safety (`vodka#698`, `vodka#670`, `vodka#672`):**
  - Added `StoredShader` (`pipeline.rs`, `pipeline/created.rs`) for faster shared-shader replay.
  - Split worker condvars into `Work::Any / Requested / Parked` with atomic `set_worker_phase` (`pipeline/make.rs`).
  - Added **`LARP_KEEP_MIN_FREE_MB=2560`** with `+512 MiB` hysteresis so brief startup memory dips do not permanently disable RAM PSO retention (`94,442` PSOs kept, `0` in-game stalls).
  - Enabled **`LARP_MIP_HEAP_INDEX=1`** and **`LARP_DSTORAGE_PREFETCH=1`** (`dstorage/prefetch.rs`) by default (opt-out with `=0`), and tuned `inflate_cache.rs` default budget to **256 MiB** on 24–47 GB RAM systems (overridable via `LARP_INFLATE_CACHE_MB`).
  - Absolute frame deadlines in `frame.rs` (`LARP_SMOOTH_FRAME_PACING` & `LARP_RT_PARALLEL` kept strictly opt-in OFF).
- **Build & Verification:** Compiled in **Fat LTO `x86-64-v3` (AVX2, `codegen-units=1`)**; **`738 / 738` unit tests passing, 0 warnings**.

### Custom launcher (`rinphetamin-launcher.exe v0.2.0`)
- Preserved the custom Bento glassmorphism UI, 3D chrome logo, isolated `app.rinphetamin.rsstudio` profile, and 1-click GitHub auto-updater (`Rinlong/rs-studio`).
- Added **`VRAM Mip Cache` (`keptMipsMb` / `LARP_KEPT_MIPS_MB`)** field in Settings and synced `settings.rs` with `v0.6.3`'s `ini_only()` schema handling (`frame_warp`).

---

## v0.1.0 (2026-12-11) — Initial Community Optimization Release (based on VODKA `v0.5.4`)

### Performance & Frametime Regularity
- **Hybrid CPU `<=12T` awareness (`effective_frame_threads()`):** Fixed MMCSS priority inversion, title priority cap (`+1`), `sendprep` splitting (`parts=2, min_weight=512`), and `shadow` worker scaling on Intel hybrid CPUs.
- **Automatic E-Core Offload (`LARP_BG_ECORES=1`):** Moved `dstorage` decompression workers and in-world pipeline compile workers onto E-cores.
- **Translator Priority & Anti-EcoQoS (`list/thin.rs`):** Boosted `larp-list-*` threads to `THREAD_PRIORITY_ABOVE_NORMAL` and cleared Windows 11 EcoQoS throttling.
- **Bounded `heapfeed::writers_done()` Spin-Yield:** Eliminated multi-hundred-millisecond priority-inversion freezes under Windows scheduling.
- **Cutscene Ray Reconstruction & Pipeline Retention Controls:** Added `LARP_RR_KEEP_SR=1`, `LARP_RR_FRESH_FRAMES=30`, `LARP_KEEP_GRAPHICS_PIPELINES=base`, `LARP_PIPELINE_BANNER=startup`, `LARP_IN_WORLD_PIPELINE_WORKERS`, and `LARP_HITCH_MS`.
- **Cherry-Picked Visual & FG Fixes from `v0.5.5`:** Red/orange smoke fix (`#222`), RR moire fix (`#242`), and two-frame DLSS-G re-arm (`#227`).
