# R&S Studio by rinphetamin

**[Read in English (README.md)](README.md)** · **[Discord Cộng đồng](https://discord.gg/nmjyD93DR)** · **[Ủng hộ PayPal](https://paypal.me/rinnin)** · **[Ví MoMo](https://me.momo.vn/znTAIdu1TNIvCBI9Tz)**

![Phiên bản](https://img.shields.io/badge/phiên%20bản-v0.9.10-00aaff?style=flat-square)
![Giấy phép](https://img.shields.io/badge/giấy%20phép-GPL--3.0--or--later-blue?style=flat-square)
![Nền tảng](https://img.shields.io/badge/nền%20tảng-Windows%2010%2F11%20x64-1f6feb?style=flat-square)
![Ngôn ngữ](https://img.shields.io/badge/ngôn%20ngữ-VI%20%7C%20EN%20%7C%20ZH%20%7C%20RU%20%7C%20ES%20%7C%20FR-0f766e?style=flat-square)

**R&S Studio by rinphetamin v0.9.10** là trình chạy tương thích D3D12 trên Windows đi kèm launcher phong cách **PS5 Pro** hỗ trợ chế độ **Đơn giản | Chuyên sâu**, tự bật **Kết xuất Native PC** (chạy tốt trên cả Windows 10 bật ReBAR qua NVAPI CVV và máy không ReBAR), **Khóa cứng tối ưu lõi (`core_lock`)**, quản lý **ngân sách VRAM DXGI thật**, tinh chỉnh **7 bậc VRAM (4 / 6 / 8 / 10 / 12 / 16 / 24+ GB)** kèm chốt chống tràn **8 GB Ultrawide**, đồng bộ trực tiếp hai chiều với menu **F10** trong game và tích hợp sẵn đầy đủ lõi nạp mod (VISE + ViceHook + Luau) cho GPU **NVIDIA RTX**.

> **Hỗ trợ GPU: chỉ NVIDIA RTX.** Card AMD Radeon và Intel Arc **không được hỗ trợ**.

> **Mã nguồn mở miễn phí, GPL-3.0-or-later** ([LICENSE](LICENSE)). Thông tin giấy phép và thư viện bên thứ ba xem tại [ATTRIBUTION.md](ATTRIBUTION.md).  
> **KHÔNG chứa file game gốc, KHÔNG chứa `render.pack`/`render.pipelines`, KHÔNG kèm save cá nhân và KHÔNG phân phối sẵn DLL runtime độc quyền của NVIDIA/AMD/Intel.**

---

## Hình ảnh giao diện

![R&S Studio v0.9.4 — Giao diện PS5 Pro Game Hub](docs/images/01-play-hub.png)

<details>
<summary><b>Xem thêm ảnh các tab (Intro 3D, Tối ưu PC, Cài đặt, Thư viện lõi, Quản lý Mod, Nhật ký)</b></summary>

| Intro 3D lật phóng xoay 1080° | Tối ưu PC |
|---|---|
| ![Intro 3D](docs/images/00-intro-3d.png) | ![Tối ưu PC](docs/images/02-pc-setup.png) |

| Cài đặt | Thư viện lõi |
|---|---|
| ![Cài đặt](docs/images/03-settings.png) | ![Thư viện lõi](docs/images/04-runtimes.png) |

| Quản lý Mod & Cài Việt hóa 1-Click | Nhật ký |
|---|---|
| ![Quản lý Mod](docs/images/05-mods.png) | ![Nhật ký](docs/images/06-console.png) |

</details>

---

## Chọn bản tải nào?

Chỉ cần tải **1 trong 2 bản dưới đây** — không phải tải lắt nhắt hay tự gộp thư mục:

| Phiên bản | Trang tải (Release) | File tải về | Dành cho ai |
|---|---|---|---|
| **Bản Việt hóa Trọn gói (Khuyên dùng cho VN)** | **[`v0.9.10-viethoa`](https://github.com/Rinlong/rs-studio/releases/tag/v0.9.10-viethoa)** | **`rs-studio-win64-viethoa.zip`** | **Tải 1 file duy nhất.** Đã tích hợp sẵn toàn bộ launcher, lõi chạy, đầy đủ lõi mod VISE 1.0.0 + ViceHook 0.33.0 + Luau và gói **RSStudio-VietHoa v2.1** (chuẩn hóa nhân xưng Jason, Lucia & cảnh sát). Giải nén → mở launcher → bấm **Cài Việt hóa 1-Click** là chơi luôn. |
| **Bản Tiêu chuẩn (Quốc tế)** | **[`v0.9.10`](https://github.com/Rinlong/rs-studio/releases/tag/v0.9.10)** | **`rs-studio-win64.zip`** | Bản core gọn nhẹ không kèm gói Việt hóa, phù hợp người chơi quốc tế hoặc chơi nguyên bản tiếng Anh. |

Mỗi Release đều kèm file `SHA256SUMS` để kiểm tra tính toàn vẹn trước khi giải nén.

---

## Điểm nổi bật ở v0.9.10

- **Khóa độ phân giải 4–6 GB & `texture_detail` (trị lỗi mặt đường caro):** tự giới hạn card 6 GB trên `1920×1200` và 4 GB trên `1600×900` khi bật `core_lock`, tự hạ `texture_detail = full → 1 level down` (giữ nguyên `2 levels down`), ép `ultra performance` cho card 6 GB ở `≥ 2560×1440`, cập nhật `resolutionForAspect` và cảnh báo Opt-Guard.
- **Sửa lỗi tự reset `settings.ini`, điều hướng GTX Legacy & chẩn đoán chính xác:** hết ghi đè `settings.ini` khi thiếu `hardwareProfile`, thêm 11 key cũ vào `anothers_key()`, giữ GTX ở `Classic` + `balanced` kèm nút tải bản Legacy, sửa báo nhầm `Shader Model 6.6 / 0x887A0004`, bổ sung `DXGI_ERROR_ACCESS_DENIED (0x887A002B)` / `Application Hang (0xCFFFFFFF)` / mẹo bật HAGS và tối ưu `Space::arena()`, `memory::empty()`, DLSS-G.

- **Bậc 4 GB VRAM & Chốt chống tràn 8 GB Ultrawide (`3440×1440` / 4K):** thêm `VramTier::Gb4` (`1024 MiB` stream, `32 MiB` kept mips, `ultra performance`); bấm tỉ lệ `21:9` trên card `≤ 8 GB` tự chọn **`2560×1080`** thay vì `3440×1440`; tự siết `stream_budget ≤ 2600 MiB`, `texture_quality = medium`, `upscaler_mode = performance`, `frame_generation ≤ 3×` khi chạy `8 GB + ≥ 3440×1440` kèm cảnh báo Opt-Guard (nếu bật tay `3440×1440` / 4K / `4×` FG / HDR).
- **Ổn định RTX 40/50, GTX & Telemetry chính xác:** RTX 40 chỉ nạp `MFGUnlocker.dll` khi dùng `3×`/`4×` (fix crash `0x887A0005` ở `2×`), chặn `DLSS INT8` (SM86) ngoài RTX 30 (Ampere), giữ card GTX ở `FSR` + `Classic`, sửa cảnh báo giả `DLSS unavailable` (`Stands::failed()`), và ghi đúng nhãn `Classic (fallback)` kèm `smart_launcher_excerpt`.
- **Sửa lỗi trừ kép VRAM & triệt tiêu tụt FPS do xả texture sang RAM (v0.9.8+):** bỏ trần tĩnh `card_budget` trên mọi bậc, tắt mặc định `LARP_RRB` (`0`) trên card **12 GB+** trong khi giữ chống tràn `LARP_RRB=1` trên **≤ 10 GB**, chỉnh lại ngưỡng đệm xả và hạ `COMFORT` `512 → 192 MiB`.

- **Chế độ giao diện `Đơn giản | Chuyên sâu` & 1-Click Chơi Game tự động cài đủ lõi:** chế độ Đơn giản rút gọn cực thoáng (Cấu hình & VRAM, Preset, Tỉ lệ màn hình, Chất lượng đồ họa, Độ mượt FPS Frame Gen, Mod & Việt hóa + chỉ hiện tab Mod & Nhật ký); bấm **Chơi** sẽ tự kiểm tra/cài thư viện lõi, áp tối ưu Native PC theo GPU và hoàn thiện 100% shader trước khi vào game.
- **Khóa cứng tối ưu lõi (`core_lock`) & Tinh chỉnh 6 bậc VRAM (6 / 8 / 10 / 12 / 16 / 24+ GB):** tự vá `settings.ini` cũ/lỗi (có backup `settings-old.ini`), khóa `rt_ultra = off` và trần `raw_shadows ≤ sun` trên card `< 14 GiB`, giới hạn `upscaler_mode ≤ quality` ở `≥ 3440×1440` trên `≤ 12 GB`, tự tắt `frame_warp` khi bật Frame Generation.
- **ReBAR Windows 10 (NVAPI CVV), khóa RTX 40/50 & thu hồi ~240–330 MiB VRAM:** tự dò NVAPI CVV cho máy Windows 10 bật ReBAR, chỉ nạp `MFGUnlocker.dll` trên RTX 40 (RTX 50 dùng 4× MFG gốc), chặn `DLSS INT8` (SM86) trên RTX 40/50, tắt mặc định `prewarm_touch` khi đã chuẩn bị shader hoặc GPU `≤ 14 GiB`, khôi phục heap `32 MiB` / `2–4 MiB` cho `≥ 10 GB` và cooldown `120 s` + trống `≥ 1,200 MiB` chặn ping-pong RR/NR.
- **Auto-fallback Frame Gen, chẩn đoán thông minh & đồng bộ 16 ngôn ngữ:** tự lùi `DLSS → XeSS → FSR` khi DLSS FG lỗi, sửa lỗi báo nhầm `.larp-root` và ẩn danh `<USER>` không đụng chữ `"PC renderer:"`, chẩn đoán rõ `0x887A0006` (tràn VRAM), `Unknown file magic / BLAKE3` và `Shader Model 6.6 (0x887A0004)`.

- **Tự động áp tối ưu ngay lần đầu & nâng cấp cấu hình cũ:** cài mới tự tạo `settings.ini` đúng bậc GPU/VRAM RTX; cấu hình cũ tự động nâng cấp 1 lần lên đầy đủ tối ưu chống nghẽn (Native PC, biên dịch full shader, Lighting Split, Async BVH, Tiled RCAS, lọc 16× Aniso, bóng lá cây, giữ tối ưu CPU khi dùng Mod, MFG-Unlocker an toàn theo thế hệ RTX).
- **Pop-up cảnh báo hoàn tác 16 ngôn ngữ (25 cài đặt quan trọng):** khi người chơi tắt hoặc chỉnh giảm các tối ưu lõi/VRAM/CPU, launcher bật cảnh báo giữa màn hình giải thích rõ tác hại kèm nút lớn **Hoàn tác về cài đặt tối ưu** và nút nhỏ giữ chỉnh tay phía dưới.
- **Pop-up gửi Logs & đánh giá trải nghiệm 16 ngôn ngữ + đính kèm đủ `settings.ini`:** dịch đầy đủ cả 16 ngôn ngữ, có 4 nút đánh giá nhanh phiên chơi, huy hiệu bảo mật 100% không lộ thông tin cá nhân, đính kèm sẵn `settings.ini` ẩn danh trong `.zip` và ưu tiên GPU timing từ phiên mới nhất `rinphetamin-native.log`.

- **Tích hợp sẵn trọn bộ lõi Mod (VISE 1.0.0 + ViceHook 0.33.0 + Thư viện Luau):** cài sẵn `xinput1_4.dll`, `vise_core.dll`, `profiles/`, `plugins/vise-{luau,textures,vfs}.asi`, `mods/ViceHook.dll` và 50 thư viện `scripts/lib/` sạch (không kèm mod gameplay cá nhân). Kéo thả trực tiếp gói `.zip`, `.dll`, `.asi`, `.luau` hoặc `.dgtex` vào tab **Quản lý Mod** là chạy.
- **Cảnh báo đích danh tệp thiếu do Windows Defender & khôi phục 1-Click:** nếu phần mềm diệt virus xóa/cách ly nhầm tệp nạp mod (như `xinput1_4.dll`, `vise_core.dll`, `mods\ViceHook.dll`), launcher chỉ rõ tên từng tệp thiếu kèm nút mở thẳng **Windows Security**, sao chép đường dẫn loại trừ và tự khôi phục có xác minh SHA-256.
- **Giảm ~1.7 GB VRAM cho Native PC, ghim TitleHeap ở mức ưu tiên HIGH & khóa chống tràn VRAM 6/8/10/12 GB:** ghim bộ đệm shader nóng ~174 MiB `TitleHeap` luôn ở VRAM ưu tiên cao (`LARP_RESIDENCY_TITLE_HEAP`), giảm kích thước heap động (`4 → 1 MiB`), heap texture (`32 → 16 MiB`), giới hạn texture giữ sẵn (`128–512 MiB`), pool hằng số vật liệu (`46 → 14 MiB`) và vùng copy (`32 → 8 MiB`), kèm hồ sơ chống tràn riêng cho card 6 GB & 8 GB.
- **Chạy Native PC không cần Resizable BAR (`twins.rs`):** các máy tắt Resizable BAR trong BIOS hoặc chạy Windows cũ vẫn khởi chạy được **Native PC** nhờ cơ chế bản sao song sinh (VRAM `DEFAULT` tốc độ cao + hàng đợi Copy gộp dải byte thay đổi) thay vì bị ép về Classic.
- **Chống crash DLSS Frame Generation trên NVIDIA & hỗ trợ build LLVM PGO:** khóa đồng bộ lần bind đầu tiên theo hash shader trên 256 khóa phân dải cho card NVIDIA (khắc phục lỗi `nvwgf2umx.dll + 0x444` không gây khựng 100 ms, chi phí bằng 0 sau lần bind đầu), đồng thời bổ sung quy trình build PGO (`-PgoGenerateDir` / `-PgoProfile` / `scripts/pgo-merge.ps1`) song song với Fat-LTO.

- **Bật mặc định Kết xuất Native PC & các tối ưu đã kiểm chứng:** cài mới tự bật Native PC, lọc bất đẳng hướng 16× (`LARP_ANISO_ALL`), khử hạt RCAS theo ô, đổ bóng tán lá & mặt trời sắc nét, tách pass ánh sáng, tách hàng đợi Compute riêng cho Async BVH (đạt 90–98% overlap GPU), và tự chọn hồ sơ CPU tối ưu.
- **Nút Tối ưu & Cài đủ lõi 1-Click ngay trang chính:** bấm 1 lần ngay dưới nút Chơi để tự tải đủ toàn bộ thư viện lõi GPU chính hãng, áp hồ sơ tối ưu kèm khóa chống tràn VRAM 12 GB, bật Native PC + tối ưu hiệu năng và dọn khóa kẹt `nr-session.lock`.
- **Đồng bộ cài đặt trực tiếp hai chiều (Launcher ↔ Menu `F10` trong game):** đổi thiết lập ngoài launcher tự lưu vào `settings.ini` và áp nóng vào game đang chạy sau ~1 giây; đổi trong menu `F10` cũng tự cập nhật ngược ra launcher trực tiếp.
- **Thanh tiến trình tiền khởi chạy & biên dịch Shader nổi bật:** hiển thị nổi bật ngay dưới nút Chơi với thanh chuyển động phát sáng, đồng hồ đếm thời gian và tên từng bước đang xử lý để người chơi biết game đang chạy chứ không bị treo.
- **Popup Cập nhật nổi bật ở giữa màn hình:** khi có phiên bản mới, hiển thị hộp thoại giữa màn hình với nút **Cập nhật ngay** cỡ lớn kèm nút **Để sau** gọn phía dưới.
- **Tối ưu Frame Gen theo thế hệ GPU & Fat-LTO toàn chương trình:** tự chọn **Intel XeSS 2× Frame Gen** và chặn `MFGUnlocker.dll` trên RTX 20/30, giữ DLSS Frame Gen gốc (`2×–4×`) trên RTX 40/50, biên dịch chuẩn `lto = fat`, `codegen-units = 1` (`x86-64-v3`).

- **Giao diện PS5 Pro Game Hub + Activity Cards:** thiết kế mới gọn đẹp, cỡ chữ lớn dễ nhìn, tự đọc ảnh artwork chỉ-đọc từ thư mục game (`xbs_splash.png` / `xbs_logo_480.png`) và có ảnh nền PS5 Pro dự phòng sẵn.
- **Intro logo 3D:** hiệu ứng lật phóng xoay `1080°` với vòng quỹ đạo và ánh lóe mượt mà.
- **Tự động cập nhật 1-Click:** kết nối sẵn với GitHub Releases `Rinlong/rs-studio`, kiểm tra SHA-256 và cập nhật sạch không mất save, mod hay cấu hình.
- **Hồ sơ phần cứng (Hardware Profiles):** tinh chỉnh sẵn cho **Phổ thông (8–10 GB VRAM)**, **Trung bình (12 GB VRAM)** và **Cao cấp (16 GB+ VRAM)** bên cạnh preset **Series S / Series X / PS5 Pro**.
- **6 ngôn ngữ & đồng bộ menu F10:** Tiếng Việt, English, 中文, Русский, Español, Français — chọn Tiếng Việt ở launcher là menu **F10** trong game tự đổi Tiếng Việt đồng nhất.
- **Quản lý gói Việt hóa 1-Click (`viethoa-dll/`):** cài, bật, tắt hoặc gỡ gói `RSStudio-VietHoa` v2.1 ngay trong tab **Quản lý Mod** mà không đụng vào thư mục game gốc.
- **Tương thích mod kiểu VODKA:** tích hợp đầy đủ lõi `xinput1_4.dll`, `vise_core.dll`, `vise-luau.asi`, `vise-textures.asi`, `vise-vfs.asi`, `mods/ViceHook.dll` và `scripts/lib/` sạch, không kèm sẵn mod gameplay cá nhân.
- **Chuyển save game & Discord Rich Presence:** hỗ trợ nhập save/cấu hình cũ an toàn và tự hiển thị trạng thái *Grand Theft Auto VI* trên Discord.

---

## Cấu hình khuyến nghị

| Linh kiện | Phổ thông (8–10 GB VRAM) | Khuyến nghị (12 GB VRAM) | Cao cấp (16 GB+ VRAM) |
|---|---|---|---|
| **GPU** (chỉ NVIDIA RTX) | RTX 20/30/40/50 8–10 GB | RTX 4070 / 4070 SUPER / 5070 | RTX 4080 / 4090 / 5070 Ti+ |
| **CPU** | 6C/12T có AVX2 (`x86-64-v3`) | 8C/16T (Ryzen X3D hoặc Intel Hybrid) | 8C–16C X3D / Intel 13th–14th Gen |
| **RAM** | 16 GB *(nên tắt giữ pipeline trên RAM)* | 32 GB | 32 GB+ |
| **Ổ cứng** | SSD / NVMe SSD | NVMe SSD | PCIe 4.0 NVMe SSD |
| **Hệ điều hành** | Windows 10/11 64-bit | Windows 11 64-bit, HAGS + VRR | Windows 11 64-bit, HAGS + VRR |

---

## Hướng dẫn cài đặt nhanh (chỉ 1 file ZIP)

1. **Tải và giải nén** [`rs-studio-win64-viethoa.zip`](https://github.com/Rinlong/rs-studio/releases/tag/v0.9.10-viethoa) (hoặc bản quốc tế [`rs-studio-win64.zip`](https://github.com/Rinlong/rs-studio/releases/tag/v0.9.10)) ra một thư mục ngắn có quyền ghi (ví dụ `C:\Games\RS-Studio`). **Không** giải nén vào thư mục game gốc hoặc `Program Files`.
2. **Mở launcher** bằng `Start-RS-Studio.cmd` hoặc `rinphetamin-launcher.exe`.
3. **Chọn thư mục game của bạn** trong tab **Chơi / Tối ưu PC**, sau đó bấm nút **Tối ưu & Cài đủ lõi** ngay trên trang chính để tải đủ toàn bộ runtime chính hãng và tự áp cấu hình tối ưu cho card RTX của bạn.
4. **Cài Việt hóa 1-Click** *(với bản Việt hóa trọn gói)*: mở tab **Quản lý Mod** → bấm **Cài Việt hóa 1-Click** → đặt ngôn ngữ launcher sang **Tiếng Việt** để đồng bộ luôn menu **F10** trong game.
5. **Bấm Chơi** và theo dõi thanh tiến trình tiền khởi chạy / biên dịch shader ngay trên trang chính.

---

## Bản Native PC (Mặc định từ v0.9.4)

R&S Studio chạy mặc định ở chế độ chương trình Windows gốc (Native PC) dựng ngay trên máy của bạn từ bản game bạn sở hữu. Nếu bản Native không thể khởi động, trình chạy sẽ tự lùi về bản Classic.

- **Bật sẵn mặc định:** Launcher → **Chơi** → **Trình kết xuất Native PC**. Save, `settings.ini`, phím tắt và mod dùng chung cho cả hai chế độ.
- **Lần chạy đầu chuẩn bị một lần:**
  1. *Chuyển đổi shader* (~10 phút trên CPU mạnh).
  2. *Biên dịch pipeline* (từ vài phút đến nửa giờ). Có thể bấm **Chơi ngay** và để phần còn lại dựng sau khi thoát game.
- **Dung lượng trống cần có:** tối thiểu **7.5 GB** trên ổ chứa launcher (~1.5 GB lưu cố định trong `native\`, tối đa 3 GB cache pipeline).

> **Lưu ý quan trọng:** các file `native\render.pack`, `native\render.pipelines` và `native\rinphetamin.exe` được tạo từ **bản game của chính bạn**. **Tuyệt đối không chia sẻ hoặc đăng tải chúng lên mạng.**

---

## Phím tắt F10 & Xử lý lỗi thường gặp

- **Phím tắt:** `F10` mở/đóng menu cài đặt trong game (đồng bộ ngôn ngữ với launcher), `F9` bật/tắt bảng FPS & frametime, `F11` ẩn thông báo.
- **Giật nhẹ lần đầu vào game:** bình thường khi pipeline đang biên dịch; hãy chờ hoàn tất ở tab **Chơi**.
- **Card 8–10 GB VRAM bị tụt FPS / tràn VRAM:** chọn hồ sơ **Phổ thông (8–10 GB)**, bật **DLSS Quality/Balanced**, chọn **Series S** hoặc tắt **Max Ray Tracing**, và tắt giữ pipeline trong RAM nếu máy chỉ có 16 GB RAM.
- **Resizable BAR:** bật *Above 4G Decoding* và *Resizable BAR* trong BIOS để bản Native đạt hiệu năng tốt nhất.
- **Màn hình siêu rộng (21:9 / 32:9):** chọn tỉ lệ hoặc độ phân giải (`2560×1080`, `3440×1440`, `3840×1600`, `5120×1440`) trong **Cài đặt → Đồ họa**; đã kèm sẵn `ultrawide\uw-options.ini`.
- **Kiểm tra lỗi / Antivirus:** mở tab **Nhật ký → Mở thư mục Logs** (`rinphetamin.log`, `rinphetamin-native.log`) và thêm thư mục launcher vào danh sách loại trừ của Windows Defender nếu cần.

---

## Giấy phép & Cộng đồng

- **Giấy phép:** **GNU GPL-3.0-or-later** ([LICENSE](LICENSE)) · Ghi công mã nguồn mở: [ATTRIBUTION.md](ATTRIBUTION.md)
- **Mã nguồn đầy đủ:** đính kèm `rs-studio-v0.9.10-source.zip` tại Release [`v0.9.10`](https://github.com/Rinlong/rs-studio/releases/tag/v0.9.10)
- **Discord cộng đồng:** https://discord.gg/nmjyD93DR
- **Ủng hộ duy trì dự án:** [PayPal (`paypal.me/rinnin`)](https://paypal.me/rinnin) · [Ví MoMo](https://me.momo.vn/znTAIdu1TNIvCBI9Tz) · Chuyển khoản **VietQR (VietinBank)** ngay trong nút **Ủng hộ** trên launcher
