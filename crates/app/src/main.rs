use bevy::prelude::*;
use bevy::window::{Window, WindowPlugin};

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "GridCalm".into(),
                resolution: (900, 1000).into(),
                ..default()
            }),
            ..default()
        }))
        .run();
}
