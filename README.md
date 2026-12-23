# GridCalm

Game puzzle xếp khối **8×8** nhẹ, sạch, thư giãn cho **Windows PC** — viết bằng **Rust + Bevy 0.20.1**, không quảng cáo, không mạng, khởi động tức thì, chỉ 1 file `.exe`.

## Tính năng (v1.0 — Classic)

- Bàn cờ `8×8`, tray 3 mảnh, xoá hàng & cột đồng thời (xử lý đúng ô giao nhau).
- Combo streak (giữ chuỗi trong 3 lượt đặt kế tiếp), hệ số tăng dần tới ×3.0.
- Spawner có kiểm soát theo tier (Warm-up / Standard / Pressure) + kiểm tra solvable bằng DFS.
- Ghost preview + highlight hàng/cột sắp xoá + báo đỏ khi va chạm.
- Hiệu ứng game juice: pop tween, flash dòng xoá, particle pool cố định, floating text `+điểm` / `COMBO ×n`, screen shake nhẹ (có thể tắt trong cài đặt).
- Âm thanh SFX tổng hợp trực tiếp trong RAM (đặt, xoá, combo tăng pitch, game over, click UI) — không phụ thuộc file âm thanh ngoài.
- Tự động tạm dừng khi mất focus cửa sổ (alt-tab).
- Giao diện **tiếng Việt** với font **Be Vietnam Pro** (nhúng sẵn trong `.exe`).
- Lưu điểm cao & cài đặt dạng JSON atomic tại `%APPDATA%\GridCalm\`.

## Điều khiển

| Thao tác | Phím / Chuột |
|---|---|
| Kéo-thả mảnh | Nhấn giữ chuột trái vào mảnh trong tray → thả lên bàn |
| Click-to-pick (touchpad) | Click mảnh để cầm → click lên bàn để đặt |
| Chọn nhanh slot | `1` / `2` / `3` |
| Huỷ cầm mảnh | `Esc` hoặc chuột phải |
| Tạm dừng / Chơi tiếp | `Esc` (khi không cầm mảnh) hoặc `P` |
| Chơi lại (Game Over) | `R` |
| Toàn màn hình | `F11` |

## Lưu trữ & Cài đặt

Game lưu 2 file JSON tại `%APPDATA%\GridCalm\`:

- `scores.json` — kỷ lục `classic_best` và thống kê (`games_played`, `best_combo`, `total_lines`).
- `settings.json` — `volume` (`0.0–1.0`), `screen_shake` (`true/false`), `fullscreen`, `window_width`, `window_height`.

Ghi file atomic (`.tmp` → rename). Nếu file bị hỏng hoặc sai version, game sẽ tự đổi tên thành `.bak` và dùng cấu hình mặc định (không bao giờ crash).

## Tải về & Chạy (Windows x64)

1. Tải `GridCalm-v0.1.0-win-x64.zip` từ mục **Releases** (hoặc artifact của workflow **Release**).
2. Giải nén ra một thư mục bất kỳ và chạy `GridCalm.exe`. Không cần cài Rust hay Visual Studio.

> **Lưu ý SmartScreen:** Vì `.exe` chưa được ký số (code signing), Windows có thể hiển thị cảnh báo *"Unknown publisher"*. Nhấn **More info → Run anyway** để chạy.

## Build từ mã nguồn

```powershell
# Chạy unit test core (thuần Rust, không cần GPU/cửa sổ)
cargo test -p gridcalm-core

# Chạy unit test app (i18n/layout/audio/vfx/persistence thuần)
cargo test -p gridcalm-app

# Chạy dev nhanh (dynamic_linking)
cargo run -p gridcalm-app --features dev

# Build release gọn 1 file .exe (KHÔNG bật feature dev)
cargo build --release -p gridcalm-app
```

Để đóng gói tự động trên GitHub Actions, đẩy tag `v*` (ví dụ `git tag v0.1.0; git push origin v0.1.0`) hoặc chạy thủ công workflow **Release** (`workflow_dispatch`).

## Bản địa hoá (Thêm ngôn ngữ)

Toàn bộ chuỗi hiển thị nằm trong [`crates/app/assets/languages/vi.toml`](crates/app/assets/languages/vi.toml) và đi qua `Localization::t(key)` / `t_fmt(key, vars)`.

- Ở v1, `vi.toml` được nhúng trực tiếp vào `.exe` bằng `include_str!`.
- Để thêm ngôn ngữ mới (sau v1 / loader động), tạo file `.toml` cùng cấu trúc khoá (`[game]`, `[hud]`, `[menu]`, `[pause]`, `[gameover]`, `[vfx]`).

## Giấy phép & Nguồn asset

- Mã nguồn GridCalm: xem [LICENSE](LICENSE).
- Font **Be Vietnam Pro** (Regular + Bold): SIL Open Font License 1.1 (`crates/app/assets/fonts/OFL.txt`).
- Biểu tượng `icon.ico`: chuyển đổi từ `grid.png` (16/32/48/64/128/256 px).
- Âm thanh SFX: tự tổng hợp bằng code (WAV PCM 16-bit mono).
