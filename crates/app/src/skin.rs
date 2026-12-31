//! Custom visual-skin project scaffolding (设置 → 主题 → 创建皮肤项目).
//!
//! Mirrors pi-harness `src/main/skins/custom-skin-service.ts::createProject`:
//! a starter `skin.manifest.json` + schema + docs + empty `assets/` folder, so
//! an author (or Pi/Codex) can fill in tokens and bitmaps and hand the folder
//! to the 能力平台 for install.

use std::io;
use std::path::{Path, PathBuf};

/// The starter manifest (pi-harness `CustomSkinManifest`).
fn starter_manifest() -> String {
    serde_json::to_string_pretty(&serde_json::json!({
        "$schema": "./skin.schema.json",
        "schemaVersion": 1,
        "id": "my-custom-skin",
        "name": "我的自定义皮肤",
        "description": "由 Codex 或 Pi 按 Pi-Harness 声明式皮肤规范生成。",
        "version": "1.0.0",
        "author": "",
        "appearance": "dark",
        "contrast": 50,
        "background": { "color": "#111318", "image": "" },
        "border": { "width": 1, "radius": 12, "color": "#303845" },
        "icons": {},
        "assets": { "preview": "assets/preview.webp" },
        "tokens": {
            "window": "#111318",
            "titlebar": "#171a21",
            "sidebar": "#15181e",
            "workspace": "#1b1f27",
            "surface": "#20252e",
            "surfaceRaised": "#272d38",
            "hover": "#303845",
            "selected": "#39465a",
            "textPrimary": "#f3f5f7",
            "textSecondary": "#c2c8d0",
            "textTertiary": "#8f99a6",
            "accent": "#6f9df4",
            "accentHover": "#8ab0f7",
            "accentActive": "#527fd6",
            "accentBorder": "#5579ad",
            "borderSubtle": "rgba(130, 154, 190, 0.14)",
            "borderDefault": "rgba(130, 154, 190, 0.25)",
            "borderStrong": "rgba(130, 154, 190, 0.42)",
            "controlBackground": "#1b2028",
            "controlBorder": "rgba(130, 154, 190, 0.28)",
            "controlBorderHover": "rgba(130, 154, 190, 0.5)"
        },
        // 皮肤必须自带主题列表（卡片下主题 + 通用设置主题下拉同列表）。
        // 每个主题含：id/name/appearance/background/panel/accent/accent_soft/accents(强调色)/component(组件色)。
        "themes": [
            {
                "id": "my-theme-dark",
                "name": "暗夜",
                "appearance": "dark",
                "background": "#111318",
                "panel": "#20252e",
                "accent": "#6f9df4",
                "accent_soft": "#243356",
                "accents": ["#6f9df4", "#9db7f5", "#6fc4a8", "#e8b64c", "#d98a8a"],
                "component": {
                    "window": "#111318",
                    "titlebar": "#171a21",
                    "sidebar": "#15181e",
                    "workspace": "#1b1f27",
                    "surface": "#20252e",
                    "surfaceRaised": "#272d38",
                    "textPrimary": "#f3f5f7",
                    "textSecondary": "#c2c8d0",
                    "textTertiary": "#8f99a6",
                    "borderSubtle": "#232a34",
                    "borderDefault": "#303845"
                }
            }
        ]
    }))
    .unwrap_or_default()
}

/// Minimal JSON schema for the manifest (kept small; the full pi-harness one
/// lives in the generated project for authors to validate against).
fn starter_schema() -> String {
    serde_json::to_string_pretty(&serde_json::json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": "Pi-Harness custom skin manifest",
        "type": "object",
        "required": [
            "schemaVersion", "id", "name", "description", "version",
            "appearance", "assets", "tokens", "themes"
        ],
        "properties": {
            "schemaVersion": { "const": 1 },
            "id": { "type": "string", "pattern": "^[a-z0-9][a-z0-9-]*$" },
            "name": { "type": "string" },
            "description": { "type": "string" },
            "version": { "type": "string" },
            "appearance": { "enum": ["dark", "light"] },
            "scene": { "type": "string" },
            "contrast": { "type": "integer", "minimum": 0, "maximum": 100 },
            "background": {
                "type": "object",
                "properties": {
                    "color": { "type": "string" },
                    "image": { "type": "string" }
                }
            },
            "border": {
                "type": "object",
                "properties": {
                    "width": { "type": "integer", "minimum": 0, "maximum": 16 },
                    "radius": { "type": "integer", "minimum": 0, "maximum": 48 },
                    "color": { "type": "string" }
                }
            },
            "icons": { "type": "object" },
            "assets": { "type": "object" },
            "tokens": { "type": "object" },
            "themes": { "type": "array", "minItems": 1 }
        }
    }))
    .unwrap_or_default()
}

