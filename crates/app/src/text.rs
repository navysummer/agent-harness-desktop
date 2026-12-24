//! UI strings and the active language (M5 i18n). Static chrome is applied
//! to the Slint `Texts` global; dynamic statuses read `AppState::text()`.

use slint::ComponentHandle;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiTexts {
    pub language: &'static str,
    pub nav_sessions: &'static str,
    pub nav_files: &'static str,
    pub nav_runs: &'static str,
    pub nav_settings: &'static str,
    pub page_sessions: &'static str,
    pub page_files: &'static str,
    pub page_runs: &'static str,
    pub page_settings: &'static str,
    pub btn_new_session: &'static str,
    pub btn_abort: &'static str,
    pub btn_resume: &'static str,
    pub btn_send: &'static str,
    pub btn_up: &'static str,
    pub btn_save: &'static str,
    pub btn_refresh: &'static str,
    pub btn_stage_all: &'static str,
    pub btn_commit: &'static str,
    pub btn_edit: &'static str,
    pub btn_import: &'static str,
    pub btn_delete: &'static str,
    pub btn_preview: &'static str,
    pub section_changes: &'static str,
    pub section_history: &'static str,
    pub section_kernel: &'static str,
    pub section_providers: &'static str,
    pub section_language: &'static str,
    pub kernel_hint: &'static str,
    pub ph_commit: &'static str,
    pub ph_name: &'static str,
    pub ph_model: &'static str,
    pub ph_key: &'static str,
    pub ph_prompt_idle: &'static str,
    pub ph_prompt_running: &'static str,
    pub status_not_started: &'static str,
    pub status_running: &'static str,
    pub status_idle: &'static str,
    pub editor_unopened: &'static str,
    pub lang_zh: &'static str,
    pub lang_en: &'static str,
}

const ZH: UiTexts = UiTexts {
    language: "zh",
    nav_sessions: "会话",
    nav_files: "文件",
    nav_runs: "运行",
    nav_settings: "设置",
    page_sessions: "会话",
    page_files: "文件",
    page_runs: "运行",
    page_settings: "设置",
    btn_new_session: "新建会话",
    btn_abort: "中断",
    btn_resume: "恢复",
    btn_send: "发送",
    btn_up: "上级",
    btn_save: "保存",
    btn_refresh: "刷新",
    btn_stage_all: "全部暂存",
    btn_commit: "提交",
    btn_edit: "编辑",
    btn_import: "导入",
    btn_delete: "删除",
    btn_preview: "预览",
    section_changes: "变更",
    section_history: "历史",
    section_kernel: "内核",
    section_providers: "供应商",
    section_language: "语言",
    kernel_hint: "默认 pi；点击“启用”切换当前内核",
    ph_commit: "提交信息",
    ph_name: "名称",
    ph_model: "模型",
    ph_key: "API Key（存入钥匙串）",
    ph_prompt_idle: "输入消息，回车发送",
    ph_prompt_running: "运行中…（点击中断停止）",
    status_not_started: "未启动",
    status_running: "运行中…",
    status_idle: "空闲",
    editor_unopened: "未打开文件",
    lang_zh: "中文",
    lang_en: "English",
};

const EN: UiTexts = UiTexts {
    language: "en",
    nav_sessions: "Sessions",
    nav_files: "Files",
    nav_runs: "Runs",
    nav_settings: "Settings",
    page_sessions: "Sessions",
    page_files: "Files",
    page_runs: "Runs",
    page_settings: "Settings",
    btn_new_session: "New session",
    btn_abort: "Abort",
    btn_resume: "Resume",
    btn_send: "Send",
    btn_up: "Up",
    btn_save: "Save",
    btn_refresh: "Refresh",
    btn_stage_all: "Stage all",
    btn_commit: "Commit",
    btn_edit: "Edit",
    btn_import: "Import",
    btn_delete: "Delete",
    btn_preview: "Preview",
    section_changes: "Changes",
    section_history: "History",
    section_kernel: "Kernel",
    section_providers: "Providers",
    section_language: "Language",
    kernel_hint: "Default pi; click Enable to switch the active kernel",
    ph_commit: "Commit message",
    ph_name: "Name",
    ph_model: "Model",
    ph_key: "API Key (stored in keychain)",
    ph_prompt_idle: "Type a message, Enter to send",
    ph_prompt_running: "Running… (click Abort to stop)",
    status_not_started: "Not started",
    status_running: "Running…",
    status_idle: "Idle",
    editor_unopened: "No file open",
    lang_zh: "中文",
    lang_en: "English",
};

#[must_use]
pub fn texts_for(language: &str) -> UiTexts {
    if language.eq_ignore_ascii_case("en") {
        EN
    } else {
        ZH
    }
}

/// Pushes the active language into the Slint `Texts` global.
pub fn apply_texts(app: &crate::AppWindow, t: &UiTexts) {
    let global = app.global::<crate::Texts>();
    global.set_nav_sessions(t.nav_sessions.into());
    global.set_nav_files(t.nav_files.into());
    global.set_nav_runs(t.nav_runs.into());
    global.set_nav_settings(t.nav_settings.into());
    global.set_page_sessions(t.page_sessions.into());
    global.set_page_files(t.page_files.into());
    global.set_page_runs(t.page_runs.into());
    global.set_page_settings(t.page_settings.into());
    global.set_btn_new_session(t.btn_new_session.into());
    global.set_btn_abort(t.btn_abort.into());
    global.set_btn_resume(t.btn_resume.into());
    global.set_btn_send(t.btn_send.into());
    global.set_btn_up(t.btn_up.into());
    global.set_btn_save(t.btn_save.into());
    global.set_btn_refresh(t.btn_refresh.into());
    global.set_btn_stage_all(t.btn_stage_all.into());
    global.set_btn_commit(t.btn_commit.into());
    global.set_btn_edit(t.btn_edit.into());
    global.set_btn_import(t.btn_import.into());
    global.set_btn_delete(t.btn_delete.into());
    global.set_btn_preview(t.btn_preview.into());
    global.set_section_changes(t.section_changes.into());
    global.set_section_history(t.section_history.into());
    global.set_section_kernel(t.section_kernel.into());
    global.set_section_providers(t.section_providers.into());
    global.set_section_language(t.section_language.into());
    global.set_kernel_hint(t.kernel_hint.into());
    global.set_ph_commit(t.ph_commit.into());
    global.set_ph_name(t.ph_name.into());
    global.set_ph_model(t.ph_model.into());
    global.set_ph_key(t.ph_key.into());
    global.set_ph_prompt_idle(t.ph_prompt_idle.into());
    global.set_ph_prompt_running(t.ph_prompt_running.into());
    global.set_status_not_started(t.status_not_started.into());
    global.set_status_running(t.status_running.into());
    global.set_status_idle(t.status_idle.into());
    global.set_editor_unopened(t.editor_unopened.into());
    global.set_lang_zh(t.lang_zh.into());
    global.set_lang_en(t.lang_en.into());
}
