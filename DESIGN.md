# GridCalm — thiết kế Classic

**Checkpoint hiện tại:** đã triển khai Classic Glossy Bevel, HUD dạng thẻ điểm/kỷ lục, nhạc trong ván và hộp thoại Google/Discord có liên kết tài khoản. Backend có CI riêng tư, giới hạn lưu lượng và cleanup định kỳ. Nhánh thử nghiệm có backport bản vá DX12 upstream cho Bevy 0.20.1; R-8 còn mở, chờ nghiệm thu trên Intel HD 620. Các thông số dưới đây mô tả code hiện tại, chưa phải kết quả nghiệm thu.

## 1. Phạm vi

GridCalm là game xếp khối thư giãn, chạy ngoại tuyến trên Windows x64. V1 chỉ có Classic, tiếng Việt, một bảng màu, không xoay mảnh khi chơi, Undo hay Hold (D-015, D-017–019, D-021). [README](README.md) hướng dẫn chơi và build.

## 2. Luật chơi

### 2.1 Bàn và mảnh

Bàn 8×8, gốc trên trái, `x` tăng sang phải, `y` tăng xuống dưới. Mỗi mảnh có một trong 37 hình/hướng cố định của [CATALOG](crates/core/src/shapes.rs) và một trong 7 màu. Màu không ảnh hưởng luật đặt.

### 2.2 Đặt và xoá (D-003)

Mọi ô của mảnh phải nằm trong bàn và còn trống. Sau khi đặt, tìm tất cả hàng và cột đầy trên **cùng một trạng thái**. Xoá hợp các ô một lần. Một hàng và một cột giao nhau tính hai dòng nhưng chỉ xoá 15 ô.

### 2.3 Khay và kết thúc (D-004)

Khay có ba vị trí. Dùng hết cả ba mới nạp lại. Sau khi xoá, tính điểm và nạp khay nếu cần, `GameSession::any_move_available()` kiểm tra mọi mảnh còn lại. Chỉ thua nếu không còn nước đi.

### 2.4 Điểm và combo

- Mỗi ô đặt được 1 điểm, không nhân combo. Thưởng xoá 1–5 dòng lần lượt là 100, 300, 600, 1.000, 1.500 điểm; mỗi dòng thêm cộng 500.
- Mỗi lượt có xoá tăng combo một lần. Ba lượt liên tiếp không xoá sẽ ngắt chuỗi. HUD hiện combo từ lần thứ hai.
- Chỉ phần thưởng xoá được nhân hệ số: ×1 ở combo 1, tăng 0,25 mỗi bậc, tối đa ×3 từ combo 9. Xem [scoring.rs](crates/core/src/scoring.rs).

## 3. Kiến trúc

### 3.1–3.2 Workspace

| Thành phần | Trách nhiệm |
|---|---|
| [gridcalm-core](crates/core/src) | Rust thuần, luật chơi, hình học, RNG có seed, sinh mảnh và tính điểm. Không phụ thuộc Bevy. |
| [gridcalm-app](crates/app/src) | Cửa sổ, input, hiển thị, âm thanh, bản địa hoá và lưu dữ liệu. |

### 3.3–3.4 Trạng thái ván

`GameSession` sở hữu trạng thái ván. `Grid` lưu bit `y * 8 + x` trong `u64` và màu tương ứng trong `[u8; 64]` (0 là trống). Kiểm tra biên trước khi dịch mask để tránh tràn sang hàng khác. `preview` chỉ dự đoán; `place` cập nhật ván và trả `MoveOutcome`. Nước đi lỗi không đổi trạng thái.

### 3.5 Luồng Bevy

`main::setup` tạo camera, tài nguyên, bàn, khay, HUD và các nhóm sprite dùng lại. `AppState` gồm `Menu`, `Playing`, `Paused`, `GameOver`; cài đặt là hộp thoại trong Menu.