const STARTER_README: &str = r#"# Pi-Harness 自定义皮肤项目

这个目录是 Pi-Harness 的声明式皮肤项目模板。

- `skin.manifest.json` — 皮肤清单：
  - 基础：`id` / `name` / `description` / `version` / `appearance`
  - 外观：`contrast`（0-100）、`background`（`color` 背景色、`image` 背景图路径）、
    `border`（`width` 边框粗细、`radius` 边框圆角、`color` 边框颜色）、
    `icons`（组件图标：图标名 → 图片/SVG 路径，留空沿用内置图标）
  - 主题：`themes[]`（id/name/appearance/background/panel/accent/accent_soft/
    accents/component）——主题页的主题列表、组件色、对比度都来自这里
- `skin.schema.json` — 清单的 JSON Schema。
- `assets/` — 把 preview、背景图 wallpaper、图标等位图放在这里。
- `AGENTS.md` / `SKIN_BRIEF.md` — 给 Codex / Pi 的生成说明。

改好清单与资源后，把整个文件夹交给 能力平台（资源市场）导入安装。
"#;

const STARTER_AGENTS: &str = r#"# Pi-Harness skin agent instructions

You are generating a Pi-Harness custom skin. Read `skin.manifest.json` and the
schema, fill in every field, and put preview / background image / icon assets
in `assets/`:

- `contrast` (0-100): component/surface contrast applied to the theme page slider.
- `background.color` / `background.image`: app background colour and image
  (`assets/...`, relative path inside the skin folder).
- `border.width` / `border.radius` / `border.color`: app window border.
- `icons`: map of NavIcon name -> `assets/icons/<name>.svg|png`.
- `themes[]`: the theme list shown in 设置 → 主题; every theme must include
  `background`, `panel`, `accent`, `accent_soft`, `accents[]` and `component{}`
  (组件色 tokens such as window/titlebar/sidebar/workspace/surface/surfaceRaised/
  textPrimary/textSecondary/textTertiary/borderSubtle/borderDefault).

Keep text/background contrast >= 4.5:1 for body text.
"#;

const STARTER_BRIEF: &str = r#"# 皮肤设计需求

描述这个皮肤的视觉目标（配色、背景、角色、氛围）。生成时据此填写
`skin.manifest.json` 的 `themes` / `component` / `background` / `border` /
`icons` / `contrast`，并产出 `assets/` 下的位图。
"#;

/// Creates a new skin project folder at `target` (must not exist).
///
/// Returns the manifest path on success (mirrors pi-harness `createProject`).
pub fn create_project(target: &Path) -> io::Result<PathBuf> {
    if target.exists() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "目标目录已存在，请选择一个新目录",
        ));
    }
    let assets = target.join("assets");
    std::fs::create_dir_all(&assets)?;
    std::fs::write(target.join("skin.manifest.json"), starter_manifest())?;
    std::fs::write(target.join("skin.schema.json"), starter_schema())?;
    std::fs::write(target.join("README.md"), STARTER_README)?;
    std::fs::write(target.join("AGENTS.md"), STARTER_AGENTS)?;
    std::fs::write(target.join("SKIN_BRIEF.md"), STARTER_BRIEF)?;
    std::fs::write(target.join(".gitignore"), ".DS_Store\nThumbs.db\n*.tmp\n*.log\n")?;
    std::fs::write(
        assets.join("README.md"),
        "将 preview、wallpaper、portrait 位图放在此目录。\n",
    )?;
    Ok(target.join("skin.manifest.json"))
}

