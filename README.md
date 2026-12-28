# R&S Studio — Legacy / GTX Edition (v0.9.6-legacy)

**Dedicated standalone edition of R&S Studio by rinphetamin built specifically for non-RTX GPUs (NVIDIA GTX 10/16, Volta, AMD RDNA 1 / Vega / Polaris, Intel Arc / iGPU) and pre-AVX2 CPUs.**

> **Have an RTX 2060+ / RX 6600+ GPU?** Use the main **R&S Studio (RTX / Native PC Edition)** instead for full Hardware Ray Tracing, Native PC Engine, and DLSS 4/5.

## What's Included

- **Dual Isolated Legacy Cores (Auto-Routed by GPU & CPU):**
  - **`cores\pascal\` — PascalVODKA v0.9.17:** NVIDIA GeForce **GTX 1060 / 1070 / 1080 / 1080 Ti**, **GTX 1650 / 1660**, Volta, plus **`vodka-avx1.exe`** automatically chosen for older non-AVX2 CPUs (Sandy Bridge / Ivy Bridge). Ships `meshemu` (`d3d12.dll` Mesh Shader emulator), calibrated `ambient-live.txt` lighting, 200 Pascal shader replacement files (114 `.dxil`), and **MVFG 2×–4× Frame Generation**.
  - **`cores\legacy\` — Vodka Legacy v0.9.2-a:** **AMD Radeon RX 5500 / 5600 / 5700 XT (RDNA 1)**, **Vega**, **Polaris**, and **Intel GPUs** via built-in compute NoMesh (no `d3d12.dll` proxy) with 342 Legacy shader replacements and **MVFG / FSR / XeSS**.
- **PS5 Pro Studio Launcher UI:** 16 launcher languages with live F10 menu language sync, 1-Click Legacy Core Switcher (`Auto` / `Pascal GTX` / `Legacy AMD`), and tailored 6 GB / 8 GB / 11 GB (GTX 1080 Ti) / High-VRAM presets.
- **1-Click Vietnamese Localization (`RSStudio-VietHoa v2.1`):** 579,495 lines with unified Jason, Lucia & police pronouns + crisp Vietnamese font (bundled offline in `rs-studio-legacy-win64-viethoa.zip`).
- **Complete Mod Core Pre-Bundled:** **VISE 1.0.0**, **ViceHook 0.33.0**, **50 Luau libraries**, and **VI-Ultrawide** pre-installed and automatically synchronized across both Legacy cores — with exact missing-file diagnostics if Windows Defender quarantines any DLL.
- **Zero RTX Conflicts:** Isolated shader caches (`cache\pascal` vs `cache\legacy`), isolated `d3d12.dll` strictly inside `cores\pascal\`, and RTX-only options (DLSS / Ray Reconstruction / MFG-Unlocker / Native PC) disabled cleanly.

## Quick Start

1. Extract the full ZIP archive into a clean folder (e.g. `C:\Games\RS-Studio-Legacy\`) — **never** extract inside the game folder or overwrite an RTX R&S Studio folder.
2. Run **`rinphetamin-launcher.exe`** (or double-click `Start-RS-Studio-Legacy.cmd`).
3. Select your game folder containing `game_scarlett_master.exe`.
4. Click **1-Click Optimize & Core** to install AMD FSR 2.4.0 / Intel XeSS 3.0.2 and apply the optimal preset for your GPU VRAM.
5. Click **Prepare Shaders** once before your first playthrough, then click **Play game**.

## License

GNU General Public License v3.0 or later (`GPL-3.0-or-later`). See [LICENSE](LICENSE) and [ATTRIBUTION.md](ATTRIBUTION.md).
