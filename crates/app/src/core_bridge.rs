//! `CorePlugin` — bọc `GameSession` (DESIGN §3.5): nhận `PlaceIntent` /
//! `RestartIntent`, gọi core, phát message gameplay. Plugin này không đụng
//! sprite/âm thanh/cửa sổ; các plugin vẽ chỉ đọc `SessionRes` + message.
//!
//! Bevy 0.20 đã đổi tên Event → Message (`MessageReader`/`MessageWriter`).

use crate::AppState;
use crate::transition::{Destination, Transition};
use bevy::prelude::*;
use gridcalm_core::session::{GameSession, MoveOutcome};
use std::time::{SystemTime, UNIX_EPOCH};

/// Nguồn sự thật duy nhất khi đang chơi ở tầng app (DESIGN §3.1.4).
#[derive(Resource, Clone)]
pub struct SessionRes(pub GameSession);

/// Ý định đặt mảnh từ tầng input (§3.5) — chỉ phát khi vị trí hợp lệ.
#[derive(Message, Clone, Copy, Debug)]
pub struct PlaceIntent {
    pub slot: usize,
    pub x: u32,
    pub y: u32,
}

/// Bắt đầu Classic từ menu hoặc chơi lại sau khi hết ván.
#[derive(Message, Clone, Copy, Debug)]
pub struct RestartIntent;

#[derive(Message, Clone, Debug)]
pub struct PiecePlaced(pub MoveOutcome);

/// Màu trước khi đặt: ô trống thuộc vùng xóa lấy màu mảnh vừa đặt.
#[derive(Message, Clone, Debug)]
pub struct LinesCleared(pub MoveOutcome, pub [u8; 64]);

#[derive(SystemSet, Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub enum Turn {
    Input,
    Apply,
    Display,
}

#[derive(Message, Clone, Copy, Debug)]
pub struct ComboUpdated {
    pub combo: u32,
    /// Hệ số combo nhân 4 (`4..=12` ↔ ×1.0..×3.0, DESIGN §2.4) sau nước đi này.
    pub multiplier_quarter: u32,
}

#[derive(Message, Clone, Copy, Debug)]
pub struct ScoreChanged {
    pub score: u32,
}

#[derive(Message, Clone, Copy, Debug)]
pub struct TrayRefilled;

#[derive(Message, Clone, Copy, Debug)]
pub struct GameOverEv;

fn random_seed() -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    nanos ^ (std::process::id() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

pub struct CorePlugin;

impl Plugin for CorePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Transition>()
            .configure_sets(Update, (Turn::Input, Turn::Apply, Turn::Display).chain())
            .insert_resource(SessionRes(GameSession::new(random_seed())))
            .add_message::<PlaceIntent>()
            .add_message::<RestartIntent>()
            .add_message::<PiecePlaced>()
            .add_message::<LinesCleared>()
            .add_message::<ComboUpdated>()
            .add_message::<ScoreChanged>()
            .add_message::<TrayRefilled>()
            .add_message::<GameOverEv>()
            .add_systems(
                Update,
                handle_place_intent
                    .in_set(Turn::Apply)
                    .run_if(in_state(AppState::Playing)),
            )
            .add_systems(Update, handle_restart_intent.in_set(Turn::Apply));
    }
}

fn handle_place_intent(
    mut intents: MessageReader<PlaceIntent>,
    mut session: ResMut<SessionRes>,
    mut placed_w: MessageWriter<PiecePlaced>,
    mut cleared_w: MessageWriter<LinesCleared>,
    mut combo_w: MessageWriter<ComboUpdated>,
    mut score_w: MessageWriter<ScoreChanged>,
    mut refill_w: MessageWriter<TrayRefilled>,
    mut over_w: MessageWriter<GameOverEv>,
    mut transition: ResMut<Transition>,
) {
    if transition.active() {
        intents.clear();
        return;
    }
    for intent in intents.read() {
        let previous_colors = *session.0.grid().colors();
        let Ok(outcome) = session.0.place(intent.slot, intent.x, intent.y) else {
            // Input chỉ phát intent khi preview hợp lệ; lệch nhau thì bỏ qua, không sửa bàn.
            continue;
        };
        let score = session.0.score();
        if outcome.tray_refilled {
            refill_w.write(TrayRefilled);
        }
        if outcome.lines.line_count() > 0 {
            cleared_w.write(LinesCleared(outcome.clone(), previous_colors));
        }
        combo_w.write(ComboUpdated {
            combo: outcome.combo,
            multiplier_quarter: outcome.combo_multiplier_quarter,
        });
        score_w.write(ScoreChanged { score });
        placed_w.write(PiecePlaced(outcome.clone()));
        if outcome.game_over {
            over_w.write(GameOverEv);
            transition.begin(Destination::GameOver);
            break;
        }
    }
}

fn handle_restart_intent(
    mut intents: MessageReader<RestartIntent>,
    mut session: ResMut<SessionRes>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    for _ in intents.read() {
        session.0 = GameSession::new(random_seed());
        next_state.set(AppState::Playing);
    }
}
