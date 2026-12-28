# R&S Studio — Legacy / GTX Edition (v0.9.6-legacy)

**Phiên bản phát hành tách riêng của R&S Studio by rinphetamin dành riêng cho máy không có Ray Tracing phần cứng / Mesh Shader: GTX 10-series, GTX 16-series, AMD RX 5000 (RDNA 1), Vega, Intel và cả CPU đời cũ không có AVX2.**

> **Lưu ý cho máy dùng RTX 2060+ / RX 6600+:** Máy có Ray Tracing phần cứng nên dùng bản **R&S Studio chính (RTX / Native PC Edition)** để có Native PC, Ray Tracing đầy đủ và DLSS 4/5. Bản Legacy này tách riêng hoàn toàn để tránh xung đột `d3d12.dll` (`meshemu`).

## Điểm nổi bật của bản Legacy / GTX Edition

1. **Lõi kép tách biệt hoàn toàn — Tự động nhận GPU & CPU (`Auto`):**
   - **Lõi `Pascal GTX` (`cores\pascal\` — PascalVODKA v0.9.17):** Tối ưu cho **GTX 1060 / 1070 / 1080 / 1080 Ti**, **GTX 1650 / 1660**, Volta — tích hợp sẵn giả lập Mesh Shader `meshemu`, ánh sáng gián tiếp cân chuẩn (`ambient-live.txt`), 200 tệp shader Pascal (114 `.dxil`), **MVFG Frame Gen 2×–4×** và tự chọn **`vodka-avx1.exe`** nếu CPU đời cũ không có AVX2 (i5-2500K / i7-2600K / i7-3770...).
   - **Lõi `Legacy AMD` (`cores\legacy\` — Vodka Legacy v0.9.2-a):** Tối ưu cho **AMD RX 5500 / 5600 / 5700 XT (RDNA 1)**, **Vega**, **Polaris**, **Intel** — giả lập compute NoMesh tích hợp sẵn (không dùng proxy `d3d12.dll`), 342 shader Legacy, hỗ trợ **FSR / XeSS / MVFG**.
   - Mỗi lõi có thư mục bộ đệm shader riêng (`cache\pascal` và `cache\legacy`), bấm chuyển qua lại ngay trên thẻ **Lõi Legacy / GTX** ở màn hình chính mà không xung đột.
2. **Việt hóa 579.495 dòng — Cài 1-Click:**
   - Giữ nguyên gói **`RSStudio-VietHoa v2.1`** đã rà soát chuẩn nhân xưng Jason, Lucia, cảnh sát & ngữ cảnh cốt truyện + đồng bộ ngôn ngữ tiếng Việt vào menu F10 trong game.
   - Bản **`rs-studio-legacy-win64-viethoa.zip`** đóng gói sẵn offline — bấm 1 nút **Cài đặt** là xong.
3. **Đầy đủ lõi Mod (VISE 1.0.0 + ViceHook 0.33.0 + 50 thư viện Luau):**
   - Cài sẵn đầy đủ ở thư mục gốc và tự động đồng bộ vào cả 2 lõi `cores\pascal\` & `cores\legacy\` trước khi vào game.
   - Nếu Windows Defender quét nhầm file nào (ví dụ `xinput1_4.dll`, `vise_core.dll`...), tab **Quản lý Mod** sẽ báo đích danh từng file thiếu kèm nút mở Windows Security.
4. **4 cấu hình tinh chỉnh sẵn cho GPU Legacy:**
   - **Thấp (GTX 1060 / 4–6 GB VRAM):** Series S · FSR Performance · MVFG 2× · giới hạn streaming 2048 MB chống tràn VRAM.
   - **Cân bằng (GTX 1070 / 1080 / RX 5700 — 8 GB VRAM):** Series S · FSR Balanced · MVFG 2× · mượt 1080p.
   - **Tối ưu (GTX 1080 Ti — 11 GB VRAM):** Series S · FSR Quality · MVFG 3× · đạt 60–90 FPS hiển thị mượt mà.
   - **Tối đa (Legacy 12–16+ GB VRAM):** Texture và tầm nhìn cao nhất không cần RT phần cứng.

## Hướng dẫn cài đặt nhanh (3 bước)

1. **Giải nén toàn bộ file `.zip`** vào một thư mục riêng sạch (ví dụ `C:\Games\RS-Studio-Legacy\`) — **KHÔNG** giải nén vào thư mục chứa game và **KHÔNG** ghi đè vào bản R&S Studio RTX.
2. Chạy **`rinphetamin-launcher.exe`** (hoặc `Start-RS-Studio-Legacy.cmd`), trỏ đường dẫn đến thư mục game (nơi có `game_scarlett_master.exe`).
3. Bấm **Tối ưu & Cài lõi 1-Click** (để tải AMD FSR 2.4.0 / Intel XeSS 3.0.2 và áp cấu hình chuẩn cho card), bấm **Biên dịch Shader** 1 lần đầu cho thật kỹ rồi bấm **Chơi game**.

## Bản quyền

Phát hành theo giấy phép **GNU GPL-3.0-or-later**. Xem chi tiết các dự án mã nguồn mở thượng nguồn tại [ATTRIBUTION.md](ATTRIBUTION.md) và [LICENSE](LICENSE).
