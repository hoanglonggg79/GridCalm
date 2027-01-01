# GridCalm

Game xếp khối 8×8 cho Windows x64. Chơi Classic bằng chuột, touchpad hoặc cảm ứng, giao diện tiếng Việt. Game chạy ngoại tuyến và lưu dữ liệu trên máy.

**Nhánh thử nghiệm sửa hiển thị DX12 (R-8).** Bản Bevy 0.20.1 gốc có lỗi một số ô biến mất và hình nút lệch khỏi vùng bấm trên Intel HD 620. Nhánh `experimental/dx12-sprite-backport` giữ 0.20.1, dùng crate sprite đã đưa vào repo với đúng bản vá upstream #26657. Chưa xác nhận hết lỗi trên máy tham chiếu; R-8 vẫn mở. Xem [nguồn bản vá và cách nghiệm thu](vendor/README.md), [tình trạng và lộ trình](DESIGN.md#4-lộ-trình).

## Chạy trên Windows

Bản chữa cháy: mở [CI nhánh DX12 backport](https://github.com/hoanglonggg79/GridCalm/actions/workflows/ci.yml?query=branch%3Aexperimental%2Fdx12-sprite-backport), chọn lần chạy thành công rồi tải artifact có đuôi **dx12-backport**. Giải nén vào thư mục riêng và chạy `GridCalm.exe`; game vẫn dùng chung dữ liệu và phiên tài khoản trên máy với bản cũ. Cần kiểm tra hình ảnh thật trước khi dùng bản này để nghiệm thu gameplay.

Bản thử mới nhất: mở [CI trên main](https://github.com/hoanglonggg79/GridCalm/actions/workflows/ci.yml?query=branch%3Amain), chọn lần chạy thành công rồi tải **GridCalm-…-win-x64** trong **Artifacts** (cần đăng nhập GitHub, lưu 14 ngày). Giải nén và chạy `GridCalm.exe`.

Tải ZIP Windows x64 từ [Releases](https://github.com/hoanglonggg79/GridCalm/releases), giải nén rồi mở `GridCalm.exe`. Bản phát hành có thể cũ hơn nhánh `main`. File chưa ký số nên Windows có thể hiện cảnh báo SmartScreen.

Giải nén **cả thư mục `assets`** cạnh `GridCalm.exe`. Game đọc `assets/sounds/*.wav` và `assets/images/*.png` khi mở, kể cả qua shortcut. Có thể thay file cùng tên rồi khởi động lại game. Nếu thiếu file, âm tương ứng sẽ tắt hoặc texture sẽ được vẽ lại bằng code.

## Chơi Classic

Đặt hết ba mảnh để nhận khay mới. Hàng và cột đầy được xoá cùng lúc. Xoá tiếp trong ba lượt đặt kế tiếp để giữ combo. Ván kết thúc khi không còn mảnh nào trong khay đặt được.

| Thao tác | Điều khiển |
|---|---|
| Vào ván từ menu | Chọn Classic, `Enter` hoặc `Space` |
| Đặt mảnh | Kéo thả hoặc bấm chọn mảnh rồi bấm lên bàn |
| Chọn bằng phím | `1` / `2` / `3`, sau đó bấm lên bàn |
| Cảm ứng | Kéo từ khay; điểm đặt cao hơn ngón tay một ô |
| Huỷ chọn | `Esc` hoặc chuột phải |
| Tạm dừng | Nút phía trên bên phải bàn, `Esc` hoặc `P` khi tay trống; tự dừng khi mất focus |
| Tiếp tục | Chọn **Tiếp tục**, `Esc` hoặc `P` |
| Về menu | Chọn **Về menu** khi tạm dừng hoặc hết ván. Ván đang chơi sẽ kết thúc. |
| Chơi lại khi hết ván | Chọn **Chơi lại** hoặc nhấn `R` |
| Bật/tắt toàn màn hình | `F11` |

Khi hết ván, game hiện điểm, kỷ lục đầu ván và kỷ lục mới nếu vượt mốc cũ. Trong `%APPDATA%\GridCalm\`, `scores.json` lưu kỷ lục và thống kê, `settings.json` lưu cài đặt. Game chưa lưu ván dở.

Góc dưới bên trái menu có phiên bản, số build và hai biểu tượng mở YouTube hoặc Discord trong trình duyệt. Xem [lịch sử thay đổi](changelogs.md).

## Tài khoản Google/Discord (tuỳ chọn)

Chọn **Đăng nhập** ở góc trên phải menu rồi chọn Google hoặc Discord. Nhập mã 6 chữ số hiện trong game vào trình duyệt mặc định (dùng `Alt+Tab` để xem lại mã), chọn tài khoản rồi quay lại game. Mã có hiệu lực 5 phút. Đóng hộp thoại hoặc chọn **Huỷ yêu cầu** để huỷ; nếu mạng lỗi, mở lại hộp thoại và thử huỷ lần nữa. Chọn **Đăng xuất** để kết thúc phiên.

Windows Credential Manager lưu phiên GridCalm tối đa 30 ngày. Game tự kiểm tra phiên khi khởi động. Bạn có thể vào Classic ngay cả khi ngoại tuyến; kỷ lục và cài đặt vẫn lưu trên máy, dùng chung giữa các tài khoản.

### Backend Google/Discord và liên kết tài khoản

Mã Worker đã hỗ trợ Google, Discord và liên kết hai phương thức vào cùng một `user_id` GridCalm. Liên kết cần phiên GridCalm đang đăng nhập và xác minh nhà cung cấp mới; không tự ghép theo tên/email, không tự gộp hai tài khoản đã tạo riêng. Sau khi liên kết, đăng nhập bằng Google hoặc Discord đều trở về cùng tài khoản.

Hộp thoại tài khoản hiển thị tên, ID GridCalm và các phương thức đã liên kết. Chọn **Liên kết** với phương thức còn thiếu để thêm cách đăng nhập. Muốn giữ tài khoản Google cũ, hãy đăng nhập Google trước rồi liên kết Discord. Chưa có đồng bộ điểm/cài đặt lên server. Push Git không tự triển khai Worker production.

Nếu mất phản hồi khi liên kết, thao tác có thể đã hoàn tất trên server. Huỷ không gỡ liên kết đã hoàn tất. Sau khi xác nhận huỷ yêu cầu hoặc yêu cầu không còn hiệu lực, game tải lại hồ sơ để cập nhật các phương thức đã liên kết. Nếu chưa tải được hồ sơ, game giữ phiên và tạm khoá các nút Google/Discord; mở hộp thoại tài khoản rồi chọn **Kết nối lại** để kiểm tra lại. Nếu chưa xác nhận huỷ được, chọn **Huỷ yêu cầu** để thử huỷ trước.

Backend được quản lý trong repository riêng tư [GridCalm-backend](https://github.com/hoanglonggg79/GridCalm-backend), với CI Worker/SQLite và Wrangler riêng. Checkout backend ở `server/` vẫn được repo game bỏ qua. Xem `server/README.md` để cấu hình rate limit, cron cleanup và triển khai. Nâng cấp giới hạn lưu lượng lần này không cần chạy lại schema hay migration.

## Phát triển

Dùng Rust stable trên Windows với bộ công cụ MSVC. Chạy từ thư mục gốc:

```powershell
cargo run -p gridcalm-app --features dev
cargo build --release --locked -p gridcalm-app
```

Test chạy trên GitHub Actions ([workflow CI](.github/workflows/ci.yml)) khi push lên `main` hoặc mở pull request, thay vì chạy `cargo test` trên máy cá nhân vì workspace Bevy biên dịch rất nặng. Xem [AGENTS.md](AGENTS.md).

Workflow portable tự đóng gói `GridCalm.exe` cùng assets. Khi tự build release, chép `crates/app/assets/sounds/*.wav` vào `target/release/assets/sounds/`. Chạy `target/release/gridcalm-app.exe --export-images` để xuất PNG mặc định khi thư mục `target/release/assets/images` chưa tồn tại. Bản debug tự tìm `crates/app/assets` nếu chưa có `assets` cạnh EXE.

## Giấy phép và tài nguyên

- Mã nguồn: [LICENSE](LICENSE). Icon ứng dụng tạo từ `grid.png`.
- Be Vietnam Pro Regular, Bold và BoldItalic: [SIL Open Font License 1.1](crates/app/assets/fonts/OFL.txt).
- Texture tĩnh được xuất từ code thành PNG khi đóng gói. [Nhạc menu và hiệu ứng](crates/app/assets/sounds/README.md) dùng WAV ngoài EXE.
