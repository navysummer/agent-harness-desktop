//! UI wiring: connects Slint callbacks to kernel-service use cases.
//!
//! Threading contract (architecture.md, UI integration): use cases run on
//! dedicated threads (keyring and file I/O can block); results re-enter the
//! UI thread through `slint::invoke_from_event_loop`.

use std::rc::Rc;
use std::sync::Arc;

use ah_domain::KernelId;
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::state::AppState;
use crate::{AppWindow, ChatBlock, KernelRow, ProviderRow};

pub fn wire(app: &AppWindow, state: Arc<AppState>) {
    refresh_kernels(app, &state);
    refresh_providers(app, &state);
    app.set_probe_status("".into());
    app.set_kernel_status(state.status_line().into());

    wire_switch_kernel(app, Arc::clone(&state));
    wire_activate_provider(app, Arc::clone(&state));
    wire_remove_provider(app, Arc::clone(&state));
    wire_probe_provider(app, Arc::clone(&state));
    wire_add_provider(app, Arc::clone(&state));
    wire_edit_provider(app, Arc::clone(&state));
    wire_adopt_native(app, Arc::clone(&state));
    wire_session(app, state);
}

fn wire_switch_kernel(app: &AppWindow, state: Arc<AppState>) {
    app.on_switch_kernel({
        let weak = app.as_weak();
        move |id| {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            let kernel_id = id.to_string();
            std::thread::spawn(move || {
                let result = state
                    .kernel()
                    .set_active_kernel(&KernelId(kernel_id.clone()));
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(_) => {
                            state.set_current_kernel(KernelId(kernel_id));
                            refresh_all(&app, &state);
                        }
                        Err(e) => app.set_probe_status(format!("切换内核失败：{e}").into()),
                    }
                });
            });
        }
    });
}

fn wire_activate_provider(app: &AppWindow, state: Arc<AppState>) {
    app.on_activate_provider({
        let weak = app.as_weak();
        move |id| {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            let kernel = state.current_kernel();
            let profile_id = id.to_string();
            std::thread::spawn(move || {
                let result = state.kernel().activate_provider(&kernel, &profile_id);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(_) => {
                            app.set_probe_status("已写入内核配置".into());
                            refresh_all(&app, &state);
                        }
                        Err(e) => app.set_probe_status(format!("启用失败：{e}").into()),
                    }
                });
            });
        }
    });
}

fn wire_edit_provider(app: &AppWindow, state: Arc<AppState>) {
    app.on_edit_provider({
        let weak = app.as_weak();
        move |id| {
            let Some(app) = weak.upgrade() else { return };
            let kernel = state.current_kernel();
            let profile = state
                .provider_rows(&kernel)
                .into_iter()
                .find(|(pid, ..)| id.as_str() == pid.as_str());
            let Some((_, name, base_url, model, _, _)) = profile else {
                return;
            };
            app.set_editing_id(id.clone());
            app.set_new_name(name.into());
            app.set_new_url(base_url.into());
            app.set_new_model(model.into());
            app.set_new_key("".into());
            app.set_probe_status(format!("正在编辑 {id}，改完点“保存修改”").into());
        }
    });
}

fn wire_adopt_native(app: &AppWindow, state: Arc<AppState>) {
    app.on_adopt_native_provider({
        let weak = app.as_weak();
        move |id| {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            let kernel = state.current_kernel();
            let native_id = id.to_string();
            std::thread::spawn(move || {
                let result = state.kernel().adopt_native_provider(&kernel, &native_id);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(_) => {
                            app.set_probe_status("已导入，可编辑后启用".into());
                            refresh_all(&app, &state);
                        }
                        Err(e) => app.set_probe_status(format!("导入失败：{e}").into()),
                    }
                });
            });
        }
    });
}