Trong `Update`, [core_bridge.rs](crates/app/src/core_bridge.rs) xếp thứ tự `Turn::Input → Apply → Display`. Input gửi `PlaceIntent`; core xử lý và phát `Message` cho HUD, âm thanh, hiệu ứng và lưu trữ. `LinesCleared` mang cả màu trước khi đặt để hiệu ứng vẫn đúng sau khi core đã xoá ô.

### 3.6–3.8 Bố cục, điều khiển và xem trước

- Cửa sổ mặc định 1280×720, tối thiểu 800×450, thay đổi kích thước tự do. Camera `AutoMin` dùng canvas tối thiểu 1080×1350. [theme.rs](crates/app/src/theme.rs) quy đổi giữa thế giới và ô bàn.
- Chuột giữ điểm cầm trên mảnh; phím số chọn tâm mảnh. Cảm ứng theo ngón bắt đầu kéo, nâng điểm đặt một ô. Mất focus huỷ cầm và tạm dừng.
- Ghost và lúc thả dùng chung `drop_candidate` → `resolve_drop_origin` → `preview`. Mảnh va chạm chuyển đỏ. Dòng sắp xoá đổi màu tạm và sáng viền, không sửa `Grid`.

### 3.9 Sinh khay

Quy tắc nằm trong [spawner.rs](crates/core/src/spawner.rs):

- **a–b.** Cùng seed và cùng chuỗi trạng thái bàn, điểm sẽ sinh cùng chuỗi khay. Tối đa hai mảnh cùng nhóm hình và một mảnh từ sáu ô trở lên trong mỗi khay.
- **c.** DFS thử xếp cả ba mảnh, tối đa 20.000 nút, không mô phỏng xoá dòng. Nếu hết lượt thử, có thể nhận ứng viên cuối theo bảng dưới; nếu không, ưu tiên khay có ít nhất một nước đi. Không đảm bảo mọi khay đều xếp hết được.
- **d.** Mức khó theo điểm hiện tại:

| Mức | Điểm | Số lần thử tối đa | Nhận ứng viên cuối khi DFS chưa tìm ra cách xếp |
|---|---:|---:|---:|
| Warm-up | 0–999 | 16 | 0% |
| Standard | 1.000–10.000 | 4 | 10% |
| Pressure | >10.000 | 2 | 45% |

**e.** Trọng số gốc theo hướng nằm ở `base_weight`. Warm-up loại mảnh từ năm ô trở lên. Hình/hướng vừa xuất hiện ở khay trước bị giảm trọng số.

### 3.11 Lưu trữ

