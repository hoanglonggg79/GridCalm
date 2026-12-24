//! `UiPlugin` — Menu chính căn giữa trên nền gradient HSL phủ kín viewport
//! (logo khối 3D, nút `Classic` / `Setting` / `Exit`), modal Cài đặt, HUD
//! điểm/combo và overlay Tạm dừng / Game Over (§3.5). Menu căn giữa theo canvas
//! `AutoMin` nên đúng trên cửa sổ PC mọi tỉ lệ, không khóa khung hình.
//!
//! Mọi chuỗi hiển thị lấy từ `Localization::t` / `t_fmt` (DESIGN §3.17) —
//! không hard-code chữ UI trong code. Text là `Text2d` trong thế giới để bám
//! theo canvas `AutoMin` như mọi sprite khác (§3.6). Biểu tượng dùng texture
//! SDF procedural từ `menu_art` — không dùng emoji Unicode (D-024).

use crate::AppState;
use crate::audio::UiClick;
use crate::core_bridge::{ComboUpdated, GameOverEv, RestartIntent, ScoreChanged, SessionRes};
use crate::i18n::Localization;
use crate::menu_art::{self, MenuArtAssets, MenuGradientRes};
use crate::persistence::{self, ScoresRes, SettingsRes};
use crate::theme;
use bevy::app::AppExit;
use bevy::input::{ButtonState, mouse::MouseButtonInput};
use bevy::prelude::*;
use bevy::text::Font;
use bevy::window::{MonitorSelection, WindowMode};

/// Kích thước & vị trí cụm nút trên Menu chính (canvas tối thiểu 1080×1350,
/// `x ∈ [-380, 380]`, `y ∈ [-675, 675]`; cửa sổ rộng hơn chỉ thêm nền gradient
/// hai bên vì cụm nút căn giữa).
pub const MENU_BTN_SIZE: Vec2 = Vec2::new(440.0, 116.0);
pub const MENU_CLASSIC_CENTER: Vec2 = Vec2::new(0.0, -210.0);
pub const MENU_SETTING_CENTER: Vec2 = Vec2::new(0.0, -358.0);

/// Nút nhỏ `Exit` ở góc dưới-phải của cụm menu căn giữa.
pub const MENU_EXIT_SIZE: Vec2 = Vec2::new(190.0, 62.0);
pub const MENU_EXIT_CENTER: Vec2 = Vec2::new(260.0, -595.0);

/// Vị trí các nút trong modal Cài đặt (toạ độ thế giới).
const SET_VOL_MINUS_CENTER: Vec2 = Vec2::new(80.0, 90.0);
const SET_VOL_PLUS_CENTER: Vec2 = Vec2::new(210.0, 90.0);
const SET_VOL_BTN_SIZE: Vec2 = Vec2::new(72.0, 56.0);
const SET_SHAKE_CENTER: Vec2 = Vec2::new(145.0, -10.0);
const SET_FULL_CENTER: Vec2 = Vec2::new(145.0, -110.0);
const SET_TOGGLE_SIZE: Vec2 = Vec2::new(160.0, 58.0);
const SET_CLOSE_CENTER: Vec2 = Vec2::new(0.0, -215.0);
const SET_CLOSE_SIZE: Vec2 = Vec2::new(220.0, 68.0);

#[derive(Resource, Default)]
pub struct SettingsOpen(pub bool);

#[derive(Component)]
pub struct ScoreText;

#[derive(Component)]
pub struct ComboText;

/// Đánh dấu chữ HUD thuộc ván đấu (tiêu đề/điểm/kỷ lục/combo/gợi ý) để ẩn
/// hẳn ở Menu. ComboText cũng mang marker này nhưng visibility của nó do
/// `handle_hud_messages` quản lý theo ngưỡng combo ≥ 2 (xem `sync_overlays`).
#[derive(Component)]
pub struct HudText;

#[derive(Component)]
pub struct GameOverScoreText;

#[derive(Component)]
pub struct BestText;

#[derive(Component)]
pub struct NewBestText;

#[derive(Component)]
pub struct MenuOverlay;

#[derive(Component)]
pub struct MenuSubtitle;