fn wire_remove_provider(app: &AppWindow, state: Arc<AppState>) {
    app.on_remove_provider({
        let weak = app.as_weak();
        move |id| {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            let kernel = state.current_kernel();
            let profile_id = id.to_string();
            std::thread::spawn(move || {
                let result = state.kernel().remove_provider(&kernel, &profile_id);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(_) => refresh_all(&app, &state),
                        Err(e) => app.set_probe_status(format!("删除失败：{e}").into()),
                    }
                });
            });
        }
    });
}

fn wire_probe_provider(app: &AppWindow, state: Arc<AppState>) {
    app.on_probe_provider({
        let weak = app.as_weak();
        move |id| {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            let kernel = state.current_kernel();
            let profile_id = id.to_string();
            if let Some(app) = weak.upgrade() {
                app.set_probe_status(format!("正在检测 {profile_id} …").into());
            }
            std::thread::spawn(move || {
                let result = state.kernel().probe_provider(&kernel, &profile_id);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(outcome) => {
                            app.set_probe_status(
                                format!("{profile_id}：{}", outcome.message).into(),
                            );
                        }
                        Err(e) => app.set_probe_status(format!("检测失败：{e}").into()),
                    }
                });
            });
        }
    });
}

fn wire_add_provider(app: &AppWindow, state: Arc<AppState>) {
    app.on_add_provider({
        let weak = app.as_weak();
        move || {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            let kernel = state.current_kernel();
            let Some(app) = weak.upgrade() else { return };
            let (name, url, model, key) = (
                app.get_new_name().to_string(),
                app.get_new_url().to_string(),
                app.get_new_model().to_string(),
                app.get_new_key().to_string(),
            );
            if name.trim().is_empty() || url.trim().is_empty() {
                app.set_probe_status("名称与 Base URL 必填".into());
                return;
            }
            let profile = ah_domain::ProviderProfile {
                id: name
                    .trim()
                    .to_lowercase()
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                    .collect(),
                name: name.trim().to_owned(),
                base_url: url.trim().to_owned(),
                api_key_ref: String::new(),
                model: model.trim().to_owned(),
                notes: String::new(),
                active: false,
            };
            std::thread::spawn(move || {
                let result = state
                    .kernel()
                    .add_provider(&kernel, profile, Some(key.as_str()));
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(_) => {
                            app.set_new_name("".into());
                            app.set_new_url("".into());
                            app.set_new_model("".into());
                            app.set_new_key("".into());
                            app.set_editing_id("".into());
                            app.set_probe_status("已保存".into());
                            refresh_providers(&app, &state);
                        }
                        Err(e) => app.set_probe_status(format!("添加失败：{e}").into()),
                    }
                });
            });
        }
    });
}

pub(crate) fn refresh_kernels(app: &AppWindow, state: &AppState) {
    let rows: Vec<KernelRow> = state
        .kernel_rows()
        .into_iter()
        .map(|(id, name, status, active)| KernelRow {
            id: id.into(),
            name: name.into(),
            status: status.into(),
            active,
        })
        .collect();
    app.set_kernels(ModelRc::from(Rc::new(VecModel::from(rows))));
}

pub(crate) fn refresh_providers(app: &AppWindow, state: &AppState) {
    let kernel = state.current_kernel();
    let rows: Vec<ProviderRow> = state
        .provider_rows(&kernel)
        .into_iter()
        .map(|(id, name, base_url, model, active, native)| ProviderRow {
            id: id.into(),
            name: name.into(),
            base_url: base_url.into(),
            model: model.into(),
            active,
            native,
            probe: String::new().into(),
        })
        .collect();
    app.set_providers(ModelRc::from(Rc::new(VecModel::from(rows))));
}

fn refresh_all(app: &AppWindow, state: &AppState) {
    refresh_kernels(app, state);
    refresh_providers(app, state);
    app.set_kernel_status(state.status_line().into());
}

// ---- Chat workspace wiring (M2) ----

fn wire_session(app: &AppWindow, state: Arc<AppState>) {
    app.set_project_dir(state.project_dir.display().to_string().into());
    wire_start_session(app, Arc::clone(&state));
    wire_send_prompt(app, Arc::clone(&state));
    wire_abort_session(app, Arc::clone(&state));
    start_chat_poll(app, state);
}

