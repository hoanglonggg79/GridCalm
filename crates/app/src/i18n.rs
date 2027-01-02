//! Bản địa hoá tối thiểu cho v1 (DESIGN §3.17, D-019): `vi.toml` nhúng sẵn qua
//! `include_str!`, mọi chuỗi UI đi qua [`Localization::t`] / [`Localization::t_fmt`].
//!
//! Parse bằng crate `toml` (DESIGN §3.17): file lỗi thì trả map rỗng — `t()`
//! khi đó hiện dạng `[khoá]` để lộ ngay, không bao giờ panic. Khi cần loader
//! động `.\languages\*.toml` (sau v1), chỉ thay ruột [`parse_strings`].

use bevy::prelude::*;
use std::collections::HashMap;

/// Nguồn chuỗi UI duy nhất của app.
#[derive(Resource, Clone, Debug, Default)]
pub struct Localization {
    entries: HashMap<String, String>,
}

/// File gốc nhúng sẵn — luôn có tiếng Việt, đồng thời là fallback (§3.17).
const VI_TOML: &str = include_str!("../assets/languages/vi.toml");

impl Localization {
    pub fn new() -> Self {
        Self {
            entries: parse_strings(VI_TOML),
        }
    }

    /// Tra chuỗi theo khoá phẳng `"section.key"`; thiếu khoá → trả `"[section.key]"`
    /// để lộ ngay khi thiếu dịch, không bao giờ panic (§3.17).
    pub fn t(&self, key: &str) -> String {
        match self.entries.get(key) {
            Some(value) => value.clone(),
            None => format!("[{key}]"),
        }
    }

    /// Như [`Self::t`] nhưng thay `{name}` bằng biến tương ứng; thiếu biến → giữ nguyên placeholder.
    pub fn t_fmt(&self, key: &str, vars: &[(&str, &str)]) -> String {
        let mut text = self.t(key);
        for (name, value) in vars {
            text = text.replace(&format!("{{{name}}}"), value);
        }
        text
    }
}

/// Parse TOML bằng crate `toml`, làm phẳng section thành khoá `"section.key"`.
/// Section `[meta]` bị bỏ qua khi tra chuỗi; giá trị không phải chuỗi bị bỏ
/// qua; tài liệu TOML lỗi thì trả map rỗng, không panic.
fn parse_strings(content: &str) -> HashMap<String, String> {
    let mut entries = HashMap::new();
    let Ok(table) = toml::from_str::<toml::Table>(content) else {
        return entries;
    };
    for (section, value) in &table {
        match value.as_table() {
            Some(section_table) => {
                if section == "meta" {
                    continue;
                }
                for (key, val) in section_table {
                    if let Some(s) = val.as_str() {
                        entries.insert(format!("{section}.{key}"), s.to_string());
                    }
                }
            }
            None => {
                // Khoá chuỗi ở tầng gốc (không có trong vi.toml hiện tại):
                // giữ nguyên tên khoá, không thêm tiền tố section.
                if let Some(s) = value.as_str() {
                    entries.insert(section.clone(), s.to_string());
                }
            }
        }
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_vi_parses_and_flattens_sections() {
        let loc = Localization::new();
        assert_eq!(loc.t("game.title"), "GRIDCALM");
        assert!(loc.t("hud.score").contains("{score}"));
        assert!(loc.t("fonttest.sample").contains("ẮẰẲẴẶ"));
        // [meta] không thành khoá tra được.
        assert_eq!(loc.t("meta.name"), "[meta.name]");
    }

    #[test]
    fn all_ui_keys_used_by_the_app_exist() {
        // Danh sách khoá mà tầng app đang dùng (DESIGN §3.15: thiếu khoá phải lộ ra).
        let loc = Localization::new();
        for key in [
            "game.title",
            "hud.score",
            "hud.number",
            "hud.combo_mult",
            "hud.record_broken",
            "hud.best",
            "hud.combo",
            "hud.hint",
            "menu.play",
            "menu.hint",
            "menu.subtitle",
            "menu.classic",
            "menu.setting",
            "menu.exit",
            "menu.back",
            "menu.version",
            "auth.login",
            "auth.title",
            "auth.account",
            "auth.profile",
            "auth.provider_login",
            "auth.provider_link",
            "auth.provider_linked",
            "auth.choose",
            "auth.optional",
            "auth.cloud_pending",
            "auth.conflict",
            "auth.rate_limited",
            "auth.unavailable",
            "auth.cancel_failed",
            "auth.busy",
            "auth.code",
            "auth.cancel",
            "auth.welcome",
            "auth.temporary",
            "auth.logout",
            "auth.retry",
            "auth.offline",
            "auth.logout_failed",
            "auth.failed",
            "auth.browser",
            "auth.expired",
            "auth.denied",
            "settings.title",
            "settings.volume",
            "settings.shake",
            "settings.fullscreen",
            "settings.on",
            "settings.off",
            "settings.close",
            "pause.title",
            "pause.resume",
            "pause.hint",
            "gameover.title",
            "gameover.score",
            "gameover.previous",
            "gameover.newbest",
            "gameover.restart",
            "vfx.points",
            "vfx.good",
            "vfx.great",
            "vfx.awesome",
        ] {
            assert_ne!(
                loc.t(key),
                format!("[{key}]"),
                "thiếu khoá {key} trong vi.toml"
            );
        }
    }

    #[test]
    fn t_fmt_substitutes_and_keeps_missing_vars() {
        let loc = Localization::new();
        assert_eq!(loc.t_fmt("hud.score", &[("score", "42")]), "ĐIỂM 42");
        assert_eq!(loc.t_fmt("hud.score", &[("combo", "3")]), "ĐIỂM {score}");
    }

    #[test]
    fn missing_key_returns_bracketed_key() {
        let loc = Localization::new();
        assert_eq!(loc.t("hud.nope"), "[hud.nope]");
    }

    #[test]
    fn parser_flattens_sections_and_skips_non_strings_and_meta() {
        let map = parse_strings(
            "# comment\n[meta]\nname = \"bỏ qua\"\n[s]\na = \"x\" # trailing\nn = 3\nb = \"có # trong chuỗi\"\n",
        );
        assert_eq!(map.get("s.a").map(String::as_str), Some("x"));
        assert_eq!(map.get("s.b").map(String::as_str), Some("có # trong chuỗi"));
        assert!(
            !map.contains_key("s.n"),
            "giá trị không phải chuỗi bị bỏ qua"
        );
        assert!(
            !map.contains_key("meta.name"),
            "[meta] không thành khoá tra được"
        );
    }

    #[test]
    fn parser_invalid_toml_returns_empty_instead_of_panicking() {
        assert!(parse_strings("not a pair\n[s\n").is_empty());
    }
}
