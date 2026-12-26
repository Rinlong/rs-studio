# Hướng dẫn Build & Test R&S Studio (`feat/v0.9.4-perf-visuals`)

Nhánh này chứa bộ tối ưu CPU/GPU cho Native PC Renderer, `LARP_ANISO_ALL` cho Classic, 8 tùy chọn hình ảnh/hiệu năng/telemetry trong Launcher, script build nhanh trên Windows, và công cụ phân tích log tự động.

> **Lưu ý:** Nhánh `main` không bị động tới. Bạn test trực tiếp trên `feat/v0.9.4-perf-visuals`.

## 1. Lấy code về máy Windows

```powershell
git fetch origin
git checkout feat/v0.9.4-perf-visuals
git pull
```

## 2. Build & cài đè an toàn (1 dòng)

Chạy PowerShell tại thư mục repo (`D:\path\to\rs-studio`):

```powershell
.\scripts\dev-test-build.ps1 -InstallDir "D:\Duong\Dan\ThuMuc\RS-Studio"
```

- Script mặc định dùng `-Lto thin` và `-C target-cpu=x86-64-v3` nên build nhanh hơn bản phát hành rất nhiều.
- Mọi file thực thi cũ (`rinphetamin.exe`, `rinphetamin-launcher.exe`, `native\rinphetamin_native.dll`, `native\rinphetamin-native.exe`) sẽ tự sao lưu vào `<InstallDir>\_backup_<timestamp>`.
- **Tuyệt đối không đụng tới** save, mods, runtimes, `render.pack`, `render.pipelines`, `settings.ini`, `launcher-config.json`.
- Tùy chọn hữu ích:
  - `-Lto fat` khi muốn đo FPS chuẩn release.
  - `-SkipClassic`, `-SkipNative`, hoặc `-SkipLauncher` nếu chỉ sửa 1 phần.

## 3. Checklist test A/B (bật Telemetry)

Mở Launcher → **Settings → Advanced** → đặt **Thu thập log hiệu năng (Performance Telemetry)** = **`Tiêu chuẩn` (Standard)**.

Chạy cùng 1 tuyến đường / cùng 1 vị trí trong game (mỗi lượt khoảng 2–3 phút sau khi shader đã ổn định):

1. **Lượt A (Baseline mặc định mới):**
   - Để `rcasTiled = Bật` (mặc định), `anisoAll = Tắt`, `rawShadows = Tắt`, `rtUltra = Tắt`, `lightingSplit = Tự động`, `asyncBvhBuilds = Tự động`.
   - Sau khi thoát game, đổi tên hoặc lưu `logs\support-bundle.txt` (bằng nút tạo Support Bundle trong Launcher) thành `bundle-A.txt` và `logs\frame-times.log` thành `frame-times-A.log`.
2. **Lượt B (Nét hình ảnh - chi phí thấp):**
   - Bật **Ép lọc 16× Anisotropic (Mọi Trilinear)** (`anisoAll = Bật`).
   - So sánh mặt đường, vạch kẻ, biển báo ở góc nghiêng.
3. **Lượt C (Bóng RT sắc nét — RTX 12 GB+ với DLSS + Ray Reconstruction):**
   - Đặt **Bóng thô (Raw Shadows)** = **`Chỉ mặt trời` (`sun`)** (sau đó thử **`Mặt trời + Đèn` (`both`)** nếu VRAM còn dư), bật **Bóng lá cây mặt trời (Alpha-Test)**.
   - Kiểm tra bóng tán cây, đèn đường và mức tăng VRAM.
4. **Lượt D (Thử nghiệm RT Ultra — RTX 16 GB+):**
   - Đặt **Preset khử nhiễu RT Ultra** = **`Sắc nét (Crisp)`**. Nếu tụt FPS nhiều thì quay lại `Tắt (Mặc định)`.
5. **Lượt E (Tinh chỉnh engine nếu cần so sánh):**
   - Thử **Chia luồng Lighting (`lightingSplit`)** = `Bật` / `Tắt` (chỉ Native PC).
   - Thử **Dựng BVH bất đồng bộ (`asyncBvhBuilds`)** = `Bật` / `Tắt`.
   - So sánh **RCAS chia ô (`rcasTiled`)** = `Bật` vs `Tắt` xem hình ảnh có giống hệt và GPU bận giảm nhẹ không.

*(Mẹo: Khi gặp giật/crash hoặc nghi ngờ thiếu dữ liệu, chuyển Telemetry sang **`Chi tiết` (`Detailed`)** cho lượt tái hiện lỗi.)*

## 4. Gửi log lại để phân tích

Sau mỗi lượt test, bấm tạo **Support Bundle** trong Launcher để xuất `logs\support-bundle.txt` (tệp này đã tự ẩn tên người dùng và tự kèm thống kê `frame-times.log` + bảng GPU pass + `long frame`).

Bạn cũng có thể chạy script phân tích trực tiếp để xem báo cáo Markdown ngay trên máy:

```powershell
python scripts\analyze-perf-log.py "D:\Duong\Dan\ThuMuc\RS-Studio\logs" --out perf-report.md
```

Gửi lại cho mình:
- `logs\support-bundle.txt` (hoặc `perf-report.md`),
- kèm ghi chú ngắn: tên lượt test (A/B/C/D/E), độ phân giải, DLSS/FG mode, và cảm nhận hình ảnh (có lỗi bóng/flicker/crash không).
