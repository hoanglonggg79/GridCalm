# GridCalm — Tài liệu thiết kế & chuẩn kỹ thuật

> **Trạng thái:** Draft v0.5 — Phase 5 hoàn tất: ẩn console release (`windows_subsystem = "windows"`), `icon.ico` đa kích thước (16/32/48/64/128/256, nguồn `grid.png`) nhúng qua `build.rs` + `winresource`, workflow đóng gói `release.yml` xuất `GridCalm-v*-win-x64.zip`, `README.md` đầy đủ; toàn bộ font + `vi.toml` + SFX đã nhúng sẵn trong 1 file `.exe`
> **Ngày tạo:** 2026-12-22 · **Cập nhật:** 2026-12-23 · **Nền tảng:** Windows PC · chuột + bàn phím
> **Stack:** Rust + Bevy (2D) · workspace `gridcalm-core` (thuần Rust) + `gridcalm-app` (Bevy)
> **Phạm vi v1:** GridCalm · chỉ Classic, không Undo, UI tiếng Việt (D-015, D-017…D-019)

Đây là **nguồn sự thật duy nhất (SSOT)** cho phạm vi, luật chơi, kiến trúc và quy ước của dự án. Code, test và mọi trao đổi kỹ thuật đều đối chiếu về tài liệu này. Khi một quyết định thay đổi: sửa trực tiếp mục liên quan **và** ghi thêm một dòng vào Phụ lục A (Decision Log).

**Quy ước trạng thái:** `[CHỐT]` đã thống nhất · `[ĐỀ XUẤT]` mặc định của tài liệu, làm theo nếu không phản đối · `[CẦN QUYẾT]` phải chốt trước khi bắt đầu phần liên quan.

---

## Mục lục

