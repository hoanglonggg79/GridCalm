//! Lưu trữ (DESIGN §3.11): `settings.json` + `scores.json` tại
//! `%APPDATA%\GridCalm\` (không ghi cạnh `.exe`), ghi atomic qua file `.tmp`,
//! file hỏng thì đổi tên thành `.bak` + dùng mặc định — không bao giờ panic
//! vì file save.
//!
//! `PersistencePlugin` nghe message gameplay: cập nhật kỷ lục trong RAM mỗi
//! khi điểm vượt kỷ lục (`ScoreChanged`), ghi `scores.json` khi Game Over /
//! thoát game. Ghi settings khi đổi fullscreen (`F11`, ở `input.rs`) và khi
//! thoát game. Không ghi file mỗi frame.

use crate::core_bridge::{ComboUpdated, GameOverEv, LinesCleared, RestartIntent, ScoreChanged};
use bevy::app::AppExit;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Thư mục dữ liệu của game: `%APPDATA%\GridCalm\` trên Windows.
pub fn data_dir() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.trim().is_empty() {
            return PathBuf::from(appdata).join("GridCalm");
        }
    }
    if let Ok(profile) = std::env::var("USERPROFILE") {
        if !profile.trim().is_empty() {
            return PathBuf::from(profile).join(".gridcalm");
        }
    }
    PathBuf::from("GridCalm")
}

const SAVE_VERSION: u32 = 1;

fn default_version() -> u32 {
    SAVE_VERSION
}
fn default_volume() -> f32 {
    1.0
}
/// Mặc định landscape vừa màn hình PC phổ thông (1280×720), không khóa tỉ lệ:
/// người dùng resize/fullscreen tự do, canvas `AutoMin` tự thích nghi.
fn default_window_width() -> f32 {
    1280.0
}
fn default_window_height() -> f32 {
    720.0
}

/// Cặp kích thước mặc định cũ (900×1000 thời còn cửa sổ dọc): file settings đã
/// lưu đúng cặp này được nâng lên mặc định landscape mới khi nạp, giữ nguyên
/// mọi field khác và không đụng `scores.json`. Kích thước người dùng tự chỉnh
/// (khác cặp này) được tôn trọng nguyên vẹn.
const LEGACY_DEFAULT_WINDOW: (f32, f32) = (900.0, 1000.0);
fn default_language() -> String {
    "vi".to_string()
}
fn default_theme() -> String {
    "default".to_string()
}
fn default_screen_shake() -> bool {
    true
}

/// Cài đặt của game (`settings.json`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default = "default_volume")]
    pub volume: f32,
    #[serde(default)]
    pub fullscreen: bool,
    #[serde(default = "default_window_width")]
    pub window_width: f32,
    #[serde(default = "default_window_height")]
    pub window_height: f32,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_screen_shake")]
    pub screen_shake: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: default_version(),
            volume: default_volume(),
            fullscreen: false,
            window_width: default_window_width(),
            window_height: default_window_height(),
            language: default_language(),
            theme: default_theme(),
            screen_shake: default_screen_shake(),
        }
    }
}

/// Thống kê tích luỹ qua các ván.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Stats {
    #[serde(default)]
    pub games_played: u32,
    #[serde(default)]
    pub best_combo: u32,
    #[serde(default)]
    pub total_lines: u32,
}

/// Điểm số (`scores.json`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scores {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub classic_best: u32,
    #[serde(default)]
    pub stats: Stats,
}

impl Default for Scores {
    fn default() -> Self {
        Self {
            version: default_version(),
            classic_best: 0,
            stats: Stats::default(),
        }
    }
}

/// Settings đang sống trong app (nguồn cho cửa sổ lúc khởi động + F11).
#[derive(Resource, Clone, Debug)]
pub struct SettingsRes(pub Settings);

/// Giữ mốc đầu ván riêng vì classic_best tăng ngay trong lúc chơi.
#[derive(Resource, Clone, Debug, Default)]
pub struct ScoresRes {
    pub scores: Scores,
    pub previous_best: u32,
}

impl ScoresRes {
    pub fn new_best(&self) -> bool {
        self.scores.classic_best > self.previous_best
    }
}

pub fn settings_path(dir: &Path) -> PathBuf {
    dir.join("settings.json")
}
pub fn scores_path(dir: &Path) -> PathBuf {
    dir.join("scores.json")
}

/// Đọc settings từ `dir`; thiếu file → mặc định; file hỏng → đổi tên `.bak`
/// (giữ một bản) rồi dùng mặc định. Không panic.
pub fn load_settings(dir: &Path) -> Settings {
    let mut settings = load_json(&settings_path(dir), |s: &Settings| {
        s.version == SAVE_VERSION
    })
    .unwrap_or_default();
    if (settings.window_width, settings.window_height) == LEGACY_DEFAULT_WINDOW {
        settings.window_width = default_window_width();
        settings.window_height = default_window_height();
    }
    settings
}

/// Đọc scores từ `dir` với cùng quy tắc như [`load_settings`].
pub fn load_scores(dir: &Path) -> Scores {
    load_json(&scores_path(dir), |s: &Scores| s.version == SAVE_VERSION).unwrap_or_default()
}

fn load_json<T, F>(path: &Path, valid_version: F) -> Option<T>
where
    T: for<'de> Deserialize<'de>,
    F: FnOnce(&T) -> bool,
{
    let content = std::fs::read_to_string(path).ok()?;
    match serde_json::from_str::<T>(&content) {
        Ok(value) if valid_version(&value) => Some(value),
        _ => {
            backup_corrupt(path);
            None
        }
    }
}

/// Đổi tên file hỏng hoặc version lạ thành `<file>.bak` (ghi đè bản `.bak` cũ nếu có).
fn backup_corrupt(path: &Path) {
    let mut bak_name = path.as_os_str().to_os_string();
    bak_name.push(".bak");
    let bak = PathBuf::from(bak_name);
    let _ = std::fs::remove_file(&bak);
    let _ = std::fs::rename(path, bak);
}

/// Ghi JSON atomic: ghi `<file>.tmp` trong cùng thư mục rồi rename đè file
/// thật — crash giữa chừng không để lại file dở.
fn save_json_atomic<T>(path: &Path, value: &T) -> std::io::Result<()>
where
    T: Serialize,
{
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut tmp_name = path.as_os_str().to_os_string();
    tmp_name.push(".tmp");
    let tmp = PathBuf::from(tmp_name);
    let content = serde_json::to_string_pretty(value)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    std::fs::write(&tmp, content)?;
    std::fs::rename(&tmp, path)
}

pub fn save_settings(dir: &Path, settings: &Settings) -> std::io::Result<()> {
    save_json_atomic(&settings_path(dir), settings)
}

pub fn save_scores(dir: &Path, scores: &Scores) -> std::io::Result<()> {
    save_json_atomic(&scores_path(dir), scores)
}

pub struct PersistencePlugin;

impl Plugin for PersistencePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                handle_restart,
                handle_score_changed,
                handle_lines_cleared,
                handle_combo_updated,
                handle_game_over,
                handle_app_exit,
            )
                .chain()
                .after(crate::core_bridge::Turn::Apply)
                .before(crate::core_bridge::Turn::Display),
        );
    }
}

/// Kỷ lục trong RAM cập nhật ngay khi điểm vượt qua (chưa ghi đĩa).
fn handle_score_changed(
    mut scores: ResMut<ScoresRes>,
    mut msgs: MessageReader<ScoreChanged>,
    mut sound: MessageWriter<crate::audio::Cue>,
) {
    for msg in msgs.read() {
        if msg.score > scores.scores.classic_best {
            if !scores.new_best() {
                sound.write(crate::audio::Cue::NewBest);
            }
            scores.scores.classic_best = msg.score;
        }
    }
}

/// Tích luỹ tổng số dòng đã xoá trong suốt ván chơi.
fn handle_lines_cleared(mut scores: ResMut<ScoresRes>, mut msgs: MessageReader<LinesCleared>) {
    for msg in msgs.read() {
        scores.scores.stats.total_lines = scores
            .scores
            .stats
            .total_lines
            .saturating_add(msg.0.lines.line_count());
    }
}

/// Cập nhật combo cao nhất trong suốt ván chơi.
fn handle_combo_updated(mut scores: ResMut<ScoresRes>, mut msgs: MessageReader<ComboUpdated>) {
    for msg in msgs.read() {
        scores.scores.stats.best_combo = scores.scores.stats.best_combo.max(msg.combo);
    }
}

/// Game Over: tăng số ván đã chơi rồi ghi `scores.json`.
/// `total_lines` và `best_combo` đã được tích luỹ qua các message trong ván.
fn handle_game_over(
    mut scores: ResMut<ScoresRes>,
    mut msgs: MessageReader<GameOverEv>,
    auth: Option<Res<crate::auth::Auth>>,
) {
    let mut changed = false;
    for _msg in msgs.read() {
        scores.scores.stats.games_played = scores.scores.stats.games_played.saturating_add(1);
        changed = true;
    }
    if changed {
        let _ = save_scores(&data_dir(), &scores.scores);
        if scores.new_best() {
            if let Some(auth) = auth {
                auth.submit_best(scores.scores.classic_best);
            }
        }
    }
}

/// Chỉ chụp mốc khi bắt đầu ván mới, không chụp lại lúc tiếp tục.
fn handle_restart(mut scores: ResMut<ScoresRes>, mut msgs: MessageReader<RestartIntent>) {
    if msgs.read().count() > 0 {
        scores.previous_best = scores.scores.classic_best;
    }
}

/// Thoát game: lưu settings (kèm kích thước/fullscreen hiện tại của cửa sổ)
/// và scores lần cuối.
fn handle_app_exit(
    settings: Res<SettingsRes>,
    scores: Res<ScoresRes>,
    window: Query<&Window>,
    mut msgs: MessageReader<AppExit>,
) {
    if msgs.read().count() == 0 {
        return;
    }
    let dir = data_dir();
    let mut current = settings.0.clone();
    if let Ok(win) = window.single() {
        current.fullscreen = win.mode != bevy::window::WindowMode::Windowed;
        if !current.fullscreen && win.width() > 0.0 && win.height() > 0.0 {
            current.window_width = win.width();
            current.window_height = win.height();
        }
    }
    let _ = save_settings(&dir, &current);
    let _ = save_scores(&dir, &scores.scores);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_snapshot_survives_multiple_improvements_and_resets_on_replay() {
        use crate::audio::Cue;
        let mut app = App::new();
        app.init_resource::<ScoresRes>()
            .add_message::<ScoreChanged>()
            .add_message::<RestartIntent>()
            .add_message::<Cue>()
            .add_systems(Update, (handle_restart, handle_score_changed).chain());
        app.world_mut()
            .resource_mut::<ScoresRes>()
            .scores
            .classic_best = 100;
        app.world_mut().write_message(RestartIntent);
        app.world_mut().write_message(ScoreChanged { score: 100 });
        app.update();
        assert!(!app.world().resource::<ScoresRes>().new_best());
        assert!(app.world().resource::<Messages<Cue>>().is_empty());
        for score in [101, 150, 200] {
            app.world_mut().write_message(ScoreChanged { score });
        }
        app.update();
        let scores = app.world().resource::<ScoresRes>();
        assert!(scores.new_best());
        assert_eq!(scores.previous_best, 100);
        assert_eq!(app.world().resource::<Messages<Cue>>().len(), 1);
        app.world_mut().write_message(RestartIntent);
        app.update();
        let scores = app.world().resource::<ScoresRes>();
        assert_eq!(scores.previous_best, 200);
        assert!(!scores.new_best());
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gridcalm-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("tạo thư mục test");
        dir
    }

    #[test]
    fn missing_files_yield_defaults() {
        let dir = temp_dir("missing");
        assert_eq!(load_settings(&dir), Settings::default());
        assert_eq!(load_scores(&dir), Scores::default());
        assert!(!settings_path(&dir).with_extension("json.bak").exists());
    }

    #[test]
    fn settings_round_trip() {
        let dir = temp_dir("settings");
        let settings = Settings {
            volume: 0.5,
            fullscreen: true,
            window_width: 1280.0,
            window_height: 800.0,
            ..Default::default()
        };
        save_settings(&dir, &settings).expect("ghi settings");
        assert_eq!(load_settings(&dir), settings);
        // Không còn file .tmp sót lại sau khi ghi atomic.
        assert!(!settings_path(&dir).with_extension("json.tmp").exists());
    }

    #[test]
    fn scores_round_trip_and_overwrite() {
        let dir = temp_dir("scores");
        let mut scores = Scores {
            classic_best: 1200,
            stats: Stats {
                games_played: 3,
                best_combo: 5,
                total_lines: 42,
            },
            ..Default::default()
        };
        save_scores(&dir, &scores).expect("ghi scores");
        assert_eq!(load_scores(&dir), scores);

        // Ghi lần hai đè lên file cũ (đường rename trên Windows).
        scores.classic_best = 1500;
        save_scores(&dir, &scores).expect("ghi đè scores");
        assert_eq!(load_scores(&dir).classic_best, 1500);
    }

    #[test]
    fn corrupt_file_becomes_bak_and_defaults() {
        let dir = temp_dir("corrupt");
        std::fs::write(scores_path(&dir), "{ không phải json").expect("ghi file hỏng");
        assert_eq!(load_scores(&dir), Scores::default());
        assert!(
            scores_path(&dir).with_extension("json.bak").exists(),
            "file hỏng được giữ lại dưới dạng <file>.bak"
        );
        assert!(!scores_path(&dir).exists(), "file hỏng đã bị đổi tên đi");
    }

    #[test]
    fn unknown_version_becomes_bak_and_defaults() {
        let dir = temp_dir("version");
        std::fs::write(scores_path(&dir), r#"{"version": 99, "classic_best": 500}"#)
            .expect("ghi json version lạ");
        assert_eq!(load_scores(&dir), Scores::default());
        assert!(
            scores_path(&dir).with_extension("json.bak").exists(),
            "file version lạ được giữ lại dưới dạng <file>.bak"
        );
        assert!(!scores_path(&dir).exists());

        std::fs::write(settings_path(&dir), r#"{"version": 99, "volume": 0.1}"#)
            .expect("ghi settings version lạ");
        assert_eq!(load_settings(&dir), Settings::default());
        assert!(settings_path(&dir).with_extension("json.bak").exists());
        assert!(!settings_path(&dir).exists());
    }

    #[test]
    fn partial_json_fills_missing_fields_with_defaults() {
        let dir = temp_dir("partial");
        std::fs::write(scores_path(&dir), r#"{"classic_best": 777}"#)
            .expect("ghi json thiếu field");
        let scores = load_scores(&dir);
        assert_eq!(scores.classic_best, 777);
        assert_eq!(scores.version, 1);
        assert_eq!(scores.stats.games_played, 0);

        std::fs::write(settings_path(&dir), r#"{"volume": 0.25}"#).expect("ghi json thiếu field");
        let settings = load_settings(&dir);
        assert_eq!(settings.volume, 0.25);
        assert_eq!(settings.window_width, 1280.0);
        assert_eq!(settings.window_height, 720.0);
        assert_eq!(settings.language, "vi");
        assert!(settings.screen_shake);
    }

    #[test]
    fn legacy_portrait_default_migrates_to_landscape() {
        // File settings từ bản cũ còn nguyên cặp mặc định dọc 900×1000: nạp lên
        // mặc định landscape mới, giữ các field người dùng đã chỉnh.
        let dir = temp_dir("legacy-window");
        std::fs::write(
            settings_path(&dir),
            r#"{"version": 1, "volume": 0.25, "window_width": 900.0, "window_height": 1000.0}"#,
        )
        .expect("ghi settings bản cũ");
        let settings = load_settings(&dir);
        assert_eq!(settings.window_width, 1280.0);
        assert_eq!(settings.window_height, 720.0);
        assert_eq!(settings.volume, 0.25);

        // Kích thước người dùng tự chỉnh (khác cặp mặc định cũ) giữ nguyên.
        std::fs::write(
            settings_path(&dir),
            r#"{"version": 1, "window_width": 1440.0, "window_height": 900.0}"#,
        )
        .expect("ghi settings đã chỉnh tay");
        let settings = load_settings(&dir);
        assert_eq!(settings.window_width, 1440.0);
        assert_eq!(settings.window_height, 900.0);
    }
}