/// Validates a skin folder's `skin.manifest.json` for the required fields:
/// 卡片信息 (name/description), 主题列表 (themes, non-empty, each with
/// id/name/appearance/background/panel/accent/accent_soft), 强调色 (accents)
/// and 组件色 (component). Any missing field fails the import.
pub fn validate_manifest(dir: &Path) -> Result<ah_domain::VisualSkin, String> {
    use ah_domain::{SkinScene, SkinTheme, VisualSkin};
    let path = dir.join("skin.manifest.json");
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("读取皮肤清单失败：{e}"))?;
    let v: serde_json::Value = serde_json::from_str(&text)
        .map_err(|e| format!("皮肤清单不是合法 JSON：{e}"))?;
    let id = v.get("id").and_then(|x| x.as_str()).unwrap_or("").to_owned();
    let name = v.get("name").and_then(|x| x.as_str()).unwrap_or("").to_owned();
    let description = v
        .get("description")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_owned();
    if id.is_empty() {
        return Err("皮肤缺少必填字段：id".to_owned());
    }
    if !ah_domain::is_valid_pack_id(&id) {
        return Err(format!(
            "皮肤 id 非法：{id}（只允许小写字母/数字/-，≤ 64 字符）"
        ));
    }
    if name.is_empty() {
        return Err("皮肤缺少必填字段：name（皮肤名）".to_owned());
    }
    if description.is_empty() {
        return Err("皮肤缺少必填字段：description（描述）".to_owned());
    }
    let themes = v
        .get("themes")
        .and_then(|x| x.as_array())
        .ok_or_else(|| "皮肤缺少必填字段：themes（主题列表）".to_owned())?;
    if themes.is_empty() {
        return Err("皮肤 themes（主题列表）不能为空".to_owned());
    }
    let mut parsed = Vec::new();
    for t in themes {
        let tid = t.get("id").and_then(|x| x.as_str()).unwrap_or("");
        let tname = t.get("name").and_then(|x| x.as_str()).unwrap_or("");
        if tid.is_empty() || tname.is_empty() {
            return Err("皮肤主题缺少必填字段：id/name".to_owned());
        }
        let bg = t.get("background").and_then(|x| x.as_str()).unwrap_or("");
        let panel = t.get("panel").and_then(|x| x.as_str()).unwrap_or("");
        let accent = t.get("accent").and_then(|x| x.as_str()).unwrap_or("");
        let accent_soft = t.get("accent_soft").and_then(|x| x.as_str()).unwrap_or("");
        if bg.is_empty() || panel.is_empty() || accent.is_empty() || accent_soft.is_empty() {
            return Err(format!(
                "皮肤主题 {tid} 缺少必填字段：background/panel/accent/accent_soft"
            ));
        }
        let accents: Vec<String> = t
            .get("accents")
            .and_then(|x| x.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_owned())).collect())
            .unwrap_or_default();
        if accents.is_empty() {
            return Err(format!("皮肤主题 {tid} 缺少必填字段：accents（强调色）"));
        }
        let component: std::collections::BTreeMap<String, String> = t
            .get("component")
            .and_then(|x| x.as_object())
            .map(|o| {
                o.iter()
                    .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_owned())))
                    .collect()
            })
            .unwrap_or_default();
        if component.is_empty() {
            return Err(format!("皮肤主题 {tid} 缺少必填字段：component（组件色）"));
        }
        parsed.push(SkinTheme {
            id: tid.to_owned(),
            name: tname.to_owned(),
            appearance: t
                .get("appearance")
                .and_then(|x| x.as_str())
                .unwrap_or("dark")
                .to_owned(),
            background: bg.to_owned(),
            panel: panel.to_owned(),
            accent: accent.to_owned(),
            accent_soft: accent_soft.to_owned(),
            accents,
            component,
        });
    }
    let scene = match v.get("scene").and_then(|x| x.as_str()) {
        Some("gufeng" | "christmas-snowman") => SkinScene::GuFeng,
        _ => SkinScene::None,
    };
    let contrast = v
        .get("contrast")
        .and_then(serde_json::Value::as_u64)
        .map_or(50, |c| u8::try_from(c.min(100)).unwrap_or(50));
    let background = v.get("background");
    let background_color = background
        .and_then(|b| b.get("color"))
        .or_else(|| v.get("background_color"))
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_owned();
    let background_image = background
        .and_then(|b| b.get("image"))
        .or_else(|| v.get("background_image"))
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_owned();
    let border = v.get("border");
    let border_width = border
        .and_then(|b| b.get("width"))
        .or_else(|| v.get("border_width"))
        .and_then(serde_json::Value::as_u64)
        .map_or(1, |w| u32::try_from(w.min(16)).unwrap_or(1));
    let border_radius = border
        .and_then(|b| b.get("radius"))
        .or_else(|| v.get("border_radius"))
        .and_then(serde_json::Value::as_u64)
        .map_or(0, |r| u32::try_from(r.min(48)).unwrap_or(0));
    let border_color = border
        .and_then(|b| b.get("color"))
        .or_else(|| v.get("border_color"))
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_owned();
    if !background_color.is_empty() && !ah_domain::is_hex_color(&background_color) {
        return Err(format!("皮肤 background.color 不是合法颜色：{background_color}"));
    }
    if !border_color.is_empty() && !ah_domain::is_hex_color(&border_color) {
        return Err(format!("皮肤 border.color 不是合法颜色：{border_color}"));
    }
    if !background_image.is_empty() && !is_safe_rel_path(&background_image) {
        return Err(format!("皮肤 background.image 路径非法：{background_image}"));
    }
    let icons: std::collections::BTreeMap<String, String> = v
        .get("icons")
        .and_then(|x| x.as_object())
        .map(|o| {
            o.iter()
                .filter_map(|(k, val)| val.as_str().map(|s| (k.clone(), s.trim().to_owned())))
                .filter(|(_, val)| !val.is_empty())
                .collect()
        })
        .unwrap_or_default();
    for (name, path) in &icons {
        if !is_safe_rel_path(path) {
            return Err(format!("皮肤图标 {name} 路径非法：{path}"));
        }
    }
    Ok(VisualSkin {
        id,
        name,
        description,
        appearance: v
            .get("appearance")
            .and_then(|x| x.as_str())
            .unwrap_or("dark")
            .to_owned(),
        scene,
        contrast,
        background_color,
        background_image,
        border_width,
        border_radius,
        border_color,
        icons,
        themes: parsed,
    })
}