#[derive(Component)]
pub struct MenuLogoLetter {
    base_y: f32,
    base_rot: f32,
    phase: f32,
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum MenuButtonKind {
    Classic,
    Setting,
    Exit,
}

#[derive(Component)]
pub struct MenuButtonVisual {
    kind: MenuButtonKind,
    base_y: f32,
}

#[derive(Component)]
pub struct SettingsOverlay;

#[derive(Component)]
pub struct SettingsVolumeValue;

#[derive(Component)]
pub struct SettingsShakeValue;

#[derive(Component)]
pub struct SettingsFullscreenValue;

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
        app.init_resource::<SettingsOpen>()
            .add_systems(Update, (handle_hud_messages, sync_overlays))
            .add_systems(
                Update,
                (animate_menu, handle_menu_input, sync_settings_text)
                    .run_if(in_state(AppState::Menu)),
            );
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

/// Spawn 1 chữ cái khối đồ chơi 3D (drop shadow + 5 lớp dày + mặt màu tươi + highlight bóng).
fn spawn_logo_letter(
    parent: &mut ChildSpawnerCommands,
    bold: &Handle<Font>,
    spec: &menu_art::LogoLetterSpec,
) {
    let base_rot = spec.tilt_deg.to_radians();
    parent
        .spawn((
            MenuLogoLetter {
                base_y: spec.y,
                base_rot,
                phase: spec.phase,
            },
            Transform::from_xyz(spec.x, spec.y, 2.0).with_rotation(Quat::from_rotation_z(base_rot)),
            Visibility::Inherited,
        ))
        .with_children(|letter| {
            // Bóng đổ mềm phía dưới-phải.
            letter.spawn((
                Text2d::new(spec.ch),
                TextFont {
                    font: bold.clone().into(),
                    font_size: FontSize::Px(spec.size),
                    ..default()
                },
                TextLayout::justify(Justify::Center),
                TextColor(Color::srgba(0.03, 0.06, 0.16, 0.38)),
                Transform::from_xyz(8.0, -16.0, 0.0),
            ));
            // 5 lớp extrusion 3D tạo độ dày khối đồ chơi.
            for step in (1..=5).rev() {
                let f = step as f32;
                let shade = 0.56 - (5 - step) as f32 * 0.03;
                letter.spawn((
                    Text2d::new(spec.ch),
                    TextFont {
                        font: bold.clone().into(),
                        font_size: FontSize::Px(spec.size),
                        ..default()
                    },
                    TextLayout::justify(Justify::Center),
                    TextColor(menu_art::darken_rgb(spec.color, shade + 0.08)),
                    Transform::from_xyz(f * 0.6, -f * 2.3, 0.05 + (6 - step) as f32 * 0.01),
                ));
            }
            // Mặt chính tươi sáng.
            letter.spawn((
                Text2d::new(spec.ch),
                TextFont {
                    font: bold.clone().into(),
                    font_size: FontSize::Px(spec.size),
                    ..default()
                },
                TextLayout::justify(Justify::Center),
                TextColor(Color::srgb_u8(spec.color[0], spec.color[1], spec.color[2])),
                Transform::from_xyz(0.0, 0.0, 0.2),
            ));
            // Ánh sáng bóng (glossy highlight) lệch nhẹ lên trên-trái.
            letter.spawn((
                Text2d::new(spec.ch),
                TextFont {
                    font: bold.clone().into(),
                    font_size: FontSize::Px(spec.size * 0.96),
                    ..default()
                },
                TextLayout::justify(Justify::Center),
                TextColor(menu_art::highlight_rgb(spec.color, 0.68, 0.34)),
                Transform::from_xyz(-2.0, 4.5, 0.3),
            ));
        });
}

/// Spawn một nút khối 3D chính gồm icon trắng bên trái + nhãn chữ trắng in nghiêng bên phải/giữa.
///
/// Nhãn dùng thẳng handle BoldItalic: trong Bevy 0.20, một `Handle<Font>` resolve
/// thành family alias chỉ chứa đúng mặt chữ đó nên `FontStyle::Italic` trên
/// handle Bold không tự chuyển sang mặt italic được.
fn spawn_menu_main_button(
    parent: &mut ChildSpawnerCommands,
    kind: MenuButtonKind,
    center: Vec2,
    bg_tex: Handle<Image>,
    icon_tex: Handle<Image>,
    bold_italic: Handle<Font>,
    label: String,
) {
    parent
        .spawn((
            MenuButtonVisual {
                kind,
                base_y: center.y,
            },
            Sprite {
                image: bg_tex,
                custom_size: Some(MENU_BTN_SIZE),
                ..default()
            },
            Transform::from_xyz(center.x, center.y, 2.0),
            Visibility::Inherited,
        ))
        .with_children(|btn| {
            // Bóng icon trắng nhẹ để tăng tương phản.
            btn.spawn((
                Sprite {
                    image: icon_tex.clone(),
                    custom_size: Some(Vec2::splat(58.0)),
                    color: Color::srgba(0.0, 0.0, 0.0, 0.18),
                    ..default()
                },
                Transform::from_xyz(-136.0, 1.0, 0.1),
            ));
            // Icon trắng bên trái.
            btn.spawn((
                Sprite {
                    image: icon_tex,
                    custom_size: Some(Vec2::splat(58.0)),
                    color: Color::WHITE,
                    ..default()
                },
                Transform::from_xyz(-138.0, 4.0, 0.2),
            ));
            // Bóng nhãn chữ.
            btn.spawn((
                Text2d::new(label.clone()),
                TextFont {
                    font: bold_italic.clone().into(),
                    font_size: FontSize::Px(46.0),
                    ..default()
                },
                TextLayout::justify(Justify::Center),
                TextColor(Color::srgba(0.0, 0.0, 0.0, 0.20)),
                Transform::from_xyz(30.0, 1.0, 0.1),
            ));
            // Nhãn chữ trắng, font dày, in nghiêng.
            btn.spawn((
                Text2d::new(label),
                TextFont {
                    font: bold_italic.into(),
                    font_size: FontSize::Px(46.0),
                    ..default()
                },
                TextLayout::justify(Justify::Center),
                TextColor(Color::WHITE),
                Transform::from_xyz(28.0, 4.0, 0.2),
            ));
        });
}

/// Spawn toàn bộ chữ HUD + Menu chính + modal Cài đặt + overlay Tạm dừng / Game Over.
pub fn spawn_hud(
    commands: &mut Commands,
    loc: &Localization,
    regular: Handle<Font>,
    bold: Handle<Font>,
    bold_italic: Handle<Font>,
    menu_grad: &MenuGradientRes,
    menu_art: &MenuArtAssets,
) {
    // Tiêu đề + điểm + combo ở đỉnh canvas, hint ở đáy. Toàn bộ HUD thuộc ván
    // đấu nên mang `HudText` + `Visibility::Hidden` lúc spawn (app mở ở Menu);
    // `sync_overlays` hiện chúng khi rời Menu.
    let mut title = text_entity(
        commands,
        bold.clone(),
        loc.t("game.title"),
        52.0,
        theme::TEXT_MAIN,
        Vec3::new(0.0, 622.0, 4.0),
    );
    title.insert(HudText).insert(Visibility::Hidden);
    let mut score = text_entity(
        commands,
        bold.clone(),
        loc.t_fmt("hud.score", &[("score", "0")]),
        40.0,
        theme::TEXT_MAIN,
        Vec3::new(0.0, 560.0, 4.0),
    );
    score
        .insert(ScoreText)
        .insert(HudText)
        .insert(Visibility::Hidden);
    let mut best = text_entity(
        commands,
        regular.clone(),
        loc.t_fmt("hud.best", &[("best", "0")]),
        28.0,
        theme::TEXT_DIM,
        Vec3::new(360.0, 560.0, 4.0),
    );
    best.insert(BestText)
        .insert(HudText)
        .insert(Visibility::Hidden);
    let mut combo = text_entity(
        commands,
        bold.clone(),
        loc.t_fmt("hud.combo", &[("combo", "2")]),
        34.0,
        theme::ACCENT,
        Vec3::new(0.0, 518.0, 4.0),
    );
    combo
        .insert(ComboText)
        .insert(HudText)
        .insert(Visibility::Hidden);
    let mut hint = text_entity(
        commands,
        regular.clone(),
        loc.t("hud.hint"),
        24.0,
        theme::TEXT_DIM,
        Vec3::new(0.0, -618.0, 4.0),
    );
    hint.insert(HudText).insert(Visibility::Hidden);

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

    // === Màn Menu chính (căn giữa, nền gradient HSL mượt phủ kín viewport) ===
    let mut menu_root = commands.spawn((
        MenuOverlay,
        OverlayPanel,
        Sprite {
            image: menu_grad.image.clone(),
            custom_size: Some(Vec2::new(theme::CANVAS_MIN_WIDTH, theme::CANVAS_MIN_HEIGHT)),
            ..default()
        },
        Transform::from_translation(Vec3::new(0.0, 0.0, 9.0)),
        Visibility::Visible,
    ));
    menu_root.with_children(|parent| {
        // --- Nửa trên: Logo khối 3D `GRIDCALM` ---
        for spec in &menu_art::LOGO_LETTERS {
            spawn_logo_letter(parent, &bold, spec);
        }

        // --- Phụ đề: cỡ nhỏ, IN HOA, in nghiêng, màu xanh nhạt hơn nền, sát dưới logo ---
        let sub_color = menu_art::subtitle_color(menu_art::sample_gradient_pair(0.0));
        parent.spawn((
            MenuSubtitle,
            Text2d::new(loc.t("menu.subtitle")),
            TextFont {
                font: bold_italic.clone().into(),
                font_size: FontSize::Px(22.0),
                ..default()
            },
            TextLayout::justify(Justify::Center),
            TextColor(sub_color),
            Transform::from_xyz(0.0, 214.0, 2.0),
        ));

        // --- Khoảng trống giữa: để thoáng mắt cho nền gradient HSL ---

        // --- Nửa dưới: Cụm 2 nút chức năng chính (`Classic`, `Setting`) ---
        spawn_menu_main_button(
            parent,
            MenuButtonKind::Classic,
            MENU_CLASSIC_CENTER,
            menu_art.btn_classic.clone(),
            menu_art.icon_infinity.clone(),
            bold_italic.clone(),
            loc.t("menu.classic"),
        );
        spawn_menu_main_button(
            parent,
            MenuButtonKind::Setting,
            MENU_SETTING_CENTER,
            menu_art.btn_setting.clone(),
            menu_art.icon_gear.clone(),
            bold_italic.clone(),
            loc.t("menu.setting"),
        );

        // --- Góc dưới cùng: Nút nhỏ `Exit` ---
        parent
            .spawn((
                MenuButtonVisual {
                    kind: MenuButtonKind::Exit,
                    base_y: MENU_EXIT_CENTER.y,
                },
                Sprite {
                    image: menu_art.btn_exit.clone(),
                    custom_size: Some(MENU_EXIT_SIZE),
                    ..default()
                },
                Transform::from_xyz(MENU_EXIT_CENTER.x, MENU_EXIT_CENTER.y, 2.0),
                Visibility::Inherited,
            ))
            .with_children(|btn| {
                btn.spawn((
                    Sprite {
                        image: menu_art.icon_exit.clone(),
                        custom_size: Some(Vec2::splat(30.0)),
                        color: Color::WHITE,
                        ..default()
                    },
                    Transform::from_xyz(-46.0, 2.0, 0.2),
                ));
                btn.spawn((
                    Text2d::new(loc.t("menu.exit")),
                    TextFont {
                        font: bold_italic.clone().into(),
                        font_size: FontSize::Px(26.0),
                        ..default()
                    },
                    TextLayout::justify(Justify::Center),
                    TextColor(Color::WHITE),
                    Transform::from_xyz(18.0, 2.0, 0.2),
                ));
            });
    });

    // === Modal Cài đặt (mở khi bấm nút `Setting`) ===
    let mut settings_root = commands.spawn((
        SettingsOverlay,
        OverlayPanel,
        Sprite::from_color(
            Color::srgba(0.03, 0.06, 0.14, 0.72),
            Vec2::new(theme::CANVAS_MIN_WIDTH, theme::CANVAS_MIN_HEIGHT),
        ),
        Transform::from_translation(Vec3::new(0.0, 0.0, 12.0)),
        Visibility::Hidden,
    ));
    settings_root.with_children(|parent| {
        // Thẻ nền modal.
        parent.spawn((
            Sprite::from_color(Color::srgb(0.11, 0.16, 0.28), Vec2::new(580.0, 560.0)),
            Transform::from_xyz(0.0, -10.0, 0.1),
        ));
        // Tiêu đề.
        parent.spawn((
            Text2d::new(loc.t("settings.title")),
            TextFont {
                font: bold_italic.clone().into(),
                font_size: FontSize::Px(42.0),
                ..default()
            },
            TextLayout::justify(Justify::Center),
            TextColor(Color::WHITE),
            Transform::from_xyz(0.0, 195.0, 0.3),
        ));
        // Hàng 1: Âm lượng.
        parent.spawn((
            Text2d::new(loc.t("settings.volume")),
            TextFont {
                font: regular.clone().into(),
                font_size: FontSize::Px(30.0),
                ..default()
            },
            TextColor(theme::TEXT_MAIN),
            Transform::from_xyz(-150.0, 90.0, 0.3),
        ));
        parent
            .spawn((
                Sprite {
                    image: menu_art.btn_small.clone(),
                    custom_size: Some(SET_VOL_BTN_SIZE),
                    ..default()
                },
                Transform::from_xyz(SET_VOL_MINUS_CENTER.x, SET_VOL_MINUS_CENTER.y, 0.3),
            ))
            .with_children(|b| {
                b.spawn((
                    Text2d::new("-"),
                    TextFont {
                        font: bold.clone().into(),
                        font_size: FontSize::Px(34.0),
                        ..default()
                    },
                    TextColor(Color::WHITE),
                    Transform::from_xyz(0.0, 2.0, 0.1),
                ));
            });
        parent.spawn((
            SettingsVolumeValue,
            Text2d::new("100%"),
            TextFont {
                font: bold.clone().into(),
                font_size: FontSize::Px(28.0),
                ..default()
            },
            TextColor(theme::ACCENT),
            Transform::from_xyz(145.0, 90.0, 0.3),
        ));
        parent
            .spawn((
                Sprite {
                    image: menu_art.btn_small.clone(),
                    custom_size: Some(SET_VOL_BTN_SIZE),
                    ..default()
                },
                Transform::from_xyz(SET_VOL_PLUS_CENTER.x, SET_VOL_PLUS_CENTER.y, 0.3),
            ))
            .with_children(|b| {
                b.spawn((
                    Text2d::new("+"),
                    TextFont {
                        font: bold.clone().into(),
                        font_size: FontSize::Px(34.0),
                        ..default()
                    },
                    TextColor(Color::WHITE),
                    Transform::from_xyz(0.0, 2.0, 0.1),
                ));
            });
        // Hàng 2: Rung màn hình.
        parent.spawn((
            Text2d::new(loc.t("settings.shake")),
            TextFont {
                font: regular.clone().into(),
                font_size: FontSize::Px(30.0),
                ..default()
            },
            TextColor(theme::TEXT_MAIN),
            Transform::from_xyz(-120.0, -10.0, 0.3),
        ));
        parent
            .spawn((
                Sprite {
                    image: menu_art.btn_small.clone(),
                    custom_size: Some(SET_TOGGLE_SIZE),
                    ..default()
                },
                Transform::from_xyz(SET_SHAKE_CENTER.x, SET_SHAKE_CENTER.y, 0.3),
            ))
            .with_children(|b| {
                b.spawn((
                    SettingsShakeValue,
                    Text2d::new(loc.t("settings.on")),
                    TextFont {
                        font: bold.clone().into(),
                        font_size: FontSize::Px(26.0),
                        ..default()
                    },
                    TextColor(Color::WHITE),
                    Transform::from_xyz(0.0, 2.0, 0.1),
                ));
            });
        // Hàng 3: Toàn màn hình.
        parent.spawn((
            Text2d::new(loc.t("settings.fullscreen")),
            TextFont {
                font: regular.clone().into(),
                font_size: FontSize::Px(30.0),
                ..default()
            },
            TextColor(theme::TEXT_MAIN),
            Transform::from_xyz(-120.0, -110.0, 0.3),
        ));
        parent
            .spawn((
                Sprite {
                    image: menu_art.btn_small.clone(),
                    custom_size: Some(SET_TOGGLE_SIZE),
                    ..default()
                },
                Transform::from_xyz(SET_FULL_CENTER.x, SET_FULL_CENTER.y, 0.3),
            ))
            .with_children(|b| {
                b.spawn((
                    SettingsFullscreenValue,
                    Text2d::new(loc.t("settings.off")),
                    TextFont {
                        font: bold.clone().into(),
                        font_size: FontSize::Px(26.0),
                        ..default()
                    },
                    TextColor(Color::WHITE),
                    Transform::from_xyz(0.0, 2.0, 0.1),
                ));
            });
        // Nút Đóng.
        parent
            .spawn((
                Sprite {
                    image: menu_art.btn_classic.clone(),
                    custom_size: Some(SET_CLOSE_SIZE),
                    ..default()
                },
                Transform::from_xyz(SET_CLOSE_CENTER.x, SET_CLOSE_CENTER.y, 0.3),
            ))
            .with_children(|b| {
                b.spawn((
                    Text2d::new(loc.t("settings.close")),
                    TextFont {
                        font: bold_italic.clone().into(),
                        font_size: FontSize::Px(30.0),
                        ..default()
                    },
                    TextColor(Color::WHITE),
                    Transform::from_xyz(0.0, 2.0, 0.1),
                ));
            });
    });
}

/// Cập nhật nền gradient HSL mượt theo thời gian + nhấp nhô nhẹ cho logo `GRIDCALM` + hover nút.
fn animate_menu(
    time: Res<Time>,
    settings_open: Res<SettingsOpen>,
    mut grad: ResMut<MenuGradientRes>,
    mut images: ResMut<Assets<Image>>,
    camera: Option<Single<(&Camera, &GlobalTransform)>>,
    window: Single<&Window>,
    mut subtitle: Query<&mut TextColor, With<MenuSubtitle>>,
    mut letters: Query<(&MenuLogoLetter, &mut Transform), Without<MenuButtonVisual>>,
    mut buttons: Query<(&MenuButtonVisual, &mut Sprite, &mut Transform), Without<MenuLogoLetter>>,
) {
    grad.elapsed += time.delta_secs();
    let pair = menu_art::sample_gradient_pair(grad.elapsed);
    if let Some(mut img) = images.get_mut(&grad.image) {
        if let Some(data) = img.data.as_mut() {
            menu_art::fill_gradient_bytes(data, pair);
        }
    }

    let sub_col = menu_art::subtitle_color(pair);
    for mut color in &mut subtitle {
        color.0 = sub_col;
    }

    for (letter, mut tf) in &mut letters {
        let (dy, dr) = menu_art::logo_bob_offset(letter.phase, grad.elapsed);
        tf.translation.y = letter.base_y + dy;
        tf.rotation = Quat::from_rotation_z(letter.base_rot + dr);
    }

    let cursor = if settings_open.0 {
        None
    } else {
        crate::input::cursor_world(camera, window)
    };
    for (btn, mut sprite, mut tf) in &mut buttons {
        let (center, size) = menu_button_rect(btn.kind);
        let hovered = cursor.is_some_and(|p| hit_rect(p, center, size));
        sprite.color = if hovered {
            Color::srgb(1.10, 1.10, 1.10)
        } else {
            Color::WHITE
        };
        tf.translation.y = if hovered {
            btn.base_y + 3.0
        } else {
            btn.base_y
        };
    }
}

#[inline]
fn menu_button_rect(kind: MenuButtonKind) -> (Vec2, Vec2) {
    match kind {
        MenuButtonKind::Classic => (MENU_CLASSIC_CENTER, MENU_BTN_SIZE),
        MenuButtonKind::Setting => (MENU_SETTING_CENTER, MENU_BTN_SIZE),
        MenuButtonKind::Exit => (MENU_EXIT_CENTER, MENU_EXIT_SIZE),
    }
}

#[inline]
fn hit_rect(pos: Vec2, center: Vec2, size: Vec2) -> bool {
    let d = (pos - center).abs();
    d.x <= size.x * 0.5 && d.y <= size.y * 0.5
}

/// Đồng bộ chữ trong modal Cài đặt theo `SettingsRes`.
fn sync_settings_text(
    settings_open: Res<SettingsOpen>,
    settings: Res<SettingsRes>,
    loc: Res<Localization>,
    mut vol_q: Query<
        &mut Text2d,
        (
            With<SettingsVolumeValue>,
            Without<SettingsShakeValue>,
            Without<SettingsFullscreenValue>,
        ),
    >,
    mut shake_q: Query<
        &mut Text2d,
        (
            With<SettingsShakeValue>,
            Without<SettingsVolumeValue>,
            Without<SettingsFullscreenValue>,
        ),
    >,
    mut full_q: Query<
        &mut Text2d,
        (
            With<SettingsFullscreenValue>,
            Without<SettingsVolumeValue>,
            Without<SettingsShakeValue>,
        ),
    >,
) {
    if !settings_open.0 {
        return;
    }
    let vol_pct = format!(
        "{}%",
        (settings.0.volume.clamp(0.0, 1.0) * 100.0).round() as i32
    );
    for mut t in &mut vol_q {
        if t.0 != vol_pct {
            t.0 = vol_pct.clone();
        }
    }
    let shake_txt = if settings.0.screen_shake {
        loc.t("settings.on")
    } else {
        loc.t("settings.off")
    };
    for mut t in &mut shake_q {
        if t.0 != shake_txt {
            t.0 = shake_txt.clone();
        }
    }
    let full_txt = if settings.0.fullscreen {
        loc.t("settings.on")
    } else {
        loc.t("settings.off")
    };
    for mut t in &mut full_q {
        if t.0 != full_txt {
            t.0 = full_txt.clone();
        }
    }
}

/// Menu & Settings: xử lý click nút `Classic`, `Setting`, `Exit`, phím `Enter`/`Space`/`Esc`.
fn handle_menu_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut mouse: MessageReader<MouseButtonInput>,
    mut click_w: MessageWriter<UiClick>,
    mut exit_w: MessageWriter<AppExit>,
    mut settings_open: ResMut<SettingsOpen>,
    mut settings: ResMut<SettingsRes>,
    camera: Option<Single<(&Camera, &GlobalTransform)>>,
    mut window: Single<&mut Window>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    if settings_open.0 {
        if keys.just_pressed(KeyCode::Escape) {
            click_w.write(UiClick);
            settings_open.0 = false;
            return;
        }
        let pos = camera
            .map(|c| *c)
            .zip(window.cursor_position())
            .and_then(|((cam, tf), p)| cam.viewport_to_world_2d(tf, p).ok());
        for event in mouse.read() {
            if event.button != MouseButton::Left || event.state != ButtonState::Pressed {
                continue;
            }
            let Some(pos) = pos else { continue };
            if hit_rect(pos, SET_VOL_MINUS_CENTER, SET_VOL_BTN_SIZE) {
                click_w.write(UiClick);
                settings.0.volume = (settings.0.volume - 0.25).clamp(0.0, 1.0);
                let _ = persistence::save_settings(&persistence::data_dir(), &settings.0);
            } else if hit_rect(pos, SET_VOL_PLUS_CENTER, SET_VOL_BTN_SIZE) {
                click_w.write(UiClick);
                settings.0.volume = (settings.0.volume + 0.25).clamp(0.0, 1.0);
                let _ = persistence::save_settings(&persistence::data_dir(), &settings.0);
            } else if hit_rect(pos, SET_SHAKE_CENTER, SET_TOGGLE_SIZE) {
                click_w.write(UiClick);
                settings.0.screen_shake = !settings.0.screen_shake;
                let _ = persistence::save_settings(&persistence::data_dir(), &settings.0);
            } else if hit_rect(pos, SET_FULL_CENTER, SET_TOGGLE_SIZE) {
                click_w.write(UiClick);
                settings.0.fullscreen = !settings.0.fullscreen;
                window.mode = if settings.0.fullscreen {
                    WindowMode::BorderlessFullscreen(MonitorSelection::Current)
                } else {
                    WindowMode::Windowed
                };
                let _ = persistence::save_settings(&persistence::data_dir(), &settings.0);
            } else if hit_rect(pos, SET_CLOSE_CENTER, SET_CLOSE_SIZE) {
                click_w.write(UiClick);
                settings_open.0 = false;
            }
        }
        return;
    }

