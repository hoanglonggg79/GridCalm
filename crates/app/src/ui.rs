//! `UiPlugin` — HUD điểm/combo + overlay Tạm dừng / Game Over (§3.5).
//!
//! Mọi chuỗi hiển thị lấy từ `Localization::t` / `t_fmt` (DESIGN §3.17) —
//! không hard-code chữ UI trong code. Text là `Text2d` trong thế giới để bám
//! theo canvas `AutoMin` như mọi sprite khác (§3.6).

use crate::AppState;
use crate::audio::UiClick;
use crate::core_bridge::{ComboUpdated, GameOverEv, RestartIntent, ScoreChanged, SessionRes};
use crate::i18n::Localization;
use crate::persistence::ScoresRes;
use crate::theme;
use bevy::input::{ButtonState, mouse::MouseButtonInput};
use bevy::prelude::*;
use bevy::text::Font;

/// Tâm nút Chơi trên màn Menu (thế giới logic) — dùng cho cả vẽ lẫn hit-test.
pub const MENU_PLAY_CENTER: Vec2 = Vec2::new(0.0, -60.0);
/// Kích thước nút Chơi.
pub const MENU_PLAY_SIZE: Vec2 = Vec2::new(360.0, 100.0);

#[derive(Component)]
pub struct ScoreText;

#[derive(Component)]
pub struct ComboText;

#[derive(Component)]
pub struct GameOverScoreText;

#[derive(Component)]
pub struct BestText;

#[derive(Component)]
pub struct NewBestText;

#[derive(Component)]
pub struct MenuOverlay;

#[derive(Component)]
pub struct PauseOverlay;

#[derive(Component)]
pub struct GameOverOverlay;

/// Đánh dấu sprite nền của overlay (khác với chữ con của nó) để phóng theo
/// kích thước viewport logic thực tế — phủ kín cả vùng dư hai bên trên màn
/// rộng, không chỉ đúng 1080×1350 tối thiểu.
#[derive(Component)]
pub struct OverlayPanel;

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (handle_hud_messages, sync_overlays))
            .add_systems(Update, handle_menu_input.run_if(in_state(AppState::Menu)));
    }
}

fn text_entity<'a>(
    commands: &'a mut Commands,
    font: Handle<Font>,
    text: String,
    size: f32,
    color: Color,
    pos: Vec3,
) -> EntityCommands<'a> {
    commands.spawn((
        Text2d::new(text),
        TextFont {
            font: font.into(),
            font_size: FontSize::Px(size),
            ..default()
        },
        TextLayout::justify(Justify::Center),
        TextColor(color),
        Transform::from_translation(pos),
    ))
}