- [0. Cách đọc tài liệu](#0-cách-đọc-tài-liệu)
- [1. Tầm nhìn & phạm vi](#1-tầm-nhìn--phạm-vi)
- [2. Luật chơi chuẩn hoá](#2-luật-chơi-chuẩn-hoá)
- [3. Kiến trúc kỹ thuật](#3-kiến-trúc-kỹ-thuật)
- [4. Kế hoạch triển khai (Roadmap)](#4-kế-hoạch-triển-khai-roadmap)
- [5. Câu hỏi mở & quyết định cần chốt](#5-câu-hỏi-mở--quyết-định-cần-chốt)
- [6. Rủi ro & giảm thiểu](#6-rủi-ro--giảm-thiểu)
- [Phụ lục A — Decision Log](#phụ-lục-a--decision-log)
- [Phụ lục B — Thuật ngữ](#phụ-lục-b--thuật-ngữ)
- [Phụ lục C — Tham khảo](#phụ-lục-c--tham-khảo)

---

## 0. Cách đọc tài liệu

- **Người mới vào dự án:** đọc §1 → §2 → §4, sau đó §3 khi bắt tay vào code. Mã định danh: `D-xxx` (quyết định), `Qxx` (câu hỏi mở), `R-x` (rủi ro).
- **Luật chơi & công thức điểm** nằm ở §2 và là hợp đồng cho `gridcalm-core`. Thay đổi cân bằng chỉ sửa bảng hằng số trong `core`, kèm cập nhật test và tài liệu này.
- Khi tài liệu và code lệch nhau: **tài liệu là chuẩn** cho tới khi tài liệu được cập nhật (hoặc ngược lại — nhưng phải sửa một trong hai ngay trong cùng PR/commit).
- Mọi con số cân bằng (điểm, trọng số sinh khối, ngưỡng tier, tolerance snap) đều là **giá trị khởi điểm để playtest**, tập trung một chỗ trong `core`, không rải rác trong hệ thống Bevy.

---

## 1. Tầm nhìn & phạm vi

### 1.1 Tóm tắt

GridCalm là game puzzle xếp khối 8×8 lấy cảm hứng từ **Block Blast**, được thiết kế lại cho **PC (Windows)**: thao tác chuột chính xác, bàn phím đầy đủ, hiển thị sắc nét trên mọi DPI, không quảng cáo, không mạng, khởi động tức thì. Định hướng cảm xúc: **thư giãn nhưng vẫn "đã tay"** — tên "Calm" gợi ý trải nghiệm nhẹ nhàng, dễ chịu cạnh cửa sổ làm việc.

### 1.2 Trụ cột thiết kế (Pillars)

1. **Game feel chuẩn PC** — khối nằm đúng nơi người chơi chỉ, ghost preview + highlight dòng sắp xoá, phản hồi tức thì.
2. **Công bằng & minh bạch** — spawner có kiểm soát theo giai đoạn, không có "batch chết" vô lý ở đầu ván; mọi luật đều dự đoán được.
3. **Nhẹ & sạch** — 1 file `.exe` + asset nhúng, không telemetry, không mạng, khởi động dưới 1 giây, RAM thấp.
4. **Thư giãn & dễ chịu** — nhịp chơi calm, màu dịu, âm thanh tiết chế, không quảng cáo; chiều sâu đến từ combo, spawner công bằng và cảm giác thao tác (các mode phụ như Zen để sau v1).

### 1.3 Trong phạm vi v1 `[CHỐT: Q3, Q4, Q5, Q6]`

- Bàn 8×8, tray 3 mảnh, xoá hàng/cột đồng thời, combo streak, điểm & high score.
- **Chế độ duy nhất: Classic (Endless).** Zen, Daily Seed, Score Attack, theme phụ, Hold… để **sau v1** (icebox — xem §4).
- Điều khiển: kéo-thả chuột, click-chọn/click-đặt, phím `1/2/3`, `Esc`/chuột phải, `R` (chơi lại), `P`/`Esc` (pause), `F11` (fullscreen). **Không Undo.**
- Lưu `settings.json` + `scores.json` vào `%APPDATA%\GridCalm\`.
- **UI tiếng Việt**: chuỗi nằm trong `vi.toml` nhúng sẵn và đi qua `t(key)`; loader động `.\languages\*.toml` đã có hạ tầng chuẩn bị nhưng làm sau v1 (§3.17).
- Hình ảnh: khối màu phẳng + bo góc procedural (không asset ảnh cho gạch), một palette mặc định.
- Âm thanh: SFX placeholder tổng hợp bằng code; thay dần bằng asset CC0/tự làm đặt trong `assets/sounds/` khi có.
- Đóng gói Windows x64: icon `.ico`, ẩn console, 1 file `.exe`/zip chạy được.

### 1.4 Ngoài phạm vi (Non-goals v1)

- Online leaderboard, tài khoản, cloud save, multiplayer; mobile/web/console (core thuần Rust để mở cửa về sau); ads, IAP, năng lượng, hồi sinh bằng quảng cáo.
- Xoay/lật mảnh, trọng lực, vật lý; modding, workshop, achievements hệ thống.
- Hold mảnh, Undo, cùng Zen / Daily Seed / Score Attack, theme phụ, đa ngôn ngữ runtime (icebox sau v1 — §4).
- Sao chép tên, logo, nhân vật, âm thanh, asset của Block Blast hay bất kỳ bản clone nào. **Luật chơi** không được bảo hộ bản quyền, nhưng **tên/logo/asset/trade dress** thì có — dùng tên riêng (GridCalm), asset tự làm hoặc có giấy phép rõ ràng (CC0/OFL).

---

## 2. Luật chơi chuẩn hoá

> Mọi luật dưới đây là **hợp đồng** cho `gridcalm-core`. Nếu muốn đổi, sửa ở đây trước, rồi sửa code + test.

### 2.1 Bàn cờ, toạ độ, mảnh

- Bàn `8×8`. `x ∈ [0,7]` trái → phải, `y ∈ [0,7]` trên → dưới. Bit index `i = y*8 + x` (bit 0 = góc trên-trái).
- Mảnh (piece) = hình dạng (`PieceShape`) + màu (`ColorId`, bảng màu 7 màu, `0` dành cho ô trống).
- Mảnh không xoay, không lật, không rơi; đặt vào ô trống bất kỳ nếu toàn bộ ô của mảnh nằm trong bàn và không trùng khối đã có.
- Tray có 3 slot cố định (`slot 0,1,2`). Đặt hết cả 3 (tray rỗng) → sinh batch 3 mảnh mới. Slot đã đặt để trống cho tới lần refill.
- Kích thước mảnh: tối đa 9 ô; bounding box tối đa 5 ô theo một chiều (thanh `1×5`) hoặc `3×3` (vuông 9 ô).

**Catalog hình khối v1** `[ĐỀ XUẤT]` (SSOT là `crates/core/src/shapes.rs`):

| Nhóm | Id | Mô tả | Số ô | Bounding box | Số hướng |
|---|---|---|---|---|---|
| 1 ô | `I1` | chấm | 1 | 1×1 | 1 |
| 2 ô | `I2H`, `I2V` | thanh 2 | 2 | 2×1 / 1×2 | 1 + 1 |
| 3 ô | `I3H`, `I3V` | thanh 3 | 3 | 3×1 / 1×3 | 1 + 1 |
| 3 ô | `Corner3` | góc vuông (2×2 thiếu 1 ô) | 3 | 2×2 | 4 |
| 4 ô | `I4H`, `I4V` | thanh 4 | 4 | 4×1 / 1×4 | 1 + 1 |
| 4 ô | `O4` | vuông 2×2 | 4 | 2×2 | 1 |
| 4 ô | `L4`, `J4` | chữ L (3+1 chân) | 4 | 3×2 / 2×3 | 4 + 4 |
| 4 ô | `T4` | chữ T | 4 | 3×2 / 2×3 | 4 |
| 4 ô | `S4`, `Z4` | zigzag | 4 | 3×2 / 2×3 | 2 + 2 |
| 5 ô | `I5H`, `I5V` | thanh 5 | 5 | 5×1 / 1×5 | 1 + 1 |
| 5 ô | `Corner5` | góc lớn chữ L (3×3) | 5 | 3×3 | 4 |
| 6 ô | `Rect6H`, `Rect6V` | chữ nhật 2×3 | 6 | 3×2 / 2×3 | 1 + 1 |
| 9 ô | `O9` | vuông 3×3 | 9 | 3×3 | 1 |

### 2.2 Đặt mảnh & xoá dòng `[CHỐT: xoá đồng thời]`

Thuật toán `place_and_clear` là **bất biến**, không được viết lại tuỳ tiện:

1. Kiểm tra `can_place` (trong bàn + không trùng). Sai → `Err`, không thay đổi gì.
2. Ghi mảnh vào bàn (bitboard + màu).
3. Trên **cùng một trạng thái bàn cờ sau khi đặt**, quét **tất cả** hàng đầy (`rows: u8`) và **tất cả** cột đầy (`cols: u8`).
4. Vùng xoá = hợp bitmask của các hàng đó và các cột đó → xoá **một lần** cả hợp (ô giao nhau được tính cho cả hai phía).
5. Số dòng tính điểm `L = popcount(rows) + popcount(cols)`. Nếu xoá `r` hàng và `c` cột thì số ô bị xoá là `8r + 8c − r·c`.

> **Cấm:** xoá hàng trước rồi mới quét cột — sẽ làm mất ô giao nhau khiến cột đầy "biến mất". Test hồi quy bắt buộc: đặt 1 mảnh làm đầy đồng thời 1 hàng + 1 cột → `rows=1, cols=1, L=2`, 15 ô bị xoá.

### 2.3 Tray & điều kiện Game Over `[CHỐT: kiểm tra sau clear + refill]`

Thứ tự xử lý một nước đi:

1. Đặt mảnh vào slot → cập nhật bàn → xoá dòng → tính điểm/combo.
2. Nếu tray rỗng → sinh batch mới (3 mảnh) ngay lập tức (dùng spawner, xem §3.9).
3. **Sau đó** mới kiểm tra Game Over: `!any_move_available()` — không còn mảnh nào trong tray đặt vừa vào bất kỳ đâu trên bàn hiện tại.
4. Chỉ có **một** hàm `any_move_available()` trong `core`; mọi tầng khác gọi lại hàm này, không tự viết điều kiện riêng.

- Game Over không bao giờ được báo giữa chừng trước khi xoá dòng / refill.
- (Ghi chú cho sau v1 — Zen Mode: bỏ Game Over; khi `!any_move_available()` → tự động dọn bàn, không cộng điểm cho lần dọn đó rồi tiếp tục. V1 không làm.)

### 2.4 Điểm số & Combo `[ĐỀ XUẤT — chốt số khi playtest]`

Tất cả hằng số nằm trong `crates/core/src/scoring.rs`; tính bằng **số nguyên**, không dấu phẩy động.

**a) Điểm đặt mảnh:** `+1` cho mỗi ô của mảnh (không nhân combo).

**b) Điểm xoá dòng:** phụ thuộc số dòng xoá đồng thời `L` (phi tuyến):

| `L` (số dòng cùng lúc) | 1 | 2 | 3 | 4 | ≥5 |
|---|---|---|---|---|---|
| `base(L)` | 100 | 300 | 600 | 1000 | `1500 + (L − 5) × 500` |

**c) Combo streak:**

- `combo` bắt đầu `0`. Mỗi lần đặt mảnh **có xoá ≥1 dòng**: `combo += 1`.
- `dry_placements` = số lần đặt liên tiếp không xoá dòng. Sau một lần xoá → `dry_placements = 0`. Mỗi lần đặt không xoá → `dry_placements += 1`; khi `dry_placements == 3` → `combo = 0`.
- Nói cách khác: **phải xoá dòng trong vòng tối đa 3 lượt đặt kế tiếp** kể từ lần xoá gần nhất để giữ chuỗi. Mốc "hết batch" **không** phải luật reset riêng.
- Hệ số combo: `mult(combo) = (4 + min(combo − 1, 8)) / 4` → combo 1 = ×1.0, combo 2 = ×1.25, …, combo 9+ = ×3.0 (tối đa).
- Điểm xoá dòng thực nhận: `base(L) × (4 + min(combo − 1, 8)) / 4` (chia nguyên, làm tròn xuống).
- Tổng điểm nước đi = điểm đặt mảnh + điểm xoá dòng.
- UI hiển thị `COMBO ×n` khi `combo ≥ 2` (floating text tăng theo combo). High score cập nhật khi `score > high_score` (lưu khi Game Over hoặc thoát); hiện "NEW BEST" khi vượt kỷ lục cũ trong ván.

### 2.5 Chế độ chơi `[CHỐT: Q3 — v1 chỉ Classic]`

- v1 chỉ có **Classic (Endless)**: luật §2.1–§2.4, có Game Over (§2.3), high score `classic_best` trong `scores.json`.
- Không có `GameMode`/màn chọn mode: `GameSession::new(seed: u64)` là đủ; thêm mode sau bằng enum + field, không phá API. Zen, Daily Seed, Score Attack… xem Icebox (§4).

### 2.6 Undo & Hold `[CHỐT: Q4 — không có trong v1]`

- **Không Undo, không Hold** ở v1: không snapshot, không phím `U`/`Ctrl+Z`, không nút UI, không event `UndoPerformed`; `GameSession` chỉ giữ trạng thái hiện tại. Nếu sau này thêm Undo/savegame/replay thì mới bổ sung snapshot (**kể cả RNG state**) và ghi Decision Log.
- RNG vẫn nhận seed ngẫu nhiên mỗi ván và vẫn deterministic theo seed — để test, mô phỏng spawner và mở đường cho Daily Seed/replay, không tốn thêm chi phí.

---

## 3. Kiến trúc kỹ thuật

### 3.1 Nguyên tắc

1. **`gridcalm-core` là crate thuần Rust, KHÔNG phụ thuộc Bevy** (kể cả dev-dependencies). Tách bằng workspace crate để trình biên dịch cưỡng chế, không chỉ bằng quy ước "để trong module riêng". Kiểm chứng bằng `cargo tree -p gridcalm-core`.
2. **Core quyết định tất cả luật** (đặt, xoá, điểm, combo, sinh khối, game over). App chỉ chuyển ý định người chơi thành lời gọi core, rồi vẽ lại theo kết quả.
3. **Core deterministic**: mọi yếu tố ngẫu nhiên đi qua một RNG có seed do core sở hữu (không dùng `thread_rng`). Cùng seed + cùng chuỗi nước đi ⇒ cùng kết quả. Nền tảng cho test, mô phỏng cân bằng spawner và các tính năng sau v1 (Daily Seed, replay).
4. **Một nguồn trạng thái**: `GameSession` là nguồn sự thật duy nhất khi đang chơi. Entity/sprite của Bevy chỉ là hình ảnh dẫn xuất, không bao giờ là nơi lưu luật.
5. **Giao tiếp qua event**: core bắn `MoveOutcome` → lớp Bevy phát event → VFX/Audio/UI nghe và phản ứng, không dính chặt vào nhau.
6. **Pin phiên bản Bevy** trong `Cargo.toml` + commit `Cargo.lock`. API Bevy thay đổi nhanh giữa các bản (tên feature, `Camera2d`/`Projection`, `viewport_to_world_2d` trả `Option` hay `Result`…): khi code phải đối chiếu đúng bản đã chốt, không dán snippet cũ từ ví dụ trên mạng.

### 3.2 Cấu trúc thư mục mục tiêu

```text
GridCalm/
├─ Cargo.toml · Cargo.lock      # workspace, dependencies, profile (commit lock)
├─ rust-toolchain.toml          # pin toolchain
├─ DESIGN.md
├─ README.md                   # giới thiệu, cách chạy/build (Phase 5)
└─ crates/
   ├─ core/                    # gridcalm-core — KHÔNG có bevy
   │  └─ src/
   │     ├─ lib.rs
   │     ├─ grid.rs            # Grid (u64 + màu), ClearSet, quét/xoá dòng
   │     ├─ shapes.rs          # PieceShape, catalog, can_place/mask_at
   │     ├─ piece.rs           # Piece (shape + color), Tray
   │     ├─ scoring.rs         # hằng số + hàm điểm/combo thuần
   │     ├─ spawner.rs         # weighted bag, lookahead, tier, RNG
   │     ├─ rng.rs             # wrapper RNG seedable (Clone)
   │     ├─ session.rs         # GameSession: new, place, preview, any_move_available
   │     ├─ geom.rs            # resolve_drop_origin...
   │     └─ save.rs            # schema Settings/Scores (serde), không đụng filesystem
   └─ app/                     # gridcalm-app — Bevy
      ├─ Cargo.toml · build.rs # build.rs: nhúng icon .ico (Windows, release)
      ├─ assets/               # languages/vi.toml · fonts/ · sounds/ · icon.ico (+ LICENSE)
      └─ src/                  # main · states · theme · core_bridge · board · tray · input ·
                               # ghost · vfx · audio · ui · persistence · i18n (xem §3.5)
```

### 3.3 Biểu diễn bàn cờ: `u64` bitboard + mảng màu

Bitboard `u64` chỉ trả lời "ô có khối hay không" — **không chứa màu**. `Grid` giữ thêm mảng màu song song với bất biến:

```rust
pub struct Grid {
    occupied: u64,      // bit i = y*8 + x (y=0 là hàng trên); 1 = có khối
    colors: [u8; 64],   // 0 = trống, 1..=7 = màu
    // BẤT BIẾN: colors[i] != 0  <=>  bit i của occupied == 1
}
pub struct ClearSet { pub rows: u8, pub cols: u8 } // bit y / bit x
```

- `Grid::lines_to_clear()` **bắt buộc** quét hàng + cột trên **cùng một** `occupied` (trước khi xoá gì); `ClearSet::mask()` trả hợp bitmask, ô giao nhau chỉ tính 1 bit.
- `colors` dùng `u8` (0 = trống) thay vì `Option<ColorId>`: gọn, `Copy`, dễ serialize; bất biến kiểm bằng `debug_assert!` sau mỗi thao tác và bằng test.
- `y = 0` là hàng **trên cùng** cho khớp trực giác mảng/màn hình; đổi chiều khi vẽ (nếu cần) ở tầng app, không đổi trong core.
- Mọi thao tác tiền cảnh (ghost, highlight) dùng bitmask `u64`, **không cấp phát `Vec`** mỗi frame.

**Bẫy tràn hàng (wrap-around):** dịch bit ngang trên `u64` chảy từ cột 7 hàng `y` sang cột 0 hàng `y+1`. Vì vậy **không** kiểm tra va chạm bằng cách dịch cả mảng bit; kiểm tra theo từng hàng của mảnh sau khi đã chặn biên:

```rust
// PieceShape { w, h, rows: [u8; 5], cells } — rows[ry] bit rx = ô (rx, ry) thuộc mảnh
pub fn can_place(&self, occ: u64, x: u32, y: u32) -> bool {
    if x + self.w as u32 > 8 || y + self.h as u32 > 8 { return false; }
    (0..self.h as usize).all(|ry| {
        // x + w <= 8 đã đảm bảo bit không tràn sang hàng kế tiếp
        let mask = (self.rows[ry] as u64) << (x + (y + ry as u32) * 8);
        mask & occ == 0
    })
}
```

### 3.4 API lõi (hợp đồng dự kiến)

```rust
// crates/core/src/session.rs (trích — tên field/hàm có thể tinh chỉnh, ngữ nghĩa thì không)
pub struct GameSession { /* grid, tray, score, combo, dry_placements, spawner, status */ }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MoveError { SlotEmpty, OutOfBounds, Collision, GameOver }

#[derive(Clone, Copy, Debug, Default)]
pub struct ClearPreview { pub lines: ClearSet, pub cells_mask: u64 } // cho ghost highlight

pub struct MoveOutcome {
    pub slot: usize,
    pub placed: [(u8, u8); 9], pub placed_count: u8,   // ô đã đặt + màu để vẽ
    pub lines: ClearSet, pub cells_cleared: u64,        // hàng/cột + bitmask ô bị xoá
    pub points_placed: u32, pub points_cleared: u32,
    pub combo: u32, pub combo_multiplier_quarter: u32, // 4..=12 (×1.0..×3.0), tránh float
    pub combo_broken: bool, pub tray_refilled: bool, pub game_over: bool,
}

impl GameSession {
    pub fn new(seed: u64) -> Self;              // v1 chỉ Classic; không GameMode, không Undo
    pub fn can_place(&self, slot: usize, x: u32, y: u32) -> bool;
    pub fn preview(&self, slot: usize, x: u32, y: u32) -> Option<ClearPreview>; // None nếu không đặt được
    pub fn place(&mut self, slot: usize, x: u32, y: u32) -> Result<MoveOutcome, MoveError>;
    pub fn any_move_available(&self) -> bool;   // nguồn duy nhất cho game-over
    pub fn score(&self) -> u32;
    pub fn visibility(&self) -> BoardView;      // hoặc truy cập read-only grid/tray cho tầng vẽ
}
```

- App **không** tự tính điểm/xoá dòng/game over; mọi thứ đọc từ `MoveOutcome` và `GameSession`.
- `MoveOutcome` chỉ cấp phát khi thực sự đặt mảnh; `preview()` mỗi frame thì `Copy`, không cấp phát.

### 3.5 Plugin & luồng dữ liệu Bevy

**AppState:** `Loading → Menu → Playing ⇄ Paused → GameOver` (dùng `OnEnter`/`OnExit` để spawn/despawn UI; cách viết state tuỳ phiên bản Bevy đã pin — `States`, `SubStates`…).

**Luồng một nước đi:**

```text
Chuột/phím
  → DragDropPlugin: cập nhật held piece, tính ô đích (core::geom + core::shapes::can_place)
  → phát PlaceIntent { slot, x, y } (chỉ khi thả/click hợp lệ)
  → CorePlugin: session.place(...) → MoveOutcome
       → cập nhật tài nguyên SessionRes
       → phát event: PiecePlaced, LinesCleared, ComboUpdated, ScoreChanged,
                     TrayRefilled, GameOver
  → BoardPlugin / TrayPlugin / GhostPlugin: đồng bộ lại sprite từ event + trạng thái
  → VfxPlugin / AudioPlugin / UiPlugin / SavePlugin: nghe event, phản ứng độc lập
```

| Plugin | Trách nhiệm | Không được làm |
|---|---|---|
| `CorePlugin` | Bọc `GameSession`; nhận `PlaceIntent`/`RestartIntent`; gọi core; phát event | Không đụng sprite, âm thanh, cửa sổ |
| `BoardPlugin` | 64 sprite ô (màu/tắt), sprite flash cho ô vừa xoá, highlight hàng/cột | Không quyết định luật, không giữ bàn cờ dạng logic |
| `TrayPlugin` | 3 slot, hiển thị mảnh + màu, animation rút/nhấc nhẹ, vị trí để hit-test | Không tự xoá slot khi đặt (nghe `PiecePlaced`) |
| `DragDropPlugin` (`input.rs`) | Chuột/phím → trạng thái cầm mảnh → `PlaceIntent`; phím tắt; pause/cancel | Không ghi trực tiếp vào `GameSession` |
| `GhostPlugin` | Ghost mờ tại ô đích + highlight dòng/cột sẽ xoá (dùng `session.preview`) | Không cấp phát mỗi frame |
| `VfxPlugin` | Tween nảy, flash, mảnh vỡ (pool), floating text, screen shake nhẹ | Không sửa trạng thái logic |
| `AudioPlugin` | SFX đặt/xoá/combo (pitch tăng theo combo), music, volume, duck khi mất focus | Không chặn logic |
| `UiPlugin` | HUD điểm/combo, menu, pause, game over, settings; mọi chuỗi hiển thị qua `Localization::t(key)` | Không chứa luật chơi, không hard-code chuỗi hiển thị |
| `SavePlugin` | Load/save settings + scores vào `%APPDATA%`, atomic, debounce | Không ghi file mỗi frame |

**Event gameplay:** `PiecePlaced`, `LinesCleared`, `ComboUpdated`, `ScoreChanged`, `TrayRefilled`, `GameOver` (payload lấy từ `MoveOutcome`). Event nội bộ UI (chọn nút, đổi setting…) có thể dùng Observer nếu bản Bevy đã pin hỗ trợ tốt; event gameplay broadcast dùng `Event` + `EventReader` là đủ và dễ test.

### 3.6 Toạ độ, layout, DPI & resize

- **Không gian ảo cố định:** thiết kế trên canvas logic `1080×1350` (tỉ lệ 4:5), gốc toạ độ ở tâm bàn cờ/tâm canvas. Board `8×96 = 768` đơn vị, căn giữa theo chiều ngang; tray + HUD bố trí trong phần còn lại.
- **Camera:** dùng `OrthographicProjection` với `ScalingMode::AutoMin { min_width: 1080.0, min_height: 1350.0 }` trên camera 2D. Bevy tự scale theo cửa sổ logic → không cần tự tính lại `tile_size` khi `WindowResized`, không méo, không cắt; DPI 125%/150%/200% và 4K được Bevy xử lý qua logical pixels/scale factor. (Tên component `Camera2d`/`Projection` tuỳ phiên bản Bevy — đối chiếu khi code.)
- **Màn hình rộng (16:9):** phần dư hai bên là chỗ đặt HUD (điểm, kỷ lục, nút Pause/Menu); màn hình hẹp/cao thì HUD gọn phía trên. Layout responsive theo bề rộng khả dụng (kiểm tra qua `Camera::logical_viewport_size()`), không hard-code vị trí theo pixel cửa sổ.
- **Chuyển toạ độ chuột:** `viewport_to_world_2d(camera_transform, cursor_pos)` → world → toạ độ ô: `tile = (world − board_origin) / TILE_SIZE + (8.0, 8.0)` (Float, có thể ngoài `[0,8]`). Lưu ý chữ ký hàm trả `Option`/`Result` tuỳ phiên bản Bevy.
- **Sắc nét:** với khối bo góc kiểu vector: sinh texture bo góc một lần lúc khởi động ở độ phân giải cao (hoặc dùng shader SDF) thay vì phóng to ảnh nhỏ; nếu chọn pixel art thì `ImagePlugin::default_nearest()`. Chọn một hướng và ghi vào `theme.rs`.
- **Cửa sổ:** mặc định `Windowed` `1280×720` (landscape vừa màn hình PC), min size `800×450`; **không khóa tỉ lệ khung hình** — không ép 16:9 hay 9:16, resize tự do và `AutoMin` thích nghi mọi tỉ lệ (16:10, 21:9, 4:3, cửa sổ nhỏ); `F11` toggle `BorderlessFullscreen` ↔ `Windowed`; lưu kích thước + trạng thái fullscreen vào settings. File settings cũ còn đúng cặp mặc định dọc `900×1000` được nâng lên `1280×720` khi nạp (giữ các field khác); kích thước tự chỉnh giữ nguyên.

### 3.7 Mô hình input (chuột + bàn phím)

Hai kiểu thao tác **cùng tồn tại, không cần chế độ riêng**:

**Trạng thái cầm mảnh:** `Idle` → `Held { slot, anchor, drag_origin, moved }` → (`Placed` | `Idle`).

- **Bắt đầu:** nhấn chuột trái lên mảnh trong tray (slot còn mảnh) → `Held`. `anchor` = vị trí ô (theo đơn vị ô, có thể lẻ) của mảnh dưới con trỏ **tại lúc nhấn** — tức giữ nguyên offset ô đã bấm. Với mảnh bất đối xứng (chữ L, T…), ô người chơi bấm sẽ nằm nguyên dưới con trỏ → không bị "nhảy" khi cầm.
- **Đang cầm:** mảnh vẽ đúng dưới con trỏ, **không có offset kiểu ngón tay** của bản mobile.
- **Thả chuột (mouse up):**
  - Nếu con trỏ đang ở vị trí đặt hợp lệ → `PlaceIntent` (đặt ngay).
  - Nếu chuột **chưa di chuyển** kể từ lúc nhấn (click thuần, ngưỡng ~`6 px` logic) → chuyển sang trạng thái **click-to-pick đã khóa**: mảnh vẫn dính con trỏ; **click trái lần nữa** ở vị trí hợp lệ để đặt; click vào chỗ không hợp lệ thì giữ nguyên (không đặt, không mất mảnh).
  - Nếu đã kéo mà thả ở vị trí không hợp lệ → mảnh trở về tray (không phạt).
- **Chọn bằng phím `1/2/3`:** cầm mảnh ở slot tương ứng; khi cầm kiểu này (không có điểm nhấn ban đầu), `anchor` = **tâm bounding box của mảnh** (`(w−1)/2, (h−1)/2` theo đơn vị ô) → mảnh căn giữa dưới con trỏ.
- **Hủy:** `Esc` hoặc chuột phải khi đang cầm → mảnh về tray, về `Idle`. Khi không cầm mảnh: `Esc`/`P` = pause.
- **Phím khác:** `R` = chơi lại khi Game Over; `F11` fullscreen. **Không có phím Undo** (Q4).
- **Quy tắc xung đột:** `Esc` ưu tiên hủy cầm mảnh; chỉ khi `Idle` mới mở pause. Không xử lý input gameplay khi đang `Paused`/`GameOver` (trừ phím tắt tương ứng).

**Chống lỗi thả ở rìa — công thức snap (hàm thuần trong `core::geom`, có unit test):**

```text
origin_f = cursor_tile − anchor                 // vị trí góc trên-trái mảnh nếu căn đúng theo con trỏ
ix = round(origin_f.x)  → clamp vào [0, 8 − w]
iy = round(origin_f.y)  → clamp vào [0, 8 − h]
nếu |ix − origin_f.x| > 0.5 + SNAP_TOL  hoặc  |iy − origin_f.y| > 0.5 + SNAP_TOL  → Không hợp lệ
ngược lại → ứng viên (ix, iy); còn phải qua shape.can_place(occupied, ix, iy) (va chạm → Không hợp lệ)
```

- `SNAP_TOL` mặc định `0.4` ô (`[ĐỀ XUẤT]`, chỉnh khi playtest, khoảng 0.25–0.5): tạo vùng dung sai quanh mép bàn để thả hơi lố ra ngoài vẫn ăn, nhưng **không** tự né khối đã có (va chạm là không hợp lệ, tránh "aim assist" gây khó đoán).
- Cùng một hàm `resolve_drop_origin` được dùng cho cả hiển thị ghost và lúc thả → những gì người chơi thấy chính là những gì được đặt.

### 3.8 Ghost preview & highlight

- Khi đang cầm mảnh và con trỏ ở ô cho ra `session.preview(slot, x, y) = Some(p)`:
  - Vẽ **ghost**: các ô của mảnh tại vị trí đặt, cùng màu, alpha ~0.35 (hoặc viền sáng) — phân biệt rõ với khối thật.
  - **Highlight mọi hàng/cột sẽ bị xoá** (`p.lines`): phủ sáng nhẹ toàn bộ hàng/cột đó + có thể phát sáng nhẹ viền ô.
- Khi vị trí **không hợp lệ**: không vẽ ghost (hoặc ghost đỏ mờ ở vị trí ứng viên nếu trong bàn — chọn một kiểu, thống nhất toàn game `[ĐỀ XUẤT: ẩn ghost + viền đỏ nhẹ quanh ô đang trỏ nếu nằm trong bàn]`).

### 3.9 Spawner — thuật toán sinh khối

Đây là bài toán thiết kế khó nhất; tách làm 3 lớp độc lập, đều nằm trong `core::spawner`:

**a) RNG có seed:** `Spawner` sở hữu RNG (ví dụ `SmallRng`/`ChaCha8Rng` từ crate `rand`, hoặc một PRNG nhỏ tự viết — chốt khi khởi tạo). Ván thường truyền seed ngẫu nhiên từ OS; test/mô phỏng truyền seed cố định (khi làm Daily Seed sau v1, seed = hàm băm của `YYYYMMDD` ngày local). Trạng thái RNG `Clone` được (và `Serialize` nếu sau này cần savegame/undo).

**b) Weighted bag + luật chống bất công:** mỗi hướng của mỗi shape có "vé" (weight); rút 3 mảnh không hoàn lại (bag) hoặc rút theo weight rồi loại trùng. Ràng buộc cứng cho mọi batch `[ĐỀ XUẤT]`:

- Không có 3 mảnh giống hệt nhau (cùng shape + hướng); tối đa 2 mảnh cùng nhóm hình.
- Tối đa 1 mảnh `O9` và 1 mảnh ≥ 6 ô mỗi batch (mọi tier); batch đầu ván luôn "hiển nhiên đặt được" (không có mảnh ≥ 5 ô, bảo đảm solvable).
- Màu: gán ngẫu nhiên từ 7 màu, ưu tiên khác màu giữa các mảnh cùng batch (thẩm mỹ, không ảnh hưởng luật).

**c) Lookahead "đặt được cả 3 mảnh" (solvable):** kiểm tra xem có tồn tại **một chuỗi đặt tuần tự cả 3 mảnh** (thứ tự bất kỳ) trên bàn hiện tại không. Đây là điều kiện mạnh hơn "mỗi mảnh có chỗ đặt riêng lẻ" — phải dùng DFS/backtracking:

```text
solvable(occ, pieces[3]):
  dfs(occ, used_mask):
    nếu used_mask == 0b111 → true
    node_budget -= 1; nếu node_budget == 0 → dừng (coi như false, không treo game)
    với mỗi i chưa dùng, theo thứ tự cố định (deterministic):
      với mỗi (x, y) mà shape[i].can_place(occ, x, y), theo thứ tự hàng→cột:
        nếu dfs(occ | shape[i].mask_at(x, y), used_mask | (1 << i)) → true
    false
  return dfs(occ, 0)
```

- Chi phí thực tế rất nhỏ (bị cắt tỉa mạnh bởi biên + va chạm); `node_budget` (vd 20 000) chặn tuyệt đối trường hợp xấu, và chỉ chạy mỗi lần refill nên không ảnh hưởng frame rate. Sinh batch: rút ứng viên → nếu `!solvable` thì rút lại, tối đa `K` lần; sau đó **chấp nhận với xác suất `p_accept`** của tier (hoặc rơi xuống batch "ít nhất 1 mảnh đặt được ngay").

**d) Tier theo tiến trình (difficulty scaling)** `[ĐỀ XUẤT — tinh chỉnh bằng playtest]`:

| Tier | Điều kiện (điểm) | Bảo đảm solvable cả batch | `p_accept` khi hết lượt thử | Điều chỉnh weight |
|---|---|---|---|---|
| Warm-up | `0 – 1 000` | Có, thử tối đa 16 lần | 0 | `I1 ×2`; `Corner3 ×1.5`; **cấm** `I5`, `Corner5`, `Rect6`, `O9` |
| Standard | `1 000 – 10 000` | Có, thử tối đa 4 lần | 0.10 | weight gốc |
| Pressure | `> 10 000` | Không bảo đảm (thử 2 lần) | 0.45 | `I1 ×0.5`; `O9 ×2` |

**e) Bảng weight gốc (số "vé" cho mỗi hướng, Tier Standard)** `[ĐỀ XUẤT]`:

| Shape (mỗi hướng) | Vé | Shape (mỗi hướng) | Vé |
|---|---|---|---|
| `I1` | 4 | `I4H`, `I4V` | 3 |
| `I2H`, `I2V` | 6 | `O4` | 5 |
| `I3H`, `I3V` | 5 | `L4`, `J4`, `T4`, `S4`, `Z4` | 2 |
| `Corner3` | 4 | `I5H`, `I5V`, `Corner5` | 2 |
| | | `Rect6H`, `Rect6V` | 2 |
| | | `O9` | 1 |

- Tổng "vé" một lần rút ≈ 102; tỉ lệ nhóm nhỏ/trung bình/lớn có thể chỉnh bằng hệ số nhóm thay vì sửa từng dòng.
- **Chống lặp:** bag ảo — giảm 50% weight của shape vừa xuất hiện ở batch trước (trừ `I1`), reset mỗi 3 batch; hoặc weighted bag không hoàn lại theo nhóm. Chọn cách đơn giản nhất khi code, miễn test được.
- **Deterministic:** cùng seed + cùng chuỗi `place` ⇒ cùng chuỗi batch. Test bắt buộc.
- **Hiệu chỉnh bằng mô phỏng (nice-to-have Phase 3):** bot tham lam chạy headless hàng nghìn ván với từng cấu hình tier/weight, đo phân phối điểm & tỉ lệ thua ở batch thứ N; chỉnh bảng trên cơ sở số liệu, không chỉ cảm giác.

### 3.11 Lưu trữ (Save) & Settings

- **Đường dẫn:** crate `directories` (hoặc `dirs`): `ProjectDirs::from("", "", "GridCalm").data_dir()` → `%APPDATA%\GridCalm\` trên Windows. **Không bao giờ** ghi cạnh `.exe` (lỗi quyền trong `C:\Program Files`).
- **File (JSON, có `version` + `#[serde(default)]`):** `settings.json` (volume, fullscreen, kích thước cửa sổ, tuỳ chọn; field `language`/`theme` thêm sau v1), `scores.json` (`{ "version": 1, "classic_best": 0, "stats": { "games_played": 0, "best_combo": 0, "total_lines": 0 } }`), `savegame.json` (sau v1 — Q8). `daily` chỉ giữ ~60 ngày gần nhất.
- **Ghi atomic:** ghi `<file>.tmp` → `fs::rename` đè file thật (nguyên tử trong cùng volume trên Windows), tránh file dở khi crash.
- **Chống lỗi:** parse lỗi/version lạ → đổi tên thành `<file>.bak` (giữ một bản), dùng mặc định, log cảnh báo; **không bao giờ panic vì file save**.
- **Thời điểm ghi:** debounce ~0.5 s sau khi settings đổi; ghi scores khi Game Over (nếu high score đổi) hoặc `AppExit`. Không ghi mỗi frame.

### 3.12 Cargo, profile & tốc độ biên dịch

```toml
# Cargo.toml (workspace) — phiên bản dependency chốt bằng `cargo add` ở Phase 0 (Q2)
[workspace]
members = ["crates/core", "crates/app"]
resolver = "2"

[workspace.package]
edition = "2024"            # theo toolchain đã pin trong rust-toolchain.toml
version = "0.1.0"

[workspace.dependencies]
bevy = { version = "0.20.1", default-features = false, features = ["2d", "ui", "audio", "wav"] }
# serde / serde_json: thêm ở Phase 3 khi có core::save

[profile.dev]
opt-level = 1
debug = "line-tables-only"   # link nhanh hơn, vẫn đủ backtrace

[profile.dev.package."*"]
opt-level = 3                # dependency (kể cả Bevy) luôn tối ưu để chạy mượt khi dev

[profile.release]
opt-level = 3
lto = "thin"
codegen-units = 1
panic = "abort"
strip = true
```

```toml
# crates/app/Cargo.toml (trích)
[features]
default = []
dev = ["bevy/dynamic_linking"]   # CHỈ bật khi dev; release build không bật feature này
```

- **Dev nhanh:** `cargo run -p gridcalm-app --features dev` — `dynamic_linking` giúp link lại rất nhanh; bản thân Bevy vẫn được build `opt-level = 3`, code của mình `opt-level = 1`.
- **Release gọn:** `cargo build --release -p gridcalm-app` (không có `dev` ⇒ không kéo theo `bevy_dylib` DLL, ra 1 file `.exe`). **Tuyệt đối** không bật `dynamic_linking` trong `[dependencies]` mặc định.
- **Feature tối thiểu:** tắt 3D/PBR/gltf/âm thanh không dùng… để giảm thời gian build và kích thước; đổi lại phải đối chiếu tên feature theo bản Bevy đã pin (và bật lại ngay nếu thiếu feature làm mất chức năng, ví dụ decode định dạng âm thanh đang dùng).
- **Linker nhanh (tuỳ chọn, đo trước khi áp dụng):** `lld`/`rust-lld` cho target `x86_64-pc-windows-msvc`; nếu không cải thiện rõ rệt thì bỏ qua, đừng thêm phức tạp.
- **`cargo test`:** core chạy độc lập, không cần GPU/cửa sổ: `cargo test -p gridcalm-core`.

### 3.13 Hiệu năng, animation & asset

- **Không dùng `FixedUpdate` cho gameplay hay hiệu ứng.** Gameplay thuần sự kiện (không physics); animation dùng `time.delta_secs()` để mượt như nhau trên 60/144/240 Hz.
- **Entity & hiệu ứng:** bàn cờ = 64 sprite cố định (đổi màu/độ hiện), tray = tối đa 3 nhóm sprite con, ghost = tối đa 9 sprite; **không spawn/despawn hàng loạt mỗi lần xoá dòng**. Mảnh vỡ/hạt dùng pool cố định (~128–256 entity) bật/tắt + tween; flash dòng xoá bằng sprite phủ mờ dần ~150 ms, logic xoá bàn vẫn tức thì.
- **Tween:** tự viết component nhỏ (`Tween { from, to, t, dur, ease }`) + hệ thống cập nhật; chỉ thêm crate ngoài nếu thật sự cần và tương thích bản Bevy đã pin. Screen shake cực nhẹ, tắt được trong settings.
- **Âm thanh `[CHỐT: Q6]`:** SFX ngắn (đặt, xoá, combo, game over, click UI), pitch tăng theo combo (chỉnh `speed` của `AudioSink`). Giai đoạn đầu **tổng hợp bằng code** (sin/click) làm placeholder; khi có asset CC0/tự làm thì thả vào `assets/sounds/`, ghi nguồn/license và đổi nguồn phát trong `audio.rs` — logic game không đổi. Nhạc nền: sau v1.
- **Mất focus (alt-tab):** bắt event `WindowFocused`; v1 tự pause khi mất focus (mặc định bật).
- **Mục tiêu cảm nhận:** khởi động tới Menu < 1 s, RAM < 150 MB, không giật khi xoá nhiều dòng/particle. Texture bo góc sinh procedural lúc khởi động; chỉ font + âm thanh + icon là asset thật.

### 3.14 Chiến lược asset & font tiếng Việt

- **Font:** Bevy không ship đủ glyph tiếng Việt. Chọn font phủ Latin Extended Additional (U+1EA0–U+1EF9) + dấu kết hợp, giấy phép OFL/Apache — vd **Be Vietnam Pro** hoặc **Noto Sans** (`.ttf/.otf` + LICENSE vào `assets/fonts/`). **Kiểm tra sớm ở Phase 2** bằng chuỗi thử: "Đặt khối, xoá dòng, kỷ lục, thử thách, ẮẰẲẴẶ ỐỒỔỖỘ ỰỨỬỮỰ". Chỉ dùng 1 font family (vài weight nếu cần) để nhẹ file.
- **Âm thanh:** WAV/OGG ngắn, CC0 hoặc tự tổng hợp; ghi nguồn vào `assets/sounds/LICENSE.md`.
- **Nhúng asset (Phase 5):** chuyển font/âm thanh/icon sang `include_bytes!` (hoặc crate nhúng tương thích bản Bevy) để release ra **1 file `.exe`** không cần thư mục `assets/`; giai đoạn dev vẫn đọc từ `crates/app/assets/`.
- **Icon:** `assets/icon.ico` (16/32/48/256 px) nhúng vào `.exe` bằng `winresource` trong `build.rs` (chỉ Windows; có thể gate theo release) + set icon cửa sổ lúc runtime.
- **Biểu tượng UI — nghiêm cấm emoji Unicode `[CHỐT]`:** mọi bề mặt hiển thị (nút bấm, menu, HUD, overlay, floating text, thông báo) **không được dùng emoji/pictogram Unicode** (kể cả khi nhúng trong chuỗi `vi.toml` — `t(key)` không phải ngoại lệ). Lý do: font nhúng Be Vietnam Pro không phủ glyph emoji ⇒ lỗi ô vuông/trống; emoji còn render khác nhau theo máy (font màu hệ thống, sắc đơn sắc) và phá vỡ đường sprite sắc nét theo DPI của §3.6 — trông thiếu chuyên nghiệp. Chỉ được dùng: (1) **SVG pack nhúng local** (vd Lucide Icons hoặc bộ SVG tự chọn có license rõ ràng, chép file vào `crates/app/assets/icons/` + ghi LICENSE/nguồn, render thành sprite/image); hoặc (2) **biểu tượng tự thiết kế đặc thù bằng code** (vẽ procedural bằng sprite/mesh/texture trong `theme.rs`, vd tam giác Play, hai vạch Pause vẽ từ hình chữ nhật) theo palette + kích thước thống nhất của game. Dấu câu/glyph typographic thường (`×`, `·`, `—`, …) không phải emoji nhưng vẫn phải thuộc vùng phủ của font nhúng mới được dùng; hình khối Unicode (▶, ★…) coi như emoji — không dùng trừ khi đã kiểm chứng glyph trong font. Khi cần icon mới thì thêm SVG/procedural vào `assets/icons/` (hoặc `theme.rs`), tuyệt đối không chèn ký tự emoji vào chuỗi UI.

### 3.15 Kiểm thử & chất lượng

**Unit test cho `gridcalm-core` (bắt buộc, không cần cửa sổ):**

| Nhóm | Ca kiểm thử |
|---|---|
| Đặt mảnh | hợp lệ; trùng khối; vượt biên từng phía; mảnh 1×5/5×1 sát biên; **hồi quy wrap-around** (ô cột 7 không đụng cột 0 hàng kế) |
| Xoá dòng | 1 hàng; 1 cột; 2 hàng; 2 cột; **1 hàng + 1 cột giao nhau cùng lúc** (`rows=1, cols=1`, 15 ô, `L=2`); nhiều hàng + nhiều cột; bàn đầy → xoá hết; **hồi quy "hàng xoá trước che cột"** |
| Bất biến | sau thao tác bất kỳ: `colors[i] != 0 ⇔ bit i = 1`; sau `place_and_clear` không còn hàng/cột nào đầy |
| Tray, refill & Game Over | refill đúng lúc, slot đã đặt rỗng, `SlotEmpty`; Game Over chỉ bật sau clear + refill; còn 1 mảnh đặt được → chưa thua; batch mới toàn mảnh không đặt được → thua ngay |
| Điểm & combo | bảng `base(L)`; điểm đặt mảnh; combo tăng khi xoá; giữ chuỗi khi xoá ở lượt thứ 3; mất chuỗi khi 3 lượt không xoá; mốc multiplier tối đa; làm tròn xuống |
| Spawner | cùng seed ⇒ cùng chuỗi; luật batch (không 3 mảnh trùng, tối đa 1 `O9`…); Tier Warm-up luôn solvable khi bàn còn lời giải; `solvable()` đối chiếu brute-force trên bàn ngẫu nhiên nhỏ; tôn trọng `node_budget`; sinh batch trên bàn gần đầy không treo |
| Geom | `resolve_drop_origin`: trong bàn, lố mép trong/ngoài `SNAP_TOL`, clamp, làm tròn nửa ô |
| Save & i18n | Save: round-trip, field mới dùng default, version lạ không panic. i18n: `vi.toml` parse được, mọi khoá UI dùng trong code đều tồn tại, `t_fmt` đúng, khoá thiếu trả về chính khoá, không panic |

- **Property test (`proptest`, khuyến khích):** chuỗi thao tác ngẫu nhiên → bất biến màu/bitboard luôn đúng; tập dòng bị xoá bằng đúng tập hàng/cột đầy trước khi xoá; điểm không bao giờ giảm. **Mô phỏng headless (nice-to-have):** bot chơi hàng nghìn ván bằng core thuần để cân bằng spawner.
- **Test tầng app:** giữ mỏng; ưu tiên tách logic thuần (geom, mapping input → intent) ra core để test không cần Bevy. Có thể thêm 1 smoke test Bevy `MinimalPlugins` cho `CorePlugin` nếu rẻ.
- **QA thủ công (checklist mỗi phase):** DPI 100/125/150/200%; cửa sổ 16:9, 16:10, 21:9, cửa sổ nhỏ; 60/144 Hz; touchpad (click-to-place) không cần kéo; kéo lố mép; phím tắt; alt-tab khi đang phát nhạc; fullscreen toggle; save khi chạy từ thư mục chỉ đọc; khởi động lại vẫn còn high score/settings; **quét toàn bộ chuỗi UI không có emoji Unicode** (§3.14).
- **CI (GitHub Actions, `windows-latest`):** `cargo fmt --all --check`, `cargo clippy -p gridcalm-core --all-targets -- -D warnings`, `cargo test -p gridcalm-core`, `cargo build -p gridcalm-app`; clippy toàn workspace chạy local hoặc khi CI đủ nhanh.

### 3.16 Đóng gói Windows

- `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` ở `main.rs` để release không hiện console; icon `.exe` qua `winresource` (`build.rs`), icon cửa sổ/taskbar set lúc runtime.
- Mặc định backend render trên Windows là **DirectX 12** (`Backends::DX12`, vẫn tôn trọng `WGPU_BACKEND` nếu người dùng tự đặt) để tránh crash driver Vulkan `igvk64.dll` trên các máy Intel HD/UHD đời cũ (D-025). **Lưu ý lỗi đã biết (R-8 / D-027):** trên Bevy `0.20.0`/`0.20.1`, backend DX12 dính regression **Bevy Issue #26509** khiến `Sprite` bị mất texture (`menu_grad`, nút 3D, icon), lệch vị trí hoặc cắt cụt batch (do `wgpu`/`naga` sinh sai shader cho `sprite_material`). Trên máy test Intel hiện tại cả `WGPU_BACKEND=vulkan` lẫn `WGPU_BACKEND=gl` đều không khởi chạy được, nên không thể né bằng cách đổi backend.
- Release: asset nhúng (hoặc `assets/` cạnh `.exe` nếu chưa nhúng), không còn phụ thuộc `bevy_dylib`. Đóng gói zip portable `GridCalm-v0.1.0-win-x64.zip` (khuyến nghị v1); installer (Inno Setup/WiX) tuỳ chọn (Q12).
- **Test trên máy Windows sạch** không cài Rust/VS: giải nén → chạy → chơi → kiểm tra save trong `%APPDATA%\GridCalm\`. SmartScreen/AV có thể cảnh báo exe chưa ký ("Unknown publisher") — ghi chú trong README, code signing tính sau.

### 3.17 Bản địa hoá (i18n): `vi.toml` nhúng + loader động `.\languages\*` (sau v1) `[CHỐT: Q5]`

V1 chỉ có tiếng Việt, nhưng **mọi chuỗi UI nằm trong file dữ liệu, không hard-code** và luôn đi qua `t(key)`.

- **Định dạng TOML** (crate `toml` + `serde`): chỉ đọc nên không cần writer; có comment `#` cho dịch giả, chuỗi nhiều dòng, section `[menu]`/`[hud]` dễ đọc, diff git sạch. Đổi sang JSON sau này chỉ ảnh hưởng `i18n.rs`.
- **File gốc nhúng sẵn:** `crates/app/assets/languages/vi.toml` qua `include_str!` ⇒ luôn có tiếng Việt, đồng thời là fallback cho ngôn ngữ khác.
- **Khoá phẳng khi nạp:** TOML → `HashMap<String, String>` với khoá `"menu.play"`, `"hud.combo"`… (bỏ qua `[meta]` khi tra chuỗi). Value không phải string → bỏ qua + cảnh báo, **không panic**.
- **Biến nội suy:** `{ten}` (vd `{combo}`) thay bằng `t_fmt(key, &[("combo", "3")])`, không dùng `format!` động; thiếu biến → giữ nguyên placeholder.
- **Thứ tự tra khoá:** ngôn ngữ đang chọn → `vi` (nhúng) → chính `key` (hiện dạng `[hud.combo]` để dễ phát hiện thiếu).
- **Loader động (sau v1):** quét `<thư mục .exe>/languages/*.toml` lúc khởi động; file trùng mã ghi đè bản nhúng (dịch giả thả file cạnh `.exe`, không build lại); file lỗi thì bỏ qua riêng file đó, không sập; ngôn ngữ chọn lưu ở `settings.json`, khởi động lại để áp dụng; danh sách ngôn ngữ trong Settings sinh từ file tìm thấy + `vi`.
- **Tiếng Việt:** ghi đúng chữ có dấu trong TOML (UTF-8, không BOM); không tự đổi hoa/thường bằng code.

---

## 4. Kế hoạch triển khai (Roadmap)

Mỗi phase kết thúc bằng một **Definition of Done (DoD)** kiểm chứng được. Không bắt đầu phase sau khi DoD phase trước chưa xanh.

| Phase | Nội dung | DoD / Deliverable |
|---|---|---|
| **0 — Kickoff** | Q1–Q6 **đã chốt** (D-015…D-020); `git init` (nếu chưa); tạo workspace, `Cargo.toml`, `rust-toolchain.toml`; `cargo add` Bevy bản stable mới nhất → **ghi version thực tế + danh sách feature tối thiểu vào doc**; cửa sổ trống chạy được | `cargo run -p gridcalm-app --features dev` mở cửa sổ; `cargo test -p gridcalm-core` chạy (0 test); `cargo tree -p gridcalm-core` không có `bevy`; Decision Log có version Bevy cụ thể |
| **1 — Core logic thuần Rust** | `grid.rs`, `shapes.rs`, `piece.rs`, `session.rs` (`new`/`place`/`preview`/`any_move_available` — **không undo**), `geom.rs`; catalog hình khối; bộ unit test §3.15 (trừ spawner/scoring đầy đủ) | Toàn bộ test nhóm Đặt mảnh / Xoá dòng / Bất biến / Tray / Game Over / Geom xanh; không có code Bevy trong crate `core` |
| **2 — Vertical slice chơi được** | `main.rs`, states cơ bản, `CorePlugin`, `BoardPlugin`, `TrayPlugin`, `DragDropPlugin` (kéo-thả + click-to-pick + phím 1/2/3 + Esc), `GhostPlugin` (+ highlight dòng sắp xoá), layout `AutoMin` + DPI, `i18n.rs` + `languages/vi.toml` (mọi chuỗi qua `t(key)`), spawner tạm random đều, game over + `R`; kiểm tra font tiếng Việt | Chơi trọn vòng lặp Classic bằng chuột và bằng touchpad (không cần kéo); ghost khớp 100% vị trí thả; resize/DPI không méo/cắt; không còn chuỗi UI hard-code; QA checklist §3.15 đạt |
| **3 — Spawner, scoring, save** | `scoring.rs` đầy đủ + test; `spawner.rs` (weighted bag + luật batch + lookahead + tier + RNG seed); `Menu`/`Paused`/`GameOver` UI; HUD điểm/combo; high score; `persistence.rs` (settings + scores, atomic, chống lỗi) | Test Spawner/Điểm/Combo/Save/i18n xanh; chơi thử nhiều ván thấy tier hoạt động; tắt/mở game vẫn còn high score + settings; file nằm trong `%APPDATA%\GridCalm\` |
| **4 — Game juice** | Tween nảy khối, flash dòng xoá, particle pool mảnh vỡ, floating text `+điểm`/`COMBO ×n`, screen shake nhẹ, SFX đặt/xoá/combo + pitch theo combo (placeholder tổng hợp bằng code → thay dần asset CC0/tự làm trong `assets/sounds/`), auto-pause khi mất focus | Cảm giác thao tác được nghiệm thu thủ công (checklist game feel); không giật khi xoá 4+ dòng; không spawn/despawn hàng loạt khi xoá dòng; animation mượt ở 60/144 Hz |
| **5 — Polish Classic & đóng gói Windows** | Cân bằng spawner + cảm giác chơi lần cuối; font tiếng Việt hoàn chỉnh + license; âm thanh hoàn chỉnh (nếu đã có asset); icon `.ico` + `windows_subsystem`; nhúng asset (kể cả `vi.toml`); release build; test trên máy Windows sạch; zip/installer + README + ghi chú cách thêm ngôn ngữ | Bản release 1 file `.exe` (hoặc zip gọn) chạy trên máy sạch không cần Rust; icon hiển thị; không có console; không còn `bevy_dylib`; toàn bộ chuỗi tiếng Việt có dấu hiển thị đúng; checklist QA đầy đủ xanh |

**Thứ tự ưu tiên khi thiếu thời gian:** Phase 1 → 2 → 3 → 5 (bản tối thiểu) → 4 (juice) → phần còn lại. Vertical slice ở Phase 2 phải **chơi được thật** trước khi thêm bất kỳ hiệu ứng nào.

**Icebox — sau v1 (ghi lại, KHÔNG đưa vào code v1):**

- **Loader ngôn ngữ động** `.\languages\*.toml` + thêm ngôn ngữ khác (hạ tầng `t(key)` + `vi.toml` đã chuẩn bị từ v1 — §3.17).
- **Mode:** Zen, Daily Seed, Score Attack.
- **Theme:** Dark / Light / Cozy; nhạc nền.
- **Cơ chế:** Hold mảnh, Undo, lưu ván đang chơi (Continue), replay/chia sẻ ván deterministic.
- **Khác:** online leaderboard, installer/code signing.

---

## 5. Câu hỏi mở & quyết định cần chốt

### 5.1 Đã chốt ngày 2026-12-22 (trước Phase 0)

Q1 tên game → **GridCalm** (D-015) · Q2 pin Bevy 0.20.1 (D-016, D-022) · Q3 v1 **chỉ Classic** (D-017) · Q4 **không Undo/Hold** (D-018) · Q5 UI **tiếng Việt** qua `vi.toml` + `t(key)` (D-019) · Q6 khối màu phẳng + SFX tổng hợp bằng code (D-020).

### 5.2 Còn mở

Tất cả câu hỏi mở ảnh hưởng tới v1 (Q1–Q6, **Q12**) đã chốt (xem Phụ lục A). Các câu còn lại (Score Attack, save ván dở (Q8), nền tảng khác, Daily Seed, replay, thứ tự sau v1) đều thuộc sau v1 và đã nằm trong Icebox (§4) — chốt khi bắt tay vào phần tương ứng, rồi ghi vào Decision Log.

---

## 6. Rủi ro & giảm thiểu

| Mã | Rủi ro | Ảnh hưởng | Giảm thiểu |
|---|---|---|---|
| R-1 | Bevy đổi API/feature; lỡ bật `dynamic_linking` hoặc thiếu asset khi release | Cao | Pin version + `Cargo.lock`; feature `dev` tách biệt; checklist release; test trên máy sạch |
| R-2 | Spawner quá khó hoặc quá dễ | Cao | Tier + weighted bag + lookahead có `node_budget`; mô phỏng bot; tham số tập trung một chỗ |
| R-3 | Scope creep | Trung bình | Roadmap DoD; v1 chỉ Classic, không Undo/Hold; mọi ý tưởng khác vào Icebox (§4) |
| R-4 | Font tiếng Việt thiếu glyph; DPI/cửa sổ méo, mờ, cắt tray | Trung bình | Font OFL đủ dấu từ Phase 2; canvas ảo + `AutoMin`; QA nhiều DPI |
| R-5 | Lỗi luật dòng giao nhau / wrap-around / Game Over sai lúc | Cao | Test hồi quy §3.15; một hàm `any_move_available()` duy nhất |
| R-6 | Save hỏng hoặc không ghi được | Trung bình | `%APPDATA%` + ghi atomic + version + fallback `.bak` + không panic |
| R-7 | SmartScreen cảnh báo exe chưa ký; bản quyền asset/tên | Thấp–Cao | Ghi chú README; cân nhắc code signing; tên riêng, asset CC0/OFL/tự làm + LICENSE |
| R-8 | **Bevy 0.20.0/0.20.1 + DX12** làm lỗi render `Sprite` (Issue #26509): mất toàn bộ texture `Image` (`menu_art`), lệch nền `PANEL`, mất ô hàng cuối bàn cờ; đồng thời máy Intel cũ không chạy được Vulkan (`igvk64.dll`) hay GL | **Cao (blocker UI)** | Thử `WGPU_DX12_COMPILER=dxc`/`fxc`; hướng bền vững: hạ Bevy xuống `0.19.x` (không dính #26509) — tránh patch shader runtime dễ vỡ hoặc git dependency nhánh dev không ổn định. Kèm theo: ẩn hẳn bàn cờ/tray/HUD khi ở `AppState::Menu`, cửa sổ mặc định landscape `1280×720` không khóa tỉ lệ (không ép 16:9/9:16, `AutoMin` lo mọi màn PC) và đăng ký thêm `BeVietnamPro-BoldItalic.ttf` — đã sửa 3 mục UI này, blocker DX12 vẫn mở |

---

## Phụ lục A — Decision Log

| Mã | Ngày | Quyết định | Lý do / Ghi chú | Trạng thái |
|---|---|---|---|---|
| D-001, 002, 005–009, 011, 012 | 2026-12-22 | Đề xuất kỹ thuật: workspace tách crate, bitboard + mảng màu, combo theo `dry_placements`, bảng điểm phi tuyến, input grab-anchor, layout `AutoMin`, save atomic, feature `dev` (D-010 đã bị thay bởi D-018) | Đã áp dụng trong §2–§3 | Đề xuất |
| D-003 | 2026-12-22 | Xoá dòng: quét toàn bộ hàng + cột trên cùng trạng thái sau khi đặt, xoá hợp mask một lần; `L = rows + cols` | Xử lý đúng ô giao nhau | Chốt (theo phân tích gốc) |
| D-004 | 2026-12-22 | Game Over chỉ kiểm tra sau clear + refill, qua một hàm `any_move_available()` duy nhất | Tránh báo thua sai thời điểm | Chốt (theo phân tích gốc) |
| D-013 | 2026-12-22 | Hold hoãn khỏi v1 | Luật chưa rõ, tương tác phức tạp với batch/undo | Chốt (Q4) |
| D-014 | 2026-12-22 | Font tiếng Việt OFL (Be Vietnam Pro / Noto Sans), kiểm tra glyph ở Phase 2 | UI tiếng Việt nên font phải phủ dấu | Chốt hướng — chọn font cụ thể ở Phase 2 |
| D-015 | 2026-12-22 | Tên chính thức: **GridCalm** | Q1 | **Chốt** |
| D-016 | 2026-12-22 | Pin Bevy bản stable mới nhất tại thời điểm khởi tạo; ghi version thực tế + feature tối thiểu vào doc ngay Phase 0 | Q2 | **Chốt** |
| D-017 | 2026-12-22 | v1 **chỉ Classic**; Zen/Daily Seed/Score Attack vào icebox sau v1 | Q3 — ổn định trước, phát triển sau | **Chốt** |
| D-018 | 2026-12-22 | **Không Undo, không Hold** ở v1; bỏ snapshot khỏi core | Q4 | **Chốt** (thay D-010) |
| D-019 | 2026-12-22 | UI **tiếng Việt**; chuỗi trong `vi.toml` nhúng sẵn qua `t(key)`; sau v1 thêm loader động `.\languages\*.toml` (TOML) | Q5 | **Chốt** (định dạng TOML theo đề xuất §3.17; đổi sang JSON chỉ ảnh hưởng `i18n.rs` nếu muốn) |
| D-020 | 2026-12-22 | Khối màu phẳng + bo góc procedural; SFX placeholder tổng hợp bằng code → thay dần asset CC0/tự làm trong `assets/sounds/` | Q6 | **Chốt** |
| D-021 | 2026-12-22 | v1 dùng một palette mặc định; theme Dark/Light/Cozy để sau v1 | Giữ v1 gọn | Đề xuất (mặc định) |
| D-022 | 2026-12-22 | Pin **Bevy 0.20.1** (stable mới nhất), feature tối thiểu `2d`, `ui`, `audio`, `wav`; Rust 1.100.0 stable | Q2 / Phase 0 — workspace `gridcalm-core` + `gridcalm-app` dựng xong, cửa sổ trống chạy được; `serde`/`serde_json` thêm lại ở Phase 3 | **Chốt** |
| D-023 | 2026-12-23 | Phase 2: chọn **Be Vietnam Pro** (Regular + Bold, OFL trong `assets/fonts/`, đã kiểm chứng bao phủ đủ U+1EA0–U+1EF9); nhúng font bằng `include_bytes!` ngay từ Phase 2 (sớm hơn mốc Phase 5 của §3.14) để exe chạy mọi thư mục; giao tiếp gameplay dùng **Message** (`MessageReader/Writer`, tên gọi mới của Bevy 0.20 thay Event); `i18n.rs` dùng parser tập con TOML tự viết thay crate `toml` cho tới khi thêm dependency ở Phase 3 | Phase 2 vertical slice — app tự chứa, không phụ thuộc đường dẫn `assets/`; API Bevy 0.20.1 là nguồn chuẩn khi code (xem source/examples bản đã pin) | **Chốt** |
| D-024 | 2026-12-23 | **Nghiêm cấm emoji Unicode trong mọi UI** (nút/menu/HUD/overlay/floating text, kể cả chuỗi `vi.toml`); biểu tượng chỉ dùng **SVG pack nhúng local** (vd Lucide Icons, kèm LICENSE vào `assets/icons/`) hoặc **tự thiết kế bằng code** (procedural sprite/mesh trong `theme.rs`). Glyph typographic thường (`×`, `·`) được phép nếu thuộc vùng phủ của font nhúng | Emoji không nằm trong Be Vietnam Pro ⇒ ô vuông/trống, render lệch theo máy và phá nét sắc DPI; SVG/procedural nhất quán, chuyên nghiệp, kiểm chứng được (§3.14) | **Chốt** |
| D-025 | 2026-12-23 | Trên Windows, `RenderPlugin` mặc định dùng **`Backends::DX12`** (vẫn ưu tiên `Backends::from_env()` / `WGPU_BACKEND` nếu người dùng tự đặt) | Tránh crash `0xc0000005` trong `igvk64.dll` trên máy Intel HD Graphics 620 driver cũ (30.0.101.3111) khi `wgpu` mặc định khởi tạo Vulkan; bản release ẩn console nên người chơi sẽ thấy app tắt im re (§3.16) | **Chốt** |
| D-026 | 2026-12-23 | Chốt **Q12**: phát hành v1 dưới dạng **zip portable** (`GridCalm.exe` + tài liệu/giấy phép và các thư mục dữ liệu đi kèm nếu có), chưa làm installer và chưa code signing (ghi chú SmartScreen trong `README.md`) | Đơn giản, chạy ngay không cần quyền admin, khớp `release.yml` (§3.16) | **Chốt** |
| D-027 | 2026-12-23 | Ghi nhận lỗi **Bevy 0.20.1 + DX12** (Issue #26509): khi chạy bản đóng gói `GridCalm-v0.1.2-win-x64` bằng DX12, toàn bộ `Sprite` dùng texture `Image` của Menu (nền gradient HSL, nút 3D `Classic`/`Setting`/`Exit`, icon SDF trắng) biến mất; mảng nền `PANEL` bị lệch xuống dưới-phải, hàng 7 bàn cờ mất 4/8 ô, chỉ `Text2d` hiển thị đúng. Test thực tế trên máy người dùng: `WGPU_BACKEND=vulkan` và `WGPU_BACKEND=gl` đều không khởi chạy được, chỉ DX12 lên | Lỗi từ engine (`wgpu`/`naga` + bindless `sprite_material` của Bevy 0.20 trên DX12), không phải lỗi phần cứng. Đang cân nhắc hạ Bevy về `0.19.x` (ưu tiên) thay vì patch shader runtime hay trỏ git commit nhánh dev. Kèm việc phải sửa thêm trong UI — **đã sửa**: ẩn hẳn bàn cờ/tray/HUD khi ở `AppState::Menu` (marker `BoardPanel`/`TrayPanel`/`HudText`, không trông chờ overlay phủ kín); cửa sổ mặc định `1280×720` cho PC, **không khóa tỉ lệ** kể cả 16:9 (chốt lại: chỉ cần vừa màn hình thiết bị PC, `AutoMin` lo 16:9/16:10/21:9/4:3 khi resize/fullscreen, min `800×450`, settings cũ `900×1000` tự nâng khi nạp); font italic: đăng ký `BeVietnamPro-BoldItalic.ttf` và dùng thẳng handle đó cho chữ nghiêng vì handle trong Bevy 0.20 là family alias 1 mặt chữ nên `FontStyle::Italic` trên handle Bold không chuyển mặt được (xem R-8, §3.16) | **Đang mở** (blocker DX12; 3 mục UI kèm theo đã đóng) |

---

## Phụ lục B — Thuật ngữ

| Thuật ngữ | Nghĩa trong tài liệu |
|---|---|
| **Batch / Tray / Slot** | Đợt 3 mảnh mới sinh khi tray rỗng; tray là khay 3 mảnh với `slot 0..2` cố định |
| **Anchor / Grab-anchor** | Vị trí tương đối (theo ô, có thể lẻ) của mảnh so với con trỏ khi đang cầm; grab-anchor lấy theo ô đã bấm lúc nhấc từ tray |
| **Solvable** | Tồn tại chuỗi đặt tuần tự cả 3 mảnh của batch lên bàn hiện tại |
| **Tier** | Giai đoạn khó theo điểm, quyết định mức "ưu ái" của spawner |
| **Bitboard** | `u64` với 1 bit cho mỗi ô của bàn 8×8 |
| **`t(key)` / i18n** | Hàm tra chuỗi UI theo khoá phẳng (vd `menu.play`) từ `vi.toml` — cách duy nhất để UI lấy chữ hiển thị |
| **Icebox** | Danh sách tính năng để sau v1, không đưa vào code v1 (§4) |

---

## Phụ lục C — Tham khảo

- Bevy Book/Examples + migration guides (đối chiếu đúng phiên bản đã pin): <https://bevyengine.org/learn/>
- Font: [Be Vietnam Pro](https://fonts.google.com/specimen/Be+Vietnam+Pro) · [Noto Sans](https://fonts.google.com/noto/specimen/Noto+Sans)
- Crate: `directories` · `winresource` · `proptest` · `toml` · `rand` (xem crates.io)
