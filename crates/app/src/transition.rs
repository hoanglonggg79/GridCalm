//! A reusable block curtain; commit scene changes only while fully covered.
use crate::core_bridge::{RestartIntent, Turn};
use crate::{AppState, block_art::BlockArt, menu_art::smoothstep};
use bevy::prelude::*;
use gridcalm_core::piece::ColorId;

const COLS: usize = 24;
const ROWS: usize = 18;
const COVER: f32 = 0.62;
const REVEAL: f32 = 0.80;
const END: f32 = 1.42;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Destination {
    Playing,
    GameOver,
}

#[derive(Resource, Default)]
pub struct Transition {
    destination: Option<Destination>,
    elapsed: f32,
    committed: bool,
}

impl Transition {
    pub fn active(&self) -> bool {
        self.destination.is_some()
    }

    pub fn begin(&mut self, destination: Destination) {
        if !self.active() {
            self.destination = Some(destination);
            self.elapsed = 0.;
            self.committed = false;
        }
    }

    fn advance(&mut self, dt: f32) -> Option<Destination> {
        if !self.active() {
            return None;
        }
        self.elapsed += dt;
        let commit = if self.elapsed >= COVER && !self.committed {
            self.committed = true;
            self.destination
        } else {
            None
        };
        if self.elapsed >= END {
            self.destination = None;
        }
        commit
    }
}

#[derive(Component)]
struct CurtainTile {
    col: usize,
    row: usize,
}

#[derive(Component)]
struct CurtainBacking;

pub struct TransitionPlugin;

impl Plugin for TransitionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Transition>()
            .add_systems(Update, animate.in_set(Turn::Display));
    }
}

pub fn spawn(commands: &mut Commands, art: &BlockArt) {
    commands.spawn((
        CurtainBacking,
        Sprite::from_color(crate::theme::BG, Vec2::ONE),
        Transform::from_xyz(0., 0., 99.),
        Visibility::Hidden,
    ));
    for col in 0..COLS {
        for row in 0..ROWS {
            commands.spawn((
                CurtainTile { col, row },
                Sprite {
                    image: art.block(ColorId::ALL[(col * 3 + row * 2) % 7]),
                    ..default()
                },
                Transform::from_xyz(0., 0., 100.),
                Visibility::Hidden,
            ));
        }
    }
}

fn animate(
    time: Res<Time>,
    mut transition: ResMut<Transition>,
    camera: Option<Single<&Projection, With<Camera2d>>>,
    mut tiles: Query<
        (&CurtainTile, &mut Transform, &mut Sprite, &mut Visibility),
        Without<CurtainBacking>,
    >,
    mut backing: Query<(&mut Transform, &mut Sprite, &mut Visibility), With<CurtainBacking>>,
    mut restart: MessageWriter<RestartIntent>,
    mut next: ResMut<NextState<AppState>>,
) {
    if !transition.active() {
        return;
    }
    if let Some(destination) = transition.advance(time.delta_secs().min(0.05)) {
        match destination {
            Destination::Playing => {
                restart.write(RestartIntent);
            }
            Destination::GameOver => next.set(AppState::GameOver),
        }
    }
    let area = camera.as_deref().and_then(|projection| match projection {
        Projection::Orthographic(cam) => Some(cam.area),
        _ => None,
    });
    for (mut tf, mut sprite, mut visibility) in &mut backing {
        *visibility = if transition.active() && (COVER..=REVEAL).contains(&transition.elapsed) {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        if let Some(area) = area {
            tf.translation = area.center().extend(99.);
            sprite.custom_size = Some(area.size());
        }
    }
    for (tile, mut tf, mut sprite, mut visibility) in &mut tiles {
        *visibility = if transition.active() {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        let Some(area) = area else { continue };
        let size = (area.width() / (COLS - 2) as f32).max(area.height() / (ROWS - 2) as f32);
        let travel = area.height() + size * ROWS as f32;
        let delay = (tile.col as f32 * 1.7).sin().abs() * 0.12;
        let t = transition.elapsed;
        let offset = if t < COVER {
            -travel * (1. - smoothstep((t - delay) / (COVER - 0.12)))
        } else if t < REVEAL {
            0.
        } else {
            -travel * smoothstep((t - REVEAL - delay) / (END - REVEAL - 0.12))
        };
        tf.translation = Vec3::new(
            area.center().x + (tile.col as f32 + 0.5 - COLS as f32 / 2.) * size,
            area.center().y + (tile.row as f32 + 0.5 - ROWS as f32 / 2.) * size + offset,
            100.,
        );
        // Overlap hides the transparent bevel border so the scene swaps invisibly.
        sprite.custom_size = Some(Vec2::splat(size * 1.12));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_bridge::{CorePlugin, PlaceIntent, SessionRes};
    use bevy::state::app::StatesPlugin;

    #[test]
    fn curtain_commits_once_under_cover_and_rejects_repeated_requests() {
        for destination in [Destination::Playing, Destination::GameOver] {
            let mut transition = Transition::default();
            transition.begin(destination);
            transition.begin(Destination::Playing);
            assert_eq!(transition.advance(COVER - 0.01), None);
            assert!(transition.active());
            assert_eq!(transition.advance(0.02), Some(destination));
            assert_eq!(transition.advance(0.1), None);
            assert!(transition.active());
            assert_eq!(transition.advance(END), None);
            assert!(!transition.active());
        }
    }

    #[test]
    fn scene_changes_wait_for_cover_and_moves_wait_for_reveal() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .add_plugins((CorePlugin, TransitionPlugin))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_secs_f64(1. / 60.),
            ));
        app.update();
        app.world_mut()
            .resource_mut::<Transition>()
            .begin(Destination::Playing);
        for _ in 0..20 {
            app.update();
        }
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Menu
        );
        for _ in 0..23 {
            app.update();
        }
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Playing
        );
        let intent = PlaceIntent {
            slot: 0,
            x: 0,
            y: 0,
        };
        app.world_mut().write_message(intent);
        app.update();
        assert_eq!(app.world().resource::<SessionRes>().0.score(), 0);
        for _ in 0..55 {
            app.update();
        }
        assert!(!app.world().resource::<Transition>().active());
        app.world_mut().write_message(intent);
        app.update();
        assert!(app.world().resource::<SessionRes>().0.score() > 0);
        app.world_mut()
            .resource_mut::<Transition>()
            .begin(Destination::GameOver);
        for _ in 0..20 {
            app.update();
        }
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Playing
        );
        for _ in 0..23 {
            app.update();
        }
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::GameOver
        );
    }
}
