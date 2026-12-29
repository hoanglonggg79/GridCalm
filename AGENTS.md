# Hướng dẫn cho agent khi làm việc với GridCalm

## Kiểm tra / test: dùng GitHub Actions CI, không chạy trên máy cá nhân

**Không chạy `cargo test`, `cargo build` hay `cargo clippy` trên máy cá nhân.** Workspace dùng Bevy nên biên dịch rất nặng (vài phút khi cache lạnh, tốn nhiều RAM/CPU).

Khi cần test sau khi sửa code:

1. Kiểm tra nhẹ cục bộ nếu cần: `git status` / `git diff`, `cargo fmt --all --check`, `ffprobe`/`ffmpeg` cho file âm thanh. Các lệnh này không biên dịch Bevy.
2. Commit thay đổi lên GitHub: push lên `main` hoặc push một branch rồi mở pull request.
   - Push lên `main` chạy workflow [CI](.github/workflows/ci.yml): format, Clippy (core), test core, test app và build portable đóng gói sẵn để tải.
   - Pull request cũng chạy phần test của CI.
3. Theo dõi kết quả trên tab Actions của GitHub (hoặc `gh run watch` nếu có GitHub CLI), đọc log khi đỏ và sửa theo log CI.
4. Chỉ báo cáo "test pass" khi CI trên GitHub đã xanh. Chưa có kết quả CI thì nói rõ là chưa kiểm chứng được, không suy đoán thay.

Lý do: máy cá nhân chạy test nặng và chậm, trong khi CI có sẵn cache Cargo cùng cấu hình Windows/MSVC đúng với bản phát hành.
