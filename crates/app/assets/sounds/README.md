# Âm thanh cho GridCalm

Đặt các file **ngay cạnh README này** trong `crates/app/assets/sounds/`. Đây là danh sách để chuẩn bị tài nguyên. Hiện `audio.rs` vẫn tự tạo âm thanh; chép file vào đây chưa làm thay đổi âm thanh trong game.

## Sáu file ưu tiên

| Tên file | Dùng lúc nào | Gợi ý |
|---|---|---|
| `menu_theme.wav` | Nhạc nền menu, kể cả lúc mở cài đặt | 30–60 giây, nhẹ, nối vòng liền mạch |
| `ui_click.wav` | Bấm nút, thay đổi cài đặt | 50–120 ms, gọn và dịu |
| `game_start.wav` | Vào Classic hoặc chơi lại | 0,4–1 giây, tín hiệu mở đầu ngắn |
| `block_place.wav` | Đặt thành công, không xoá dòng | 80–200 ms, tiếng khớp nhẹ, nghe lặp không mệt |
| `line_clear.wav` | Xoá hàng/cột, kể cả combo | 0,3–0,7 giây, vẫn dễ nghe ở tốc độ 1,6× |
| `game_over.wav` | Hết nước đi | 1–2 giây, kết nhẹ |

Bốn file `ui_click`, `block_place`, `line_clear`, `game_over` tương ứng với âm đang tổng hợp. Nhạc menu và âm vào ván cần tích hợp mới. Không cần bộ file combo riêng: game tăng tốc độ phát âm xoá theo chuỗi.

## Tuỳ chọn

| Tên file | Sự kiện dự kiến |
|---|---|
| `block_pick.wav` | Nhấc mảnh khỏi khay |
| `block_return.wav` | Huỷ cầm hoặc thả sai, mảnh trở về khay |
| `tray_refill.wav` | Nhận bộ ba mảnh mới |
| `multi_clear.wav` | Xoá nhiều dòng cùng lượt, thay âm xoá thường |
| `pause.wav` / `resume.wav` | Tạm dừng / tiếp tục, thay tiếng click |
| `new_best.wav` | Phá kỷ lục cá nhân |

## Quy cách đề xuất

- WAV PCM 16-bit, 44,1 hoặc 48 kHz. Hiệu ứng mono, nhạc menu có thể stereo. Giữ đúng tên chữ thường và dấu gạch dưới.
- Cắt khoảng lặng đầu hiệu ứng; kiểm tra điểm nối nhạc bằng cách phát lặp. Tránh âm bị vỡ hoặc chênh âm lượng lớn giữa các file.
- Ghi nguồn, tác giả và giấy phép từng file vào bảng dưới để chuẩn bị đóng gói. Nếu tự làm, ghi “Tự tạo”.

| File | Tác giả / nguồn | Giấy phép / ghi công |
|---|---|---|
