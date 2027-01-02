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
use crate::auth::{Auth, Provider, View};
use crate::block_art::BlockArt;
use crate::core_bridge::{ComboUpdated, GameOverEv, RestartIntent, ScoreChanged, SessionRes};
use crate::i18n::Localization;
use crate::menu_art::{self, MenuArtAssets, MenuGradientRes};
use crate::persistence::{self, ScoresRes, SettingsRes};
use crate::theme;
use crate::transition::{Destination, Transition, TransitionPlugin};
use bevy::app::AppExit;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::text::Font;
use bevy::window::{MonitorSelection, WindowMode};

/// Kích thước & vị trí cụm nút trên Menu chính (canvas tối thiểu 1080×1350,
/// `x ∈ [-380, 380]`, `y ∈ [-675, 675]`; cửa sổ rộng hơn chỉ thêm nền gradient
/// hai bên vì cụm nút căn giữa).
pub const MENU_BTN_SIZE: Vec2 = Vec2::new(440.0, 116.0);
pub const MENU_CLASSIC_CENTER: Vec2 = Vec2::new(0.0, -210.0);
pub const MENU_SETTING_CENTER: Vec2 = Vec2::new(0.0, -358.0);
const ACCOUNT_SIZE: Vec2 = Vec2::new(340., 74.);
const PROVIDER_SIZE: Vec2 = Vec2::new(520., 76.);
const GOOGLE_CENTER: Vec2 = Vec2::new(0., 72.);
const DISCORD_CENTER: Vec2 = Vec2::new(0., -26.);
const AUTH_ACTION: Vec2 = Vec2::new(0., -130.);
const AUTH_CLOSE: Vec2 = Vec2::new(0., -246.);

fn account_center(projection: &Projection) -> Vec2 {
    match projection {
        Projection::Orthographic(cam) => {
            cam.area.max - Vec2::new(ACCOUNT_SIZE.x * 0.5 + 32., ACCOUNT_SIZE.y * 0.5 + 32.)
        }
        _ => Vec2::new(330., 600.),
    }
}
#[derive(Component)]
struct AccountAnchor;
#[derive(Component)]
struct AccountOverlay;

#[derive(Clone, Copy)]
pub(crate) enum HoverScope {
    Menu,
    Settings,
    Account,
    Provider(Provider),
    AccountAction,
}

#[derive(Component)]
pub(crate) struct HoverButton {
    size: Vec2,
    scope: HoverScope,
    tint: Color,
}

impl HoverButton {
    pub(crate) fn new(size: Vec2, scope: HoverScope) -> Self {
        Self::tinted(size, scope, Color::WHITE)
    }

    fn tinted(size: Vec2, scope: HoverScope, tint: Color) -> Self {
        Self { size, scope, tint }
    }
}

fn provider_disabled(auth: &Auth, provider: Provider) -> bool {
    auth.waiting()
        || matches!(
            auth.view,
            View::Offline | View::LogoutFailed | View::CancelFailed
        )
        || auth
            .user
            .as_ref()
            .is_some_and(|user| user.providers.iter().any(|name| name == provider.name()))
}

fn account_action_enabled(auth: &Auth) -> bool {
    !matches!(auth.view, View::Busy | View::Cancelling)
        && (auth.user.is_some()
            || matches!(
                auth.view,
                View::Pairing(_) | View::CancelFailed | View::Offline
            ))
}

fn hover_buttons(
    time: Res<Time>,
    state: Res<State<AppState>>,
    settings: Res<SettingsOpen>,
    auth: Res<Auth>,
    transition: Res<Transition>,
    camera: Option<Single<(&Camera, &GlobalTransform)>>,
    window: Single<&Window>,
    mut buttons: Query<(&HoverButton, &GlobalTransform, &mut Transform, &mut Sprite)>,
) {
    let cursor = crate::input::cursor_world(camera, window);
    let blend = 1. - (-16. * time.delta_secs()).exp();
    for (button, global, mut tf, mut sprite) in &mut buttons {
        let enabled = match button.scope {
            HoverScope::Menu => !settings.0 && !auth.open,
            HoverScope::Settings => settings.0 && !auth.open,
            HoverScope::Account => auth.open,
            HoverScope::Provider(provider) => auth.open && !provider_disabled(&auth, provider),
            HoverScope::AccountAction => auth.open && account_action_enabled(&auth),
        };
        let interactive = enabled && *state.get() == AppState::Menu && !transition.active();
        let hovered = interactive
            && cursor
                .is_some_and(|pos| hit_rect(pos, global.translation().truncate(), button.size));
        tf.scale = tf
            .scale
            .lerp(Vec3::splat(if hovered { 1.045 } else { 1. }), blend);
        let tint = button.tint.to_srgba();
        let light = if hovered { 1.12 } else { 1. };
        let disabled = match button.scope {
            HoverScope::Provider(provider) => provider_disabled(&auth, provider),
            HoverScope::AccountAction => !account_action_enabled(&auth),
            _ => false,
        };
        sprite.color = Color::srgba(
            (tint.red * light).min(1.),
            (tint.green * light).min(1.),
            (tint.blue * light).min(1.),
            if disabled { 0.45 } else { tint.alpha },
        );
    }
}

/// Nút nhỏ `Exit` ở góc dưới-phải của cụm menu căn giữa.
pub const MENU_EXIT_SIZE: Vec2 = Vec2::new(190.0, 62.0);
pub const MENU_EXIT_CENTER: Vec2 = Vec2::new(260.0, -595.0);