/// Spawn toàn bộ chữ HUD + 2 overlay (ẩn, bật theo state). Gọi từ `main::setup`.
pub fn spawn_hud(
    commands: &mut Commands,
    loc: &Localization,
    regular: Handle<Font>,
    bold: Handle<Font>,
) {
    // Tiêu đề + điểm + combo ở đỉnh canvas, hint ở đáy.
    text_entity(
        commands,
        bold.clone(),
        loc.t("game.title"),
        52.0,
        theme::TEXT_MAIN,
        Vec3::new(0.0, 622.0, 4.0),
    );
    let mut score = text_entity(
        commands,
        bold.clone(),
        loc.t_fmt("hud.score", &[("score", "0")]),
        40.0,
        theme::TEXT_MAIN,
        Vec3::new(0.0, 560.0, 4.0),
    );
    score.insert(ScoreText);
    let mut best = text_entity(
        commands,
        regular.clone(),
        loc.t_fmt("hud.best", &[("best", "0")]),
        28.0,
        theme::TEXT_DIM,
        Vec3::new(360.0, 560.0, 4.0),
    );
    best.insert(BestText);
    let mut combo = text_entity(
        commands,
        bold.clone(),
        loc.t_fmt("hud.combo", &[("combo", "2")]),
        34.0,
        theme::ACCENT,
        Vec3::new(0.0, 518.0, 4.0),
    );
    combo.insert(ComboText).insert(Visibility::Hidden);
    text_entity(
        commands,
        regular.clone(),
        loc.t("hud.hint"),
        24.0,
        theme::TEXT_DIM,
        Vec3::new(0.0, -618.0, 4.0),
    );

    // Overlay tạm dừng.
    let mut panel = commands.spawn((
        PauseOverlay,
        OverlayPanel,
        Sprite::from_color(
            theme::OVERLAY,
            Vec2::new(theme::CANVAS_MIN_WIDTH, theme::CANVAS_MIN_HEIGHT),
        ),
        Transform::from_translation(Vec3::new(0.0, 0.0, 9.0)),
        Visibility::Hidden,
    ));
    panel.with_children(|parent| {
        parent.spawn((
            PauseOverlay,
            Text2d::new(loc.t("pause.title")),
            TextFont {
                font: bold.clone().into(),
                font_size: FontSize::Px(56.0),
                ..default()
            },
            TextLayout::justify(Justify::Center),
            TextColor(theme::TEXT_MAIN),
            Transform::from_translation(Vec3::new(0.0, 40.0, 1.0)),
        ));
        parent.spawn((
            PauseOverlay,
            Text2d::new(loc.t("pause.hint")),
            TextFont {
                font: regular.clone().into(),
                font_size: FontSize::Px(28.0),
                ..default()
            },
            TextLayout::justify(Justify::Center),
            TextColor(theme::TEXT_DIM),
            Transform::from_translation(Vec3::new(0.0, -40.0, 1.0)),
        ));
    });

    // Overlay game over.
    let mut panel = commands.spawn((
        GameOverOverlay,
        OverlayPanel,
        Sprite::from_color(
            theme::OVERLAY,
            Vec2::new(theme::CANVAS_MIN_WIDTH, theme::CANVAS_MIN_HEIGHT),
        ),
        Transform::from_translation(Vec3::new(0.0, 0.0, 9.0)),
        Visibility::Hidden,
    ));
    panel.with_children(|parent| {
        parent.spawn((
            GameOverOverlay,
            Text2d::new(loc.t("gameover.title")),
            TextFont {
                font: bold.clone().into(),
                font_size: FontSize::Px(56.0),
                ..default()
            },
            TextLayout::justify(Justify::Center),
            TextColor(theme::TEXT_MAIN),
            Transform::from_translation(Vec3::new(0.0, 90.0, 1.0)),
        ));
        let mut score = parent.spawn((
            GameOverOverlay,
            Text2d::new(loc.t_fmt("gameover.score", &[("score", "0")])),
            TextFont {
                font: regular.clone().into(),
                font_size: FontSize::Px(34.0),
                ..default()
            },
            TextLayout::justify(Justify::Center),
            TextColor(theme::TEXT_MAIN),
            Transform::from_translation(Vec3::new(0.0, 10.0, 1.0)),
        ));
        score.insert(GameOverScoreText);
        // Không gắn GameOverOverlay: visibility của nó do `scores.new_best`
        // quản lý riêng (cha Game Over đã ẩn/hiện theo state).
        let mut newbest = parent.spawn((
            Text2d::new(loc.t("gameover.newbest")),
            TextFont {
                font: bold.clone().into(),
                font_size: FontSize::Px(36.0),
                ..default()
            },
            TextLayout::justify(Justify::Center),
            TextColor(theme::ACCENT),
            Transform::from_translation(Vec3::new(0.0, 45.0, 1.0)),
        ));
        newbest.insert(NewBestText).insert(Visibility::Hidden);
        let mut best = parent.spawn((
            GameOverOverlay,
            Text2d::new(loc.t_fmt("hud.best", &[("best", "0")])),
            TextFont {
                font: regular.clone().into(),
                font_size: FontSize::Px(30.0),
                ..default()
            },
            TextLayout::justify(Justify::Center),
            TextColor(theme::TEXT_DIM),
            Transform::from_translation(Vec3::new(0.0, -30.0, 1.0)),
        ));
        best.insert(BestText);
        parent.spawn((
            GameOverOverlay,
            Text2d::new(loc.t("gameover.restart")),
            TextFont {
                font: bold.clone().into(),
                font_size: FontSize::Px(30.0),
                ..default()
            },
            TextLayout::justify(Justify::Center),
            TextColor(theme::ACCENT),
            Transform::from_translation(Vec3::new(0.0, -78.0, 1.0)),
        ));
    });

    // Màn Menu chính (trạng thái mặc định lúc khởi động).
    let mut panel = commands.spawn((
        MenuOverlay,
        OverlayPanel,
        Sprite::from_color(
            theme::BG,
            Vec2::new(theme::CANVAS_MIN_WIDTH, theme::CANVAS_MIN_HEIGHT),
        ),
        Transform::from_translation(Vec3::new(0.0, 0.0, 9.0)),
        Visibility::Visible,
    ));
    panel.with_children(|parent| {
        parent.spawn((
            MenuOverlay,
            Text2d::new(loc.t("game.title")),
            TextFont {
                font: bold.clone().into(),
                font_size: FontSize::Px(72.0),
                ..default()
            },
            TextLayout::justify(Justify::Center),
            TextColor(theme::TEXT_MAIN),
            Transform::from_translation(Vec3::new(0.0, 180.0, 1.0)),
        ));
        let mut play = parent.spawn((
            Sprite::from_color(theme::ACCENT, MENU_PLAY_SIZE),
            Transform::from_translation(MENU_PLAY_CENTER.extend(1.0)),
        ));
        play.with_children(|b| {
            b.spawn((
                Text2d::new(loc.t("menu.play")),
                TextFont {
                    font: bold.clone().into(),
                    font_size: FontSize::Px(40.0),
                    ..default()
                },
                TextLayout::justify(Justify::Center),
                TextColor(theme::BG),
                Transform::from_translation(Vec3::new(0.0, 0.0, 1.0)),
            ));
        });
        parent.spawn((
            MenuOverlay,
            Text2d::new(loc.t("menu.hint")),
            TextFont {
                font: regular.clone().into(),
                font_size: FontSize::Px(26.0),
                ..default()
            },
            TextLayout::justify(Justify::Center),
            TextColor(theme::TEXT_DIM),
            Transform::from_translation(Vec3::new(0.0, -190.0, 1.0)),
        ));
    });
}

