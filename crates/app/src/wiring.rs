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
use crate::{AppWindow, KernelRow, ProviderRow};

pub fn wire(app: &AppWindow, state: Arc<AppState>) {
    refresh_kernels(app, &state);
    refresh_providers(app, &state);
    app.set_probe_status("".into());
    app.set_kernel_status(state.status_line().into());

    wire_switch_kernel(app, Arc::clone(&state));
    wire_activate_provider(app, Arc::clone(&state));
    wire_remove_provider(app, Arc::clone(&state));
    wire_probe_provider(app, Arc::clone(&state));
    wire_add_provider(app, state);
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
                            app.set_probe_status("已添加".into());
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
        .map(|(id, name, base_url, model, active)| ProviderRow {
            id: id.into(),
            name: name.into(),
            base_url: base_url.into(),
            model: model.into(),
            active,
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