/// Vị trí các nút trong modal Cài đặt (toạ độ thế giới).
const SET_VOL_MINUS_CENTER: Vec2 = Vec2::new(34.0, 90.0);
const SET_VOL_PLUS_CENTER: Vec2 = Vec2::new(256.0, 90.0);
const SET_VOL_BTN_SIZE: Vec2 = Vec2::new(72.0, 56.0);
const SET_SHAKE_CENTER: Vec2 = Vec2::new(145.0, -10.0);
const SET_FULL_CENTER: Vec2 = Vec2::new(145.0, -110.0);
const SET_TOGGLE_SIZE: Vec2 = Vec2::new(160.0, 58.0);
const SET_CLOSE_CENTER: Vec2 = Vec2::new(0.0, -215.0);
const SET_CLOSE_SIZE: Vec2 = Vec2::new(220.0, 68.0);

const ACTION_SIZE: Vec2 = Vec2::new(368., 96.);
const PAUSE_ACTION: Vec2 = Vec2::new(0., 34.);
const OVER_ACTION: Vec2 = Vec2::new(0., -102.);
const BACK_OFFSET: Vec2 = Vec2::new(0., -118.);

#[derive(Resource, Default)]
pub struct SettingsOpen(pub bool);

#[derive(Component)]
pub struct ScoreText;

#[derive(Component)]
pub struct ComboText(String);

#[derive(Component)]
struct ComboLetter(usize);

#[derive(Component)]
struct RecordToast;

/// Đánh dấu chữ HUD thuộc ván đấu (tiêu đề/điểm/kỷ lục/combo/gợi ý) để ẩn
/// hẳn ở Menu. ComboText cũng mang marker này nhưng visibility của nó do
/// `handle_hud_messages` quản lý theo ngưỡng combo ≥ 2 (xem `sync_overlays`).
#[derive(Component)]
pub struct HudText;

#[derive(Component)]
struct HudHint;

#[derive(Component)]
enum GameButton {
    Pause,
    Action,
}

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
enum AccountText {
    Status,
    Profile,
    Button,
    Google,
    Discord,
    Action,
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

/// Gói tài nguyên vẽ UI Classic: 3 mặt chữ + texture procedural.
pub struct ClassicTheme {
    pub regular: Handle<Font>,
    pub bold: Handle<Font>,
    pub bold_italic: Handle<Font>,
    pub block_art: BlockArt,
}

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(TransitionPlugin)
            .init_resource::<SettingsOpen>()
            .add_systems(Update, hover_buttons)
            .add_systems(
                Update,
                hover_game_buttons.run_if(not(in_state(AppState::Menu))),
            )
            .add_systems(
                Update,
                (
                    handle_hud_messages,
                    sync_overlays,
                    animate_combo,
                    show_record_toast,
                )
                    .chain()
                    .in_set(crate::core_bridge::Turn::Display),
            )
            .add_systems(
                Update,
                (animate_menu, crate::menu_decor::animate, sync_settings_text)
                    .run_if(in_state(AppState::Menu)),
            )
            .add_systems(Update, sync_account)
            .add_systems(
                Update,
                (
                    handle_menu_input.run_if(in_state(AppState::Menu)),
                    handle_overlay_input.run_if(|state: Res<State<AppState>>| {
                        matches!(state.get(), AppState::Paused | AppState::GameOver)
                    }),
                )
                    .in_set(crate::core_bridge::Turn::Input),
            );
    }
}

fn hover_game_buttons(
    time: Res<Time>,
    transition: Res<Transition>,
    state: Res<State<AppState>>,
    camera: Option<Single<(&Camera, &GlobalTransform)>>,
    window: Single<&Window>,
    mut buttons: Query<(&GameButton, &mut Transform, &mut Sprite)>,
) {
    let cursor = (!transition.active())
        .then(|| crate::input::cursor_world(camera, window))
        .flatten();
    for (button, mut tf, mut sprite) in &mut buttons {
        let hovered = cursor.is_some_and(|p| match button {
            GameButton::Pause => *state.get() == AppState::Playing && crate::input::pause_hit(p),
            GameButton::Action => hit_rect(p, tf.translation.truncate(), ACTION_SIZE),
        });
        let target = Vec3::splat(if hovered { 1.045 } else { 1. });
        tf.scale = tf.scale.lerp(target, 1. - (-16. * time.delta_secs()).exp());
        sprite.color = if hovered {
            Color::srgb(1.12, 1.12, 1.12)
        } else {
            Color::WHITE
        };
    }
}