/// 相对皮肤目录的安全资源路径（禁止绝对路径与 `..`）。
fn is_safe_rel_path(path: &str) -> bool {
    let path = path.trim();
    !path.is_empty()
        && !path.starts_with('/')
        && !path.starts_with('\\')
        && !path.contains("..")
        && !path.contains(':')
}

/// Installed skins: the built-in ones plus every `<config>/skins/<id>/`
/// manifest installed through 导入皮肤 / 能力平台.
#[must_use]
pub fn installed_skins(config_dir: &Path) -> Vec<ah_domain::VisualSkin> {
    let mut skins = ah_domain::builtin_skins();
    let root = config_dir.join("skins");
    let Ok(entries) = std::fs::read_dir(&root) else {
        return skins;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        match validate_manifest(&dir) {
            Ok(skin) => {
                if !skins.iter().any(|s| s.id == skin.id) {
                    skins.push(skin);
                }
            }
            Err(e) => tracing::warn!(path = %dir.display(), error = %e, "skipping invalid skin"),
        }
    }
    skins
}

/// Validates a manifest folder and installs it to `<config>/skins/<id>/`.
/// Built-in skin ids are reserved (cannot be overwritten).
pub fn install_manifest(
    config_dir: &Path,
    dir: &Path,
) -> Result<ah_domain::VisualSkin, String> {
    let skin = validate_manifest(dir)?;
    if ah_domain::builtin_skins().iter().any(|s| s.id == skin.id) {
        return Err(format!("`{}` 是内置皮肤 id，不可覆盖", skin.id));
    }
    let target = config_dir.join("skins").join(&skin.id);
    if target.exists() {
        let _ = std::fs::remove_dir_all(&target);
    }
    std::fs::create_dir_all(&target).map_err(|e| format!("创建皮肤目录失败：{e}"))?;
    copy_dir(dir, &target)?;
    Ok(skin)
}

/// 递归复制皮肤文件夹（清单 + 背景图/图标等资源）。
fn copy_dir(from: &Path, to: &Path) -> Result<(), String> {
    let entries = std::fs::read_dir(from).map_err(|e| format!("读取皮肤目录失败：{e}"))?;
    for entry in entries.flatten() {
        let src = entry.path();
        let name = entry.file_name();
        let dst = to.join(&name);
        if src.is_dir() {
            std::fs::create_dir_all(&dst).map_err(|e| format!("创建目录失败：{e}"))?;
            copy_dir(&src, &dst)?;
        } else {
            std::fs::copy(&src, &dst).map_err(|e| format!("复制 {} 失败：{e}", src.display()))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starter_template_passes_validation() {
        let dir = std::env::temp_dir().join(format!("ah-skin-template-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        create_project(&dir).expect("scaffold");
        let skin = validate_manifest(&dir).expect("starter manifest must validate");
        assert_eq!(skin.id, "my-custom-skin");
        assert_eq!(skin.themes.len(), 1);
        assert!(!skin.themes[0].component.is_empty());

        let config = std::env::temp_dir().join(format!("ah-skin-config-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&config);
        install_manifest(&config, &dir).expect("install");
        let installed = installed_skins(&config);
        assert!(installed.iter().any(|s| s.id == "my-custom-skin"));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&config);
    }

    #[test]
    fn builtin_skins_have_theme_appropriate_components() {
        let skins = ah_domain::builtin_skins();
        let christmas = skins
            .iter()
            .find(|s| s.id == "gufeng")
            .expect("built-in christmas skin");
        let night = christmas
            .themes
            .iter()
            .find(|t| t.appearance == "dark")
            .expect("dark theme");
        let dawn = christmas
            .themes
            .iter()
            .find(|t| t.appearance == "light")
            .expect("light theme");
        assert_ne!(
            night.component.get("window"),
            dawn.component.get("window"),
            "light skin theme must not reuse the dark component colors"
        );
    }
}
