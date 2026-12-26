# R&S Studio by rinphetamin

**[Read in English (README.md)](README.md)** · **[Discord Cộng đồng](https://discord.gg/fbzK43NzhG)** · **[Ủng hộ PayPal](https://paypal.me/rinnin)** · **[Ví MoMo](https://me.momo.vn/znTAIdu1TNIvCBI9Tz)**

![Phiên bản](https://img.shields.io/badge/phiên%20bản-v0.8.0-00aaff?style=flat-square)
![Giấy phép](https://img.shields.io/badge/giấy%20phép-GPL--3.0--or--later-blue?style=flat-square)
![Nền tảng](https://img.shields.io/badge/nền%20tảng-Windows%2010%2F11%20x64-1f6feb?style=flat-square)
![Ngôn ngữ](https://img.shields.io/badge/ngôn%20ngữ-VI%20%7C%20EN%20%7C%20ZH%20%7C%20RU%20%7C%20ES%20%7C%20FR-0f766e?style=flat-square)

**R&S Studio by rinphetamin v0.8.0** là trình chạy tương thích D3D12 trên Windows đi kèm launcher phong cách **PS5 Pro** (phát triển tiếp từ **Tequila v0.7.1**), tập trung vào hình ảnh sắc nét, khung hình ổn định, các cấu hình phần cứng tinh chỉnh sẵn, menu **F10** đồng bộ ngôn ngữ trong game và quản lý mod / Việt hóa tiện lợi cho GPU **NVIDIA RTX** (từ 8 GB đến 16 GB+ VRAM).

> **Hỗ trợ GPU: chỉ NVIDIA RTX.** Card AMD Radeon và Intel Arc **không được hỗ trợ**.

> **Mã nguồn mở miễn phí, GPL-3.0-or-later** ([LICENSE](LICENSE)). R&S Studio kế thừa từ **Tequila**, **VODKA**, **Hustler**, **Darner**, **LarpSandwich Native** và cộng đồng mã nguồn mở — danh sách ghi công đầy đủ xem tại [ATTRIBUTION.md](ATTRIBUTION.md).  
> **Repository và gói tải chính (`rs-studio-win64.zip`) KHÔNG chứa file game, KHÔNG chứa tài nguyên bản quyền, KHÔNG chứa `render.pack`/`render.pipelines`, và KHÔNG phân phối sẵn DLL runtime độc quyền của NVIDIA/AMD/Intel.**

---

## Hình ảnh giao diện

![R&S Studio v0.8.0 — Giao diện PS5 Pro Game Hub](docs/images/01-play-hub.png)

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

## Nên tải file nào?

Vào mục **[Releases](https://github.com/Rinlong/rs-studio/releases/latest)**:

| Tên file | Bắt buộc? | Nội dung |
|---|---|---|
| **`rs-studio-win64.zip`** | **Có (bắt buộc cho mọi người)** | Bản portable sạch gồm `rinphetamin-launcher.exe`, `rinphetamin.exe`, lõi `native/` + `D3D12Core.dll`, `SDL3.dll`, lõi nạp mod tương thích VODKA (VISE/ASI/VFS), `shader-replace/`, `ultrawide/`, giấy phép và tài liệu. Không kèm save cá nhân, không kèm file game, không kèm DLL GPU độc quyền. |
| **`RSStudio-VietHoa-v2.1.zip`** | Tùy chọn (cộng đồng Việt Nam) | Gói `packages/viethoa/` (`rinphetamin-VietHoa.dll`, font tiếng Việt, 3 file `.dtx` v2.1 đã chuẩn hóa nhân xưng và ngữ cảnh). Tách riêng khỏi mã nguồn Git. |
| **`SHA256SUMS.txt`** | Khuyên dùng | Mã kiểm tra SHA-256 để xác minh tính toàn vẹn của hai file ZIP trước khi giải nén. |

---

## Điểm mới ở v0.8.0

- **Giao diện PS5 Pro Game Hub + Activity Cards:** thiết kế lại hoàn toàn, tự đọc artwork chỉ-đọc từ thư mục game của người chơi (`xbs_splash.png` / `xbs_logo_480.png`) và có ảnh nền PS5 Pro dự phòng sẵn.
- **Intro logo 3D:** hiệu ứng lật phóng xoay `1080°` với vòng quỹ đạo và ánh lóe mượt mà.
- **Hồ sơ phần cứng (Hardware Profiles):** tinh chỉnh sẵn cho máy **Cấu hình thấp (8–10 GB VRAM)**, **Trung bình (12 GB VRAM)** và **Cấu hình cao (16 GB+ VRAM)** bên cạnh preset **Series S / Series X / PS5 Pro**.
- **6 ngôn ngữ & đồng bộ menu F10:** hỗ trợ Tiếng Việt, English, 中文, Русский, Español, Français — đặt ngôn ngữ ở launcher là menu **F10** trong game tự động đổi theo đồng nhất.
- **Quản lý gói Việt hóa 1-Click (`viethoa-dll/`):** cài, bật, tắt hoặc gỡ gói `RSStudio-VietHoa` v2.1 ngay trong tab **Quản lý Mod** mà không đụng vào thư mục game gốc.
- **Tương thích mod kiểu VODKA:** tích hợp lõi `xinput1_4.dll`, `vise_core.dll`, `vise-luau.asi`, `vise-textures.asi`, `vise-vfs.asi` sạch, không kèm sẵn mod gameplay cá nhân.
- **Chuyển dữ liệu từ VODKA / Tequila:** hỗ trợ sao chép save game và thiết lập cũ an toàn.
- **Discord Rich Presence:** tự hiển thị trạng thái đang chơi *Grand Theft Auto VI* (có thể tắt trong Cài đặt).

Xem lịch sử thay đổi đầy đủ (bao gồm các bản Tequila trước đó) tại [CHANGELOG.md](CHANGELOG.md).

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

## Hướng dẫn cài đặt nhanh (5 bước)

1. **Giải nén** `rs-studio-win64.zip` ra thư mục ngắn, có quyền ghi (ví dụ `C:\Games\RS-Studio`). **Không** giải nén vào thư mục game gốc hoặc `Program Files`.
2. **Kiểm tra mã băm (khuyên dùng):** đối chiếu `Get-FileHash .\rs-studio-win64.zip -Algorithm SHA256` với file `SHA256SUMS.txt`.
3. **Mở launcher** bằng `Start-RS-Studio.cmd` hoặc `rinphetamin-launcher.exe`.
4. **Chọn thư mục game của bạn** trong tab **Chơi / Tối ưu PC**, sau đó vào tab **Thư viện lõi** để tải 1-click các gói runtime chính hãng (DLSS / FSR / XeSS / Streamline).
5. **Chọn hồ sơ phần cứng** (hoặc Series S / Series X / PS5 Pro), kiểm tra thông số ở **Tối ưu PC**, rồi bấm **Chơi**.

- **Chuyển save từ VODKA hoặc Tequila:** dùng chức năng chuyển dữ liệu trong launcher để đưa `data\7952987A` và cấu hình qua an toàn.
- **Cập nhật bản mới:** giải nén đè file `rs-studio-win64.zip` mới (hoặc dùng nút cập nhật trong app nếu repo đã cấu hình `RS_STUDIO_UPDATE_REPO`). Dữ liệu `data\`, `mods\` và `launcher-config.json` sẽ được giữ nguyên.

---

## Cài gói Việt hóa v2.1 (Tùy chọn)

1. Tải **`RSStudio-VietHoa-v2.1.zip`** từ mục Releases.
2. Giải nén trực tiếp vào **cùng thư mục với `rinphetamin-launcher.exe`** (đảm bảo có đúng đường dẫn `packages\viethoa\rinphetamin-VietHoa.dll` và `packages\viethoa\RSStudio-VietHoa\`).
3. Mở launcher → vào tab **Quản lý Mod** → bấm nút **Cài Việt hóa 1-Click**.
4. Đặt ngôn ngữ launcher là **Tiếng Việt** để đồng bộ cả giao diện launcher lẫn menu **F10** trong game.

---

## Bản Native PC (Tùy chọn)

R&S Studio có thể dựng game thành chương trình Windows gốc ngay trên máy của bạn từ chính bản game bạn sở hữu. Nếu bản Native không thể khởi động, trình chạy sẽ tự lùi về bản Classic.

- **Bật:** Launcher → **Chơi** → **Trình kết xuất Native PC (thử nghiệm)**. Save, `settings.ini`, phím tắt và mod dùng chung cho cả hai chế độ.
- **Lần chạy đầu chuẩn bị một lần:**
  1. *Chuyển đổi shader* (~10 phút trên CPU mạnh).
  2. *Biên dịch pipeline* (từ vài phút đến nửa giờ). Có thể bấm **Chơi ngay** và để phần còn lại dựng sau khi thoát game.
- **Dung lượng trống cần có:** tối thiểu **7.5 GB** trên ổ chứa launcher (~1.5 GB lưu cố định trong `native\`, tối đa 3 GB cache pipeline).

> **Lưu ý quan trọng:** các file `native\render.pack`, `native\render.pipelines` và `native\rinphetamin.exe` được tạo từ **bản game của chính bạn**. **Tuyệt đối không chia sẻ hoặc đăng tải chúng lên mạng.**

---

## Phím tắt F10 & Xử lý lỗi thường gặp

- **Phím tắt:** `F10` mở/đóng menu cài đặt trong game (đồng bộ ngôn ngữ với launcher), `F9` bật/tắt bảng FPS & frametime, `F11` ẩn thông báo.
- **Giật nhẹ lần đầu vào game:** bình thường khi pipeline đang biên dịch; hãy chờ hoàn tất ở tab **Chơi** hoặc bật prewarm.
- **Card 8–10 GB VRAM bị tụt FPS / tràn VRAM:** chọn hồ sơ **Phổ thông (8–10 GB)**, bật **DLSS Quality/Balanced**, chọn **Series S** hoặc tắt **Max Ray Tracing**, và tắt giữ pipeline trong RAM nếu máy chỉ có 16 GB RAM.
- **Resizable BAR:** bật *Above 4G Decoding* và *Resizable BAR* trong BIOS để bản Native đạt hiệu năng tốt nhất.
- **Màn hình siêu rộng (21:9 / 32:9):** chọn tỉ lệ hoặc độ phân giải (`2560×1080`, `3440×1440`, `3840×1600`, `5120×1440`) trong **Cài đặt → Đồ họa**; đã kèm sẵn `ultrawide\uw-options.ini`.
- **Lỗi thiếu file / nghi ngờ antivirus:** kiểm tra tab **Nhật ký → Mở thư mục Logs** (`rinphetamin.log`, `rinphetamin-native.log`) và thêm thư mục launcher vào danh sách loại trừ của Windows Defender nếu cần.

---

## Tự biên dịch từ mã nguồn (Windows x64)

Yêu cầu: Rust (`x86_64-pc-windows-msvc`), LLVM/Clang, Windows SDK (`dxc.exe`), Node.js 22+ và `npm`.

```powershell
# Tùy chọn: trỏ tới repo GitHub của bạn để bật cập nhật tự động
$env:RS_STUDIO_UPDATE_REPO = "Rinlong/rs-studio"
$env:TEQUILA_BUILD_ID = "rsstudio0080-20261226000000"

# 1. Runtime Classic
cargo build --release --locked --target x86_64-pc-windows-msvc -p larp --bin rinphetamin

# 2. Launcher UI + Tauri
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

# 4. DLL móc Việt hóa (viethoa-dll/)
Push-Location viethoa-dll
cargo build --release --target x86_64-pc-windows-msvc
Pop-Location
```

---

## Cấu trúc thư mục

| Thư mục / File | Mô tả |
|---|---|
| `apps/` | Ứng dụng runtime chính (`larp` / `rinphetamin.exe`) |
| `crates/` | Các crate lõi: dịch D3D12, shader translator, overlay GPU, âm thanh, đóng gói |
| `launcher/` | Desktop launcher Tauri v2 + TypeScript (PS5 Pro Game Hub, đa ngôn ngữ, updater, Discord RPC) |
| `native/` | Workspace trình kết xuất Native PC (kế thừa Hustler, Darner, LarpSandwich Native) |
| `viethoa-dll/` | Mã nguồn DLL Việt hóa (`rinphetamin-VietHoa.dll`) — không kèm file `.dtx` |
| `shaders/` | Shader thay thế và mã HLSL |
| `docs/` | Tài liệu kỹ thuật và ảnh chụp màn hình README (`docs/images/`) |
| `scripts/` | Script build, kiểm tra, hỗ trợ mod và tải runtime |
| `third-party/` | Thư viện mã nguồn mở bên thứ ba |
| `ATTRIBUTION.md` | Danh sách ghi công đầy đủ các dự án gốc và cộng đồng |
| `CHANGELOG.md` | Lịch sử phiên bản đầy đủ |
| `LICENSE` | Giấy phép GNU GPL-3.0-or-later |

---

## Ghi công & Giấy phép

Phân phối theo giấy phép **GNU GPL-3.0-or-later** ([LICENSE](LICENSE)).

- **R&S Studio v0.8.0:** **rinphetamin**
- **Nền tảng gốc:** **Tequila** (`recompdev`, `Xmarc`, đến v0.7.1)
- **Các dự án nền móng:** **VODKA** (`skuza-oss/vodka`), **larp-more-better (LMB)**, **Hustler** (CoinTosser), **Darner** (TrustNo1), **LarpSandwich Native** (MochaMishu), **Whiskey**, **NEAT**, **VI-Ultrawide** (outcome), **D3D12MA** (AMD), **Unbounded**, **Opus 1.5.2**.

Chi tiết đầy đủ xem tại [ATTRIBUTION.md](ATTRIBUTION.md).
