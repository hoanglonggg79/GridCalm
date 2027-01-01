//! Mảnh nền và chân trang của menu, neo theo vùng nhìn của camera.
use crate::{block_art::BlockArt, i18n::Localization, menu_art::MenuArtAssets};
use bevy::prelude::*;
use gridcalm_core::{piece::ColorId, shapes::PieceShape};

#[derive(Component)]
pub struct Link(&'static str);

impl Link {
    pub fn open(&self) {
        if let Err(err) = std::process::Command::new("explorer.exe")
            .arg(self.0)
            .spawn()
        {
            warn!("Không mở được {}: {err}", self.0);
        }
    }
}

#[derive(Component)]
pub enum Decor {
    Falling { lane: f32, phase: f32, period: f32 },
    Footer(Vec2),
}

pub fn spawn(
    parent: &mut ChildSpawnerCommands,
    blocks: &BlockArt,
    art: &MenuArtAssets,
    font: &Handle<Font>,
    loc: &Localization,
) {
    let shapes = [
        PieceShape::L4_R3,
        PieceShape::O4,
        PieceShape::T4_R0,
        PieceShape::S4_R0,
        PieceShape::CORNER3_R1,
    ];
    for i in 0..10 {
        let shape = shapes[i % shapes.len()];
        let image = blocks.block(ColorId::ALL[i % 7]);
        let tile = 36. + (i % 3) as f32 * 9.;
        let side = if i % 2 == 0 { -1. } else { 1. };
        parent
            .spawn((
                Decor::Falling {
                    lane: side * (0.1 + (i * 3 % 5) as f32 * 0.2),
                    phase: i as f32 / 10.,
                    period: 22. + (i % 4) as f32 * 4.,
                },
                Transform::default(),
                Visibility::Inherited,
            ))
            .with_children(|piece| {
                for &(x, y) in shape.cells() {
                    let dx = x as f32 + 0.5 - shape.w as f32 / 2.;
                    let dy = shape.h as f32 / 2. - y as f32 - 0.5;
                    piece.spawn((
                        Sprite {
                            image: image.clone(),
                            color: Color::srgba(1., 1., 1., 0.23),
                            custom_size: Some(Vec2::splat(tile - 2.)),
                            ..default()
                        },
                        Transform::from_xyz(dx * tile, dy * tile, 0.),
                    ));
                }
            });
    }
    for (x, image, url) in [
        (80., &art.youtube, "https://Youtube.com/@LongHoang-2105"),
        (180., &art.discord, "https://discord.gg/PECavu2q4w"),
    ] {
        parent.spawn((
            Link(url),
            crate::ui::HoverButton::new(Vec2::splat(88.), crate::ui::HoverScope::Menu),
            Decor::Footer(Vec2::new(x, 124.)),
            Sprite {
                image: image.clone(),
                custom_size: Some(Vec2::splat(76.)),
                ..default()
            },
            Transform::default(),
        ));
    }
    let version = loc.t_fmt(
        "menu.version",
        &[
            ("version", env!("CARGO_PKG_VERSION")),
            ("build", env!("GRIDCALM_BUILD")),
        ],
    );
    parent.spawn((
        Decor::Footer(Vec2::new(44., 48.)),
        Text2d::new(version),
        bevy::sprite::Anchor::CENTER_LEFT,
        TextFont {
            font: font.clone().into(),
            font_size: FontSize::Px(26.),
            ..default()
        },
        TextColor(Color::WHITE),
        Transform::default(),
    ));
}

pub fn animate(
    time: Res<Time>,
    camera: Single<&Projection, With<Camera2d>>,
    mut items: Query<(&Decor, &mut Transform)>,
) {
    let Projection::Orthographic(cam) = *camera else {
        return;
    };
    let half = cam.area.size() * 0.5;
    let t = time.elapsed_secs();
    for (decor, mut tf) in &mut items {
        match *decor {
            Decor::Footer(offset) => tf.translation = (offset - half).extend(2.),
            Decor::Falling {
                lane,
                phase,
                period,
            } => {
                let angle = t * 0.28 + phase * std::f32::consts::TAU;
                let x = lane.signum() * (434. + (half.x - 530.).max(0.) * lane.abs())
                    + 15. * angle.sin();
                let y = (half.y + 128.) * (1. - 2. * (phase + t / period).fract());
                tf.translation = Vec3::new(x, y, 0.1);
                tf.rotation = Quat::from_rotation_z(0.32 * angle.cos());
            }
        }
    }
}