[persistence.rs](crates/app/src/persistence.rs) dùng `%APPDATA%\GridCalm\`, dự phòng `%USERPROFILE%\.gridcalm`. Ghi JSON vào `.tmp` cùng thư mục rồi đổi tên. File hỏng hoặc sai phiên bản được thử đổi tên thành `.bak` và dùng mặc định.

- `scores.json`: `classic_best`, thống kê số ván, combo cao nhất và tổng dòng đã xoá.
- `settings.json`: âm lượng chung, rung màn hình, toàn màn hình, kích thước cửa sổ. `language` và `theme` chưa có bộ chọn trong UI.

### 3.12 Build (D-022)

Rust edition 2024, Bevy 0.20.1 theo `Cargo.lock`, tắt feature mặc định, bật `2d`, `ui`, `audio`, `wav`. Feature `dev` bật `dynamic_linking` chỉ để phát triển. Cấu hình thực tế ở [Cargo.toml](Cargo.toml) và [manifest app](crates/app/Cargo.toml).

### 3.13–3.14 Hình ảnh và âm thanh

- **D-029:** Classic Glossy Bevel thay khối phẳng. `block_art.rs` tạo texture khi khởi động. Bàn navy có 64 ô cố định. HUD có kỷ lục, điểm đếm tăng và nút tạm dừng.
- `vfx.rs` tạo sóng xoá từ mảnh vừa đặt, dùng lại 64 sprite và 512 hạt. Hiệu ứng không chặn lượt sau. Rung nếu bật và xoá ít nhất hai dòng hoặc combo từ 4.
- `audio.rs` đọc 13 WAV nền tảng và `game_theme.wav` tuỳ chọn từ `assets/sounds` cạnh EXE. Xoá nhiều dòng dùng âm riêng, cả hai âm xoá thay âm đặt và tăng tốc 0,075 mỗi bậc combo đến 1,6×. Nhạc menu tự dừng khi rời Menu. Nhạc trong ván lặp ở Playing, dừng tại chỗ khi Paused, tiếp tục tại vị trí cũ khi resume, kết thúc ở GameOver/Menu. `RestartIntent` bắt đầu ván mới từ menu hoặc Game Over; tiếp tục sau tạm dừng giữ nguyên ván và phát âm riêng. Âm phá kỷ lục phát một lần khi vượt điểm cao nhất đầu ván.
- `media.rs` nạp texture tĩnh từ `assets/images` cạnh EXE, dùng hàm vẽ gốc khi thiếu PNG. Workflow portable chạy `--export-images` để tạo bộ ảnh mặc định. Gradient động vẫn cập nhật mỗi frame.
- `menu_decor.rs` dùng mảnh từ catalog cho nền menu. Phiên bản lấy từ Cargo, số build từ `GITHUB_RUN_NUMBER` hoặc số commit cục bộ. Khi tạm dừng hoặc hết ván, người chơi có thể về menu bằng chuột hoặc cảm ứng.
- **D-023–024:** nhúng Be Vietnam Pro (Regular, Bold, BoldItalic). Dùng icon tự vẽ hoặc SVG nhúng có giấy phép, không dùng emoji trong UI.

### 3.15 Kiểm tra tự động

[CI](.github/workflows/ci.yml) chạy format, Clippy core với `-D warnings` và test core/app trên Windows. PR build debug sau test. Push `main` và CI thủ công chạy song song [build portable](.github/workflows/portable.yml) với kiểm thử, lưu artifact ZIP 14 ngày. Test không mở cửa sổ nên không xác nhận được render hay vùng bấm.

Ở checkpoint `8539cc7`, Clippy toàn workspace còn báo `too_many_arguments`, `type_complexity` và `collapsible_if` ở app. Đây là kiểm tra bổ sung ngoài CI.

### 3.16 Windows và lỗi DX12 (R-8)

**D-025, D-027–028:** Windows mặc định DX12, tôn trọng `WGPU_BACKEND`. Vulkan từng crash trong `igvk64.dll`; Vulkan và GL không chạy được trên máy tham chiếu.

Ngày 25/12/2026, Windows 10, Intel HD 620 driver 31.0.101.2146, 1280×720, Bevy 0.20.1: cả FXC và DXC đều cho nền nút lệch chữ, khung bàn lệch xuống phải, hàng cuối chỉ còn 4/8 ô, khay và HUD sai. DXC động dùng `dxcompiler.dll` từ Windows SDK; kiểm tra compiler thực tế qua log.

[Bevy #26509](https://github.com/bevyengine/bevy/issues/26509) đã đóng qua [PR #26657](https://github.com/bevyengine/bevy/pull/26657). **R-8 của GridCalm vẫn mở.** Theo quyết định mới, cho phép nhánh `experimental/dx12-sprite-backport` dùng backport chính xác bản sửa upstream trên Bevy 0.20.1 để thử nghiệm trước khi có stable mới. Không hạ phiên bản, dùng toàn bộ Bevy nhánh dev hay vá shader lúc chạy.

`[patch.crates-io]` chọn `vendor/bevy_sprite_render` 0.20.1, giữ nguyên mã crate đã phát hành ngoại trừ `sprite_material.wesl` lấy đúng từ merge commit `5c485c424a0834de2a701c85af364ec72367bb22`. Shader đọc trực tiếp `vertex.instance_index` để tránh lỗi DX12 tính sai chỉ số instance. Nguồn, checksum archive, giấy phép, giới hạn và kế hoạch gỡ bản vá nằm trong [vendor/README.md](vendor/README.md). CI chạy cả test và portable trên nhánh thử nghiệm, artifact có đuôi `dx12-backport`; bản chính vẫn giữ nguyên. Build/test xanh không đủ đóng R-8.

**D-026:** [Release](.github/workflows/release.yml) build ZIP portable x64 gồm `GridCalm.exe`, README, LICENSE và giấy phép font. Chạy thủ công tạo artifact; push tag `v*` còn công bố GitHub Release.

### 3.17 Tiếng Việt

[vi.toml](crates/app/assets/languages/vi.toml) nhúng bằng `include_str!`, đọc qua `toml`. Dùng `Localization::t` và `t_fmt`; khoá thiếu hiện dạng `[key]`. Cập nhật test khoá trong `i18n.rs` khi thêm chuỗi.

### 3.18 Tài khoản và liên kết Google/Discord

- Client dùng `auth.rs`: HTTP nền qua `ureq`, mở trình duyệt mặc định, mã ghép nối sáu chữ số trong 5 phút, polling, phiên GridCalm 30 ngày trong Windows Credential Manager. Hộp thoại góc trên phải chọn Google/Discord, hiển thị tên, user ID và provider; liên kết giữ phiên gốc. Đăng nhập tuỳ chọn, không chặn Classic ngoại tuyến.
- `server/worker.js` là Cloudflare Worker ES module, D1 lưu `users`, `identities`, `login_requests`, `sessions`. Google dùng `openid profile` và PKCE; Discord dùng `identify` và confidential web client. Token nhà cung cấp chỉ dùng để lấy hồ sơ, không lưu D1 hay chuyển về game. D1 giữ hash token phiên GridCalm và poll token.
- Mỗi người dùng GridCalm có tối đa một định danh mỗi provider; một định danh provider chỉ thuộc một người dùng. Định danh là Google `sub` hoặc Discord `id` dạng chuỗi, không dùng email/tên để ghép.
- `POST /auth/start` mặc định Google/login để giữ tương thích client cũ. Body mới chọn `provider` và `intent`. `intent=link` lấy người dùng đích từ Bearer session; yêu cầu liên kết lưu cả hash phiên gốc. Callback chỉ xác minh và giữ định danh chờ; `/auth/poll` với đúng phiên gốc còn hiệu lực mới gắn identity trong một D1 transaction, tiêu thụ yêu cầu và trả `linked`, không tạo phiên đăng nhập mới. Huỷ trước bước này không thay đổi identity.
- `/me` trả thêm `user.providers`. Hai phương thức đã liên kết đăng nhập về cùng `user.id`; liên kết không đổi tên/avatar hồ sơ, lần đăng nhập sau cập nhật từ nhà cung cấp vừa dùng. Xung đột trả 409 `identity_conflict`; chưa hỗ trợ merge hai tài khoản riêng, đổi identity hay unlink.
- Backend checkout trong `server/` thuộc repository riêng tư `GridCalm-backend` với CI Worker/SQLite và Wrangler; repo game công khai vẫn bỏ qua thư mục này. Migration 0002 dành cho D1 Google cũ; schema.sql dành cho database mới. Không chạy lại migration khi chỉ nâng Worker lần này.
- Hộp thoại chặn input menu bên dưới. Đóng khi chờ gọi `/auth/cancel`; nếu mạng lỗi, giữ yêu cầu trong RAM để thử huỷ lại. Huỷ login đến muộn thu hồi phiên vừa nhận; huỷ link giữ phiên cũ. Giữ link cộng đồng Discord riêng ở chân trang.
- Khi pairing lỗi hoặc bị huỷ, client xác nhận huỷ/xử lý yêu cầu không còn hiệu lực trước, rồi gọi `/me` nếu còn phiên. Áp dụng cả khi thử huỷ lại và khi lệnh huỷ đến sau kết quả link. Link đã commit không thể hoàn tác bằng huỷ; hồ sơ mới xác định các provider hiện tại. Nếu tải hồ sơ lỗi, giữ `Offline`, giữ phiên/hồ sơ cũ để thử lại, khoá chọn provider và dùng **Kết nối lại** → `Check`. Không ghi đè `Offline` bằng lỗi pairing hay trạng thái đăng nhập cũ. Khi tải hồ sơ thành công sau một lỗi pairing, vẫn hiển thị lỗi pairing cùng danh sách provider vừa cập nhật; 401 xoá phiên không còn hợp lệ.
- Test auth chạy worker loop bằng HTTP middleware và browser launcher giả, không đụng Windows Credential Manager. Các ca hồi quy bao phủ mất phản hồi link rồi huỷ, poll trả 410 sau khi yêu cầu đã tiêu thụ, huỷ lỗi rồi thử lại, huỷ đến muộn sau kết quả link, và retry `/me` từ `Offline` về cùng user ID với danh sách provider mới. Các test này không thay nghiệm thu OAuth/UI thật.
- Worker giới hạn body 2 KiB, rate limit Cloudflare trước D1; trả 429 + Retry-After. Client backoff khi mất mạng/503/429. Cron mỗi phút dọn tối đa 1000 dòng hết hạn mỗi bảng; start không còn cleanup. `/me` đọc profile/providers trong một query. Rate limit theo location, cần đo tải staging và theo dõi quota D1/Workers để xác định công suất thực tế.
- Điểm/cài đặt vẫn lưu trên máy, dùng chung giữa tài khoản. Cùng `user.id` là nền tảng cho đồng bộ sau này; backend hiện không nhận hay lưu tiến trình chơi.

## 4. Lộ trình

1. **Thử nghiệm backport:** chạy CI nhánh DX12, tải portable và kiểm tra trên máy tham chiếu theo `vendor/README.md`. Nếu hình ảnh/vùng bấm đúng, bắt đầu nghiệm thu chơi thật và cân bằng trên bản đã vá, ghi rõ build; nếu chưa đúng, tiếp tục hoãn các công việc đó. R-8 vẫn mở tới khi có xác nhận thực tế. Song song duy trì CI app/backend, kiểm tra OAuth/liên kết trong client, đo tải staging và theo dõi quota.
2. **Khi có Bevy stable chứa bản sửa:** nâng dependency và lockfile, gỡ bản vá vendor theo hướng dẫn, chạy CI rồi kiểm tra lại trên máy tham chiếu. Đối chiếu vị trí nút với vùng bấm, đủ 64 ô, khung bàn, khay, HUD, ghost và VFX. Chỉ đóng R-8 khi hiển thị và điều khiển ổn định; kết quả nhánh backport không thay nghiệm thu bản stable mới.
3. **Sau khi đóng R-8:** chơi trọn ván bằng chuột, touchpad và cảm ứng; kiểm tra thả sát mép, pause, Alt-Tab, chơi lại. Sau đó mới đánh giá độ khó, điểm, combo, hiệu ứng và âm lượng.
4. **Trước v1:** thử DPI 100/125/150/200%, cửa sổ nhỏ, 16:9, 16:10, 21:9, fullscreen, 60/144 Hz và xoá nhiều dòng. Thử ZIP trên Windows sạch: không cần Rust, không console hay `bevy_dylib`, đủ dấu tiếng Việt, lưu được từ thư mục chỉ đọc và giữ dữ liệu sau khi mở lại.

Sau v1 mới xem xét lưu ván dở, Undo/Hold, replay, Zen, Daily Seed, Score Attack, thêm ngôn ngữ, theme, bảng xếp hạng, installer và ký số.