/// Menu: Enter/Space hoặc click nút Chơi để vào ván.
fn handle_menu_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut mouse: MessageReader<MouseButtonInput>,
    mut click_w: MessageWriter<UiClick>,
    camera: Option<Single<(&Camera, &GlobalTransform)>>,
    window: Single<&Window>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Space) {
        click_w.write(UiClick);
        next_state.set(AppState::Playing);
        return;
    }
    let pos = crate::input::cursor_world(camera, window);
    for event in mouse.read() {
        if event.button == MouseButton::Left && event.state == ButtonState::Pressed {
            let Some(pos) = pos else { continue };
            let d = (pos - MENU_PLAY_CENTER).abs();
            if d.x <= MENU_PLAY_SIZE.x * 0.5 && d.y <= MENU_PLAY_SIZE.y * 0.5 {
                click_w.write(UiClick);
                next_state.set(AppState::Playing);
                return;
            }
        }
    }
}

/// HUD chạy theo message gameplay từ `CorePlugin` (§3.5) thay vì poll
/// `GameSession` mỗi frame: `ScoreChanged`/`ComboUpdated` chỉ phát đúng lúc
/// điểm/combo đổi sau một nước đặt; `RestartIntent` đặt lại điểm về 0 và ẩn
/// combo cho ván mới. Giá trị khởi tạo (0) đã có sẵn lúc spawn.
fn handle_hud_messages(
    session: Res<SessionRes>,
    scores: Res<ScoresRes>,
    loc: Res<Localization>,
    mut restart_msgs: MessageReader<RestartIntent>,
    mut score_msgs: MessageReader<ScoreChanged>,
    mut combo_msgs: MessageReader<ComboUpdated>,
    mut over_msgs: MessageReader<GameOverEv>,
    mut score: Query<
        &mut Text2d,
        (
            With<ScoreText>,
            Without<ComboText>,
            Without<GameOverScoreText>,
        ),
    >,
    mut combo: Query<
        (&mut Text2d, &mut Visibility),
        (
            With<ComboText>,
            Without<ScoreText>,
            Without<GameOverScoreText>,
        ),
    >,
    mut over_score: Query<
        &mut Text2d,
        (
            With<GameOverScoreText>,
            Without<ScoreText>,
            Without<ComboText>,
        ),
    >,
    mut best: Query<
        &mut Text2d,
        (
            With<BestText>,
            Without<ScoreText>,
            Without<GameOverScoreText>,
            Without<ComboText>,
        ),
    >,
) {
    // Ván mới: điểm 0, ẩn combo (xử lý trước để điểm/combo của ván mới —
    // nếu có cùng frame — ghi đè sau).
    if restart_msgs.read().count() > 0 {
        let score_text = loc.t_fmt("hud.score", &[("score", "0")]);
        for mut text in &mut score {
            text.0 = score_text.clone();
        }
        for (_, mut vis) in &mut combo {
            *vis = Visibility::Hidden;
        }
    }
    for msg in score_msgs.read() {
        let score_text = loc.t_fmt("hud.score", &[("score", &msg.score.to_string())]);
        for mut text in &mut score {
            text.0 = score_text.clone();
        }
    }
    for msg in combo_msgs.read() {
        // Chỉ hiện COMBO ×n khi combo ≥ 2 (DESIGN §2.4).
        let show = msg.combo >= 2;
        for (mut text, mut vis) in &mut combo {
            *vis = if show {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
            if show {
                text.0 = loc.t_fmt("hud.combo", &[("combo", &msg.combo.to_string())]);
            }
        }
    }
    for _msg in over_msgs.read() {
        // `MoveOutcome` không chứa tổng điểm — đọc từ nguồn sự thật.
        let over_text = loc.t_fmt(
            "gameover.score",
            &[("score", &session.0.score().to_string())],
        );
        for mut text in &mut over_score {
            text.0 = over_text.clone();
        }
    }
    // Kỷ lục hiển thị: giá trị lớn nhất giữa kỷ lục đã lưu và điểm ván hiện
    // tại (kỷ lục trong RAM được `PersistencePlugin` cập nhật qua
    // `ScoreChanged`; lấy max ở đây tránh phụ thuộc thứ tự hệ thống).
    let shown_best = scores.scores.classic_best.max(session.0.score());
    let best_text = loc.t_fmt("hud.best", &[("best", &shown_best.to_string())]);
    for mut text in &mut best {
        if text.0 != best_text {
            text.0 = best_text.clone();
        }
    }
}

fn sync_overlays(
    state: Res<State<AppState>>,
    scores: Res<ScoresRes>,
    camera: Query<&Camera>,
    mut panels: Query<&mut Sprite, With<OverlayPanel>>,
    mut pause: Query<&mut Visibility, (With<PauseOverlay>, Without<GameOverOverlay>)>,
    mut over: Query<&mut Visibility, (With<GameOverOverlay>, Without<PauseOverlay>)>,
    mut menu: Query<
        &mut Visibility,
        (
            With<MenuOverlay>,
            Without<PauseOverlay>,
            Without<GameOverOverlay>,
        ),
    >,
    mut newbest: Query<
        &mut Visibility,
        (
            With<NewBestText>,
            Without<PauseOverlay>,
            Without<GameOverOverlay>,
            Without<MenuOverlay>,
        ),
    >,
) {
    // Phóng nền overlay theo viewport logic hiện tại (AutoMin có thể rộng
    // hơn 1080×1350 trên màn ngang) để phủ kín toàn bộ khung nhìn.
    if let Some(cam) = camera.iter().next() {
        if let Some(viewport) = cam.logical_viewport_size() {
            for mut sprite in &mut panels {
                if sprite.custom_size != Some(viewport) {
                    sprite.custom_size = Some(viewport);
                }
            }
        }
    }
    let pause_vis = if *state.get() == AppState::Paused {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    for mut vis in &mut pause {
        *vis = pause_vis;
    }
    let over_vis = if *state.get() == AppState::GameOver {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    for mut vis in &mut over {
        *vis = over_vis;
    }
    let menu_vis = if *state.get() == AppState::Menu {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    for mut vis in &mut menu {
        *vis = menu_vis;
    }
    // "KỶ LỤC MỚI!" chỉ hiện trên overlay Game Over khi ván vừa phá kỷ lục.
    // Bắt buộc kiểm tra state vì `Visibility::Visible` của entity con ghi đè
    // `Visibility::Hidden` của entity cha trong Bevy.
    let newbest_vis = if *state.get() == AppState::GameOver && scores.new_best {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    for mut vis in &mut newbest {
        *vis = newbest_vis;
    }
}
