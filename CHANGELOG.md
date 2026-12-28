# Changelog — R&S Studio Legacy / GTX Edition

## v0.9.6-legacy (2026-12-28)

- **Complete 114-DXIL Pascal Shader Pack (GTX 1660 SUPER Hair-Only Fix):** synced all 14 missing compiled `.dxil` replacements + `nvidia-od/` sidecar (ped mesh shaders, G-buffer/hair/foliage pixel shaders, vertex & volumetric compute) bringing `cores\pascal\shader-replace` from 186 files (`100 .dxil`) to **200 files (`114 .dxil`)**, and enforced a `>= 109 .dxil` assertion in `scripts/package-legacy-release.ps1`.
- **Full Legacy FPS & Diagnostic Telemetry (`LARP_FRAME_TIMES`):** ported `frame_times_out()` into Pascal Core (`host.rs`, `manifest.rs`) so `frame-times.log` is recorded cleanly without invalidating pipeline caches; added `parse_launcher_log_frame_stats()` fallback, `smart_launcher_excerpt()`, sanitized `settings.ini`, multi-path `crashes.log`, and `meshemu.log` tail into the diagnostic `.zip`.
- **Pascal Env & GTX 4–6 GB Safety Guards:** eliminated `LARP_SUBRENDER_WORKERS=auto` warnings in both launcher and `subrender.rs`; forced `LARP_RT=off` on non-RTX GPUs (`resolve_legacy_rt`); stopped forcing `upscaler=dlss` on GTX GPUs; clamped 6 GB GPUs at `<= 1920×1080` (`stream_budget=1792`, `kept_mips_mb=64`) and 4 GB GPUs at `<= 1280×720` (`1280` / `32`); added `LARP_NO_MESHEMU=1` diagnostic toggle.
- **Branding, Anonymizer & GPL-3.0 Source Hygiene:** fixed path-scoped `<USER>` anonymization (`"PC renderer:"` preserved), removed remaining legacy runtime branding strings, added `malformed image` and `Shader Model 6.6 (0x887A0004)` diagnostics, rebuilt both `rinphetamin-pascal.exe` / `rinphetamin-pascal-avx1.exe` and `rinphetamin-launcher.exe` with real release Build IDs, and published corresponding GPL-3.0-or-later source on the `legacy` branch.

## v0.9.5-legacy

- **Standalone Dual-Core Legacy / GTX Release:**
  - Bundled `PascalVODKA v0.9.17` (`cores\pascal\`) with `meshemu` (`d3d12.dll`), `ambient-live.txt`, 186 Pascal shader replacements, MVFG 2×–4×, and `vodka-avx1.exe` auto-selection for non-AVX2 CPUs.
  - Bundled `Vodka Legacy v0.9.2-a` (`cores\legacy\`) with built-in compute NoMesh and 342 Legacy shader replacements for AMD RDNA 1 (RX 5000), Vega, Polaris, and Intel GPUs.
  - Automatic GPU vendor + CPU AVX2 routing (`Auto`), plus 1-click core switching (`Auto` / `Pascal GTX` / `Legacy AMD`) directly from the Play Hub with isolated `cache\pascal` and `cache\legacy` caches.
- **Full R&S Studio Experience Preserved:**
  - PS5 Pro Studio UI, 16 launcher languages with live F10 sync, 1-Click `RSStudio-VietHoa v2.1` (579,495 lines), and pre-bundled Mod Core (`VISE 1.0.0`, `ViceHook 0.33.0`, 50 Luau libraries, `VI-Ultrawide`) mirrored cleanly into both cores.
  - Universal Legacy runtime panel (`Direct3D 12 Agility SDK 1.620.2`, `SDL3 3.4.20`, `AMD FidelityFX 2.4.0`, `Intel XeSS 3.0.2`) with automatic sync into both core directories.
  - Dedicated Legacy / GTX controls (`Legacy / GTX Core`, `Pascal Ambient Lighting`, `Software Ray Tracing`, `Use System D3D12`, `MVFG Camera Turn Reset`) and tuned 6 GB / 8 GB / 11 GB (GTX 1080 Ti) / High-VRAM profiles.
- **Safety & Isolation:**
  - Isolated updater channel (`rs-studio-legacy-win64.zip`) so RTX Native releases never overwrite a Legacy installation.
  - Safe Shader Toolkit (`Fix Shaders` / `Rebuild Shaders` / `Overwrite Shaders`) preserves bundled Pascal/Legacy shaders while clearing both isolated core caches.