fn spawn_actions(
    parent: &mut ChildSpawnerCommands,
    center: Vec2,
    primary: &str,
    art: &MenuArtAssets,
    font: &Handle<Font>,
    loc: &Localization,
) {
    for (pos, label, image) in [
        (center, primary, &art.btn_classic),
        (center + BACK_OFFSET, "menu.back", &art.btn_exit),
    ] {
        parent
            .spawn((
                GameButton::Action,
                Sprite {
                    image: image.clone(),
                    custom_size: Some(ACTION_SIZE),
                    ..default()
                },
                Transform::from_translation(pos.extend(1.)),
            ))
            .with_child((
                Text2d::new(loc.t(label)),
                TextFont {
                    font: font.clone().into(),
                    font_size: FontSize::Px(36.),
                    ..default()
                },
                TextColor(Color::WHITE),
                TextLayout::justify(Justify::Center),
                Transform::from_xyz(0., 4., 0.1),
            ));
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
    classic: ClassicTheme,
    menu_grad: &MenuGradientRes,
    menu_art: &MenuArtAssets,
) {
    let ClassicTheme {
        regular,
        bold,
        bold_italic,
        block_art,
    } = classic;
    commands.spawn((
        HudText,
        OverlayPanel,
        Sprite::from_image(block_art.backdrop.clone()),
        Transform::from_xyz(0., 0., -10.),
        Visibility::Hidden,
    ));
    // Các cụm ô mờ ở rìa canvas gợi hình mảnh ghép, nằm sau bàn chơi.
    for (x, y, angle, shape) in [
        (-495., 380., 0.28, [(0, 0), (0, 1), (0, 2), (1, 0)]),
        (485., 100., -0.22, [(0, 0), (1, 0), (0, 1), (0, -1)]),
        (-525., -225., -0.32, [(0, 0), (1, 0), (1, 1), (2, 1)]),
        (520., -500., 0.3, [(0, 0), (-1, 0), (0, 1), (-1, 1)]),
    ] {
        commands
            .spawn((
                HudText,
                Transform::from_xyz(x, y, -6.).with_rotation(Quat::from_rotation_z(angle)),
                Visibility::Hidden,
            ))
            .with_children(|parent| {
                for (dx, dy) in shape {
                    parent.spawn((
                        Sprite {
                            image: block_art.flash.clone(),
                            color: Color::srgba(0.7, 0.9, 1., 0.065),
                            custom_size: Some(Vec2::splat(38.)),
                            ..default()
                        },
                        Transform::from_xyz(dx as f32 * 43., dy as f32 * 43., 0.),
                    ));
                }
            });
    }
    for (pos, size, image, z) in [
        (
            Vec2::new(-289., 590.),
            Vec2::new(226., 94.),
            block_art.card.clone(),
            2.,
        ),
        (
            Vec2::new(-355., 590.),
            Vec2::splat(61.),
            block_art.crown.clone(),
            3.,
        ),
    ] {
        commands.spawn((
            HudText,
            Sprite {
                image,
                custom_size: Some(size),
                ..default()
            },
            Transform::from_translation(pos.extend(z)),
            Visibility::Hidden,
        ));
    }
    commands
        .spawn((
            HudText,
            GameButton::Pause,
            Sprite {
                image: menu_art.btn_small.clone(),
                custom_size: Some(Vec2::splat(88.)),
                ..default()
            },
            Transform::from_translation(theme::PAUSE_POS.extend(3.)),
            Visibility::Hidden,
        ))
        .with_children(|parent| {
            for dx in [-10., 10.] {
                parent.spawn((
                    Sprite::from_color(Color::WHITE, Vec2::new(10., 36.)),
                    Transform::from_xyz(dx, 4., 1.),
                ));
            }
        });
    for (key, x, y, color) in [
        ("hud.best_label", -252., 611., Color::srgb_u8(255, 220, 128)),
        ("hud.score_label", 0., 641., Color::srgb_u8(144, 242, 234)),
    ] {
        text_entity(
            commands,
            bold.clone(),
            loc.t(key),
            21.,
            color,
            Vec3::new(x, y, 4.),
        )
        .insert((HudText, Visibility::Hidden));
    }
    for (i, &x) in theme::TRAY_SLOT_X.iter().enumerate() {
        commands.spawn((
            HudText,
            Sprite {
                image: block_art.card.clone(),
                custom_size: Some(Vec2::new(54., 43.)),
                ..default()
            },
            Transform::from_xyz(x, -586., 2.),
            Visibility::Hidden,
        ));
        text_entity(
            commands,
            bold.clone(),
            loc.t_fmt("hud.slot", &[("key", &(i + 1).to_string())]),
            25.,
            theme::TEXT_MAIN,
            Vec3::new(x, -585., 3.),
        )
        .insert((HudText, Visibility::Hidden));
    }
    text_entity(
        commands,
        bold_italic.clone(),
        loc.t_fmt("hud.number", &[("score", "0")]),
        78.,
        Color::WHITE,
        Vec3::new(0., 579., 4.),
    )
    .insert((
        ScoreText,
        HudText,
        Visibility::Hidden,
        bevy::sprite::Text2dShadow {
            offset: Vec2::new(2., -5.),
            color: Color::srgba(0.02, 0.04, 0.16, 0.5),
        },
    ));
    text_entity(
        commands,
        bold.clone(),
        loc.t_fmt("hud.number", &[("score", "0")]),
        33.,
        Color::srgb_u8(255, 215, 71),
        Vec3::new(-252., 574., 4.),
    )
    .insert((BestText, HudText, Visibility::Hidden));
    let mut combo = text_entity(
        commands,
        bold.clone(),
        String::new(),
        30.0,
        theme::ACCENT,
        Vec3::new(0.0, -639.0, 4.0),
    );
    combo
        .insert(ComboText(String::new()))
        .insert(HudText)
        .insert(Visibility::Hidden)
        .with_children(|line| {
            for i in 0..64 {
                line.spawn((
                    ComboLetter(i),
                    TextSpan::default(),
                    TextFont {
                        font: bold.clone().into(),
                        font_size: FontSize::Px(30.),
                        ..default()
                    },
                    TextColor(theme::ACCENT),
                ));
            }
        });
    text_entity(
        commands,
        bold.clone(),
        String::new(),
        28.,
        Color::srgb_u8(255, 220, 128),
        Vec3::new(0., 454., 8.),
    )
    .insert((RecordToast, Visibility::Hidden));
    let mut hint = text_entity(
        commands,
        regular.clone(),
        loc.t("hud.hint"),
        23.0,
        Color::srgb_u8(197, 216, 246),
        Vec3::new(0.0, -639.0, 4.0),
    );
    hint.insert((HudText, HudHint, Visibility::Hidden));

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
        // Thẻ phía sau chữ Tạm dừng.
        parent.spawn((
            Sprite {
                image: menu_art.icon_infinity.clone(),
                custom_size: Some(Vec2::splat(90.)),
                ..default()
            },
            Transform::from_xyz(0., 245., 1.),
        ));
        parent.spawn((
            PauseOverlay,
            Sprite {
                image: block_art.card.clone(),
                custom_size: Some(Vec2::new(620.0, 490.0)),
                ..default()
            },
            Transform::from_translation(Vec3::new(0.0, 0.0, 0.5)),
        ));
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
            Transform::from_translation(Vec3::new(0.0, 154.0, 1.0)),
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
            Transform::from_translation(Vec3::new(0.0, -181.0, 1.0)),
        ));
        spawn_actions(parent, PAUSE_ACTION, "pause.resume", menu_art, &bold, loc);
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
        // Thẻ phía sau chữ Game Over.
        parent.spawn((
            Sprite {
                image: block_art.crown.clone(),
                custom_size: Some(Vec2::splat(104.)),
                ..default()
            },
            Transform::from_xyz(0., 330., 1.),
        ));
        parent.spawn((
            GameOverOverlay,
            Sprite {
                image: block_art.card.clone(),
                custom_size: Some(Vec2::new(680.0, 650.0)),
                ..default()
            },
            Transform::from_translation(Vec3::new(0.0, 5.0, 0.5)),
        ));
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
            Transform::from_translation(Vec3::new(0.0, 235.0, 1.0)),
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
            Transform::from_translation(Vec3::new(0.0, 143.0, 1.0)),
        ));
        score.insert(GameOverScoreText);
        let mut newbest = parent.spawn((
            Text2d::new(""),
            TextFont {
                font: bold.clone().into(),
                font_size: FontSize::Px(36.0),
                ..default()
            },
            TextLayout::justify(Justify::Center),
            TextColor(theme::ACCENT),
            Transform::from_translation(Vec3::new(0.0, 8.0, 1.0)),
        ));
        newbest.insert((NewBestText, GameOverScoreText, Visibility::Hidden));
        let mut best = parent.spawn((
            GameOverOverlay,
            Text2d::new(loc.t_fmt("gameover.previous", &[("best", "0")])),
            TextFont {
                font: regular.clone().into(),
                font_size: FontSize::Px(30.0),
                ..default()
            },
            TextLayout::justify(Justify::Center),
            TextColor(theme::TEXT_DIM),
            Transform::from_translation(Vec3::new(0.0, 77.0, 1.0)),
        ));
        best.insert(BestText);
        spawn_actions(
            parent,
            OVER_ACTION,
            "gameover.restart",
            menu_art,
            &bold,
            loc,
        );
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
        crate::menu_decor::spawn(parent, &block_art, menu_art, &regular, loc);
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

        parent
            .spawn((
                AccountAnchor,
                HoverButton::new(ACCOUNT_SIZE, HoverScope::Menu),
                Sprite {
                    image: menu_art.btn_exit.clone(),
                    custom_size: Some(ACCOUNT_SIZE),
                    ..default()
                },
                Transform::from_xyz(330., 600., 2.),
            ))
            .with_child((
                AccountText::Button,
                Text2d::new(loc.t("auth.login")),
                TextFont {
                    font: bold.clone().into(),
                    font_size: FontSize::Px(28.),
                    ..default()
                },
                TextLayout::justify(Justify::Center),
                TextColor(Color::WHITE),
                Transform::from_xyz(0., 2., 0.2),
            ));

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

    commands
        .spawn((
            AccountOverlay,
            OverlayPanel,
            Sprite::from_color(
                Color::srgba(0.03, 0.06, 0.14, 0.88),
                Vec2::new(theme::CANVAS_MIN_WIDTH, theme::CANVAS_MIN_HEIGHT),
            ),
            Transform::from_xyz(0., 0., 13.),
            Visibility::Hidden,
        ))
        .with_children(|parent| {
            parent.spawn((
                Sprite {
                    image: block_art.card.clone(),
                    custom_size: Some(Vec2::new(920., 860.)),
                    ..default()
                },
                Transform::from_xyz(0., 0., 0.1),
            ));
            for (i, id) in gridcalm_core::piece::ColorId::ALL.into_iter().enumerate() {
                parent.spawn((
                    Sprite {
                        image: block_art.block(id),
                        custom_size: Some(Vec2::splat(30.)),
                        ..default()
                    },
                    Transform::from_xyz((i as f32 - 3.) * 42., 385., 0.3),
                ));
            }
            parent.spawn((
                Text2d::new(loc.t("auth.cloud_pending")),
                TextFont {
                    font: regular.clone().into(),
                    font_size: FontSize::Px(22.),
                    ..default()
                },
                TextLayout::justify(Justify::Center),
                TextColor(theme::TEXT_DIM),
                Transform::from_xyz(0., -348., 0.3),
            ));
            for (kind, y, size) in [
                (AccountText::Profile, 300., 28.),
                (AccountText::Status, 178., 25.),
            ] {
                parent.spawn((
                    kind,
                    Text2d::new(""),
                    TextFont {
                        font: bold.clone().into(),
                        font_size: FontSize::Px(size),
                        ..default()
                    },
                    TextLayout::justify(Justify::Center),
                    TextColor(Color::WHITE),
                    Transform::from_xyz(0., y, 0.3),
                ));
            }
            for (kind, center, scope, image) in [
                (
                    AccountText::Google,
                    GOOGLE_CENTER,
                    HoverScope::Provider(Provider::Google),
                    &menu_art.provider_google,
                ),
                (
                    AccountText::Discord,
                    DISCORD_CENTER,
                    HoverScope::Provider(Provider::Discord),
                    &menu_art.provider_discord,
                ),
                (
                    AccountText::Action,
                    AUTH_ACTION,
                    HoverScope::AccountAction,
                    &menu_art.btn_exit,
                ),
            ] {
                parent
                    .spawn((
                        HoverButton::new(PROVIDER_SIZE, scope),
                        Sprite {
                            image: image.clone(),
                            custom_size: Some(PROVIDER_SIZE),
                            ..default()
                        },
                        Transform::from_translation(center.extend(0.2)),
                    ))
                    .with_child((
                        kind,
                        Text2d::new(""),
                        TextFont {
                            font: bold.clone().into(),
                            font_size: FontSize::Px(28.),
                            ..default()
                        },
                        TextLayout::justify(Justify::Center),
                        TextColor(Color::WHITE),
                        Transform::from_xyz(0., 2., 0.1),
                    ));
            }
            parent
                .spawn((
                    HoverButton::new(PROVIDER_SIZE, HoverScope::Account),
                    Sprite {
                        image: menu_art.btn_exit.clone(),
                        custom_size: Some(PROVIDER_SIZE),
                        ..default()
                    },
                    Transform::from_translation(AUTH_CLOSE.extend(0.2)),
                ))
                .with_child((
                    Text2d::new(loc.t("settings.close")),
                    TextFont {
                        font: bold.clone().into(),
                        font_size: FontSize::Px(28.),
                        ..default()
                    },
                    TextLayout::justify(Justify::Center),
                    TextColor(Color::WHITE),
                    Transform::from_xyz(0., 2., 0.1),
                ));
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
            Sprite {
                image: block_art.card.clone(),
                custom_size: Some(Vec2::new(700.0, 560.0)),
                ..default()
            },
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
                HoverButton::new(SET_VOL_BTN_SIZE, HoverScope::Settings),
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
                HoverButton::new(SET_VOL_BTN_SIZE, HoverScope::Settings),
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
                HoverButton::new(SET_TOGGLE_SIZE, HoverScope::Settings),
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
                HoverButton::new(SET_TOGGLE_SIZE, HoverScope::Settings),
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
                HoverButton::new(SET_CLOSE_SIZE, HoverScope::Settings),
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
    transition: Res<Transition>,
    time: Res<Time>,
    settings_open: Res<SettingsOpen>,
    auth: Res<Auth>,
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

    let cursor = if settings_open.0 || auth.open || transition.active() {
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
        let blend = 1. - (-16. * time.delta_secs()).exp();
        let target_y = btn.base_y + if hovered { 5. } else { 0. };
        tf.translation.y += (target_y - tf.translation.y) * blend;
        tf.scale = tf
            .scale
            .lerp(Vec3::splat(if hovered { 1.025 } else { 1. }), blend);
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

fn sync_account(
    auth: Res<Auth>,
    state: Res<State<AppState>>,
    loc: Res<Localization>,
    camera: Single<&Projection, With<Camera2d>>,
    mut anchors: Query<&mut Transform, With<AccountAnchor>>,
    mut overlays: Query<&mut Visibility, With<AccountOverlay>>,
    mut labels: Query<(&AccountText, &mut Text2d, &mut TextColor)>,
) {
    for mut tf in &mut anchors {
        let position = account_center(&camera).extend(2.);
        if tf.translation != position {
            tf.translation = position;
        }
    }
    for mut vis in &mut overlays {
        let desired = if auth.open && *state.get() == AppState::Menu {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *vis != desired {
            *vis = desired;
        }
    }
    if !auth.is_changed() {
        return;
    }
    let status = match &auth.view {
        View::Busy | View::Cancelling => loc.t("auth.busy"),
        View::Pairing(code) => loc.t_fmt("auth.code", &[("code", code)]),
        View::Failed(key) => loc.t(key),
        View::Offline => loc.t("auth.offline"),
        View::LogoutFailed => loc.t("auth.logout_failed"),
        View::CancelFailed => loc.t("auth.cancel_failed"),
        _ => loc.t("auth.optional"),
    };
    let profile = auth.user.as_ref().map_or_else(
        || loc.t("auth.title"),
        |u| {
            let name: String = u
                .display_name
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(28)
                .collect();
            let mut text = loc.t_fmt("auth.profile", &[("name", &name), ("id", &u.id)]);
            if !auth.saved {
                text.push_str(&loc.t("auth.temporary"));
            }
            text
        },
    );
    for (kind, mut text, mut color) in &mut labels {
        let mut disabled = false;
        text.0 = match kind {
            AccountText::Status => status.clone(),
            AccountText::Profile => profile.clone(),
            AccountText::Button => loc.t(if auth.user.is_some() {
                "auth.account"
            } else {
                "auth.login"
            }),
            AccountText::Google | AccountText::Discord => {
                let (provider, name) = if matches!(kind, AccountText::Google) {
                    (Provider::Google, "Google")
                } else {
                    (Provider::Discord, "Discord")
                };
                let linked = auth
                    .user
                    .as_ref()
                    .is_some_and(|u| u.providers.iter().any(|p| p == provider.name()));
                disabled = linked
                    || auth.waiting()
                    || matches!(
                        auth.view,
                        View::Offline | View::LogoutFailed | View::CancelFailed
                    );
                loc.t_fmt(
                    if linked {
                        "auth.provider_linked"
                    } else if auth.user.is_some() {
                        "auth.provider_link"
                    } else {
                        "auth.provider_login"
                    },
                    &[("provider", name)],
                )
            }
            AccountText::Action => {
                let key = match auth.view {
                    View::Pairing(_) | View::CancelFailed => "auth.cancel",
                    View::Offline => "auth.retry",
                    View::Busy | View::Cancelling => {
                        disabled = true;
                        "auth.busy"
                    }
                    _ if auth.user.is_some() => "auth.logout",
                    _ => {
                        disabled = true;
                        "auth.choose"
                    }
                };
                loc.t(key)
            }
        };
        color.0 = if disabled {
            Color::srgb(0.52, 0.59, 0.69)
        } else if matches!(kind, AccountText::Google) {
            Color::srgb(0.10, 0.16, 0.26)
        } else if matches!(kind, AccountText::Status) {
            theme::ACCENT
        } else {
            Color::WHITE
        };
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
#[derive(SystemParam)]
struct Pointer<'w, 's> {
    mouse: Res<'w, ButtonInput<MouseButton>>,
    touches: Res<'w, Touches>,
    camera: Query<'w, 's, (&'static Camera, &'static GlobalTransform), With<Camera2d>>,
}

impl Pointer<'_, '_> {
    fn press(&self, window: &Window) -> Option<Vec2> {
        let pos = self
            .touches
            .iter_just_pressed()
            .next()
            .map(|t| t.start_position())
            .or_else(|| {
                self.mouse
                    .just_pressed(MouseButton::Left)
                    .then(|| window.cursor_position())
                    .flatten()
            })?;
        let (camera, tf) = self.camera.single().ok()?;
        camera.viewport_to_world_2d(tf, pos).ok()
    }
}

fn handle_overlay_input(
    mut transition: ResMut<Transition>,
    state: Res<State<AppState>>,
    pointer: Pointer,
    window: Single<&Window>,
    keys: Res<ButtonInput<KeyCode>>,
    mut next: ResMut<NextState<AppState>>,
    mut sound: MessageWriter<crate::audio::Cue>,
    mut click: MessageWriter<UiClick>,
) {
    if transition.active() {
        return;
    }
    let paused = *state.get() == AppState::Paused;
    let primary = if paused { PAUSE_ACTION } else { OVER_ACTION };
    let pressed = pointer.press(&window);
    let hit = |center| pressed.is_some_and(|p| hit_rect(p, center, ACTION_SIZE));
    if hit(primary + BACK_OFFSET) {
        click.write(UiClick);
        next.set(AppState::Menu);
    } else if paused {
        if hit(primary) || keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::KeyP) {
            sound.write(crate::audio::Cue::Resume);
            next.set(AppState::Playing);
        }
    } else if hit(primary) || keys.just_pressed(KeyCode::KeyR) {
        transition.begin(Destination::Playing);
    }
}

fn handle_menu_input(
    mut transition: ResMut<Transition>,
    mut auth: ResMut<Auth>,
    keys: Res<ButtonInput<KeyCode>>,
    pointer: Pointer,
    links: Query<(&crate::menu_decor::Link, &Transform)>,
    camera_projection: Single<&Projection, With<Camera2d>>,
    mut click_w: MessageWriter<UiClick>,
    mut exit_w: MessageWriter<AppExit>,
    mut settings_open: ResMut<SettingsOpen>,
    mut settings: ResMut<SettingsRes>,
    mut window: Single<&mut Window>,
) {
    if transition.active() {
        return;
    }
    let press = pointer.press(&window);
    if auth.open {
        if keys.just_pressed(KeyCode::Escape)
            || press.is_some_and(|p| hit_rect(p, AUTH_CLOSE, PROVIDER_SIZE))
        {
            click_w.write(UiClick);
            auth.close();
        } else if let Some(pos) = press {
            if hit_rect(pos, GOOGLE_CENTER, PROVIDER_SIZE)
                && !provider_disabled(&auth, Provider::Google)
            {
                click_w.write(UiClick);
                auth.choose(Provider::Google);
            } else if hit_rect(pos, DISCORD_CENTER, PROVIDER_SIZE)
                && !provider_disabled(&auth, Provider::Discord)
            {
                click_w.write(UiClick);
                auth.choose(Provider::Discord);
            } else if hit_rect(pos, AUTH_ACTION, PROVIDER_SIZE) && account_action_enabled(&auth) {
                click_w.write(UiClick);
                auth.activate();
            }
        }
        return;
    }
    if settings_open.0 {
        if keys.just_pressed(KeyCode::Escape) {
            click_w.write(UiClick);
            settings_open.0 = false;
            return;
        }
        if let Some(pos) = press {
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
        transition.begin(Destination::Playing);
        return;
    }
    if let Some(pos) = press {
        if hit_rect(pos, account_center(&camera_projection), ACCOUNT_SIZE) {
            click_w.write(UiClick);
            auth.open = true;
        } else if hit_rect(pos, MENU_CLASSIC_CENTER, MENU_BTN_SIZE) {
            transition.begin(Destination::Playing);
        } else if hit_rect(pos, MENU_SETTING_CENTER, MENU_BTN_SIZE) {
            click_w.write(UiClick);
            settings_open.0 = true;
        } else if hit_rect(pos, MENU_EXIT_CENTER, MENU_EXIT_SIZE) {
            click_w.write(UiClick);
            exit_w.write(AppExit::Success);
        } else if let Some((link, _)) = links
            .iter()
            .find(|(_, tf)| hit_rect(pos, tf.translation.truncate(), Vec2::splat(88.)))
        {
            click_w.write(UiClick);
            link.open();
        }
    }
}

#[derive(Default)]
struct ScoreRoll {
    start: u32,
    shown: u32,
    target: u32,
    elapsed: f32,
}
impl ScoreRoll {
    fn retarget(&mut self, score: u32) {
        self.start = self.shown;
        self.target = score;
        self.elapsed = 0.;
    }

    fn advance(&mut self, dt: f32) -> u32 {
        self.elapsed = (self.elapsed + dt).min(0.28);
        let t = (self.elapsed as f64 / 0.24).min(1.);
        self.shown =
            self.start + ((self.target - self.start) as f64 * (1. - (1. - t).powi(3))) as u32;
        self.shown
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
    time: Res<Time>,
    state: Res<State<AppState>>,
    mut roll: Local<ScoreRoll>,
    mut score: Query<(&mut Text2d, &mut Transform), With<ScoreText>>,
    mut combo: Query<
        (&mut ComboText, &mut Visibility),
        (
            With<ComboText>,
            Without<ScoreText>,
            Without<GameOverScoreText>,
        ),
    >,
    mut over_score: Query<
        (&mut Text2d, Has<NewBestText>),
        (
            With<GameOverScoreText>,
            Without<ScoreText>,
            Without<ComboText>,
        ),
    >,
    mut best: Query<
        (&mut Text2d, Has<HudText>, &mut Transform),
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
        *roll = ScoreRoll::default();
        for (mut text, mut tf) in &mut score {
            text.0 = loc.t_fmt("hud.number", &[("score", "0")]);
            tf.scale = Vec3::ONE;
        }
        for (_, mut vis) in &mut combo {
            *vis = Visibility::Hidden;
        }
    }
    for msg in score_msgs.read() {
        roll.retarget(msg.score);
    }
    if *state.get() != AppState::Paused && roll.elapsed < 0.28 && roll.target > 0 {
        let value = roll.advance(time.delta_secs());
        let punch = 1. + 0.12 * (std::f32::consts::PI * roll.elapsed / 0.28).sin();
        for (mut text, mut tf) in &mut score {
            let number = loc.t_fmt("hud.number", &[("score", &value.to_string())]);
            tf.scale = Vec3::splat(punch * (5. / number.len() as f32).min(1.));
            if text.0 != number {
                text.0 = number;
            }
        }
    }
    for msg in combo_msgs.read() {
        // Chỉ hiện COMBO ×n khi combo ≥ 2 (DESIGN §2.4).
        let show = msg.combo >= 2;
        let mult_whole = msg.multiplier_quarter / 4;
        let mult_frac = match msg.multiplier_quarter % 4 {
            1 => "25",
            2 => "50",
            3 => "75",
            _ => "0",
        };
        let mult = if mult_frac == "0" {
            format!("{mult_whole}.0")
        } else {
            format!("{mult_whole}.{mult_frac}")
        };
        let combo_text = loc.t_fmt(
            "hud.combo_mult",
            &[("combo", &msg.combo.to_string()), ("mult", &mult)],
        );
        for (mut text, mut vis) in &mut combo {
            *vis = if show {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
            if show {
                text.0 = combo_text.clone();
            }
        }
    }
    for _msg in over_msgs.read() {
        // `MoveOutcome` không chứa tổng điểm — đọc từ nguồn sự thật.
        let value = session.0.score().to_string();
        for (mut text, record) in &mut over_score {
            let key = if record {
                "gameover.newbest"
            } else {
                "gameover.score"
            };
            text.0 = loc.t_fmt(key, &[("score", &value)]);
        }
    }
    // Kỷ lục hiển thị: giá trị lớn nhất giữa kỷ lục đã lưu và điểm ván hiện
    // tại (kỷ lục trong RAM được `PersistencePlugin` cập nhật qua
    // `ScoreChanged`; lấy max ở đây tránh phụ thuộc thứ tự hệ thống).
    let shown_best = scores.scores.classic_best.max(session.0.score());
    for (mut text, hud, mut tf) in &mut best {
        let value = shown_best.to_string();
        let label = if hud {
            loc.t_fmt("hud.number", &[("score", &value)])
        } else {
            loc.t_fmt(
                "gameover.previous",
                &[("best", &scores.previous_best.to_string())],
            )
        };
        if text.0 != label {
            if hud {
                tf.scale = Vec3::splat((6. / value.len() as f32).min(1.));
            }
            text.0 = label;
        }
    }
}

fn animate_combo(
    time: Res<Time>,
    session: Res<SessionRes>,
    state: Res<State<AppState>>,
    label: Query<&ComboText>,
    mut letters: Query<(&ComboLetter, &mut TextSpan, &mut TextColor)>,
    mut phase: Local<f32>,
) {
    if *state.get() == AppState::Playing {
        *phase = (*phase + time.delta_secs() * 85.) % 360.;
    }
    let Ok(label) = label.single() else { return };
    for (letter, mut text, mut color) in &mut letters {
        let value = label
            .0
            .chars()
            .nth(letter.0)
            .map(|c| c.to_string())
            .unwrap_or_default();
        if text.0 != value {
            text.0 = value;
        }
        color.0 = if session.0.combo() >= 4 {
            Color::hsl((*phase + letter.0 as f32 * 19.) % 360., 0.9, 0.72)
        } else {
            theme::ACCENT
        };
    }
}

fn show_record_toast(
    time: Res<Time>,
    state: Res<State<AppState>>,
    scores: Res<ScoresRes>,
    loc: Res<Localization>,
    mut restart: MessageReader<RestartIntent>,
    mut changed: MessageReader<ScoreChanged>,
    mut shown: Local<bool>,
    mut remaining: Local<f32>,
    mut toast: Query<(&mut Text2d, &mut Visibility, &mut TextColor), With<RecordToast>>,
) {
    if restart.read().count() > 0 {
        *shown = false;
        *remaining = 0.;
    }
    if changed.read().any(|msg| msg.score > scores.previous_best) && !*shown {
        *shown = true;
        *remaining = 4.;
        for (mut text, _, _) in &mut toast {
            text.0 = loc.t_fmt(
                "hud.record_broken",
                &[("best", &scores.previous_best.to_string())],
            );
        }
    }
    let visible = *remaining > 0. && *state.get() == AppState::Playing;
    for (_, mut vis, mut color) in &mut toast {
        *vis = if visible {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        color.0 = Color::srgba(1., 0.86, 0.5, (*remaining / 0.6).clamp(0., 1.));
    }
    if visible {
        *remaining = (*remaining - time.delta_secs()).max(0.);
    }
}

fn sync_overlays(
    state: Res<State<AppState>>,
    session: Res<SessionRes>,
    settings_open: Res<SettingsOpen>,
    scores: Res<ScoresRes>,
    camera: Query<&Projection, With<Camera2d>>,
    mut panels: Query<&mut Sprite, With<OverlayPanel>>,
    mut layers: Query<
        (
            &mut Visibility,
            Has<PauseOverlay>,
            Has<GameOverOverlay>,
            Has<MenuOverlay>,
            Has<SettingsOverlay>,
            Has<NewBestText>,
            Has<ComboText>,
            Has<HudHint>,
        ),
        Or<(
            With<PauseOverlay>,
            With<GameOverOverlay>,
            With<MenuOverlay>,
            With<SettingsOverlay>,
            With<NewBestText>,
            With<HudText>,
        )>,
    >,
) {
    // Sprite dùng world units, không phải pixel logic của cửa sổ.
    if let Some(Projection::Orthographic(cam)) = camera.iter().next() {
        for mut sprite in &mut panels {
            let size = cam.area.size();
            if sprite.custom_size != Some(size) {
                sprite.custom_size = Some(size);
            }
        }
    }
    let cur = *state.get();
    for (mut vis, pause, over, menu, settings, new_best, combo, hint) in &mut layers {
        if combo && cur != AppState::Menu {
            continue;
        }
        let show = if hint {
            cur == AppState::Playing && session.0.combo() < 2
        } else if new_best {
            cur == AppState::GameOver && scores.new_best()
        } else if pause {
            cur == AppState::Paused
        } else if over {
            cur == AppState::GameOver
        } else if settings {
            cur == AppState::Menu && settings_open.0
        } else if menu {
            cur == AppState::Menu
        } else {
            cur != AppState::Menu
        };
        *vis = if show {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_notice_appears_once_per_game_and_resets_on_restart() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default())
            .insert_resource(State::new(AppState::Playing))
            .insert_resource(Localization::new())
            .insert_resource(ScoresRes {
                previous_best: 100,
                ..default()
            })
            .add_message::<RestartIntent>()
            .add_message::<ScoreChanged>()
            .add_systems(Update, show_record_toast);
        let toast = app
            .world_mut()
            .spawn((
                RecordToast,
                Text2d::default(),
                Visibility::Hidden,
                TextColor::default(),
            ))
            .id();
        app.world_mut().write_message(ScoreChanged { score: 100 });
        app.update();
        assert_eq!(
            *app.world().get::<Visibility>(toast).unwrap(),
            Visibility::Hidden
        );
        app.world_mut().write_message(ScoreChanged { score: 101 });
        app.update();
        assert_eq!(
            *app.world().get::<Visibility>(toast).unwrap(),
            Visibility::Visible
        );
        assert!(app.world().get::<Text2d>(toast).unwrap().0.contains("100"));
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs(5));
        app.update();
        app.world_mut().write_message(ScoreChanged { score: 200 });
        app.update();
        assert_eq!(
            *app.world().get::<Visibility>(toast).unwrap(),
            Visibility::Hidden
        );
        app.world_mut().write_message(RestartIntent);
        app.update();
        app.world_mut().write_message(ScoreChanged { score: 201 });
        app.update();
        assert_eq!(
            *app.world().get::<Visibility>(toast).unwrap(),
            Visibility::Visible
        );
    }

    #[test]
    fn score_roll_retargets_without_jumping_and_finishes_at_exact_total() {
        let mut roll = ScoreRoll::default();
        roll.retarget(300);
        let mid = roll.advance(0.06);
        assert!((1..300).contains(&mid));
        roll.retarget(302);
        assert_eq!(roll.advance(0.), mid);
        for _ in 0..40 {
            let before = roll.shown;
            assert!((before..=302).contains(&roll.advance(1. / 144.)));
        }
        assert_eq!(roll.shown, 302);
    }
}
