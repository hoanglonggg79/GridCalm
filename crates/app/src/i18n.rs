//! Bản địa hoá tối thiểu cho v1 (DESIGN §3.17, D-019): `vi.toml` nhúng sẵn qua
//! `include_str!`, mọi chuỗi UI đi qua [`Localization::t`] / [`Localization::t_fmt`].
//!
//! Parser ở đây chỉ hỗ trợ tập con TOML dùng trong `vi.toml` (section `[name]`,
//! khoá = chuỗi `"..."`, comment `#`): đủ cho file dữ liệu tĩnh, không thêm
//! dependency `toml`/`serde` (sẽ xem lại ở Phase 3 khi có `core::save`, §3.12).
//! Khi cần loader động `.\languages\*.toml` (sau v1), chỉ thay ruột parser này.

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

/// Parse tập con TOML: `[section]`, `key = "value"`, comment `#`.
/// Section `[meta]` bị bỏ qua khi tra chuỗi; dòng/khoá sai định dạng bị bỏ qua, không panic.
fn parse_strings(content: &str) -> HashMap<String, String> {
    let mut entries = HashMap::new();
    let mut section = String::new();
    for raw_line in content.lines() {
        let line = strip_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        if let Some(inner) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            section = inner.trim().to_string();
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let Some(unquoted) = unquote(value.trim()) else {
            continue;
        };
        if section == "meta" {
            continue;
        }
        let flat_key = if section.is_empty() {
            key.trim().to_string()
        } else {
            format!("{}.{}", section, key.trim())
        };
        entries.insert(flat_key, unquoted);
    }
    entries
}

/// Cắt comment `#` ở cuối dòng, trừ khi `#` nằm trong chuỗi trích dẫn.
fn strip_comment(line: &str) -> &str {
    let mut in_string = false;
    let mut escaped = false;
    for (i, ch) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' if in_string => escaped = true,
            '"' => in_string = !in_string,
            '#' if !in_string => return line[..i].trim_end(),
            _ => {}
        }
    }
    line
}

/// Bỏ cặp nháy quanh chuỗi và xử lý escape cơ bản (`\"`, `\\`, `\n`, `\t`).
/// Không phải chuỗi trích dẫn → `None` (khoá bị bỏ qua, không panic).
fn unquote(value: &str) -> Option<String> {
    let inner = value.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('"') => out.push('"'),
            Some('\\') => out.push('\\'),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    Some(out)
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
            "hud.combo",
            "hud.hint",
            "pause.title",
            "pause.hint",
            "gameover.title",
            "gameover.score",
            "gameover.restart",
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
    fn parser_ignores_comments_bad_lines_and_non_strings() {
        let map = parse_strings(
            "# comment\n[s]\na = \"x\" # trailing\nnot a pair\nn = 3\nb = \"có # trong chuỗi\"\n",
        );
        assert_eq!(map.get("s.a").map(String::as_str), Some("x"));
        assert_eq!(map.get("s.b").map(String::as_str), Some("có # trong chuỗi"));
        assert!(!map.contains_key("s.n"));
    }
}