    if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Space) {
        click_w.write(UiClick);
        next_state.set(AppState::Playing);
        return;
    }
    let pos = camera
        .map(|c| *c)
        .zip(window.cursor_position())
        .and_then(|((cam, tf), p)| cam.viewport_to_world_2d(tf, p).ok());
    for event in mouse.read() {
        if event.button == MouseButton::Left && event.state == ButtonState::Pressed {
            let Some(pos) = pos else { continue };
            if hit_rect(pos, MENU_CLASSIC_CENTER, MENU_BTN_SIZE) {
                click_w.write(UiClick);
                next_state.set(AppState::Playing);
                return;
            } else if hit_rect(pos, MENU_SETTING_CENTER, MENU_BTN_SIZE) {
                click_w.write(UiClick);
                settings_open.0 = true;
                return;
            } else if hit_rect(pos, MENU_EXIT_CENTER, MENU_EXIT_SIZE) {
                click_w.write(UiClick);
                exit_w.write(AppExit::Success);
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
    settings_open: Res<SettingsOpen>,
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
            Without<SettingsOverlay>,
        ),
    >,
    mut settings_vis: Query<
        &mut Visibility,
        (
            With<SettingsOverlay>,
            Without<PauseOverlay>,
            Without<GameOverOverlay>,
            Without<MenuOverlay>,
        ),
    >,
    mut newbest: Query<
        &mut Visibility,
        (
            With<NewBestText>,
            Without<PauseOverlay>,
            Without<GameOverOverlay>,
            Without<MenuOverlay>,
            Without<SettingsOverlay>,
        ),
    >,
    mut hud: Query<&mut Visibility, (With<HudText>, Without<ComboText>)>,
    mut combo_vis: Query<&mut Visibility, (With<ComboText>, Without<ScoreText>)>,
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
    let cur = *state.get();
    let pause_v = if cur == AppState::Paused {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    for mut vis in &mut pause {
        *vis = pause_v;
    }
    let over_v = if cur == AppState::GameOver {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    for mut vis in &mut over {
        *vis = over_v;
    }
    let menu_v = if cur == AppState::Menu {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    for mut vis in &mut menu {
        *vis = menu_v;
    }
    let set_v = if cur == AppState::Menu && settings_open.0 {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    for mut vis in &mut settings_vis {
        *vis = set_v;
    }
    // "KỶ LỤC MỚI!" chỉ hiện trên overlay Game Over khi ván vừa phá kỷ lục.
    // Bắt buộc kiểm tra state vì `Visibility::Visible` của entity con ghi đè
    // `Visibility::Hidden` của entity cha trong Bevy.
    let newbest_v = if cur == AppState::GameOver && scores.new_best {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    for mut vis in &mut newbest {
        *vis = newbest_v;
    }
    // HUD thuộc ván đấu: ẩn hẳn ở Menu, hiện ở Playing/Paused/GameOver. Combo
    // nằm ngoài vòng này — `handle_hud_messages` quản visibility theo ngưỡng
    // combo ≥ 2, ở đây chỉ ép ẩn khi ở Menu để không hiện chữ combo mẫu lúc mở app.
    let hud_v = if cur == AppState::Menu {
        Visibility::Hidden
    } else {
        Visibility::Visible
    };
    for mut vis in &mut hud {
        *vis = hud_v;
    }
    if cur == AppState::Menu {
        for mut vis in &mut combo_vis {
            *vis = Visibility::Hidden;
        }
    }
}
