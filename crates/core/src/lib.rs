//! Logic thuần Rust của GridCalm — không phụ thuộc Bevy.
//!
//! Luật chơi, bàn cờ, spawner, scoring và session sống ở đây; tầng Bevy chỉ
//! chuyển ý định người chơi thành lời gọi core và vẽ lại kết quả.
//!
//! Phase 1: `grid`/`shapes`/`piece`/`session`/`geom` hoàn chỉnh; `spawner`
//! và `scoring` mới ở mức tạm tối thiểu cho `session.place()` (DESIGN §3.9,
//! §2.4 sẽ được làm đầy đủ ở Phase 3).

pub mod geom;
pub mod grid;
pub mod piece;
pub mod rng;
pub mod scoring;
pub mod session;
pub mod shapes;
pub mod spawner;

pub use grid::{ClearSet, Grid};
pub use piece::{ColorId, Piece, Tray};
pub use session::{ClearPreview, GameSession, MoveError, MoveOutcome};
pub use shapes::{CATALOG, PieceShape, ShapeId};
