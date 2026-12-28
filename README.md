# R&S Studio by rinphetamin

**[Đọc bản Tiếng Việt (README.vi.md)](README.vi.md)** · **[Discord Community](https://discord.gg/nmjyD93DR)** · **[Support via PayPal](https://paypal.me/rinnin)** · **[MoMo (VN)](https://me.momo.vn/znTAIdu1TNIvCBI9Tz)**

![Version](https://img.shields.io/badge/version-v0.9.10-00aaff?style=flat-square)
![License](https://img.shields.io/badge/license-GPL--3.0--or--later-blue?style=flat-square)
![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-1f6feb?style=flat-square)
![Languages](https://img.shields.io/badge/languages-VI%20%7C%20EN%20%7C%20ZH%20%7C%20RU%20%7C%20ES%20%7C%20FR-0f766e?style=flat-square)

**R&S Studio by rinphetamin v0.9.10** is a Windows D3D12 compatibility runtime and PS5 Pro-inspired desktop launcher, built for crisp visuals, smooth frame pacing, live DXGI VRAM budgeting with 7-tier tuning (4 GB to 24+ GB), 8 GB Ultrawide anti-spill protection, Windows 10 ReBAR via NVAPI CVV + non-ReBAR Native PC support, global **Simple / Advanced** UI modes, live bi-directional **F10** in-game settings sync, and full out-of-the-box mod support on NVIDIA RTX GPUs.

> **GPU support: NVIDIA RTX only.** AMD Radeon and Intel Arc GPUs are **not supported**.

> **Free and open-source, GPL-3.0-or-later** ([LICENSE](LICENSE)). Full third-party and open-source credits are listed in [ATTRIBUTION.md](ATTRIBUTION.md).  
> **No game files, `render.pack`/`render.pipelines`, personal saves, or proprietary NVIDIA/AMD/Intel runtime DLLs are distributed in this repository or its core release.**

---

## Screenshots

![R&S Studio v0.9.4 — PS5 Pro Game Hub](docs/images/01-play-hub.png)

<details>
<summary><b>More screenshots (3D Intro, PC Setup, Settings, Runtimes, Mods, Console)</b></summary>

| 3D Flip-Zoom-Spin Intro | PC Setup |
|---|---|
| ![3D Intro](docs/images/00-intro-3d.png) | ![PC Setup](docs/images/02-pc-setup.png) |

| Settings | Runtimes |
|---|---|
| ![Settings](docs/images/03-settings.png) | ![Runtimes](docs/images/04-runtimes.png) |

| Mods & 1-Click Việt hóa | Console |
|---|---|
| ![Mods](docs/images/05-mods.png) | ![Console](docs/images/06-console.png) |

</details>

---

## Which Release Should I Download?

Pick **one** release — no extra merging needed:

| Edition | Release Page | Download File | Best For |
|---|---|---|---|
| **Standard Edition (International)** | **[`v0.9.10`](https://github.com/Rinlong/rs-studio/releases/tag/v0.9.10)** | **`rs-studio-win64.zip`** | Lightweight portable core (`rinphetamin-launcher.exe`, `rinphetamin.exe`, Native PC core, `D3D12Core.dll`, `SDL3.dll`, integrated VISE 1.0.0 + ViceHook 0.33.0 + Luau stdlib mod core, `shader-replace/`, `ultrawide/`). |
| **Vietnamese All-in-One Edition** | **[`v0.9.10-viethoa`](https://github.com/Rinlong/rs-studio/releases/tag/v0.9.10-viethoa)** | **`rs-studio-win64-viethoa.zip`** | **Vietnamese players — single ZIP download.** Everything from Standard Edition plus the complete **RSStudio-VietHoa v2.1** pack pre-bundled inside. Extract once, open launcher, click **Cài Việt hóa 1-Click**, and play. |

Checksums (`SHA256SUMS.txt` / `SHA256SUMS-viethoa.txt`) are attached to each release.

---

## Highlights in v0.9.10

- **4–6 GB QHD+ Resolution Guards & `texture_detail` Healing:** clamps 6 GB GPUs above `1920×1200` and 4 GB GPUs above `1600×900` under `core_lock`, heals `texture_detail = full` to `1 level down` without overriding `2 levels down`, keeps 6 GB upscaling safe (`ultra performance` at `≥ 2560×1440`), and updates Simple-mode `resolutionForAspect` + Opt-Guard warnings.
- **Settings Reset Fix, GTX Legacy Routing & Accurate Diagnostics:** stops `main.ts` from overwriting saved `settings.ini` when `hardwareProfile` is unset, silences 11 legacy `nobody knows` keys, keeps GTX cards on `Classic` + `balanced` with a Play-tab Legacy download callout, fixes false `Shader Model 6.6 / 0x887A0004` errors, adds `DXGI_ERROR_ACCESS_DENIED (0x887A002B)` / `Application Hang (0xCFFFFFFF)` / HAGS tips, and improves `Space::arena()`, `memory::empty()`, and DLSS-G mode transitions.

- **4 GB VRAM Tier & 8 GB Ultrawide (`3440×1440` / 4K) Anti-Spill Guards:** adds dedicated `VramTier::Gb4` (`1024 MiB` stream, `32 MiB` kept mips, `ultra performance`), smart `21:9` pill routing (`2560×1080` on `≤ 8 GB`), `stream_budget ≤ 2600 MiB` + `texture_quality = medium` + `upscaler_mode = performance` + `frame_generation ≤ 3×` on 8 GB `≥ 3440×1440`, and Opt-Guard warnings for `3440×1440` / 4K / `4×` FG / HDR on `≤ 8 GB`.
- **RTX 40/50 & GTX Stability + Accurate Telemetry:** restricts `MFGUnlocker.dll` on RTX 40 to `3×`/`4×` only (fixes RTX 4080 SUPER `2×` crash), restricts SM86 `DLSS INT8` strictly to RTX 30 (Ampere), keeps GTX GPUs on `FSR` + `Classic`, eliminates false `DLSS unavailable` FG fallback warnings (`Stands::failed()`), and reports `Classic (fallback)` accurately in telemetry with `smart_launcher_excerpt`.
- **Live DXGI VRAM Budget & Zero Premature PCIe Texture Spill (v0.9.8+):** eliminates double-subtracted static `card_budget` caps across all tiers, disables `LARP_RRB` by default on **12 GB+ GPUs** while keeping auto-enabled spill protection on **≤ 10 GB GPUs**, right-sizes `spill_at()` cushions, and lowers `COMFORT` from `512 MiB` to `192 MiB` for rapid VRAM recovery.

- **Global `Simple | Advanced` Mode & 1-Click Play Auto-Setup:** clean beginner-friendly Home mode (System & VRAM gauge, Ready Presets, Screen Size & Ratio, Graphics Quality, Smoothness & FPS, Mods & VietHoa + Mods/Console tabs), while clicking **Play** automatically installs missing core runtimes, tunes Native PC + GPU settings, and finishes full shader prep.
- **Core Optimization Lock (`core_lock`) & 6-Tier VRAM Matrix (6 / 8 / 10 / 12 / 16 / 24+ GB):** auto-heals legacy `settings.ini` keys with backup, enforces Native PC anti-bottleneck defaults, caps `rt_ultra = off` / `raw_shadows ≤ sun` on `< 14 GiB`, clamps `upscaler_mode ≤ quality` at `≥ 3440×1440` on `≤ 12 GB`, and disables `frame_warp` automatically when Frame Generation is ON.
- **Win10 ReBAR (NVAPI CVV), RTX 40/50 Guards & ~240–330 MiB VRAM Recovery:** enables NVAPI CVV probing for Windows 10 ReBAR users, restricts `MFGUnlocker.dll` strictly to RTX 40 (native 4× MFG on RTX 50), blocks SM86 `DLSS INT8` on RTX 40/50, disables `prewarm_touch` by default when `prepared` or `≤ 14 GiB`, restores `32 MiB` texture / `2–4 MiB` tile heaps on `≥ 10 GB`, and enforces a `120 s` cooldown + `≥ 1,200 MiB` free headroom for RR/NR anti-ping-pong.
- **FG Auto-Fallback, Better Diagnostics & 16-Language Sync:** auto-fallbacks `DLSS → XeSS → FSR` on DLSS FG failure, fixes `is_in_source_tree` and `<USER>` path-scoped redaction, diagnoses `0x887A0006` OOM / `Unknown file magic` / `Shader Model 6.6 (0x887A0004)`, and syncs all 16 languages.

- **Auto-Applied Optimal Setup & One-Time Upgrade Migration:** fresh installs automatically configure `settings.ini` for your exact RTX GPU/VRAM tier on first launch, and older configs migrate once to all verified anti-bottleneck defaults (Native PC, full shader prep, Lighting Split, Async BVH, Tiled RCAS, 16× Aniso, Sun Leaf Shadows, Keep Mod Job Hooks, GPU-safe MFG-Unlocker).
- **16-Language Optimization Guard Modal:** disabling or downgrading any of 25 critical performance/VRAM settings shows a centered warning explaining the impact with a large **Revert to Optimal Setting** button and a subtle option to keep custom overrides.
- **16-Language Post-Session / Crash Log Report & Full `settings.ini` Diagnostics:** complete translations across all 16 languages, 4-option quick gameplay experience rating, 100% privacy shield guarantee, sanitized `settings.ini` included in `.zip`, and latest-session GPU timing priority in `support-bundle.txt`.

- **Full Modding Core Pre-Integrated (VISE 1.0.0 + ViceHook 0.33.0 + Luau Stdlib):** ships with `xinput1_4.dll`, `vise_core.dll`, `profiles/`, `plugins/vise-{luau,textures,vfs}.asi`, `mods/ViceHook.dll`, and 50 `scripts/lib/` Luau helpers out of the box (zero personal gameplay mods). Drag and drop `.zip`, `.dll`, `.asi`, `.luau`, or `.dgtex` packs straight into **Mods**.
- **Exact Missing-File & Windows Defender Diagnostics:** if Windows Defender quarantines any mod-loader DLL (such as `xinput1_4.dll`, `vise_core.dll`, or `mods\ViceHook.dll`), the launcher names the exact missing file(s) and gives 1-click buttons to open Windows Security, copy the exclusion folder path, and restore missing files automatically.
- **~1.7 GB Native PC VRAM Reduction + Hot TitleHeap Residency & 6/8/10/12 GB Anti-Overflow Guards:** pins the hot ~174 MiB `TitleHeap` at `HIGH` WDDM priority (`LARP_RESIDENCY_TITLE_HEAP`), shrinks Native PC heap/texture/pool/copy overhead (`1 MiB` dynamic heaps, `16 MiB` texture heaps, `128–512 MiB` kept-texture caps, `14 MiB` material pool, `8 MiB` constant ring), and adds dedicated 6 GB & 8 GB hardware preset guards.
- **Native PC Without Resizable BAR (`twins.rs`):** DXR 1.1 + Mesh Shader GPUs without Resizable BAR (or on older Windows builds) now run **Native PC** using fast `DEFAULT` VRAM backed by coalesced Copy-queue system-RAM twins instead of falling back to Classic (`LARP_RESIZABLE_BAR=off` supported for testing).
- **NVIDIA DLSS Frame Generation First-Bind Crash Fix & PGO Build Pipeline:** serializes concurrent first `SetPipelineState` calls across PSOs sharing shader hashes via 256 lock stripes on NVIDIA (`nvwgf2umx.dll + 0x444` fix, zero steady-state cost) and adds LLVM PGO build flags (`-PgoGenerateDir` / `-PgoProfile` / `scripts/pgo-merge.ps1`) alongside Fat-LTO.

- **Native PC Renderer & Verified Optimizations On by Default:** out-of-the-box Native PC mode with 16× anisotropic upgrade (`LARP_ANISO_ALL`), tiled RCAS sharpening, sun leaf & raw sun shadows, lighting split pass, decoupled async BVH compute queue (90–98% GPU overlap), and automatic CPU profile tuning.
- **1-Click Optimize & Core Setup on the Home Hub:** single hero button installs all missing official GPU runtimes, applies the best GPU/VRAM preset with 12 GB anti-overflow guard, turns on Native PC + verified optimizations, and clears stale session locks.
- **Bi-Directional Live Sync (Launcher ↔ In-Game `F10`):** edits in the Launcher save atomically to `settings.ini` and hot-reload inside the running game within 1 second, while in-game `F10` edits sync back to the Launcher live.
- **Prominent Pre-Game & Shader Progress Bar:** high-contrast animated stage tracker right below the Play button with live elapsed timer and milestone status so first-run shader/pipeline builds never look frozen.
- **Centered Update Modal & Stability Guards:** prominent update popup with large **Update Now** CTA, 1-click stale `nr-session.lock` unlock, and 1-click disable for conflicting graphics proxy mods (`dxgi.dll`, `d3d12.dll`, `nvngx_dlss*.dll`, `sl.interposer.dll`).
- **GPU-Generation-Aware Frame Generation & Full Fat-LTO Build:** automatically picks **Intel XeSS 2× Frame Generation** without `MFGUnlocker.dll` on RTX 20/30 while preserving native DLSS FG (`2×–4×`) on RTX 40/50, compiled with whole-program `lto = fat`, `codegen-units = 1` (`x86-64-v3`).

- **PS5 Pro Game Hub + Activity Cards UI:** sleek desktop launcher loading artwork read-only from your game folder (`xbs_splash.png` / `xbs_logo_480.png`) with bundled PS5 Pro fallback art and large, legible typography.
- **3D Flip-Zoom-Spin Intro:** animated `1080°` chrome emblem intro with orbital rings and flare transition.
- **Built-in 1-Click Auto-Updater:** checks `Rinlong/rs-studio` GitHub Releases, verifies SHA-256 checksums, and updates cleanly while keeping your saves, mods, and settings.
- **Hardware Profiles:** tuned presets for **Entry (8–10 GB)**, **Balanced (12 GB)**, and **High-End (16 GB+)** alongside **Series S / Series X / PS5 Pro** console profiles.
- **6 Launcher Languages + Synchronized F10 Overlay:** `vi`, `en`, `zh`, `ru`, `es`, `fr` synchronized directly between the launcher and the in-game `F10` settings menu.
- **1-Click Vietnamese Pack Manager (`viethoa-dll/`):** install, toggle, or uninstall `RSStudio-VietHoa` v2.1 right from the **Mods** tab without modifying the game folder.
- **VODKA-Compatible Mod Core:** includes clean `xinput1_4.dll`, `vise_core.dll`, `vise-luau.asi`, `vise-textures.asi`, `vise-vfs.asi`, `mods/ViceHook.dll`, and `scripts/lib/` helpers with zero bundled personal gameplay mods.
- **Save & Config Migration:** import existing saves (`data\7952987A`) and settings safely.
- **Discord Rich Presence & Community:** native *Grand Theft Auto VI* activity status and quick Discord / Support access in the top bar.

---

## Recommended Hardware

| Component | Entry (8–10 GB VRAM) | Recommended (12 GB VRAM) | High-End (16 GB+ VRAM) |
|---|---|---|---|
| **GPU** (NVIDIA RTX only) | RTX 20/30/40/50 with 8–10 GB | RTX 4070 / 4070 SUPER / 5070 | RTX 4080 / 4090 / 5070 Ti+ |
| **CPU** | 6C/12T with AVX2 (`x86-64-v3`) | 8C/16T (Ryzen X3D or Intel Hybrid) | 8C–16C X3D / Intel 13th–14th Gen |
| **RAM** | 16 GB *(disable pipeline RAM retention if tight)* | 32 GB | 32 GB+ |
| **Storage** | SSD / NVMe SSD | NVMe SSD | PCIe 4.0 NVMe SSD |
| **OS** | Windows 10/11 64-bit | Windows 11 64-bit, HAGS + VRR | Windows 11 64-bit, HAGS + VRR |

---

## Quick Start (5 Steps)

1. **Download & extract** either `rs-studio-win64.zip` (`v0.9.10`) or `rs-studio-win64-viethoa.zip` (`v0.9.10-viethoa`) into a short, writable folder (for example `C:\Games\RS-Studio`). Do **not** extract into the game folder or `Program Files`.
2. **Launch** `Start-RS-Studio.cmd` or `rinphetamin-launcher.exe`.
3. **Select your game folder** in **Play / PC Setup**, then click **1-Click Optimize & Core** right on the Play page to download all official GPU runtimes (DLSS / FSR / XeSS / Streamline) and apply the optimal preset for your RTX GPU automatically.
4. *(Vietnamese All-in-One Edition only)* Open the **Mods** tab and click **Cài Việt hóa 1-Click** — everything is already inside the folder.
5. **Press Play** and follow the live Pre-Game & Shader progress bar on the Play hub.

---

## The Native PC Version (Default in v0.9.4)

R&S Studio runs the game by default as a native Windows program built locally on your PC from your own copy of the game. The classic runtime stays the automatic fallback whenever native cannot start.

- **Enabled by default:** Launcher → **Play** → **Native PC renderer**. Saves, `settings.ini`, key bindings, and mods are shared seamlessly between Native and Classic.
- **First start prepares once:**
  1. *Converting the game's shaders* (~10 minutes on a fast CPU).
  2. *Building pipelines* (a few minutes up to half an hour). **Play now** starts immediately and leaves the remainder for after exit.
- **Cancel & resume anytime:** everything generated so far is kept for the next launch.
- **Disk space:** allow at least **7.5 GB free** on the launcher drive for first-time preparation (~1.5 GB kept in `native\`, plus up to 3 GB pipeline cache).

> **Important:** `native\render.pack`, `native\render.pipelines`, and `native\rinphetamin.exe` are generated from **your own copy of the game**. **Never upload or share those files.**

---

## In-Game Settings (`F10`) & Troubleshooting

- **Keys:** `F10` opens/closes the in-game settings overlay (synchronized with the launcher language). `F9` toggles the performance overlay. `F11` dismisses alerts.
- **First-session stutter:** normal while pipelines warm up; let **Building pipelines** finish in Native mode.
- **Low FPS / VRAM spikes on 8–10 GB cards:** switch to the **Entry (8–10 GB)** hardware profile, use **DLSS Quality/Balanced**, keep **Series S** or turn off **Max Ray Tracing**, and disable pipeline RAM retention if system RAM is 16 GB.
- **Resizable BAR:** enable Above 4G Decoding and Resizable BAR in BIOS for best native renderer throughput.
- **Ultrawide (21:9 / 32:9):** pick your aspect ratio or resolution (`2560×1080`, `3440×1440`, `3840×1600`, `5120×1440`) in **Settings → Graphics**; `ultrawide\uw-options.ini` is bundled.
- **Antivirus / logs:** open **Console → Open Logs Folder** (`rinphetamin.log`, `rinphetamin-native.log`) and add the launcher folder to Windows Defender exclusions if any mod DLL is flagged.

---

## Building from Source (Windows x64)

Full GPL-3.0 corresponding source code is published in `rs-studio-v0.9.10-source.zip` under [`v0.9.10`](https://github.com/Rinlong/rs-studio/releases/tag/v0.9.10).

Requirements: Rust (`x86_64-pc-windows-msvc`), LLVM/Clang, Windows SDK (`dxc.exe`), Node.js 22+ & `npm`.

```powershell
$env:RS_STUDIO_UPDATE_REPO = "Rinlong/rs-studio"

# 1. Classic runtime
cargo build --release --locked --target x86_64-pc-windows-msvc -p larp --bin rinphetamin

# 2. Launcher frontend + Tauri binary
Push-Location launcher
npm.cmd install
npm.cmd run build
Push-Location src-tauri
cargo build --release
Pop-Location; Pop-Location

# 3. Native workspace
Push-Location native
cargo build --release --target x86_64-pc-windows-msvc
Pop-Location

# 4. Vietnamese localization hook DLL
Push-Location viethoa-dll
cargo build --release --target x86_64-pc-windows-msvc
Pop-Location
```

---

## License & Support

- **License:** **GNU GPL-3.0-or-later** ([LICENSE](LICENSE)) · Third-party notices: [ATTRIBUTION.md](ATTRIBUTION.md)
- **Discord:** https://discord.gg/nmjyD93DR
- **Support development:** [PayPal (`paypal.me/rinnin`)](https://paypal.me/rinnin) · [MoMo (VN)](https://me.momo.vn/znTAIdu1TNIvCBI9Tz) · VietQR (available directly inside the launcher's **Support** dialog)
