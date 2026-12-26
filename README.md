# R&S Studio by rinphetamin

**[Đọc bản Tiếng Việt (README.vi.md)](README.vi.md)** · **[Discord Community](https://discord.gg/fbzK43NzhG)** · **[Support via PayPal](https://paypal.me/rinnin)** · **[MoMo (VN)](https://me.momo.vn/znTAIdu1TNIvCBI9Tz)**

![Version](https://img.shields.io/badge/version-v0.8.0-00aaff?style=flat-square)
![License](https://img.shields.io/badge/license-GPL--3.0--or--later-blue?style=flat-square)
![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-1f6feb?style=flat-square)
![Languages](https://img.shields.io/badge/languages-VI%20%7C%20EN%20%7C%20ZH%20%7C%20RU%20%7C%20ES%20%7C%20FR-0f766e?style=flat-square)

**R&S Studio by rinphetamin v0.8.0** is a Windows D3D12 compatibility runtime and PS5 Pro-inspired desktop launcher (forked from **Tequila v0.7.1**), built for clean visuals, stable frame pacing, tuned hardware profiles, synchronized multi-language **F10** in-game settings, and easy mod/localization management on NVIDIA RTX GPUs (8 GB to 16 GB+).

> **GPU support: NVIDIA RTX only.** AMD Radeon and Intel Arc GPUs are **not supported**.

> **Free and open-source, GPL-3.0-or-later** ([LICENSE](LICENSE)). R&S Studio builds on **Tequila**, **VODKA**, **Hustler**, **Darner**, **LarpSandwich Native**, and other open-source projects: full credit is recorded in [ATTRIBUTION.md](ATTRIBUTION.md).  
> **No game files, copyrighted assets, `render.pack`/`render.pipelines`, or proprietary NVIDIA/AMD/Intel runtime DLLs are distributed in this repository or its core release ZIP.**

---

## Screenshots

![R&S Studio v0.8.0 — PS5 Pro Game Hub](docs/images/01-play-hub.png)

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

## Which Download Should I Pick?

Go to **[Releases](https://github.com/Rinlong/rs-studio/releases/latest)**:

| File | Required? | Size | What's inside |
|---|---|---|---|
| **`rs-studio-win64.zip`** | **Yes (everyone)** | Portable core | `rinphetamin-launcher.exe`, `rinphetamin.exe`, `native/` core DLL/tool + `D3D12Core.dll`, `SDL3.dll`, clean VODKA-compatible VISE mod loader core, `shader-replace/`, `ultrawide/`, licenses & docs. Zero personal saves, zero game data, zero proprietary GPU DLLs. |
| **`RSStudio-VietHoa-v2.1.zip`** | Optional (VN players) | Separate addon | `packages/viethoa/` (`rinphetamin-VietHoa.dll`, Vietnamese font, and v2.1 localized `.dtx` databases). Excluded from the Git source tree. |
| **`SHA256SUMS.txt`** | Recommended | Tiny text | SHA-256 checksums to verify both ZIP archives before extracting. |

---

## What's New in v0.8.0

No upstream shader rebuild is required when updating from compatible builds; your saves and `settings.ini` stay safe.

- **PS5 Pro Game Hub + Activity Cards UI:** redesigned launcher layout with read-only artwork loading from your own game folder (`xbs_splash.png` / `xbs_logo_480.png`) and bundled PS5 Pro fallback art.
- **3D Flip-Zoom-Spin Intro:** `1080°` animated chrome emblem intro with orbital rings and flare transition.
- **Hardware Profiles:** tuned presets for **Entry (8–10 GB)**, **Balanced (12 GB)**, and **High-End (16 GB+)** alongside **Series S / Series X / PS5 Pro** console profiles.
- **6 Launcher Languages + Synchronized F10 Overlay:** `vi`, `en`, `zh`, `ru`, `es`, `fr` synchronized directly between the launcher and the in-game `F10` settings menu.
- **1-Click Vietnamese Pack Manager (`viethoa-dll/`):** enable, disable, install, or uninstall the optional `RSStudio-VietHoa` v2.1 pack from the **Mods** tab without modifying the game folder.
- **VODKA-Compatible Mod Core:** includes clean `xinput1_4.dll`, `vise_core.dll`, `vise-luau.asi`, `vise-textures.asi`, and `vise-vfs.asi` with zero bundled personal gameplay mods.
- **Save & Config Migration:** import saves and settings from **VODKA** or **Tequila**.
- **Discord Rich Presence:** displays *Grand Theft Auto VI* activity natively (can be disabled in Settings).

Full release history (including Tequila v0.7.1 and earlier): [CHANGELOG.md](CHANGELOG.md).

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

1. **Extract** `rs-studio-win64.zip` into a short, writable folder (for example `C:\Games\RS-Studio`). Do **not** extract it into the game folder or `Program Files`.
2. **Verify (optional):** compare `Get-FileHash .\rs-studio-win64.zip -Algorithm SHA256` against `SHA256SUMS.txt`.
3. **Launch** `Start-RS-Studio.cmd` or `rinphetamin-launcher.exe`.
4. **Select your game folder** in **Play / PC Setup**, then open the **Runtimes** tab and download the official GPU runtime packages (DLSS / FSR / XeSS / Streamline) in 1 click directly from NVIDIA / AMD / Intel / GitHub.
5. **Choose a Hardware Profile** (or Console Profile: Series S / Series X / PS5 Pro), verify diagnostics in **PC Setup**, and press **Play**.

- **Migrating from VODKA or Tequila:** use the migration option inside the launcher to copy your existing saves (`data\7952987A`) and settings safely.
- **Updating later:** extract the new `rs-studio-win64.zip` over the existing folder (or use the in-app updater if `RS_STUDIO_UPDATE_REPO` is configured). Your `data\`, `mods\`, and `launcher-config.json` are kept.

---

## The Native PC Version (Optional)

R&S Studio can run the game as a native Windows program built locally on your PC from your own copy of the game. The classic runtime stays the fallback whenever native cannot start.

- **Turn it on:** Launcher → **Play** → **Experimental: Native PC renderer** (off by default). Saves, `settings.ini`, key bindings, and mods are shared between both modes.
- **First start prepares once:**
  1. *Converting the game's shaders* (~10 minutes on a fast CPU).
  2. *Building pipelines* (a few minutes up to half an hour). **Play now** starts immediately and leaves the remainder for after exit.
- **Cancel & resume anytime:** everything generated so far is kept for the next launch.
- **Disk space:** allow at least **7.5 GB free** on the launcher drive for first-time preparation (~1.5 GB kept in `native\`, plus up to 3 GB pipeline cache).

> **Important:** `native\render.pack`, `native\render.pipelines`, and `native\rinphetamin.exe` are generated from **your own copy of the game**. **Never upload or share those files.**

---

## Mods & Optional Vietnamese Localization Pack

- **General `.asi` / Luau / VFS mods:** drop VODKA-compatible mods into `mods\` or `plugins\`. Toggle and manage them from the **Mods** tab.
- **Optional `RSStudio-VietHoa-v2.1.zip`:**
  1. Extract `RSStudio-VietHoa-v2.1.zip` directly into your `RS-Studio` folder (so `packages\viethoa\rinphetamin-VietHoa.dll` and `packages\viethoa\RSStudio-VietHoa\` are in place).
  2. Open `rinphetamin-launcher.exe` → **Mods** tab → click **Install 1-Click Việt hóa** (*Cài Việt hóa 1-Click*).
  3. Set the launcher language to **Tiếng Việt** so both the launcher UI and in-game `F10` overlay match automatically.

---

## In-Game Settings (`F10`) & Troubleshooting

- **Keys:** `F10` opens/closes the in-game settings overlay (synchronized with the launcher language). `F9` toggles the performance overlay. `F11` dismisses alerts.
- **First-session stutter:** normal while pipelines warm up; let **Building pipelines** finish or enable the prewarmed pipeline flow in Native mode.
- **Low FPS / VRAM spikes on 8–10 GB cards:** switch to the **Entry (8–10 GB)** hardware profile, use **DLSS Quality/Balanced**, keep **Series S** or lower **Max Ray Tracing**, and disable pipeline RAM retention if system RAM is 16 GB.
- **Resizable BAR:** enable Above 4G Decoding and Resizable BAR in BIOS for best native renderer throughput.
- **Ultrawide (21:9 / 32:9):** pick your aspect ratio or resolution (`2560×1080`, `3440×1440`, `3840×1600`, `5120×1440`) in **Settings → Graphics**; `ultrawide\uw-options.ini` is bundled.
- **Windows ASLR / low-address errors:** keep Windows memory integrity defaults or add the launcher folder to antivirus exclusions if a mod DLL is quarantined.
- **Logs & diagnostics:** open the **Console** tab → **Open Logs Folder** to inspect `rinphetamin.log` and `rinphetamin-native.log` before reporting an issue.

Further technical docs: [docs/mods.md](docs/mods.md), [docs/frame-warp.md](docs/frame-warp.md), [docs/native-version.md](docs/native-version.md), [docs/RECOMMENDED_CONFIG.md](docs/RECOMMENDED_CONFIG.md).

---

## Building from Source (Windows x64)

Requirements:
- Rust toolchain (`x86_64-pc-windows-msvc`) — see `rust-toolchain.toml`
- LLVM / Clang, Windows SDK (`dxc.exe`)
- Node.js 22+ & `npm` (for the Tauri launcher UI)

```powershell
# Optional: enable in-launcher GitHub updater for your fork
$env:RS_STUDIO_UPDATE_REPO = "Rinlong/rs-studio"
$env:TEQUILA_BUILD_ID = "rsstudio0080-20261226000000"

# 1. Classic runtime binary
cargo build --release --locked --target x86_64-pc-windows-msvc -p larp --bin rinphetamin

# 2. Launcher frontend + Tauri binary
Push-Location launcher
npm.cmd install
npm.cmd run build
Push-Location src-tauri
cargo build --release
Pop-Location; Pop-Location

# 3. Native workspace (native/)
Push-Location native
cargo build --release --target x86_64-pc-windows-msvc
Pop-Location

# 4. Optional Vietnamese localization hook DLL
Push-Location viethoa-dll
cargo build --release --target x86_64-pc-windows-msvc
Pop-Location
```

For clean release archive staging & verification, see `../tools/package_github_release.ps1` (outside the upstream `src/` tree) or `scripts/build-release.ps1`.

---

## Repository Layout

| Path | Description |
|---|---|
| `apps/` | Main runtime executable (`larp` / `rinphetamin.exe`) |
| `crates/` | Core D3D12 translation, shader translator, GPU overlay, audio, and pack crates |
| `launcher/` | Tauri v2 + TypeScript desktop launcher (PS5 Pro Game Hub UI, i18n, updater, Discord RPC) |
| `native/` | Standalone native PC renderer workspace (from Hustler, Darner & LarpSandwich Native) |
| `viethoa-dll/` | Optional Vietnamese localization hook DLL (`rinphetamin-VietHoa.dll`) — source only |
| `shaders/` | Custom shader replacements and HLSL sources |
| `docs/` | Technical notes, guides, and README screenshots (`docs/images/`) |
| `scripts/` | Build, verification, mod helper, and runtime download scripts |
| `third-party/` | Vendored third-party open-source dependencies |
| `ATTRIBUTION.md` | Complete upstream and contributor credits |
| `CHANGELOG.md` | Full version history including Tequila upstream releases |
| `LICENSE` | GNU General Public License v3.0 or later |

---

## Credits & License

Distributed under **GPL-3.0-or-later** ([LICENSE](LICENSE)).

- **R&S Studio v0.8.0:** **rinphetamin**
- **Upstream base:** **Tequila** (`recompdev`, `Xmarc`, up to v0.7.1)
- **Foundational projects:** **VODKA** (`skuza-oss/vodka`), **larp-more-better (LMB)**, **Hustler** (CoinTosser), **Darner** (TrustNo1), **LarpSandwich Native** (MochaMishu), **Whiskey**, **NEAT**, **VI-Ultrawide** (outcome), **D3D12MA** (AMD), **Unbounded**, **Opus 1.5.2**.

See [ATTRIBUTION.md](ATTRIBUTION.md) for the complete attribution list.
