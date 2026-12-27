# Âm thanh cho GridCalm

Các file WAV đã được chuyển đổi và đang được nhúng vào executable từ thư mục này. Các file MP3 được giữ lại làm bản nguồn; build không sử dụng chúng.

## Sáu file ưu tiên

| Tên file | Dùng lúc nào | Gợi ý |
|---|---|---|
| `menu_theme.wav` | Nhạc nền menu, kể cả lúc mở cài đặt | 30–60 giây, nhẹ, nối vòng liền mạch |
| `ui_click.wav` | Bấm nút, thay đổi cài đặt | 50–120 ms, gọn và dịu |
| `game_start.wav` | Vào Classic hoặc chơi lại | 0,4–1 giây, tín hiệu mở đầu ngắn |
| `block_place.wav` | Đặt thành công, không xoá dòng | 80–200 ms, tiếng khớp nhẹ, nghe lặp không mệt |
| `line_clear.wav` | Xoá hàng/cột, kể cả combo | 0,3–0,7 giây, vẫn dễ nghe ở tốc độ 1,6× |
| `game_over.wav` | Hết nước đi | 1–2 giây, kết nhẹ |

Bốn file `ui_click`, `block_place`, `line_clear`, `game_over` nối với các sự kiện hiện có. `game_start.wav` phát khi vào ván và `menu_theme.wav` lặp ở Main Menu. Không cần bộ file combo riêng: game tăng tốc độ phát âm xoá theo chuỗi.

## Hiệu ứng bổ sung đã tích hợp

| Tên file | Sự kiện |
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