fn wire_start_session(app: &AppWindow, state: Arc<AppState>) {
    app.on_start_session({
        let weak = app.as_weak();
        move || {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let result = match state.chat.lock() {
                    Ok(mut hub) => hub.start(state.kernel(), &state.project_dir),
                    Err(e) => Err(e.to_string()),
                };
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    if let Err(e) = &result {
                        app.set_session_status(format!("启动失败：{e}").into());
                    }
                    sync_chat(&app, &state);
                });
            });
        }
    });
}

fn wire_send_prompt(app: &AppWindow, state: Arc<AppState>) {
    app.on_send_prompt({
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let text = app.get_prompt_input().to_string();
            if text.trim().is_empty() {
                return;
            }
            let running = match state.chat.lock() {
                Ok(hub) => hub.is_running(),
                Err(_) => true,
            };
            if running {
                app.set_session_status("正在运行，请先中断或等待完成".into());
                return;
            }
            app.set_prompt_input("".into());
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let result = match state.chat.lock() {
                    Ok(mut hub) => hub.prompt(text.as_str()),
                    Err(e) => Err(e.to_string()),
                };
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    if let Err(e) = &result {
                        app.set_session_status(format!("发送失败：{e}").into());
                    }
                    sync_chat(&app, &state);
                });
            });
        }
    });
}

fn wire_abort_session(app: &AppWindow, state: Arc<AppState>) {
    app.on_abort_session({
        let weak = app.as_weak();
        move || {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let result = match state.chat.lock() {
                    Ok(hub) => hub.abort(),
                    Err(e) => Err(e.to_string()),
                };
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    if let Err(e) = &result {
                        app.set_session_status(format!("中断失败：{e}").into());
                    }
                    sync_chat(&app, &state);
                });
            });
        }
    });
}

/// Polls the session's event stream on the UI thread and refreshes the
/// transcript model when something changed.
fn start_chat_poll(app: &AppWindow, state: Arc<AppState>) {
    // `slint::Timer` is not `Sync`; the poll timer lives on the UI thread,
    // which is the only thread that ever touches it.
    thread_local! {
        static TIMER: std::cell::RefCell<Option<slint::Timer>> =
            const { std::cell::RefCell::new(None) };
    }
    let weak = app.as_weak();
    TIMER.with(|cell| {
        let mut slot = cell.borrow_mut();
        let timer = slot.get_or_insert_with(slint::Timer::default);
        timer.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_millis(60),
            move || {
                let Some(app) = weak.upgrade() else { return };
                let changed = state.chat.lock().is_ok_and(|mut hub| hub.poll());
                if changed {
                    sync_chat(&app, &state);
                }
            },
        );
    });
}

fn sync_chat(app: &AppWindow, state: &AppState) {
    let hub = state.chat.lock().expect("poisoned chat hub");
    let rows: Vec<ChatBlock> = hub
        .blocks()
        .iter()
        .map(|b| ChatBlock {
            kind: chat_kind_name(b.kind).into(),
            text: b.text.clone().into(),
        })
        .collect();
    app.set_chat_blocks(ModelRc::from(Rc::new(VecModel::from(rows))));
    app.set_chat_running(hub.is_running());
    app.set_session_status(
        if hub.blocks().is_empty() {
            "未启动"
        } else if hub.is_running() {
            "运行中…"
        } else {
            "空闲"
        }
        .into(),
    );
}

fn chat_kind_name(kind: crate::chat::BlockKind) -> &'static str {
    match kind {
        crate::chat::BlockKind::User => "user",
        crate::chat::BlockKind::Assistant => "assistant",
        crate::chat::BlockKind::Thinking => "thinking",
        crate::chat::BlockKind::Tool => "tool",
        crate::chat::BlockKind::Error => "error",
    }
}
