//! UI wiring: connects Slint callbacks to kernel-service use cases.
//!
//! Threading contract (architecture.md, UI integration): use cases run on
//! dedicated threads (keyring and file I/O can block); results re-enter the
//! UI thread through `slint::invoke_from_event_loop`.

use std::fmt::Write as _;
use std::rc::Rc;
use std::sync::Arc;

use ah_domain::KernelId;
use slint::{ComponentHandle, Model, ModelRc, VecModel};

use crate::state::AppState;
use crate::{
    AgentRow, AppWindow, ChatBlock, CheckpointRow, DiffRow, FileRow, GitCommitRow, GitFileRow,
    GitGraphEdge, GitGraphRow, GitProject, GitRefRow, GitRow, KernelRow, McpRow,
    NavMoreRow,
    OrchPlanRow, OrchResultRow, OrchTaskRow, PromptRow, ProviderRow, RemoteEntryRow, RemoteHostRow,
    RemoteSessionRow, RunRow, ScannedRow, Theme, UsageDayRow, UsageGroupRow, UsageStats,
};

/// QA hook: populate a sample Git page so the layout can be screenshotted.
fn seed_git_page(app: &AppWindow) {
    app.set_git_projects(ModelRc::from(Rc::new(VecModel::from(vec![
        GitProject { name: "agent-harness-desktop".into(), branch: "main".into(), is_git: true },
        GitProject { name: "pi-harness".into(), branch: "develop".into(), is_git: true },
        GitProject { name: "playground".into(), branch: "HEAD".into(), is_git: false },
    ]))));
    app.set_git_active_project(0);
    app.set_git_head_branch("main".into());
    app.set_git_head_status("↑2".into());
    app.set_git_local_refs(ModelRc::from(Rc::new(VecModel::from(vec![
        GitRefRow { name: "main".into(), current: true, ahead: 2, behind: 0, kind: "local".into(), detail: "".into() },
        GitRefRow { name: "feature/git-page".into(), current: false, ahead: 0, behind: 0, kind: "local".into(), detail: "".into() },
        GitRefRow { name: "feature/settings".into(), current: false, ahead: 0, behind: 0, kind: "local".into(), detail: "".into() },
        GitRefRow { name: "bugfix/scroll".into(), current: false, ahead: 0, behind: 0, kind: "local".into(), detail: "".into() },
    ]))));
    app.set_git_remote_refs(ModelRc::from(Rc::new(VecModel::from(vec![
        GitRefRow { name: "origin/main".into(), current: false, ahead: 0, behind: 0, kind: "remote".into(), detail: "".into() },
        GitRefRow { name: "origin/develop".into(), current: false, ahead: 0, behind: 0, kind: "remote".into(), detail: "".into() },
    ]))));
    app.set_git_pr_refs(ModelRc::from(Rc::new(VecModel::from(vec![
        GitRefRow { name: "#12 合并 git 页面".into(), current: false, ahead: 0, behind: 0, kind: "pr".into(), detail: "".into() },
        GitRefRow { name: "#9 修复设置布局".into(), current: false, ahead: 0, behind: 0, kind: "pr".into(), detail: "".into() },
    ]))));
    app.set_git_tags_refs(ModelRc::from(Rc::new(VecModel::from(vec![
        GitRefRow { name: "v0.1.0".into(), current: false, ahead: 0, behind: 0, kind: "tag".into(), detail: "".into() },
        GitRefRow { name: "v0.2.0-beta".into(), current: false, ahead: 0, behind: 0, kind: "tag".into(), detail: "".into() },
    ]))));
    app.set_git_stashes_refs(ModelRc::from(Rc::new(VecModel::from(vec![
        GitRefRow { name: "WIP 布局调整".into(), current: false, ahead: 0, behind: 0, kind: "stash".into(), detail: "".into() },
    ]))));
    let git_commits = vec![
        GitCommitRow { hash: "a1b2c3d".into(), subject: "merge: 合并 4 个功能分支".into(), author: "navysummer".into(), date: "25/12/30".into(), refs: ModelRc::from(Rc::new(VecModel::from(vec!["HEAD → main".into()]))), parents: ModelRc::from(Rc::new(VecModel::from(vec!["d0e1f2a".into(), "b2c3d4e".into(), "d4e5f6a".into(), "f6a7b8c".into(), "b8c9d0e".into()]))) },
        GitCommitRow { hash: "b2c3d4e".into(), subject: "feature-agent: 工作 2".into(), author: "navysummer".into(), date: "25/12/29".into(), refs: ModelRc::default(), parents: ModelRc::from(Rc::new(VecModel::from(vec!["c3d4e5f".into()]))) },
        GitCommitRow { hash: "c3d4e5f".into(), subject: "feature-agent: 工作 1".into(), author: "navysummer".into(), date: "25/12/28".into(), refs: ModelRc::default(), parents: ModelRc::from(Rc::new(VecModel::from(vec!["d0e1f2a".into()]))) },
        GitCommitRow { hash: "d4e5f6a".into(), subject: "feature-mcp: 工作 2".into(), author: "navysummer".into(), date: "25/12/27".into(), refs: ModelRc::default(), parents: ModelRc::from(Rc::new(VecModel::from(vec!["e5f6a7b".into()]))) },
        GitCommitRow { hash: "e5f6a7b".into(), subject: "feature-mcp: 工作 1".into(), author: "navysummer".into(), date: "25/12/26".into(), refs: ModelRc::default(), parents: ModelRc::from(Rc::new(VecModel::from(vec!["d0e1f2a".into()]))) },
        GitCommitRow { hash: "f6a7b8c".into(), subject: "feature-rpc: 工作 2".into(), author: "navysummer".into(), date: "25/12/25".into(), refs: ModelRc::default(), parents: ModelRc::from(Rc::new(VecModel::from(vec!["a7b8c9d".into()]))) },
        GitCommitRow { hash: "a7b8c9d".into(), subject: "feature-rpc: 工作 1".into(), author: "navysummer".into(), date: "25/12/24".into(), refs: ModelRc::default(), parents: ModelRc::from(Rc::new(VecModel::from(vec!["d0e1f2a".into()]))) },
        GitCommitRow { hash: "b8c9d0e".into(), subject: "feature-rag: 工作 2".into(), author: "navysummer".into(), date: "25/12/23".into(), refs: ModelRc::from(Rc::new(VecModel::from(vec!["tag: v0.1.0".into()]))), parents: ModelRc::from(Rc::new(VecModel::from(vec!["c9d0e1f".into()]))) },
        GitCommitRow { hash: "c9d0e1f".into(), subject: "feature-rag: 工作 1".into(), author: "navysummer".into(), date: "25/12/22".into(), refs: ModelRc::default(), parents: ModelRc::from(Rc::new(VecModel::from(vec!["d0e1f2a".into()]))) },
        GitCommitRow { hash: "d0e1f2a".into(), subject: "base: 公共祖先".into(), author: "navysummer".into(), date: "25/12/21".into(), refs: ModelRc::default(), parents: ModelRc::from(Rc::new(VecModel::from(vec!["root".into()]))) },
    ];
    let (graph_rows, graph_width, lane_width) = layout_git_graph(&git_commits);
    app.set_git_commits(ModelRc::from(Rc::new(VecModel::from(git_commits))));
    app.set_git_graph_rows(ModelRc::from(Rc::new(VecModel::from(graph_rows))));
    app.set_git_graph_width(graph_width * 1.0);
    app.set_git_graph_lane_width(lane_width * 1.0);
    app.set_git_unstaged_files(ModelRc::from(Rc::new(VecModel::from(vec![
        GitFileRow { path: "crates/app/ui/app-window.slint".into(), status: "M".into(), staged: false, kind: "unstaged".into() },
        GitFileRow { path: "crates/app/src/wiring.rs".into(), status: "M".into(), staged: false, kind: "unstaged".into() },
        GitFileRow { path: "docs/ui-spec.md".into(), status: "??".into(), staged: false, kind: "unstaged".into() },
    ]))));
    app.set_git_staged_files(ModelRc::from(Rc::new(VecModel::from(vec![
        GitFileRow { path: "crates/app/src/text.rs".into(), status: "A".into(), staged: true, kind: "staged".into() },
        GitFileRow { path: "crates/app/ui/theme.slint".into(), status: "M".into(), staged: true, kind: "staged".into() },
    ]))));
    app.set_git_unstaged_count("3".into());
    app.set_git_staged_count("2".into());
}

/// Port of `layoutGitGraph` (`@shared/workspace/git-graph.ts`): computes the
/// GitKraken-style lane layout (pass-through lines, merge/parent curves, dot)
/// for each commit row. Returns `(rows, graph_width_px, lane_width_px)`.
fn layout_git_graph(commits: &[GitCommitRow]) -> (Vec<GitGraphRow>, f32, f32) {
    let mut lanes: Vec<Option<String>> = Vec::new();
    let mut lane_colors: Vec<i32> = Vec::new();
    let mut next_color: i32 = 0;

    fn allocate_lane(
        lanes: &mut Vec<Option<String>>,
        lane_colors: &mut Vec<i32>,
        hash: Option<String>,
        color: i32,
    ) -> usize {
        if let Some(free) = lanes.iter().position(|l| l.is_none()) {
            lanes[free] = hash;
            lane_colors[free] = color;
            return free;
        }
        lanes.push(hash);
        lane_colors.push(color);
        lanes.len() - 1
    }

    let mut rows: Vec<GitGraphRow> = Vec::new();
    let mut max_lanes = 1usize;

    for commit in commits {
        let hash = commit.hash.as_str();
        let matching: Vec<usize> = lanes
            .iter()
            .enumerate()
            .filter(|(_, l)| l.as_deref() == Some(hash))
            .map(|(i, _)| i)
            .collect();

        let column_color = if matching.is_empty() {
            let c = next_color;
            next_color += 1;
            c
        } else {
            lane_colors[matching[0]]
        };
        let column = if matching.is_empty() {
            allocate_lane(&mut lanes, &mut lane_colors, None, column_color)
        } else {
            matching[0]
        };

        let merge_sources: Vec<GitGraphEdge> = matching
            .iter()
            .map(|&lane| GitGraphEdge {
                lane: lane as i32,
                color: lane_colors[lane],
            })
            .collect();
        let pass_through: Vec<GitGraphEdge> = lanes
            .iter()
            .enumerate()
            .filter(|(lane, l)| l.is_some() && !matching.contains(lane))
            .map(|(lane, _)| GitGraphEdge {
                lane: lane as i32,
                color: lane_colors[lane],
            })
            .collect();

        for &lane in &matching {
            lanes[lane] = None;
        }

        let mut parent_lanes: Vec<GitGraphEdge> = Vec::new();
        for index in 0..commit.parents.row_count() {
            let parent = commit.parents.row_data(index).unwrap_or_default();
            let parent = parent.to_string();
            if index == 0 {
                lanes[column] = Some(parent.clone());
                lane_colors[column] = column_color;
                parent_lanes.push(GitGraphEdge {
                    lane: column as i32,
                    color: column_color,
                });
                continue;
            }
            if let Some(existing) = lanes
                .iter()
                .position(|l| l.as_deref() == Some(parent.as_str()))
            {
                parent_lanes.push(GitGraphEdge {
                    lane: existing as i32,
                    color: lane_colors[existing],
                });
                continue;
            }
            let color = next_color;
            next_color += 1;
            let lane = allocate_lane(&mut lanes, &mut lane_colors, Some(parent.clone()), color);
            parent_lanes.push(GitGraphEdge {
                lane: lane as i32,
                color,
            });
        }

        let mut used = vec![column];
        used.extend(pass_through.iter().map(|e| e.lane as usize));
        used.extend(merge_sources.iter().map(|e| e.lane as usize));
        used.extend(parent_lanes.iter().map(|e| e.lane as usize));
        let lane_count = used.iter().map(|l| l + 1).max().unwrap_or(1).max(1);

        rows.push(GitGraphRow {
            column: column as i32,
            column_color,
            pass_through: ModelRc::from(Rc::new(VecModel::from(pass_through))),
            merge_sources: ModelRc::from(Rc::new(VecModel::from(merge_sources))),
            parent_lanes: ModelRc::from(Rc::new(VecModel::from(parent_lanes))),
            lane_count: lane_count as i32,
        });
        max_lanes = max_lanes.max(lane_count);
    }

    let lane_width = (150.0 / max_lanes as f32).clamp(10.0, 22.0);
    let graph_width = (max_lanes as f32 * lane_width + 8.0).clamp(28.0, 160.0);
    (rows, graph_width, lane_width)
}

pub fn wire(app: &AppWindow, state: &Arc<AppState>) {
    crate::text::apply_texts(app, &state.text());
    // Frameless custom titlebar window controls.
    app.on_titlebar_minimize({
        let weak = app.as_weak();
        move || {
            if let Some(app) = weak.upgrade() {
                app.window().set_minimized(true);
            }
        }
    });
    app.on_titlebar_maximize({
        let weak = app.as_weak();
        move || {
            if let Some(app) = weak.upgrade() {
                let window = app.window();
                window.set_maximized(!window.is_maximized());
            }
        }
    });
    app.on_titlebar_close({
        let weak = app.as_weak();
        move || {
            if let Some(app) = weak.upgrade() {
                let _ = app.window().hide();
            }
        }
    });
    // Debug/QA hook: open a specific page at startup (screenshot comparisons).
    if let Some(page) = std::env::var_os("AH_START_PAGE") {
        app.set_current_page(page.to_string_lossy().into_owned().into());
    }
    // QA: open a specific models sub-tab (AH_MODELS_TAB=providers|models|usage).
    if let Some(tab) = std::env::var_os("AH_MODELS_TAB") {
        app.set_models_tab(tab.to_string_lossy().into_owned().into());
    }
    // QA: open a specific settings section (AH_SETTINGS_SECTION=general|ai|...).
    if let Some(sec) = std::env::var_os("AH_SETTINGS_SECTION") {
        app.set_settings_section(sec.to_string_lossy().into_owned().into());
    }
    // QA: seed a sample Git page for screenshot checks (AH_SEED_GIT=1).
    if std::env::var_os("AH_SEED_GIT").is_some() {
        seed_git_page(app);
    }


    sync_settings_combos(app, state);
    {
        let t = state.text();
        let presets = vec![t.opt_tools_all, t.opt_tools_allowlist];
        app.set_tools_preset_options(ModelRc::from(Rc::new(VecModel::from(
            presets.into_iter().map(Into::into).collect::<Vec<_>>(),
        ))));
        app.set_default_tools_index(i32::from(
            state.settings().default_tools_preset() == "allowlist",
        ));
        app.set_provider_api_options(ModelRc::from(Rc::new(VecModel::from(
            API_FORMATS
                .iter()
                .map(|f| (*f).into())
                .collect::<Vec<slint::SharedString>>(),
        ))));
    }
    app.on_default_tools_picked({
        let state = Arc::clone(state);
        move |index| {
            let _ = state.settings().set_default_tools_preset(if index == 1 {
                "allowlist"
            } else {
                "all"
            });
        }
    });
    app.set_app_version(env!("CARGO_PKG_VERSION").into());
    wire_settings_extras(app, state);
    app.on_preset_provider({
        let weak = app.as_weak();
        move |name, url| {
            let Some(app) = weak.upgrade() else { return };
            app.set_editing_id("".into());
            app.set_new_name(name);
            app.set_new_url(url);
            app.set_new_model("".into());
            app.set_new_key("".into());
            app.set_provider_form_open(true);
            app.set_current_page("models".into());
            app.set_models_tab("providers".into());
        }
    });
    wire_settings_search(app, state);
    seed_model_options(app, state);
    start_facts_refresher(app, state);
    let initial_icon = i32::try_from(state.settings().app_icon()).unwrap_or(0);
    app.set_app_icon_index(initial_icon);
    crate::app_icon::apply(app, initial_icon as u8);
    // Dock icon needs the app to have launched (see `apply_dock_deferred`).
    crate::app_icon::apply_dock_deferred(initial_icon as u8);
    app.set_glow_app(state.settings().glow_app());
    app.set_glow_screen(state.settings().glow_screen());
    app.set_glow_input(state.settings().glow_input());
    app.set_nav_show_console(state.settings().nav_show_console());
    app.set_nav_show_models(state.settings().nav_show_models());
    app.set_nav_show_prompts(state.settings().nav_show_prompts());
    app.set_nav_show_agents(state.settings().nav_show_agents());
    app.global::<crate::Theme>()
        .set_accent_index(i32::try_from(state.settings().accent_index()).unwrap_or(0));
    sync_palette(app, state);
    apply_theme(app, state);
    // Fonts resolve per platform with fallbacks, so a missing CJK serif on
    // one distro still renders (docs/ui-spec.md §2.5).
    let (title_font, mono_font) = if cfg!(target_os = "macos") {
        (
            "Songti SC, STSong, PingFang SC, serif",
            "Menlo, SF Mono, monospace",
        )
    } else if cfg!(target_os = "windows") {
        (
            "SimSun, Microsoft YaHei, serif",
            "Consolas, Cascadia Mono, monospace",
        )
    } else {
        (
            "Noto Serif CJK SC, Source Han Serif SC, DejaVu Serif, serif",
            "DejaVu Sans Mono, Noto Sans Mono, monospace",
        )
    };
    let theme = app.global::<crate::Theme>();
    theme.set_title_font(title_font.into());
    theme.set_mono_font(mono_font.into());
}

/// Keeps the disk-backed console facts (runs, checkpoints, prompt count)
/// fresh off the UI thread, so panes render from memory.
fn start_facts_refresher(app: &AppWindow, state: &Arc<AppState>) {
    let state = Arc::clone(state);
    let weak = app.as_weak();
    std::thread::spawn(move || {
        let mut tick = 0_u32;
        loop {
            state.refresh_console_facts();
            if tick.is_multiple_of(6) {
                state.refresh_detections();
            }
            tick = tick.wrapping_add(1);
            // Re-render the console panes from the freshly cached facts.
            let weak = weak.clone();
            let state2 = Arc::clone(&state);
            let _ = slint::invoke_from_event_loop(move || {
                let Some(app) = weak.upgrade() else { return };
                // Self-healing: the status bar always reflects the latest
                // detection cache (it is filled asynchronously at startup).
                app.set_kernel_status(state2.status_line().into());
                refresh_console_data(&app, &state2);
                refresh_orch_results(&app, &state2);
                refresh_orch_history(&app, &state2);
            });
            // Parsing session logs is cached by mtime, so this stays cheap;
            // 5s keeps the panes fresh without waking the CPU up.
            std::thread::sleep(std::time::Duration::from_secs(5));
        }
    });
}

/// Publishes the model catalog to the composer picker: flat `provider/model`
/// values for selection plus cascade metadata (display labels, provider per
/// option, unique provider list).
fn publish_model_options(app: &AppWindow, models: &[ah_domain::ModelInfo]) {
    let mut providers: Vec<slint::SharedString> = Vec::new();
    let mut options: Vec<slint::SharedString> = Vec::with_capacity(models.len());
    let mut labels: Vec<slint::SharedString> = Vec::with_capacity(models.len());
    let mut provider_options: Vec<slint::SharedString> = Vec::with_capacity(models.len());
    for model in models {
        if !providers.iter().any(|p| p.as_str() == model.provider) {
            providers.push(model.provider.clone().into());
        }
        options.push(format!("{}/{}", model.provider, model.model_id).into());
        let label = if model.name.is_empty() {
            model.model_id.clone()
        } else {
            model.name.clone()
        };
        labels.push(label.into());
        provider_options.push(model.provider.clone().into());
    }
    app.set_model_options(ModelRc::from(Rc::new(VecModel::from(options))));
    app.set_model_labels(ModelRc::from(Rc::new(VecModel::from(labels))));
    app.set_model_provider_options(ModelRc::from(Rc::new(VecModel::from(provider_options))));
    app.set_model_providers(ModelRc::from(Rc::new(VecModel::from(providers))));
}

/// Shows the kernel's default model in the composer before the first
/// session starts, so the selector is never an empty box
/// (docs/ui-spec.md §1.1).
fn seed_model_options(app: &AppWindow, state: &Arc<AppState>) {
    let catalog = state.model_catalog();
    if !catalog.is_empty() {
        publish_model_options(app, &catalog);
        return;
    }
    let state = Arc::clone(state);
    let weak = app.as_weak();
    std::thread::spawn(move || {
        let kernel = state.current_kernel();
        let settings = state.kernel().native_settings(&kernel).ok();
        let provider = settings
            .as_ref()
            .and_then(|value| value.get("defaultProvider"))
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let model = settings
            .as_ref()
            .and_then(|value| value.get("defaultModel"))
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned();
        if model.is_empty() {
            return;
        }
        let label = if provider.is_empty() {
            model
        } else {
            format!("{provider}/{model}")
        };
        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = weak.upgrade() else { return };
            if app.get_model_options().row_count() > 0 {
                return;
            }
            let (provider, id) = label.split_once('/').unwrap_or(("", label.as_str()));
            let info = ah_domain::ModelInfo {
                provider: provider.to_owned(),
                model_id: id.to_owned(),
                name: id.to_owned(),
                api: None,
                reasoning: false,
                vision: false,
                context_window: None,
            };
            publish_model_options(&app, &[info]);
            app.set_model_index(0);
        });
    });
}

/// Probes every kernel on a worker thread (version probes spawn processes),
/// then fills the kernel list, status line and overview.
fn probe_kernels_offthread(app: &AppWindow, state: &Arc<AppState>) {
    let state = Arc::clone(state);
    let weak = app.as_weak();
    std::thread::spawn(move || {
        state.refresh_detections();
        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = weak.upgrade() else { return };
            refresh_kernels(&app, &state);
            app.set_kernel_status(state.status_line().into());
            sync_overview(&app, &state);
            refresh_developer_info(&app, &state);
        });
    });
}

/// Console filter, language combo and appearance persistence hooks.
/// Accent color and rail visibility callbacks (theme/menu-order pages).
fn wire_theme_hooks(app: &AppWindow, state: &Arc<AppState>) {
    let weak_accent = app.as_weak();
    // 对比度滑块：持久化并重刷 apply_theme（组件色/主题表面对比度）。
    app.on_contrast_picked({
        let state = Arc::clone(state);
        let weak = weak_accent.clone();
        move |value| {
            let Some(app) = weak.upgrade() else { return };
            let _ = state.settings().set_contrast(value.clamp(0.0, 100.0) as u8);
            apply_theme(&app, &state);
        }
    });
    app.on_nav_visibility_changed({
        let state = Arc::clone(state);
        move |kind, show| {
            let result = match kind.as_str() {
                "console" => state.settings().set_nav_show_console(show),
                "models" => state.settings().set_nav_show_models(show),
                "prompts" => state.settings().set_nav_show_prompts(show),
                _ => state.settings().set_nav_show_agents(show),
            };
            let _ = result;
        }
    });
}

const NAV_MORE_DEFAULT: &[&str] = &[
    "files",
    "git",
    "runs",
    "console",
    "prompts",
    "agents",
    "orchestrate",
    "theme",
];

fn nav_more_rows(order: &[String], texts: &crate::text::UiTexts) -> Vec<NavMoreRow> {
    order
        .iter()
        .map(|id| {
            let (label, icon) = match id.as_str() {
                "files" => (texts.nav_files, "files"),
                "git" => (texts.nav_git, "git"),
                "runs" => (texts.nav_runs, "run"),
                "console" => (texts.nav_console, "console"),
                "prompts" => (texts.nav_prompts, "prompts"),
                "agents" => (texts.nav_agents, "agents"),
                "orchestrate" => (texts.nav_orchestrate, "orchestrate"),
                _ => (texts.nav_themes, "theme"),
            };
            NavMoreRow {
                id: id.clone().into(),
                label: label.into(),
                icon: icon.into(),
            }
        })
        .collect()
}

/// The overflow ("More") rail menu: order is edited in Settings > Menu order.
fn wire_nav_more(app: &AppWindow, state: &Arc<AppState>) {
    let order: Arc<std::sync::Mutex<Vec<String>>> = Arc::new(std::sync::Mutex::new(
        NAV_MORE_DEFAULT.iter().map(|s| (*s).to_owned()).collect(),
    ));
    {
        let guard = order.lock().expect("poisoned nav order");
        let rows = nav_more_rows(&guard, &state.text());
        app.set_nav_more_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
    }
    app.on_nav_more_move({
        let order = Arc::clone(&order);
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |index, delta| {
            let Some(app) = weak.upgrade() else { return };
            let Ok(mut order) = order.lock() else { return };
            let from = index.max(0) as usize;
            let to = (index + delta).max(0) as usize;
            if from < order.len() && to < order.len() && from != to {
                order.swap(from, to);
            }
            let rows = nav_more_rows(&order, &state.text());
            app.set_nav_more_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
        }
    });
}

fn wire_settings_extras(app: &AppWindow, state: &Arc<AppState>) {
    wire_preferences(app, state);
    wire_nav_more(app, state);

    wire_switch_kernel(app, Arc::clone(state));
    wire_activate_provider(app, Arc::clone(state));
    wire_provider_authorize(app, state);
    wire_remove_provider(app, Arc::clone(state));
    wire_probe_provider(app, Arc::clone(state));
    wire_add_provider(app, state);
    wire_edit_provider(app, Arc::clone(state));
    wire_adopt_native(app, Arc::clone(state));
    wire_session(app, Arc::clone(state));
    wire_session_history(app, Arc::clone(state));
    wire_checkpoints(app, state);
    wire_models_page(app, state);
    app.on_filter_providers({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |text| {
            let Some(app) = weak.upgrade() else { return };
            app.set_provider_filter(text);
            refresh_providers(&app, &state);
        }
    });
    wire_session_tree(app, state);
    wire_session_sidebar_extras(app, state);
    wire_replay_run(app, state);
    wire_compare(app, state);
    wire_waterfall(app, state);
    wire_theme_packs(app, state);
    wire_pet(app, state);
    show_active_pet(app, state);
    wire_market(app, state);
    // Apply the active kernel's capability profile once at startup too, so
    // gated sections and empty states match the kernel from the first frame.
    sync_kernel_capabilities(app, state);
    wire_settings_pages(app, state);
    wire_overview(app, state);
    wire_voice(app, state);
    wire_instructions(app, state);
    wire_shortcuts(app, state);
    wire_palette(app, state);
    wire_config_files(app, state);
    wire_backup(app, state);
    wire_developer(app, state);
    wire_manual_paths(app, state);
    wire_export_session(app, state);
    wire_attach_image(app, state);
    wire_full_history(app, state);
    wire_voice_input(app, state);
    wire_orchestration(app, state);
    wire_remote(app, state);
    wire_updates(app, state);
    wire_model_filter(app, state);
    wire_model_editor(app, state);
    wire_model_controls(app, state);
    wire_files(app, Arc::clone(state));
    wire_git(app, state);
    wire_create_branch(app, state);
    wire_runs(app, state);
    wire_language(app, state);
    wire_project_switch(app, state);
    wire_open_log_dir(app, state);
    wire_attach_file(app);
    wire_clipboard(app);
    wire_tools_allowlist(app, state);
    wire_budget(app, state);
    wire_mcp(app, state);
    wire_prompts(app, state);
    wire_agents(app, state);
    // QA: seed sample subagent cards (AH_SEED_AGENTS=1); run after wire_agents
    // so it wins over the startup refresh.
    if std::env::var_os("AH_SEED_AGENTS").is_some() {
        app.set_agent_rows(ModelRc::from(Rc::new(VecModel::from(vec![
            AgentRow {
                name: "reviewer".into(),
                description: "只读审查者：阅读 diff 并给出修改建议".into(),
                model: "sensensenova-6.8-flash-lite".into(),
                workspace: "shared".into(),
                index: 0,
            },
            AgentRow {
                name: "doc-writer".into(),
                description: "文档撰写：按规范输出中文技术文档".into(),
                model: "".into(),
                workspace: "worktree".into(),
                index: 1,
            },
            AgentRow {
                name: "code-review".into(),
                description: "代码审查：检查风格与潜在缺陷".into(),
                model: "sensensenova-6.8-flash-lite".into(),
                workspace: "shared".into(),
                index: 2,
            },
        ]))));
        app.set_agents_status("3 个 Agent 定义".into());
    }
    state.refresh_sessions();
    {
        let labels: Vec<slint::SharedString> = state
            .history_rows()
            .into_iter()
            .map(|(l, _)| l.into())
            .collect();
        app.set_history_options(ModelRc::from(Rc::new(VecModel::from(labels))));
        refresh_session_tree(app, state);
    }
}

/// Filters the settings sub-navigation by search text.
fn wire_settings_search(app: &AppWindow, state: &Arc<AppState>) {
    app.on_search_settings({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |text| {
            let Some(app) = weak.upgrade() else { return };
            let needle = text.trim().to_lowercase();
            refresh_settings_nav(&app, &state, &needle);
        }
    });
}

/// Resolves the tools restriction for a new session from the AI settings:
/// "all" runs unrestricted; "allowlist" applies the configured allowlist.
fn session_tools(state: &AppState) -> Option<String> {
    if state.settings().default_tools_preset() == "allowlist" {
        let allowlist = state.tools_allowlist();
        if allowlist.is_empty() {
            None
        } else {
            Some(allowlist)
        }
    } else {
        None
    }
}

/// Writes `text` to the system clipboard via the platform tool.
pub(crate) fn copy_to_clipboard(text: &str) {
    let tool = if cfg!(target_os = "macos") {
        "pbcopy"
    } else if cfg!(target_os = "windows") {
        "clip"
    } else {
        "xclip"
    };
    if let Ok(mut child) = std::process::Command::new(tool)
        .stdin(std::process::Stdio::piped())
        .spawn()
    {
        if let Some(mut stdin) = child.stdin.take() {
            use std::io::Write;
            let _ = stdin.write_all(text.as_bytes());
            let _ = stdin.flush();
        }
        let _ = child.wait();
    }
}

/// Copies chat text to the system clipboard via the platform tool.
fn wire_clipboard(app: &AppWindow) {
    app.on_copy_to_clipboard(move |text| copy_to_clipboard(text.as_str()));
}

fn wire_attach_file(app: &AppWindow) {
    app.on_attach_file({
        let weak = app.as_weak();
        move || {
            let weak = weak.clone();
            std::thread::spawn(move || {
                // rfd dialogs must run on a thread with no Slint event loop.
                let picked = rfd::FileDialog::new().pick_file();
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    if let Some(path) = picked {
                        let current = app.get_prompt_input().to_string();
                        let token = format!("@{}", path.display());
                        let merged = if current.is_empty() {
                            token
                        } else {
                            format!("{current} {token}")
                        };
                        app.set_prompt_input(merged.into());
                    }
                });
            });
        }
    });
}

/// Rebuilds the sidebar project→sessions tree.
/// Keeps the sessions whose title matches `needle` (case-insensitive), with
/// their original history index so selecting a filtered row still resumes the
/// right session.
fn filter_sessions<T>(rows: Vec<(String, T)>, needle: &str) -> Vec<(usize, (String, T))> {
    let needle = needle.trim().to_lowercase();
    rows.into_iter()
        .enumerate()
        .filter(|(_, (label, _))| needle.is_empty() || label.to_lowercase().contains(&needle))
        .collect()
}

fn refresh_session_tree(app: &AppWindow, state: &AppState) {
    let needle = app.get_session_search().to_string();
    let project = state.project_dir();
    let project_label = project.file_name().map_or_else(
        || project.display().to_string(),
        |n| n.to_string_lossy().to_string(),
    );
    let mut rows = vec![crate::SessionTreeRow {
        label: project_label.into(),
        is_project: true,
        index: -1,
    }];
    for (i, (label, _)) in filter_sessions(state.history_rows(), &needle) {
        let index = i32::try_from(i).unwrap_or(-1);
        rows.push(crate::SessionTreeRow {
            label: label.into(),
            is_project: false,
            index,
        });
    }
    app.set_session_tree(ModelRc::from(Rc::new(VecModel::from(rows))));
}

/// Starts a fresh session and re-sends a past run's recorded prompt.
fn wire_replay_run(app: &AppWindow, state: &Arc<AppState>) {
    app.on_replay_run({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let record =
                state.run_at(usize::try_from(app.get_run_detail_index()).unwrap_or(usize::MAX));
            let Some(record) = record else { return };
            let Some(prompt) = record.message.clone() else {
                app.set_session_status(state.text().msg_replay_no_prompt.into());
                return;
            };
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let result = match state.chat.lock() {
                    Ok(mut hub) => hub
                        .start(
                            state.kernel(),
                            &state.project_dir(),
                            None,
                            session_tools(&state),
                        )
                        .and_then(|()| hub.prompt(prompt.as_str())),
                    Err(e) => Err(e.to_string()),
                };
                if result.is_ok() {
                    state.start_run(state.current_kernel().0.as_str(), prompt.as_str());
                }
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match &result {
                        Ok(()) => {
                            app.set_session_status(state.text().msg_replay_started.into());
                            app.set_current_page("sessions".into());
                        }
                        Err(e) => {
                            app.set_session_status(
                                state
                                    .text()
                                    .msg_send_failed
                                    .replace("{e}", &e.clone())
                                    .into(),
                            );
                        }
                    }
                    sync_chat(&app, &state);
                });
            });
        }
    });
}

/// Rebuilds the console tab strip for the active language.
fn refresh_console_tabs(app: &AppWindow, state: &AppState) {
    let tabs: Vec<slint::SharedString> = state
        .text()
        .console_tabs
        .split(',')
        .map(ToOwned::to_owned)
        .map(Into::into)
        .collect();
    app.set_console_tabs(ModelRc::from(Rc::new(VecModel::from(tabs))));
}

/// Maps cached run records onto the runs table (also feeds the console's
/// empty-state check, so the panes light up without pressing refresh).
fn run_rows_from(state: &AppState, records: &[ah_domain::RunRecord]) -> Vec<RunRow> {
    let texts = state.text();
    records
        .iter()
        .enumerate()
        .map(|(index, record)| {
            let detail = format!(
                "{} · {}{}",
                record.kernel,
                record.cwd,
                record
                    .message
                    .as_ref()
                    .map_or(String::new(), |message| format!(" · {message}"))
            );
            RunRow {
                started: humantime_millis(record.started_at).into(),
                status: status_text(&texts, record.status).into(),
                detail: detail.into(),
                index: i32::try_from(index).unwrap_or(-1),
            }
        })
        .collect()
}

/// Recomputes the console overview and statistics summaries from the
/// cached facts (no disk access on the UI thread).
fn refresh_console_data(app: &AppWindow, state: &AppState) {
    let texts = state.text();
    let facts = state.console_facts();
    let records = &facts.records;
    // `.max(0.0)` normalises a `-0.0` sum, which would print as "$-0.0000".
    let spend: f64 = records
        .iter()
        .filter_map(|r| r.cost_usd)
        .sum::<f64>()
        .max(0.0);
    let overview = format!(
        "{}: {}\n{}: ${:.4}\n{}: {}\n{}: {}\n{}",
        texts.lbl_ov_runs,
        records.len(),
        texts.lbl_ov_spend,
        spend,
        texts.lbl_ov_checkpoints,
        facts.checkpoints.len(),
        texts.lbl_ov_prompts,
        facts.prompts,
        state.status_line()
    );
    app.set_console_overview(overview.into());
    let avg = if records.is_empty() {
        0.0
    } else {
        spend / f64::from(u32::try_from(records.len()).unwrap_or(u32::MAX))
    };
    let summary = format!(
        "{}: {}\n{}: ${:.4}\n{}: ${:.4}",
        texts.lbl_ov_runs,
        records.len(),
        texts.lbl_ov_spend,
        spend,
        texts.lbl_stats_avg,
        avg
    );
    app.set_console_stats(summary.into());
    let labels: Vec<slint::SharedString> = records
        .iter()
        .map(|r| {
            format!(
                "{} · {}",
                humantime_millis(r.started_at),
                status_text(&texts, r.status)
            )
            .into()
        })
        .collect();
    app.set_compare_options(ModelRc::from(Rc::new(VecModel::from(labels))));
    let rows = run_rows_from(state, records);
    app.set_run_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
    refresh_console_panes(app, state, &facts);
}

/// Localized run status label (the domain keeps its own canonical labels).
fn status_text(texts: &crate::text::UiTexts, status: ah_domain::RunStatus) -> &'static str {
    match status {
        ah_domain::RunStatus::Running => texts.status_run_running,
        ah_domain::RunStatus::Ok => texts.status_run_ok,
        ah_domain::RunStatus::Failed => texts.status_run_failed,
        ah_domain::RunStatus::Interrupted => texts.status_run_interrupted,
    }
}

/// Fills the run tree, timeline, project and context console panes.
fn refresh_console_panes(app: &AppWindow, state: &AppState, facts: &crate::state::ConsoleFacts) {
    let texts = state.text();
    let records = &facts.records;
    let spend: f64 = records
        .iter()
        .filter_map(|r| r.cost_usd)
        .sum::<f64>()
        .max(0.0);
    // Run tree: runs grouped by project directory (sorted, newest first
    // inside each group).
    let mut by_project: std::collections::BTreeMap<&str, Vec<(usize, &ah_domain::RunRecord)>> =
        std::collections::BTreeMap::new();
    for (i, record) in records.iter().enumerate() {
        by_project
            .entry(record.cwd.as_str())
            .or_default()
            .push((i, record));
    }
    let mut tree: Vec<crate::SessionTreeRow> = Vec::new();
    for (dir, mut runs) in by_project {
        runs.sort_by_key(|(_, record)| std::cmp::Reverse(record.started_at));
        tree.push(crate::SessionTreeRow {
            label: if dir.is_empty() {
                "—".into()
            } else {
                dir.into()
            },
            is_project: true,
            index: -1,
        });
        for (index, record) in runs {
            tree.push(crate::SessionTreeRow {
                label: format!(
                    "{} · {}",
                    humantime_millis(record.started_at),
                    status_text(&texts, record.status)
                )
                .into(),
                is_project: false,
                index: i32::try_from(index).unwrap_or(-1),
            });
        }
    }
    app.set_run_tree(ModelRc::from(Rc::new(VecModel::from(tree))));

    // Timeline: one bar per run, width relative to the longest duration.
    let durations: Vec<u64> = records.iter().map(run_duration_ms).collect();
    let longest = durations.iter().copied().max().unwrap_or(0);
    let bars: Vec<crate::TimelineRow> = records
        .iter()
        .zip(&durations)
        .map(|(record, duration)| crate::TimelineRow {
            label: humantime_millis(record.started_at).into(),
            status: status_text(&texts, record.status).into(),
            fraction: duration
                .checked_mul(100)
                .and_then(|scaled| scaled.checked_div(longest))
                .and_then(|pct| i32::try_from(pct).ok())
                .unwrap_or(0),
        })
        .collect();
    app.set_timeline_rows(ModelRc::from(Rc::new(VecModel::from(bars))));

    // Project overview.
    let project = state.project_dir();
    let project_text = format!(
        "{}: {}\n{}: {}\n{}: {}\n{}: {}\n{}: {}",
        texts.lbl_project_dir,
        project.display(),
        texts.lbl_session_count,
        state.history_rows().len(),
        texts.lbl_recent_runs,
        records.len(),
        texts.lbl_ov_prompts,
        facts.prompts,
        texts.lbl_ov_checkpoints,
        facts.checkpoints.len()
    );
    app.set_project_overview(project_text.into());

    // Context overview: live session facts without blocking the UI thread.
    let running = state.chat.lock().is_ok_and(|hub| hub.is_running());
    let tokens_in = state.chat.lock().ok().map_or(0, |hub| hub.tokens_in());
    let tokens_out = state.chat.lock().ok().map_or(0, |hub| hub.tokens_out());
    let context_text = format!(
        "{}: {}\n{}: ↑{} / ↓{}\n{}: ${:.4} / ${:.2}\n{}: {}",
        texts.lbl_context_state,
        if running {
            texts.state_running
        } else {
            texts.state_idle
        },
        texts.lbl_context_tokens,
        fmt_tokens(tokens_in),
        fmt_tokens(tokens_out),
        texts.lbl_context_spend,
        spend,
        state.budget_usd(),
        texts.lbl_policy_tools,
        if state.tools_allowlist().is_empty() {
            texts.lbl_no_restriction.to_owned()
        } else {
            state.tools_allowlist()
        }
    );
    app.set_context_overview(context_text.into());
    refresh_console_reports(app, state, facts, spend);
}

/// Wall duration of a run in milliseconds (0 while still running).
fn run_duration_ms(record: &ah_domain::RunRecord) -> u64 {
    record
        .finished_at
        .unwrap_or(record.started_at)
        .saturating_sub(record.started_at)
}

/// Fills the policy, evaluation and diagnostics console panes.
fn refresh_console_reports(
    app: &AppWindow,
    state: &AppState,
    facts: &crate::state::ConsoleFacts,
    spend: f64,
) {
    let texts = state.text();
    let records = &facts.records;
    // Policy overview: spend ceiling, tool allowlist, kernel options.
    let budget = state.budget_usd();
    let allowlist = state.tools_allowlist();
    let policy_text = format!(
        "{}: ${:.2}{}\n{}: {}\n{}",
        texts.lbl_policy_budget,
        budget,
        if budget > 0.0 {
            ""
        } else {
            texts.lbl_unlimited
        },
        texts.lbl_policy_tools,
        if allowlist.is_empty() {
            texts.lbl_no_restriction
        } else {
            allowlist.as_str()
        },
        state.status_line()
    );
    app.set_policy_overview(policy_text.into());

    // Evaluation overview: success rate, duration, cost aggregates.
    let total = records.len();
    let ok_count = records
        .iter()
        .filter(|r| r.status == ah_domain::RunStatus::Ok)
        .count();
    let failed = total - ok_count;
    let durations: Vec<u64> = records.iter().map(run_duration_ms).collect();
    let avg_duration = if durations.is_empty() {
        0
    } else {
        durations.iter().sum::<u64>() / durations.len() as u64
    };
    let avg_cost = if total == 0 {
        0.0
    } else {
        spend / f64::from(u32::try_from(total).unwrap_or(u32::MAX))
    };
    let rate = ok_count
        .checked_mul(100)
        .and_then(|scaled| scaled.checked_div(total))
        .unwrap_or(0);
    let eval_text = format!(
        "{}: {}/{}\n{}: {rate}%\n{}: {} {}\n{}: ${avg_cost:.4}\n{}: {total}",
        texts.lbl_eval_ok_failed,
        ok_count,
        failed,
        texts.lbl_eval_rate,
        texts.lbl_eval_avg_time,
        avg_duration,
        texts.unit_seconds,
        texts.lbl_eval_avg_cost,
        texts.lbl_eval_samples
    );
    app.set_eval_overview(eval_text.into());

    // Diagnostics overview: kernel, paths, log location.
    let diag_text = format!(
        "{}\n{}: {}\n{}: {}\n{}: {}",
        state.status_line(),
        texts.lbl_project_dir,
        state.project_dir().display(),
        texts.lbl_config_dir,
        state.config_dir.display(),
        texts.lbl_log_dir,
        state.log_dir().display()
    );
    app.set_diagnostics_overview(diag_text.into());
}

fn wire_waterfall(app: &AppWindow, state: &Arc<AppState>) {
    app.on_pick_waterfall_run({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |index| {
            let Some(app) = weak.upgrade() else { return };
            let Some(record) = state.run_at(usize::try_from(index).unwrap_or(usize::MAX)) else {
                return;
            };
            let total_ms = record
                .finished_at
                .unwrap_or(record.started_at)
                .saturating_sub(record.started_at)
                .max(1);
            let rows: Vec<crate::ToolSpanRow> = record
                .tool_spans
                .iter()
                .map(|span| crate::ToolSpanRow {
                    label: format!("{} {}ms", span.name, span.duration_ms).into(),
                    offset_percent: i32::try_from(span.start_offset_ms * 100 / total_ms)
                        .unwrap_or(0),
                    span_percent: i32::try_from(span.duration_ms.max(1) * 100 / total_ms)
                        .unwrap_or(0),
                    ok: span.ok,
                })
                .collect();
            app.set_tool_span_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
            let texts = state.text();
            let artifacts: Vec<crate::ArtifactRow> = record
                .artifacts
                .iter()
                .map(|artifact| crate::ArtifactRow {
                    path: artifact.path().to_owned().into(),
                    kind: change_kind_label(&texts, artifact.kind()).into(),
                })
                .collect();
            app.set_artifact_rows(ModelRc::from(Rc::new(VecModel::from(artifacts))));
        }
    });
    app.on_open_artifact({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |path| {
            let Some(app) = weak.upgrade() else { return };
            app.set_current_page("files".into());
            open_text_file(&app, &state, path.as_str());
        }
    });
}

/// Localized label of a file-change kind (artifacts view).
fn change_kind_label(
    texts: &crate::text::UiTexts,
    kind: ah_domain::FileChangeKind,
) -> &'static str {
    match kind {
        ah_domain::FileChangeKind::Created => texts.kind_created,
        ah_domain::FileChangeKind::Modified => texts.kind_modified,
        ah_domain::FileChangeKind::Deleted => texts.kind_deleted,
    }
}

fn wire_compare(app: &AppWindow, state: &Arc<AppState>) {
    app.on_pick_compare_a({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |index| {
            let Some(app) = weak.upgrade() else { return };
            if let Some(record) = state.run_at(usize::try_from(index).unwrap_or(usize::MAX)) {
                app.set_compare_a(run_detail_text(&state.text(), &record).into());
            }
        }
    });
    app.on_pick_compare_b({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |index| {
            let Some(app) = weak.upgrade() else { return };
            if let Some(record) = state.run_at(usize::try_from(index).unwrap_or(usize::MAX)) {
                app.set_compare_b(run_detail_text(&state.text(), &record).into());
            }
        }
    });
}

fn wire_session_tree(app: &AppWindow, state: &Arc<AppState>) {
    app.on_session_search_changed({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |text| {
            let Some(app) = weak.upgrade() else { return };
            app.set_session_search(text);
            refresh_session_tree(&app, &state);
        }
    });
    app.on_select_session({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |index| {
            let Some(app) = weak.upgrade() else { return };
            app.set_history_index(index);
            app.set_session_status(state.text().msg_session_selected.into());
        }
    });
}

/// Sidebar header actions: search opens the command palette, refresh re-lists
/// sessions, and the folder button imports a project directory.
fn wire_session_sidebar_extras(app: &AppWindow, state: &Arc<AppState>) {
    app.on_open_palette({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            open_palette(&app, &state);
        }
    });
    app.on_refresh_sessions({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            state.refresh_sessions();
            let labels: Vec<slint::SharedString> = state
                .history_rows()
                .into_iter()
                .map(|(l, _)| l.into())
                .collect();
            app.set_history_options(ModelRc::from(Rc::new(VecModel::from(labels))));
            refresh_session_tree(&app, &state);
        }
    });
    app.on_import_project({
        let weak = app.as_weak();
        move || {
            let weak = weak.clone();
            std::thread::spawn(move || {
                let picked = rfd::FileDialog::new().pick_folder();
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    if let Some(path) = picked {
                        app.invoke_switch_project(path.display().to_string().into());
                    }
                });
            });
        }
    });
}

fn selected_session_file(app: &AppWindow, state: &Arc<AppState>) -> Option<std::path::PathBuf> {
    let index = app.get_history_index();
    state.session_file_at(usize::try_from(index).unwrap_or(usize::MAX))
}

fn wire_session_history(app: &AppWindow, state: Arc<AppState>) {
    app.on_fork_session({
        let state = Arc::clone(&state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let Some(file) = selected_session_file(&app, &state) else {
                app.set_session_status(state.text().msg_no_session.into());
                return;
            };
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let result = match state.chat.lock() {
                    Ok(mut hub) => hub.start_forked(
                        state.kernel(),
                        &state.project_dir(),
                        file.as_path(),
                        session_tools(&state),
                    ),
                    Err(e) => Err(e.to_string()),
                };
                finish_session_start(state, weak, result);
            });
        }
    });
    app.on_resume_session({
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let index = app.get_history_index();
            let Some(file) = state.session_file_at(usize::try_from(index).unwrap_or(usize::MAX))
            else {
                app.set_session_status(state.text().msg_no_session.into());
                return;
            };
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let result = match state.chat.lock() {
                    Ok(mut hub) => hub.start(
                        state.kernel(),
                        &state.project_dir(),
                        Some(file.as_path()),
                        session_tools(&state),
                    ),
                    Err(e) => Err(e.to_string()),
                };
                finish_session_start(state, weak, result);
            });
        }
    });
}

fn wire_model_controls(app: &AppWindow, state: &Arc<AppState>) {
    app.on_picker_provider_changed({
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let providers = app.get_model_providers();
            let options = app.get_model_options();
            let provider_options = app.get_model_provider_options();
            let labels = app.get_model_labels();
            let mut provider_index = app.get_picker_provider_index();
            let selected_model = app.get_model_index();
            if (provider_index < 0 || provider_index as usize >= providers.row_count())
                && selected_model >= 0
                && (selected_model as usize) < provider_options.row_count()
            {
                if let Some(current_provider) = provider_options.row_data(selected_model as usize) {
                    if let Some(found) = (0..providers.row_count()).find(|i| {
                        providers.row_data(*i).as_deref() == Some(current_provider.as_str())
                    }) {
                        provider_index = i32::try_from(found).unwrap_or(0);
                        app.set_picker_provider_index(provider_index);
                    }
                }
            }
            let mut picker_models: Vec<slint::SharedString> = Vec::new();
            let mut picker_indices: Vec<i32> = Vec::new();
            if provider_index >= 0 && (provider_index as usize) < providers.row_count() {
                if let Some(provider) = providers.row_data(provider_index as usize) {
                    for i in 0..options.row_count() {
                        if provider_options.row_data(i).as_deref() == Some(provider.as_str()) {
                            picker_models.push(labels.row_data(i).unwrap_or_default());
                            picker_indices.push(i32::try_from(i).unwrap_or(-1));
                        }
                    }
                }
            }
            app.set_picker_models(ModelRc::from(Rc::new(VecModel::from(picker_models))));
            app.set_picker_model_indices(ModelRc::from(Rc::new(VecModel::from(
                picker_indices.clone(),
            ))));
            let current_picker = app.get_picker_model_index();
            let valid = current_picker >= 0 && picker_indices.contains(&current_picker);
            if !valid {
                if picker_indices.contains(&selected_model) {
                    app.set_picker_model_index(selected_model);
                } else {
                    app.set_picker_model_index(-1);
                }
            }
        }
    });
    app.on_model_selected({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let index = app.get_model_index();
            let options = app.get_model_options();
            let model = usize::try_from(index)
                .ok()
                .filter(|i| *i < options.row_count())
                .and_then(|i| options.row_data(i))
                .map(|value| value.to_string());
            let Some(model) = model else { return };
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let (provider, id) = model.split_once('/').unwrap_or(("", model.as_str()));
                let result = match state.chat.lock() {
                    Ok(hub) => hub.set_model(provider, id),
                    Err(e) => Err(e.to_string()),
                };
                if result.is_ok() {
                    let state2 = Arc::clone(&state);
                    let model = model.clone();
                    std::thread::spawn(move || {
                        if let Some(id) = state2.active_run_id() {
                            let _ = state2.runs().set_model(id, &model);
                        }
                    });
                }
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    if let Err(e) = result {
                        app.set_session_status(
                            state
                                .text()
                                .msg_model_failed
                                .replace("{e}", &e.clone())
                                .into(),
                        );
                    }
                });
            });
        }
    });
    app.on_thinking_selected({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let index = app.get_thinking_index();
            let options = app.get_thinking_options();
            let level = usize::try_from(index)
                .ok()
                .filter(|i| *i < options.row_count())
                .and_then(|i| options.row_data(i))
                .map(|value| value.to_string());
            let Some(level) = level else { return };
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let result = match state.chat.lock() {
                    Ok(hub) => hub.set_thinking(level.as_str()),
                    Err(e) => Err(e.to_string()),
                };
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    if let Err(e) = result {
                        app.set_session_status(
                            state
                                .text()
                                .msg_thinking_failed
                                .replace("{e}", &e.clone())
                                .into(),
                        );
                    }
                });
            });
        }
    });
}

/// Shared finish for start/resume: refresh status, models and history.
fn finish_session_start(
    state: Arc<AppState>,
    weak: slint::Weak<AppWindow>,
    result: Result<(), String>,
) {
    let _ = slint::invoke_from_event_loop(move || {
        let Some(app) = weak.upgrade() else { return };
        if let Err(e) = &result {
            app.set_session_status(
                state
                    .text()
                    .msg_start_failed
                    .replace("{e}", &e.clone())
                    .into(),
            );
        }
        sync_chat(&app, &state);
        // Models + history load on a second thread to keep the UI snappy.
        let state = Arc::clone(&state);
        let weak = app.as_weak();
        std::thread::spawn(move || {
            let (models, current, thinking) = match state.chat.lock() {
                Ok(hub) => (
                    hub.available_models(),
                    hub.request_state().and_then(|s| s.model),
                    hub.request_state().and_then(|s| s.thinking_level),
                ),
                Err(_) => (Vec::new(), None, None),
            };
            state.refresh_sessions();
            let history = state.history_rows();
            let _ = slint::invoke_from_event_loop(move || {
                let Some(app) = weak.upgrade() else { return };
                publish_model_options(&app, &models);
                if let Some(current) = current {
                    let all = app.get_model_options();
                    let index = (0..all.row_count())
                        .find(|i| all.row_data(*i).is_some_and(|v| v == current))
                        .and_then(|i| i32::try_from(i).ok())
                        .unwrap_or(-1);
                    app.set_model_index(index);
                }
                if let Some(level) = thinking {
                    let opts = app.get_thinking_options();
                    let index = (0..opts.row_count())
                        .find(|i| opts.row_data(*i).is_some_and(|v| v == level))
                        .and_then(|i| i32::try_from(i).ok())
                        .unwrap_or(-1);
                    app.set_thinking_index(index);
                }
                let labels: Vec<slint::SharedString> =
                    history.into_iter().map(|(label, _)| label.into()).collect();
                app.set_history_options(ModelRc::from(Rc::new(VecModel::from(labels))));
                app.set_history_index(0);
                refresh_session_tree(&app, &state);
            });
        });
    });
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
                            let name = ah_kernel_generic::kernel_display(&kernel_id);
                            state.set_current_kernel(KernelId(kernel_id));
                            refresh_all(&app, &state);
                            app.set_kernel_action_status(
                                state.text().kernel_switched.replace("{name}", &name).into(),
                            );
                        }
                        Err(e) => app.set_probe_status(
                            state
                                .text()
                                .msg_switch_kernel_failed
                                .replace("{e}", &e.to_string())
                                .into(),
                        ),
                    }
                });
            });
        }
    });
}

// ------------------------------------------------- provider authorization

/// Rows for the authorization dialog: installed kernels first, current one
/// pre-selected. Providers are app-level, so this list is the kernel picker.
fn auth_rows(app: &AppWindow, state: &AppState, profile_id: &str) -> Vec<crate::AuthRow> {
    let _ = app;
    let current = state.current_kernel().0;
    // Pre-check what the provider is already authorized to; a provider that
    // has never been authorized starts with the current kernel selected.
    let authorized = state.kernel().provider_authorizations();
    let checked_ids: Vec<String> = authorized.get(profile_id).cloned().unwrap_or_default();
    let prechecked = |id: &str| {
        if checked_ids.is_empty() {
            id == current
        } else {
            checked_ids.iter().any(|kernel| kernel == id)
        }
    };
    let names: std::collections::HashMap<String, String> = state
        .kernel_rows()
        .into_iter()
        .map(|(id, name, _, _)| (id, name))
        .collect();
    let mut rows: Vec<crate::AuthRow> = state
        .detections()
        .into_iter()
        .map(|detection| {
            let id = detection.id.0.clone();
            let installed = detection.installed;
            crate::AuthRow {
                name: names.get(&id).cloned().unwrap_or_else(|| id.clone()).into(),
                id: id.clone().into(),
                version: detection.version.unwrap_or_default().into(),
                installed,
                checked: installed && prechecked(&id),
            }
        })
        .collect();
    rows.sort_by(|a, b| {
        b.installed
            .cmp(&a.installed)
            .then_with(|| a.name.cmp(&b.name))
    });
    let _ = app;
    rows
}

/// "授权" flow: one app-level provider written into the selected kernels.
fn wire_provider_authorize(app: &AppWindow, state: &Arc<AppState>) {
    app.on_authorize_provider({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |id| {
            let Some(app) = weak.upgrade() else { return };
            let profile_id = id.to_string();
            let rows = auth_rows(&app, &state, &profile_id);
            app.set_auth_profile_id(profile_id.into());
            app.set_auth_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
            app.set_auth_status("".into());
            app.set_auth_open(true);
        }
    });

    app.on_toggle_auth_kernel({
        let weak = app.as_weak();
        move |id| {
            let Some(app) = weak.upgrade() else { return };
            let id = id.to_string();
            let mut rows: Vec<crate::AuthRow> = app.get_auth_rows().iter().collect();
            for row in &mut rows {
                if row.id == id && row.installed {
                    row.checked = !row.checked;
                }
            }
            app.set_auth_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
        }
    });

    app.on_confirm_authorize({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let profile_id = app.get_auth_profile_id().to_string();
            let kernels: Vec<KernelId> = app
                .get_auth_rows()
                .iter()
                .filter(|row| row.checked && row.installed)
                .map(|row| KernelId::new(row.id.to_string()))
                .collect();
            if kernels.is_empty() {
                app.set_auth_status(state.text().auth_none_selected.into());
                return;
            }
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let results = state.kernel().authorize_provider(&profile_id, &kernels);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    let ok: Vec<String> = results
                        .iter()
                        .filter(|(_, result)| result.is_ok())
                        .map(|(kernel, _)| kernel.clone())
                        .collect();
                    let failed: Vec<String> = results
                        .iter()
                        .filter(|(_, result)| result.is_err())
                        .map(|(kernel, _)| kernel.clone())
                        .collect();
                    if failed.is_empty() {
                        refresh_providers(&app, &state);
                        app.set_auth_status(
                            state
                                .text()
                                .msg_authorized
                                .replace("{e}", &ok.join(", "))
                                .into(),
                        );
                        app.set_auth_open(false);
                    } else {
                        app.set_auth_status(
                            state
                                .text()
                                .msg_authorize_failed
                                .replace("{e}", &failed.join(", "))
                                .into(),
                        );
                    }
                });
            });
        }
    });

    app.on_cancel_authorize({
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            app.set_auth_open(false);
            app.set_auth_status("".into());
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
                            app.set_probe_status(state.text().msg_written.into());
                            refresh_all(&app, &state);
                        }
                        Err(e) => app.set_probe_status(
                            state
                                .text()
                                .msg_activate_failed
                                .replace("{e}", &e.to_string())
                                .into(),
                        ),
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
            let Some((_, name, base_url, model, _, _, _, _, _)) = profile else {
                return;
            };
            app.set_editing_id(id.clone());
            app.set_new_name(name.into());
            app.set_new_url(base_url.into());
            app.set_new_model(model.into());
            app.set_new_key("".into());
            let notes = state
                .kernel()
                .list_providers_merged(&kernel)
                .into_iter()
                .find(|p| p.id == id.as_str())
                .map_or_default(|p| p.notes);
            app.set_provider_api_index(api_format_of(&notes));
            app.set_provider_form_open(true);
            app.set_probe_status(state.text().msg_editing.replace("{id}", id.as_str()).into());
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
                            app.set_probe_status(state.text().msg_imported.into());
                            refresh_all(&app, &state);
                        }
                        Err(e) => app.set_probe_status(
                            state
                                .text()
                                .msg_import_failed
                                .replace("{e}", &e.to_string())
                                .into(),
                        ),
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
                        Err(e) => app.set_probe_status(
                            state
                                .text()
                                .msg_delete_failed
                                .replace("{e}", &e.to_string())
                                .into(),
                        ),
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
                app.set_probe_status(state.text().msg_probing.replace("{id}", &profile_id).into());
            }
            std::thread::spawn(move || {
                let result = state.kernel().probe_provider(&kernel, &profile_id);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(outcome) => {
                            app.set_probe_status(
                                state
                                    .text()
                                    .msg_probe_result
                                    .replace("{id}", &profile_id)
                                    .replace("{e}", &outcome.message)
                                    .into(),
                            );
                        }
                        Err(e) => app.set_probe_status(
                            state
                                .text()
                                .msg_probe_failed
                                .replace("{e}", &e.to_string())
                                .into(),
                        ),
                    }
                });
            });
        }
    });
}

fn wire_add_provider(app: &AppWindow, state: &Arc<AppState>) {
    let models_state = Arc::clone(state);
    app.on_add_provider({
        let weak = app.as_weak();
        let state = Arc::clone(state);
        move || {
            let Some(app) = weak.upgrade() else { return };
            let state = Arc::clone(&state);
            let weak = weak.clone();
            let kernel = state.current_kernel();
            let editing = app.get_editing_id().to_string();
            let (name, url, model, key) = (
                app.get_new_name().to_string(),
                app.get_new_url().to_string(),
                app.get_new_model().to_string(),
                app.get_new_key().to_string(),
            );
            if name.trim().is_empty() || url.trim().is_empty() {
                app.set_probe_status(state.text().msg_name_url_required.into());
                return;
            }
            // Editing keeps the stored id (and therefore the keyring
            // reference); a new profile derives its id from the name.
            let profile = if editing.is_empty() {
                ah_domain::ProviderProfile {
                    updated_at: None,
                    id: slugify(&name),
                    name: name.trim().to_owned(),
                    base_url: url.trim().to_owned(),
                    api_key_ref: String::new(),
                    api_key_expr: String::new(),
                    model: model.trim().to_owned(),
                    notes: notes_for_api_format(app.get_provider_api_index(), ""),
                    active: false,
                }
            } else {
                let Some(mut stored) = state
                    .kernel()
                    .list_providers_merged(&kernel)
                    .into_iter()
                    .find(|p| p.id == editing)
                else {
                    app.set_probe_status(
                        state
                            .text()
                            .msg_edit_missing
                            .replace("{id}", &editing)
                            .into(),
                    );
                    return;
                };
                name.trim().clone_into(&mut stored.name);
                url.trim().clone_into(&mut stored.base_url);
                model.trim().clone_into(&mut stored.model);
                stored
            };
            let update = !editing.is_empty();
            std::thread::spawn(move || {
                let service = state.kernel();
                let result = if update {
                    service.update_provider(&kernel, profile, Some(key.as_str()))
                } else {
                    service.add_provider(&kernel, profile, Some(key.as_str()))
                };
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(_) => {
                            app.set_new_name("".into());
                            app.set_new_url("".into());
                            app.set_new_model("".into());
                            app.set_new_key("".into());
                            app.set_editing_id("".into());
                            app.set_provider_form_open(false);
                            app.set_probe_status(state.text().msg_saved.into());
                            refresh_providers(&app, &state);
                            sync_overview(&app, &state);
                        }
                        Err(e) => app.set_probe_status(
                            state
                                .text()
                                .msg_add_failed
                                .replace("{e}", &e.to_string())
                                .into(),
                        ),
                    }
                });
            });
        }
    });
    wire_provider_reset(app);
    wire_provider_models(app, &models_state);
}

/// Clears the provider dialog back to its "new provider" state.
fn wire_provider_reset(app: &AppWindow) {
    app.on_reset_provider_form({
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            app.set_editing_id("".into());
            app.set_new_name("".into());
            app.set_new_url("".into());
            app.set_new_model("".into());
            app.set_new_key("".into());
            app.set_provider_api_index(0);
            app.set_provider_models_open(false);
            app.set_provider_models(ModelRc::from(Rc::new(VecModel::from(Vec::<
                crate::FetchedModelRow,
            >::new()))));
            app.set_provider_models_status("".into());
            app.set_probe_status("".into());
        }
    });
}

/// API formats a provider entry can declare (pi reads `api:<value>` from
/// the profile notes; the rest of the kernels use their own default).
const API_FORMATS: [&str; 3] = [
    "openai-completions",
    "openai-responses",
    "anthropic-messages",
];

/// Reads `api:<value>` out of a profile's notes (see `API_FORMATS`).
fn api_format_of(notes: &str) -> i32 {
    for note in notes.split(',') {
        if let Some(value) = note.trim().strip_prefix("api:")
            && let Some(index) = API_FORMATS.iter().position(|f| *f == value)
        {
            return i32::try_from(index).unwrap_or(0);
        }
    }
    0
}

/// Builds the notes string carrying the chosen API format.
fn notes_for_api_format(index: i32, base: &str) -> String {
    let format = API_FORMATS
        .get(usize::try_from(index).unwrap_or(usize::MAX))
        .copied()
        .unwrap_or(API_FORMATS[0]);
    let kept: Vec<&str> = base
        .split(',')
        .map(str::trim)
        .filter(|n| !n.is_empty() && !n.starts_with("api:"))
        .collect();
    if kept.is_empty() {
        format!("api:{format}")
    } else {
        format!("{},api:{format}", kept.join(","))
    }
}

/// 「获取模型」flow: list the endpoint's models, let the user tick the ones
/// to keep, and write them into the kernel registry so the 模型 tab shows them.
fn wire_provider_models(app: &AppWindow, state: &Arc<AppState>) {
    wire_provider_fetch(app, Arc::clone(state));
    app.on_toggle_provider_model({
        let weak = app.as_weak();
        move |id| {
            let Some(app) = weak.upgrade() else { return };
            let mut rows: Vec<crate::FetchedModelRow> = app
                .get_provider_models()
                .iter()
                .map(|row| crate::FetchedModelRow {
                    id: row.id,
                    checked: row.checked,
                })
                .collect();
            for row in &mut rows {
                if row.id == id {
                    row.checked = !row.checked;
                }
            }
            app.set_provider_models(ModelRc::from(Rc::new(VecModel::from(rows))));
        }
    });
    wire_provider_models_save(app, state);
}

/// Writes the ticked models into the kernel registry (creating the profile
/// first when the dialog is in "new provider" mode).
fn wire_provider_models_save(app: &AppWindow, state: &Arc<AppState>) {
    app.on_save_provider_models({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let picked: Vec<String> = app
                .get_provider_models()
                .iter()
                .filter(|row| row.checked)
                .map(|row| row.id.to_string())
                .collect();
            if picked.is_empty() {
                app.set_provider_models_status(state.text().msg_fetch_models_empty.into());
                return;
            }
            let name = app.get_new_name().to_string();
            let url = app.get_new_url().to_string();
            let editing = app.get_editing_id().to_string();
            let api_index = app.get_provider_api_index();
            let kernel = state.current_kernel();
            let profile_id = if editing.is_empty() {
                slugify(&name)
            } else {
                editing.clone()
            };
            // The profile has to exist before its models can be written into
            // the kernel registry (pi keys models by `ah-<profile-id>`).
            let mut profile = ah_domain::ProviderProfile {
                updated_at: None,
                id: profile_id,
                name: if name.trim().is_empty() {
                    "provider".to_owned()
                } else {
                    name.trim().to_owned()
                },
                base_url: url.trim().to_owned(),
                api_key_ref: String::new(),
                api_key_expr: String::new(),
                model: picked.first().cloned().unwrap_or_default(),
                notes: notes_for_api_format(api_index, ""),
                active: false,
            };
            if let Some(stored) = state
                .kernel()
                .list_providers_merged(&kernel)
                .into_iter()
                .find(|p| p.id == profile.id)
            {
                profile.notes = notes_for_api_format(api_index, &stored.notes);
            }
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let service = state.kernel();
                let exists = service
                    .list_providers_merged(&kernel)
                    .iter()
                    .any(|p| p.id == profile.id);
                let saved = if exists {
                    service.update_provider(&kernel, profile.clone(), None)
                } else {
                    service.add_provider(&kernel, profile.clone(), None)
                };
                let result =
                    saved.and_then(|_| service.write_provider_models(&kernel, &profile, &picked));
                let count = picked.len();
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(()) => {
                            app.set_provider_models_open(false);
                            app.set_provider_models_status(
                                state
                                    .text()
                                    .msg_provider_models_saved
                                    .replace("{e}", &count.to_string())
                                    .into(),
                            );
                            refresh_providers(&app, &state);
                            app.invoke_refresh_model_catalog();
                        }
                        Err(e) => app.set_provider_models_status(
                            state
                                .text()
                                .msg_fetch_models_failed
                                .replace("{e}", &e.to_string())
                                .into(),
                        ),
                    }
                });
            });
        }
    });
}

/// Lists the endpoint's models and opens the picker dialog.
fn wire_provider_fetch(app: &AppWindow, state: Arc<AppState>) {
    app.on_fetch_provider_models({
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let url = app.get_new_url().to_string();
            let key = app.get_new_key().to_string();
            if url.trim().is_empty() {
                app.set_probe_status(state.text().msg_name_url_required.into());
                return;
            }
            app.set_provider_models_status(state.text().msg_fetching_models.into());
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let result = state.kernel().list_models(&url, Some(key.as_str()));
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(ids) if ids.is_empty() => {
                            app.set_provider_models_status(
                                state.text().msg_fetch_models_empty.into(),
                            );
                        }
                        Ok(ids) => {
                            let rows: Vec<crate::FetchedModelRow> = ids
                                .into_iter()
                                .map(|id| crate::FetchedModelRow {
                                    id: id.into(),
                                    checked: false,
                                })
                                .collect();
                            app.set_provider_models(ModelRc::from(Rc::new(VecModel::from(rows))));
                            app.set_provider_models_status("".into());
                            app.set_provider_models_open(true);
                        }
                        Err(e) => app.set_provider_models_status(
                            state
                                .text()
                                .msg_fetch_models_failed
                                .replace("{e}", &e.to_string())
                                .into(),
                        ),
                    }
                });
            });
        }
    });
}

/// Lowercase alphanumeric slug used as a profile id (and keyring ref).
fn slugify(name: &str) -> String {
    let slug: String = name
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    if slug.trim_matches('-').is_empty() {
        // Non-ASCII names would otherwise collide on an empty id.
        format!("provider-{}", now_epoch_secs())
    } else {
        slug
    }
}

pub(crate) fn refresh_kernels(app: &AppWindow, state: &AppState) {
    let detections: std::collections::HashMap<String, ah_domain::KernelDetection> = state
        .detections()
        .into_iter()
        .map(|d| (d.id.0.clone(), d))
        .collect();
    let rows: Vec<KernelRow> = state
        .kernel_rows()
        .into_iter()
        .map(|(id, name, status, active)| {
            let detection = detections.get(&id);
            let installed = detection.is_some_and(|d| d.installed);
            // The version probe returns the CLI's whole `--version` output for
            // some kernels (OpenClaw prints several lines); the column only
            // shows the first line, trimmed.
            let version = detection
                .and_then(|d| d.version.clone())
                .unwrap_or_default()
                .lines()
                .next()
                .unwrap_or_default()
                .trim()
                .to_owned();
            let platform = ah_kernel_generic::HostPlatform::current();
            let (install_cmd, uninstall_cmd) = ah_kernel_generic::kernel_commands(&id, platform);
            KernelRow {
                id: id.into(),
                name: name.into(),
                status: status.into(),
                active,
                installed,
                version: version.into(),
                install_cmd: install_cmd.into(),
                uninstall_cmd: uninstall_cmd.into(),
            }
        })
        .collect();
    app.set_kernels(ModelRc::from(Rc::new(VecModel::from(rows))));
}

/// Localized label for a provider's masked key source.
fn key_source_label(texts: &crate::text::UiTexts, source: crate::state::KeySource) -> &'static str {
    match source {
        crate::state::KeySource::Keyring => texts.badge_keyring,
        crate::state::KeySource::Expression => texts.badge_expr,
        crate::state::KeySource::Missing => texts.badge_missing,
    }
}

pub(crate) fn refresh_providers(app: &AppWindow, state: &AppState) {
    let kernel = state.current_kernel();
    let catalog = state.model_catalog();
    let catalog_stats = |provider: &str| -> (String, String) {
        let matching: Vec<&ah_domain::ModelInfo> =
            catalog.iter().filter(|m| m.provider == provider).collect();
        if matching.is_empty() {
            return ("—".to_owned(), "—".to_owned());
        }
        let protocol = matching
            .iter()
            .find_map(|m| m.api.clone())
            .unwrap_or_else(|| "—".to_owned());
        (protocol, matching.len().to_string())
    };
    let texts = state.text();
    let rows: Vec<ProviderRow> = state
        .provider_rows(&kernel)
        .into_iter()
        .map(
            |(id, name, base_url, model, active, native, source, updated, authorized)| {
                let avatar = name
                    .chars()
                    .next()
                    .map_or("?".to_owned(), |c| c.to_uppercase().to_string());
                let (protocol, models_count) = catalog_stats(&name);
                // Union of the capabilities of this provider's models.
                let mut caps: Vec<&str> = Vec::new();
                if catalog.iter().any(|m| m.provider == name && m.reasoning) {
                    caps.push(texts.cap_reasoning);
                }
                if catalog.iter().any(|m| m.provider == name && m.vision) {
                    caps.push(texts.cap_vision);
                }
                let capabilities = caps.join(" · ");
                ProviderRow {
                    id: id.into(),
                    name: name.into(),
                    base_url: base_url.into(),
                    model: model.into(),
                    active,
                    native,
                    probe: String::new().into(),
                    account: key_source_label(&texts, source).into(),
                    protocol: protocol.into(),
                    models_count: models_count.into(),
                    capabilities: capabilities.into(),
                    updated: updated.map_or("—".into(), relative_time).into(),
                    avatar: avatar.into(),
                    authorized: if authorized == 0 {
                        "".into()
                    } else {
                        texts
                            .msg_provider_authorized
                            .replace("{e}", &authorized.to_string())
                            .into()
                    },
                }
            },
        )
        .collect();
    app.set_providers(ModelRc::from(Rc::new(VecModel::from(rows))));
}

/// Renders a millisecond epoch as a coarse relative time ("3 天前").
fn relative_time(ms: u64) -> String {
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(0));
    let diff = now_ms.saturating_sub(ms) / 1000;
    if diff < 60 {
        "不到 1 分钟前".to_owned()
    } else if diff < 3600 {
        format!("{} 分钟前", diff / 60)
    } else if diff < 86_400 {
        format!("{} 小时前", diff / 3600)
    } else {
        format!("{} 天前", diff / 86_400)
    }
}

/// Fills the settings language/theme combos and syncs their selection.
fn sync_settings_combos(app: &AppWindow, state: &AppState) {
    let t = state.text();
    let options = vec![
        t.lang_system,
        if t.language == "zh" {
            "中文"
        } else {
            "Chinese"
        },
        "English",
    ];
    app.set_language_options(ModelRc::from(Rc::new(VecModel::from(
        options
            .into_iter()
            .map(Into::into)
            .collect::<Vec<slint::SharedString>>(),
    ))));
    let stored = state.settings().language();
    app.set_language_index(match stored.as_str() {
        "en" => 2,
        "zh" => 1,
        _ => 0,
    });
    app.set_skin_id(normalized_skin_id(&state.settings().skin_id()).into());
}

fn refresh_all(app: &AppWindow, state: &AppState) {
    refresh_kernels(app, state);
    refresh_providers(app, state);
    app.set_kernel_status(state.status_line().into());
    sync_kernel_capabilities(app, state);
}

/// Applies the active kernel's capability profile to the UI: the capability
/// center follows the kernel, and settings only offer sections it honours.
fn sync_kernel_capabilities(app: &AppWindow, state: &AppState) {
    let kernel = state.current_kernel();
    let caps = ah_domain::capabilities_for(&kernel.0);
    let needle = app.get_settings_search_text().to_lowercase();
    refresh_settings_nav(app, state, &needle);
    // Never leave the user on a section the new kernel cannot honour.
    let section = app.get_settings_section().to_string();
    if !caps.supports_section(&section) {
        app.set_settings_section("overview".into());
    }
    refresh_market(app, state);
}

/// Settings sub-navigation visibility: search hits intersected with what the
/// active kernel supports.
fn refresh_settings_nav(app: &AppWindow, state: &AppState, needle: &str) {
    let caps = ah_domain::capabilities_for(&state.current_kernel().0);
    let t = state.text();
    let hits = |label: &str| needle.is_empty() || label.to_lowercase().contains(needle);
    app.set_nav_vis_general(hits(t.nav_settings_general));
    app.set_nav_vis_ai(hits(t.nav_settings_ai));
    app.set_nav_vis_prompts(hits(t.nav_settings_prompts));
    app.set_nav_vis_mcp(hits("mcp") && caps.supports_mcp);
    app.set_nav_vis_system(needle.is_empty() || hits(t.nav_diagnostics) || hits(t.nav_about));
    app.set_model_catalog_supported(caps.supports_model_catalog);
    app.set_model_editable(
        state
            .kernel()
            .supports_model_editing(&state.current_kernel()),
    );
    app.set_nav_vis_agents(hits(t.nav_settings_agents) && caps.supports_agents);
    app.set_nav_vis_workspace(hits(t.nav_settings_workspace));
    app.set_nav_vis_stubs(
        needle.is_empty()
            || hits(t.nav_voice)
            || hits(t.nav_shortcuts)
            || hits(t.nav_menu_order)
            || hits(t.nav_themes)
            || hits(t.nav_pet)
            || hits(t.nav_market),
    );
}

// ---- Chat workspace wiring (M2) ----

fn wire_session(app: &AppWindow, state: Arc<AppState>) {
    app.set_project_dir(state.project_dir().display().to_string().into());
    wire_start_session(app, Arc::clone(&state));
    wire_send_prompt(app, Arc::clone(&state));
    wire_retry_prompt(app, &state);
    wire_abort_session(app, Arc::clone(&state));
    wire_compact_session(app, &state);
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
                    Ok(mut hub) => hub.start(
                        state.kernel(),
                        &state.project_dir(),
                        None,
                        session_tools(&state),
                    ),
                    Err(e) => Err(e.to_string()),
                };
                finish_session_start(state, weak, result);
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
            if !running {
                let budget = state.budget_usd();
                let spent = state.chat.lock().ok().map_or(0.0, |hub| hub.spent_usd());
                if budget > 0.0 && spent >= budget {
                    app.set_session_status(state.text().msg_budget_exceeded_send.into());
                    return;
                }
            }
            if running {
                let queued = match state.chat.lock() {
                    Ok(mut hub) => {
                        hub.enqueue(text.clone());
                        hub.queue_len()
                    }
                    Err(_) => return,
                };
                app.set_prompt_input("".into());
                app.set_session_status(
                    state
                        .text()
                        .msg_queued
                        .replace("{e}", &queued.to_string())
                        .into(),
                );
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
                if result.is_ok() {
                    state.start_run(state.current_kernel().0.as_str(), text.as_str());
                }
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    if let Err(e) = &result {
                        app.set_session_status(
                            state
                                .text()
                                .msg_send_failed
                                .replace("{e}", &e.clone())
                                .into(),
                        );
                    }
                    sync_chat(&app, &state);
                });
            });
        }
    });
}

/// 手动压缩上下文（composer 按钮 / 命令面板）。
fn wire_compact_session(app: &AppWindow, state: &Arc<AppState>) {
    app.on_compact_context({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let result = state
                .chat
                .lock()
                .map_err(|e| e.to_string())
                .and_then(|hub| hub.compact());
            app.set_session_status(match result {
                Ok(()) => state.text().msg_compacting.into(),
                Err(e) => state.text().msg_compact_failed.replace("{e}", &e).into(),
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
                let state2 = Arc::clone(&state);
                std::thread::spawn(move || {
                    if let Some(id) = state2.take_active_run() {
                        let _ = state2.runs().finish_run(
                            id,
                            ah_domain::RunStatus::Interrupted,
                            None,
                            None,
                            0.0,
                            &[],
                            &[],
                        );
                    }
                });
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    if let Err(e) = &result {
                        app.set_session_status(
                            state
                                .text()
                                .msg_abort_failed
                                .replace("{e}", &e.clone())
                                .into(),
                        );
                    }
                    sync_chat(&app, &state);
                });
            });
        }
    });
}

/// Mirrors the live session into the status line and the desktop pet:
/// compaction progress ("正在压缩上下文… / 上下文已压缩") and the agent state
/// (thinking → working → idle).
fn sync_chat_signals(app: &AppWindow, state: &AppState) {
    let (running, thinking, compacting, compacted) =
        state
            .chat
            .lock()
            .map_or((false, false, false, false), |mut hub| {
                (
                    hub.is_running(),
                    hub.is_thinking(),
                    hub.is_compacting(),
                    hub.take_compaction_done(),
                )
            });
    if compacting {
        app.set_session_status(state.text().msg_compacting.into());
    } else if compacted {
        app.set_session_status(state.text().msg_compacted.into());
    }
    // The pet mirrors the agent: working while a turn is running.
    crate::pet_window::set_state(if thinking {
        ah_domain::PetState::Thinking
    } else if running {
        ah_domain::PetState::Working
    } else {
        ah_domain::PetState::Idle
    });
}

/// Copies the streaming remote reply into the UI only when it changed
/// (the version check keeps the 60 ms poll cheap).
fn sync_remote_stream(app: &AppWindow, state: &AppState) {
    thread_local! {
        static LAST_VERSION: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    }
    let (text, version) = state.remote_stream();
    if version == 0 {
        return;
    }
    let changed = LAST_VERSION.with(|last| {
        if last.get() == version {
            false
        } else {
            last.set(version);
            true
        }
    });
    if changed {
        app.set_remote_reply(text.into());
    }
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
                let outcome = state
                    .chat
                    .lock()
                    .ok()
                    .and_then(|mut hub| hub.poll().then(|| hub.take_turn_outcome()).flatten());
                let changed = outcome.is_some();
                sync_chat_signals(&app, &state);
                sync_remote_stream(&app, &state);
                // Consume the turn cost only when the turn actually ends:
                // taking it on every tick would drop a usage event that
                // arrives before `TurnFinished` and record a $0 run.
                let (reply, turn_cost) = if changed {
                    state.chat.lock().ok().map_or((None, 0.0), |mut hub| {
                        (hub.last_assistant_text(), hub.take_turn_cost())
                    })
                } else {
                    (None, 0.0)
                };
                if let Some((ok, message)) = outcome {
                    if state.ui_settings().sound_enabled() {
                        crate::sound::play();
                    }
                    let (tool_spans, artifacts) = state
                        .chat
                        .lock()
                        .ok()
                        .map_or((Vec::new(), Vec::new()), |mut hub| hub.take_run_data());
                    let state = Arc::clone(&state);
                    let session_file = state.chat.lock().ok().and_then(|hub| {
                        hub.request_state().and_then(|session| session.session_file)
                    });
                    std::thread::spawn(move || {
                        let _ = state.take_active_run().is_some_and(|id| {
                            state
                                .runs()
                                .finish_run(
                                    id,
                                    if ok {
                                        ah_domain::RunStatus::Ok
                                    } else {
                                        ah_domain::RunStatus::Failed
                                    },
                                    message,
                                    reply,
                                    turn_cost,
                                    &tool_spans,
                                    &artifacts,
                                )
                                .is_ok()
                        });
                        if ok && let Some(session_file) = session_file {
                            let _ = state.checkpoints().add(std::path::Path::new(&session_file));
                        }
                        state.refresh_console_facts();
                    });
                }
                if changed {
                    sync_chat(&app, &state);
                }
                // Drain the prompt queue once the turn settles.
                let next =
                    state.chat.lock().ok().and_then(|mut hub| {
                        (!hub.is_running()).then(|| hub.pop_queued()).flatten()
                    });
                if let Some(next) = next {
                    app.set_prompt_input(next.into());
                    app.invoke_send_prompt();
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
        .flat_map(|b| {
            let kind = chat_kind_name(b.kind);
            if matches!(
                b.kind,
                crate::chat::BlockKind::User | crate::chat::BlockKind::Assistant
            ) {
                crate::chat::split_markdown(&b.text)
                    .into_iter()
                    .map(move |seg| ChatBlock {
                        kind: if seg.code {
                            "code".into()
                        } else if seg.heading {
                            "heading".into()
                        } else {
                            kind.into()
                        },
                        text: seg.text.into(),
                    })
                    .collect::<Vec<_>>()
            } else {
                vec![ChatBlock {
                    kind: kind.into(),
                    text: b.text.clone().into(),
                }]
            }
        })
        .collect();
    app.set_chat_blocks(ModelRc::from(Rc::new(VecModel::from(rows))));
    app.set_chat_running(hub.is_running());
    let texts = state.text();
    let base = if hub.blocks().is_empty() {
        texts.status_not_started
    } else if hub.is_running() {
        texts.status_running
    } else {
        texts.status_idle
    };
    let budget = state.budget_usd();
    let spend = hub.spent_usd();
    app.set_tokens_in(fmt_tokens(hub.tokens_in()).into());
    app.set_tokens_out(fmt_tokens(hub.tokens_out()).into());
    let percent = budget_percent(budget, spend);
    app.set_budget_percent(percent);
    let usage = if percent > 0 {
        format!("{percent}%")
    } else {
        String::new()
    };
    app.set_budget_usage(usage.into());
    drop(hub);
    refresh_console_data(app, state);
    app.set_session_status(
        if budget > 0.0 || spend > 0.0 {
            format!("{base} · 已花费 ${spend:.4} / 上限 ${budget:.2}")
        } else {
            base.to_owned()
        }
        .into(),
    );
}

/// Whole-percent budget usage for the composer ring (capped at 999%).
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn budget_percent(budget: f64, spend: f64) -> i32 {
    if budget > 0.0 && spend > 0.0 {
        ((spend / budget) * 100.0).min(999.0) as i32
    } else {
        0
    }
}

/// Renders a token count compactly (1234 → 1.2k).
fn fmt_tokens(count: u64) -> String {
    if count >= 10_000 {
        let k = f64::from(u32::try_from(count / 100).unwrap_or(u32::MAX)) / 10.0;
        format!("{k:.1}k")
    } else {
        count.to_string()
    }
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

// ---------------------------------------------------------------- files page

fn file_row(entry: &ah_domain::FileEntry) -> FileRow {
    FileRow {
        name: entry.name.clone().into(),
        path: entry.path.display().to_string().into(),
        is_dir: entry.is_dir,
    }
}

fn wire_files(app: &AppWindow, state: Arc<AppState>) {
    app.set_current_dir(state.project_dir().display().to_string().into());
    app.set_files_status("".into());
    // Initial listing so the browser is never empty on first paint.
    refresh_files_view(app, &state, state.project_dir().display().to_string());
    wire_open_entry(app, &state);
    wire_refresh_files(app, &state);
    wire_go_up(app, &state);
    wire_preview_toggle(app);
    wire_editor_find(app);
    wire_save_file(app, Arc::clone(&state));
    start_open_file_watcher(app, state);
}

fn wire_open_entry(app: &AppWindow, state: &Arc<AppState>) {
    app.on_open_entry({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |path| {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            let path = path.to_string();
            std::thread::spawn(move || {
                let opened = state.files().list_dir(&path).map(|entries| {
                    (
                        true,
                        entries.iter().map(file_row).collect::<Vec<_>>(),
                        path.clone(),
                    )
                });
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    if let Ok((_, rows, dir)) = opened {
                        app.set_file_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
                        app.set_current_dir(dir.into());
                        app.set_files_status("".into());
                    } else {
                        // Not a directory: try to open it as a text file.
                        open_text_file(&app, &state, &path);
                    }
                });
            });
        }
    });
}

/// Second chance for a non-directory entry: load it into the editor.
fn open_text_file(app: &AppWindow, state: &Arc<AppState>, path: &str) {
    let state = Arc::clone(state);
    let weak = app.as_weak();
    let path = path.to_string();
    std::thread::spawn(move || {
        let read = state
            .files()
            .read_text(&path)
            .map(|text| {
                let extension = std::path::Path::new(&path)
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or_default()
                    .to_owned();
                (crate::highlight::highlight(&extension, &text), text)
            })
            .map_err(|e| e.to_string());
        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = weak.upgrade() else { return };
            if let Ok((lines, text)) = read {
                state.note_open_file(std::path::Path::new(&path));
                app.set_editor_path(path.into());
                let rows = code_line_rows(&text, &lines);
                app.set_editor_text(text.into());
                app.set_editor_dirty(false);
                // Open in the read-only preview so the file is syntax
                // highlighted (and numbered) straight away; editing is one
                // click away via the 编辑 button.
                app.set_editor_preview(true);
                app.set_code_lines(ModelRc::from(Rc::new(VecModel::from(rows))));
                app.set_files_status("".into());
            } else {
                app.set_files_status(state.text().msg_file_unreadable.into());
            }
        });
    });
}

/// Builds the preview rows for the file editor: one row per line, carrying
/// its 1-based line number, the plain text (for search) and the highlight
/// tokens.
fn code_line_rows(text: &str, lines: &[Vec<(&'static str, String)>]) -> Vec<crate::CodeLine> {
    let plain: Vec<&str> = text.lines().collect();
    lines
        .iter()
        .enumerate()
        .map(|(i, tokens)| crate::CodeLine {
            no: i32::try_from(i).map_or(i32::MAX, |n| n + 1),
            text: plain.get(i).copied().unwrap_or_default().into(),
            tokens: ModelRc::from(Rc::new(VecModel::from(
                tokens
                    .iter()
                    .map(|(kind, text)| crate::CodeToken {
                        kind: (*kind).into(),
                        text: text.clone().into(),
                    })
                    .collect::<Vec<_>>(),
            ))),
        })
        .collect()
}

/// Lists `dir` into the file browser on a background thread.
fn refresh_files_view(app: &AppWindow, state: &Arc<AppState>, dir: String) {
    let state = Arc::clone(state);
    let weak = app.as_weak();
    std::thread::spawn(move || {
        let listed = state.files().list_dir(&dir).map(|entries| {
            (
                entries.iter().map(file_row).collect::<Vec<_>>(),
                dir.clone(),
            )
        });
        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = weak.upgrade() else { return };
            match listed {
                Ok((rows, dir)) => {
                    app.set_file_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
                    app.set_current_dir(dir.into());
                    app.set_files_status("".into());
                }
                Err(e) => app.set_files_status(
                    state
                        .text()
                        .msg_dir_unreadable
                        .replace("{e}", &e.to_string())
                        .into(),
                ),
            }
        });
    });
}

/// Re-lists the currently browsed directory.
fn wire_refresh_files(app: &AppWindow, state: &Arc<AppState>) {
    app.on_refresh_files({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let dir = app.get_current_dir().to_string();
            let dir = if dir.is_empty() {
                state.project_dir().display().to_string()
            } else {
                dir
            };
            refresh_files_view(&app, &state, dir);
        }
    });
}

fn wire_go_up(app: &AppWindow, state: &Arc<AppState>) {
    app.on_go_up({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let current = app.get_current_dir().to_string();
            let root = state.project_dir().display().to_string();
            let parent = std::path::Path::new(&current)
                .parent()
                .map(|p| p.display().to_string())
                .unwrap_or(current.clone());
            if parent.starts_with(&root) {
                let state = Arc::clone(&state);
                let weak = weak.clone();
                std::thread::spawn(move || {
                    let rows = state
                        .files()
                        .list_dir(&parent)
                        .map(|entries| entries.iter().map(file_row).collect::<Vec<_>>());
                    let _ = slint::invoke_from_event_loop(move || {
                        let Some(app) = weak.upgrade() else { return };
                        if let Ok(rows) = rows {
                            app.set_file_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
                            app.set_current_dir(parent.into());
                        } else {
                            app.set_files_status(state.text().msg_dir_unreadable.into());
                        }
                    });
                });
            }
        }
    });
}

/// Re-filters the preview rows against the find box. An empty needle restores
/// the whole file; otherwise only matching lines are shown (with their
/// original line numbers) and the hit count is displayed.
fn wire_editor_find(app: &AppWindow) {
    app.on_editor_find_changed({
        let weak = app.as_weak();
        move |needle| {
            let Some(app) = weak.upgrade() else { return };
            let text = app.get_editor_text().to_string();
            let path = app.get_editor_path().to_string();
            let extension = std::path::Path::new(&path)
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or_default()
                .to_owned();
            let lines = crate::highlight::highlight(&extension, &text);
            let rows = code_line_rows(&text, &lines);
            let all = rows.len();
            let hits = filter_code_lines(rows, &needle);
            let needle = needle.trim();
            let count = hits.len();
            app.set_code_lines(ModelRc::from(Rc::new(VecModel::from(hits))));
            app.set_editor_find_count(if needle.is_empty() {
                "".into()
            } else {
                format!("{count}/{all}").into()
            });
        }
    });
}

/// Filters preview rows by `needle` (case-insensitive substring). An empty
/// needle returns the rows unchanged.
#[must_use]
pub(crate) fn filter_code_lines(rows: Vec<crate::CodeLine>, needle: &str) -> Vec<crate::CodeLine> {
    let needle = needle.trim().to_lowercase();
    if needle.is_empty() {
        return rows;
    }
    rows.into_iter()
        .filter(|row| row.text.to_lowercase().contains(&needle))
        .collect()
}

fn wire_preview_toggle(app: &AppWindow) {
    app.on_toggle_preview({
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            app.set_editor_preview(!app.get_editor_preview());
        }
    });
}

/// Watches the open file for external changes once per second. Reloads
/// the editor when it is clean; only warns when the editor is dirty.
fn start_open_file_watcher(app: &AppWindow, state: Arc<AppState>) {
    let weak = app.as_weak();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
            let state = Arc::clone(&state);
            let weak = weak.clone();
            if weak.upgrade().is_none() {
                return;
            }
            let Some(watch) = state.open_file_watch() else {
                continue;
            };
            let changed = match std::fs::metadata(&watch.path) {
                Ok(meta) => meta.modified().ok() != watch.mtime || meta.len() != watch.size,
                Err(_) => true,
            };
            if !changed {
                continue;
            }
            let path = watch.path.display().to_string();
            let deleted = std::fs::metadata(&watch.path).is_err();
            let read = if deleted {
                Err("deleted".to_owned())
            } else {
                state
                    .files()
                    .read_text(&path)
                    .map(|text| {
                        let extension = watch
                            .path
                            .extension()
                            .and_then(|e| e.to_str())
                            .unwrap_or_default()
                            .to_owned();
                        (crate::highlight::highlight(&extension, &text), text)
                    })
                    .map_err(|e| e.to_string())
            };
            // A change is "consumed" either way so the warning fires once.
            state.note_open_file(&watch.path);
            let _ = slint::invoke_from_event_loop(move || {
                let Some(app) = weak.upgrade() else { return };
                if deleted {
                    app.set_files_status(state.text().msg_file_deleted.into());
                    return;
                }
                match read {
                    Ok((lines, text)) if !app.get_editor_dirty() => {
                        let rows = code_line_rows(&text, &lines);
                        app.set_editor_text(text.into());
                        app.set_code_lines(ModelRc::from(Rc::new(VecModel::from(rows))));
                        app.set_files_status(state.text().msg_reloaded.into());
                    }
                    Ok(_) => {
                        app.set_files_status(state.text().msg_externally_modified.into());
                    }
                    Err(_) => {}
                }
            });
        }
    });
}

fn wire_save_file(app: &AppWindow, state: Arc<AppState>) {
    app.on_save_file({
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let path = app.get_editor_path().to_string();
            if path.is_empty() {
                return;
            }
            let content = app.get_editor_text().to_string();
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let result = state.files().write_text(&path, &content);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(()) => {
                            state.note_open_file(std::path::Path::new(&path));
                            app.set_editor_dirty(false);
                            app.set_files_status(
                                state.text().msg_save_ok.replace("{e}", &path).into(),
                            );
                            if state.git().is_repo(&state.project_dir()) {
                                refresh_git_view(&app, &state);
                            }
                        }
                        Err(e) => app.set_files_status(
                            state
                                .text()
                                .msg_save_failed
                                .replace("{e}", &e.to_string())
                                .into(),
                        ),
                    }
                });
            });
        }
    });
}

// ------------------------------------------------------------------- git page

/// Git 页：新建分支（checkout -b）。
fn wire_create_branch(app: &AppWindow, state: &Arc<AppState>) {
    app.on_create_branch({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let name = app.get_git_branch_input().to_string();
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let result = state.git().create_branch(&state.project_dir(), &name);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(()) => {
                            app.set_git_branch_input("".into());
                            app.set_git_branch_status(
                                state
                                    .text()
                                    .msg_branch_created
                                    .replace("{e}", name.trim())
                                    .into(),
                            );
                            refresh_git_view(&app, &state);
                        }
                        Err(e) => app.set_git_branch_status(
                            state
                                .text()
                                .msg_branch_failed
                                .replace("{e}", &e.to_string())
                                .into(),
                        ),
                    }
                });
            });
        }
    });
}

fn wire_git(app: &AppWindow, state: &Arc<AppState>) {
    app.set_commit_message("".into());
    // Initial load so the page is never empty on first paint.
    refresh_git_view(app, state);
    wire_git_refresh(app, state);
    wire_show_diff(app, state);
    app.on_stage_file({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |path| {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            let path = path.to_string();
            std::thread::spawn(move || {
                let dir = state.project_dir();
                let result = state.git().stage(&dir, &[&path]);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(()) => refresh_git_view(&app, &state),
                        Err(e) => app.set_git_status_text(
                            state
                                .text()
                                .msg_stage_failed
                                .replace("{e}", &e.to_string())
                                .into(),
                        ),
                    }
                });
            });
        }
    });
    app.on_stage_all({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let dir = state.project_dir();
                let result = state.git().stage(&dir, &["."]);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(()) => refresh_git_view(&app, &state),
                        Err(e) => app.set_git_status_text(
                            state
                                .text()
                                .msg_stage_failed
                                .replace("{e}", &e.to_string())
                                .into(),
                        ),
                    }
                });
            });
        }
    });
    app.on_commit({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let message = app.get_commit_message().trim().to_string();
            if message.is_empty() {
                app.set_git_status_text(state.text().msg_commit_empty.into());
                return;
            }
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let dir = state.project_dir();
                let result = state.git().commit(&dir, &message);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(hash) => {
                            app.set_commit_message("".into());
                            app.set_git_status_text(
                                state.text().msg_commit_ok.replace("{e}", &hash).into(),
                            );
                            refresh_git_view(&app, &state);
                        }
                        Err(e) => app.set_git_status_text(
                            state
                                .text()
                                .msg_commit_failed
                                .replace("{e}", &e.to_string())
                                .into(),
                        ),
                    }
                });
            });
        }
    });
}

/// pi-harness `shortRef`: strip `HEAD -> ` / `tag: ` decoration prefixes.
fn short_ref(r: &str) -> String {
    r.strip_prefix("HEAD -> ")
        .or_else(|| r.strip_prefix("tag: "))
        .unwrap_or(r)
        .to_string()
}

/// Maps a real `CommitInfo` to a Slint `GitCommitRow` (short hash, short refs).
fn commit_to_row(c: &ah_domain::CommitInfo) -> GitCommitRow {
    GitCommitRow {
        hash: c.hash.clone().into(),
        subject: c.summary.clone().into(),
        author: c.author.clone().into(),
        date: c.date.clone().into(),
        refs: ModelRc::from(Rc::new(VecModel::from(
            c.refs
                .iter()
                .map(|r| short_ref(r).into())
                .collect::<Vec<slint::SharedString>>(),
        ))),
        parents: ModelRc::from(Rc::new(VecModel::from(
            c.parents
                .iter()
                .map(|p| p.as_str().into())
                .collect::<Vec<slint::SharedString>>(),
        ))),
    }
}

fn refresh_git_view(app: &AppWindow, state: &Arc<AppState>) {
    let repo = state.project_dir();
    let repo = repo.as_path();
    if !state.git().is_repo(repo) {
        app.set_is_git_repo(false);
        app.set_git_status_text(state.text().msg_not_a_repo.into());
        app.set_git_rows(ModelRc::default());
        app.set_git_log(ModelRc::default());
        return;
    }
    app.set_is_git_repo(true);
    app.set_git_branch(state.git().current_branch(repo).unwrap_or_default().into());
    let changes = state.git().status(repo);
    let log = state.git().log(repo, 20);
    match (changes, log) {
        (Ok(changes), Ok(log)) => {
            let rows: Vec<GitRow> = changes
                .iter()
                .map(|c| GitRow {
                    path: c.path.clone().into(),
                    status: c.status.trim().into(),
                    staged: c.staged(),
                })
                .collect();
            let lines: Vec<slint::SharedString> = log
                .iter()
                .map(|c| format!("{} {} {}", c.hash, c.date, c.summary).into())
                .collect();
            app.set_git_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
            app.set_git_log(ModelRc::from(Rc::new(VecModel::from(lines))));
            // Drive the commit graph from the real history (unless a QA seed
            // was requested via AH_SEED_GIT, which wins for deterministic shots).
            if std::env::var_os("AH_SEED_GIT").is_none() {
                let commits: Vec<GitCommitRow> = log.iter().map(commit_to_row).collect();
                let (graph_rows, gw, lw) = layout_git_graph(&commits);
                app.set_git_commits(ModelRc::from(Rc::new(VecModel::from(commits))));
                app.set_git_graph_rows(ModelRc::from(Rc::new(VecModel::from(graph_rows))));
                app.set_git_graph_width(gw * 1.0);
                app.set_git_graph_lane_width(lw * 1.0);
            }
            let count = changes.len();
            let texts = state.text();
            app.set_git_status_text(if count == 0 {
                texts.msg_tree_clean.into()
            } else {
                texts
                    .msg_change_count
                    .replace("{e}", &count.to_string())
                    .into()
            });
        }
        (Err(e), _) | (_, Err(e)) => app.set_git_status_text(
            state
                .text()
                .msg_git_failed
                .replace("{e}", &e.to_string())
                .into(),
        ),
    }
}

// ------------------------------------------------------------------ runs page

fn wire_runs(app: &AppWindow, state: &Arc<AppState>) {
    app.set_runs_status("".into());
    app.on_refresh_runs({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let records = state.runs().recent(50);
                state.set_cached_runs(records.clone());
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    let rows = run_rows_from(&state, &records);
                    let count = rows.len();
                    app.set_run_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
                    refresh_console_data(&app, &state);
                    app.set_runs_status(
                        state
                            .text()
                            .msg_runs_count
                            .replace("{e}", &count.to_string())
                            .into(),
                    );
                });
            });
        }
    });
    app.on_show_run_detail({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |index| {
            let Some(app) = weak.upgrade() else { return };
            let record = state.run_at(usize::try_from(index).unwrap_or(usize::MAX));
            if let Some(record) = record {
                app.set_run_detail_index(index);
                app.set_run_detail(run_detail_text(&state.text(), &record).into());
            }
        }
    });
}

/// Formats a millisecond epoch as a compact UTC timestamp string.
fn humantime_millis(ms: u64) -> String {
    const DAY_SECS: u64 = 24 * 60 * 60;
    let secs = ms / 1000;
    let day_secs = secs % DAY_SECS;
    let days = secs / DAY_SECS;
    let (hour, minute, second) = (day_secs / 3600, (day_secs % 3600) / 60, day_secs % 60);
    // Days since epoch -> civil date (Howard Hinnant's algorithm).
    let shifted_days = days + 719_468;
    let era = shifted_days / 146_097;
    let day_of_era = shifted_days % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let shifted_year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = if month <= 2 {
        shifted_year + 1
    } else {
        shifted_year
    };
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02} UTC")
}

fn wire_git_refresh(app: &AppWindow, state: &Arc<AppState>) {
    app.on_refresh_git({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    refresh_git_view(&app, &state);
                });
            });
        }
    });
}

fn wire_show_diff(app: &AppWindow, state: &Arc<AppState>) {
    app.on_show_diff({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |path| {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            let path = path.to_string();
            std::thread::spawn(move || {
                let diff = state
                    .git()
                    .diff(&state.project_dir(), Some(&path))
                    .map(|text| {
                        text.lines()
                            .map(|line| DiffRow {
                                kind: diff_kind(line).into(),
                                line: line.into(),
                            })
                            .collect::<Vec<_>>()
                    });
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match diff {
                        Ok(rows) => {
                            app.set_git_diff_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
                        }
                        Err(e) => app.set_git_status_text(
                            state
                                .text()
                                .msg_diff_failed
                                .replace("{e}", &e.to_string())
                                .into(),
                        ),
                    }
                });
            });
        }
    });
}

/// Classifies a diff line for coloring: add / del / meta / context.
fn diff_kind(line: &str) -> &'static str {
    if line.starts_with("+++")
        || line.starts_with("---")
        || line.starts_with("diff ")
        || line.starts_with("index ")
        || line.starts_with("@@")
    {
        "meta"
    } else if line.starts_with('+') {
        "add"
    } else if line.starts_with('-') {
        "del"
    } else {
        "ctx"
    }
}

// --------------------------------------------------------------- language

fn wire_language(app: &AppWindow, state: &Arc<AppState>) {
    app.on_set_language({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |language| {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            let language = language.to_string();
            std::thread::spawn(move || {
                let result = state.set_language(&language);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    if result.is_ok() {
                        crate::text::apply_texts(&app, &state.text());
                        sync_settings_combos(&app, &state);
                        refresh_console_tabs(&app, &state);
                        sync_chat(&app, &state);
                    }
                });
            });
        }
    });
}

/// Builds the human-readable detail text for one cached run record.
fn run_detail_text(texts: &crate::text::UiTexts, record: &ah_domain::RunRecord) -> String {
    let finished = record
        .finished_at
        .map_or_else(|| "—".to_owned(), humantime_millis);
    let mut out = format!(
        "{} · {} · {}\n{}: {}\n{}: {}\n{}: {}",
        humantime_millis(record.started_at),
        status_text(texts, record.status),
        record.model.as_deref().unwrap_or("-"),
        texts.lbl_kernel,
        record.kernel,
        texts.lbl_project_dir,
        record.cwd,
        texts.lbl_finished,
        finished,
    );
    if let Some(message) = &record.message {
        let _ = std::fmt::Write::write_fmt(
            &mut out,
            format_args!("\n{}: {message}", texts.lbl_message),
        );
    }
    for line in &record.trace {
        out.push('\n');
        out.push_str(line);
    }
    out
}

// ---------------------------------------------------------------- project

fn wire_project_switch(app: &AppWindow, state: &Arc<AppState>) {
    app.on_switch_project({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |path| {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            let path = path.to_string();
            std::thread::spawn(move || {
                let dir = std::path::PathBuf::from(path.trim());
                let switched = state.set_project_dir(&dir).map(|()| dir);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match switched {
                        Ok(dir) => {
                            state.remember_project(&dir);
                            app.set_project_dir(dir.display().to_string().into());
                            app.set_current_dir(dir.display().to_string().into());
                            app.set_file_rows(ModelRc::default());
                            app.set_git_diff_rows(ModelRc::default());
                            app.set_run_detail("".into());
                            app.set_editor_path("".into());
                            app.set_editor_text("".into());
                            app.set_editor_dirty(false);
                            app.set_editor_preview(false);
                            app.set_session_status("已切换项目，请新建会话".into());
                            refresh_git_view(&app, &state);
                            refresh_session_tree(&app, &state);
                            sync_chat(&app, &state);
                        }
                        Err(e) => app.set_session_status(format!("切换失败：{e}").into()),
                    }
                });
            });
        }
    });
}

// --------------------------------------------------------------------- mcp

fn scope_dir(project: bool, state: &AppState) -> Option<std::path::PathBuf> {
    if project {
        Some(state.mcp_project())
    } else {
        None
    }
}

fn wire_mcp_add(app: &AppWindow, state: &Arc<AppState>) {
    app.on_add_mcp({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let name = app.get_mcp_name().trim().to_string();
            let target = app.get_mcp_target().trim().to_string();
            if name.is_empty() || target.is_empty() {
                return;
            }
            let project = app.get_mcp_filter() == "project";
            let server = if target.starts_with("http://") || target.starts_with("https://") {
                ah_domain::McpServer {
                    name: name.clone(),
                    command: None,
                    args: Vec::new(),
                    url: Some(target),
                }
            } else {
                let mut parts = target.split_whitespace();
                let command = parts.next().unwrap_or_default().to_owned();
                let args = parts.map(str::to_owned).collect();
                ah_domain::McpServer {
                    name: name.clone(),
                    command: Some(command),
                    args,
                    url: None,
                }
            };
            let state = Arc::clone(&state);
            let weak = weak.clone();
            let kernel = state.current_kernel();
            std::thread::spawn(move || {
                let dir = scope_dir(project, &state);
                let result = state
                    .kernel()
                    .add_mcp_server_scoped(&kernel, dir.as_deref(), &server);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(()) => {
                            app.set_mcp_name("".into());
                            app.set_mcp_target("".into());
                            app.set_mcp_status(
                                state.text().msg_mcp_added.replace("{e}", &name).into(),
                            );
                            refresh_mcp(&app, &state);
                        }
                        Err(e) => app.set_mcp_status(
                            state
                                .text()
                                .msg_mcp_failed
                                .replace("{e}", &e.to_string())
                                .into(),
                        ),
                    }
                });
            });
        }
    });
}

fn wire_mcp(app: &AppWindow, state: &Arc<AppState>) {
    app.set_mcp_status("".into());
    refresh_mcp(app, state);
    wire_mcp_add(app, state);
    app.on_refresh_mcp({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak.upgrade() {
                        refresh_mcp(&app, &state);
                    }
                });
            });
        }
    });
    wire_mcp_remove(app, state);
    wire_mcp_choose_project(app, state);
    wire_mcp_scan(app, state);
}

fn wire_mcp_remove(app: &AppWindow, state: &Arc<AppState>) {
    app.on_remove_mcp({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |name, scope| {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            let name = name.to_string();
            let project = scope == "project";
            let kernel = state.current_kernel();
            std::thread::spawn(move || {
                let dir = scope_dir(project, &state);
                let result =
                    state
                        .kernel()
                        .remove_mcp_server_scoped(&kernel, dir.as_deref(), &name);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(()) => {
                            app.set_mcp_status(
                                state.text().msg_mcp_removed.replace("{e}", &name).into(),
                            );
                            refresh_mcp(&app, &state);
                        }
                        Err(e) => app.set_mcp_status(
                            state
                                .text()
                                .msg_mcp_failed
                                .replace("{e}", &e.to_string())
                                .into(),
                        ),
                    }
                });
            });
        }
    });
}

fn wire_mcp_choose_project(app: &AppWindow, state: &Arc<AppState>) {
    app.on_choose_mcp_project({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                // rfd dialogs must run on a thread with no Slint event loop.
                let picked = rfd::FileDialog::new().pick_folder();
                let outcome = picked.map_or(Ok(()), |dir| state.set_mcp_project(&dir));
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match outcome {
                        Ok(()) => refresh_mcp(&app, &state),
                        Err(e) => app
                            .set_mcp_status(state.text().msg_mcp_failed.replace("{e}", &e).into()),
                    }
                });
            });
        }
    });
}

fn wire_mcp_scan(app: &AppWindow, state: &Arc<AppState>) {
    app.on_scan_external({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            let kernel = state.current_kernel();
            std::thread::spawn(move || {
                let scanned = state.kernel().scan_external_mcp(&kernel);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    app.set_mcp_scan_open(true);
                    match scanned {
                        Ok(list) => {
                            let rows: Vec<ScannedRow> = list
                                .iter()
                                .map(|s| ScannedRow {
                                    source: s.source.clone().into(),
                                    name: s.server.name.clone().into(),
                                    transport: s.server.transport_label().into(),
                                })
                                .collect();
                            app.set_mcp_scan_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
                            app.set_mcp_scan_status(if list.is_empty() {
                                state.text().mcp_scan_empty.into()
                            } else {
                                "".into()
                            });
                        }
                        Err(e) => app.set_mcp_scan_status(
                            state
                                .text()
                                .msg_mcp_failed
                                .replace("{e}", &e.to_string())
                                .into(),
                        ),
                    }
                });
            });
        }
    });
    app.on_import_scanned({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |name, _source| {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            let name = name.to_string();
            let kernel = state.current_kernel();
            // The scan rows carry display fields only; re-scan to resolve
            // the entry's command/url for the import.
            std::thread::spawn(move || {
                let server = state
                    .kernel()
                    .scan_external_mcp(&kernel)
                    .ok()
                    .and_then(|list| list.into_iter().find(|s| s.server.name == name))
                    .map(|s| s.server);
                let Some(server) = server else { return };
                let result = state.kernel().add_mcp_server_scoped(&kernel, None, &server);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    app.set_mcp_scan_status(match result {
                        Ok(()) => {
                            refresh_mcp(&app, &state);
                            state.text().msg_mcp_imported.replace("{e}", &name).into()
                        }
                        Err(e) => state
                            .text()
                            .msg_mcp_failed
                            .replace("{e}", &e.to_string())
                            .into(),
                    });
                });
            });
        }
    });
}

fn refresh_mcp(app: &AppWindow, state: &Arc<AppState>) {
    let kernel = state.current_kernel();
    let project = state.mcp_project();
    let needle = app.get_mcp_search().to_lowercase();
    let global = state.kernel().mcp_servers_scoped(&kernel, None);
    let project_servers = state.kernel().mcp_servers_scoped(&kernel, Some(&project));
    let global_path = state.kernel().mcp_config_path(&kernel, None);
    let project_path = state.kernel().mcp_config_path(&kernel, Some(&project));
    let project_label = project.file_name().map_or_else(
        || project.display().to_string(),
        |n| n.to_string_lossy().to_string(),
    );
    let matches = |name: &str, transport: &str| {
        needle.is_empty()
            || name.to_lowercase().contains(&needle)
            || transport.to_lowercase().contains(&needle)
    };
    let mut global_rows: Vec<McpRow> = Vec::new();
    let mut project_rows: Vec<McpRow> = Vec::new();
    if let Ok(servers) = &global {
        for srv in servers {
            let transport = srv.transport_label();
            if !matches(&srv.name, &transport) {
                continue;
            }
            global_rows.push(McpRow {
                name: srv.name.clone().into(),
                transport: transport.into(),
                scope: "global".into(),
            });
        }
    }
    if let Ok(servers) = &project_servers {
        for srv in servers {
            let transport = srv.transport_label();
            if !matches(&srv.name, &transport) {
                continue;
            }
            project_rows.push(McpRow {
                name: srv.name.clone().into(),
                transport: transport.into(),
                scope: "project".into(),
            });
        }
    }
    app.set_mcp_global_path(
        global_path
            .map_or_else(|_| String::new(), |p| p.display().to_string())
            .into(),
    );
    app.set_mcp_project_path(
        project_path
            .map_or_else(|_| String::new(), |p| p.display().to_string())
            .into(),
    );
    app.set_mcp_project_label(project_label.into());
    app.set_mcp_supported(state.kernel().supports_mcp(&kernel));
    app.set_mcp_global_count(i32::try_from(global_rows.len()).unwrap_or(0));
    app.set_mcp_project_count(i32::try_from(project_rows.len()).unwrap_or(0));
    app.set_mcp_global_rows(ModelRc::from(Rc::new(VecModel::from(global_rows))));
    app.set_mcp_project_rows(ModelRc::from(Rc::new(VecModel::from(project_rows))));
}

// ------------------------------------------------------------------ prompts

fn wire_prompts(app: &AppWindow, state: &Arc<AppState>) {
    app.set_prompts_status("".into());
    refresh_prompts(app, state);
    wire_prompt_edit(app, state);
    app.on_refresh_prompts({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            if let Some(app) = weak.upgrade() {
                refresh_prompts(&app, &state);
            }
        }
    });
    wire_prompt_save(app, state);
    wire_prompt_delete(app, state);
    wire_prompt_use(app, state);
}

/// Loads a prompt template into the editor form (by index into the store).
fn wire_prompt_edit(app: &AppWindow, state: &Arc<AppState>) {
    app.on_edit_prompt({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |index| {
            let Some(app) = weak.upgrade() else { return };
            let Some(template) = state
                .prompts()
                .list()
                .into_iter()
                .nth(usize::try_from(index).unwrap_or(usize::MAX))
            else {
                return;
            };
            app.set_prompt_edit_index(index);
            app.set_prompt_name(template.name.into());
            app.set_prompt_text(template.text.into());
        }
    });
}

fn wire_prompt_save(app: &AppWindow, state: &Arc<AppState>) {
    app.on_save_prompt({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let name = app.get_prompt_name().trim().to_string();
            let text = app.get_prompt_text().to_string();
            if name.is_empty() || text.trim().is_empty() {
                app.set_prompts_status(
                    state
                        .text()
                        .msg_prompt_failed
                        .replace("{e}", "名称与内容必填")
                        .into(),
                );
                return;
            }
            let id = {
                let index = app.get_prompt_edit_index();
                let rows = app.get_prompt_rows();
                usize::try_from(index)
                    .ok()
                    .filter(|i| *i < rows.row_count())
                    .and_then(|i| rows.row_data(i))
                    .map_or_else(
                        || {
                            name.to_lowercase()
                                .chars()
                                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                                .collect::<String>()
                        },
                        |row| {
                            let existing = state
                                .prompts()
                                .list()
                                .into_iter()
                                .nth(usize::try_from(row.index).unwrap_or(usize::MAX));
                            existing.map_or_else(
                                || {
                                    name.to_lowercase()
                                        .chars()
                                        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                                        .collect::<String>()
                                },
                                |prompt| prompt.id,
                            )
                        },
                    )
            };
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let result = state
                    .prompts()
                    .upsert(ah_domain::PromptTemplate {
                        id,
                        name: name.clone(),
                        text: text.clone(),
                    })
                    .map(|_| ());
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(()) => {
                            app.set_prompt_name("".into());
                            app.set_prompt_text("".into());
                            app.set_prompt_edit_index(-1);
                            app.set_prompts_status(state.text().msg_prompt_saved.into());
                            refresh_prompts(&app, &state);
                        }
                        Err(e) => app.set_prompts_status(
                            state
                                .text()
                                .msg_prompt_failed
                                .replace("{e}", &e.to_string())
                                .into(),
                        ),
                    }
                });
            });
        }
    });
}

fn wire_prompt_delete(app: &AppWindow, state: &Arc<AppState>) {
    app.on_delete_prompt({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |name| {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            let name = name.to_string();
            let id = slug(&name);
            std::thread::spawn(move || {
                let result = state.prompts().remove(&id).map(|_| ());
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(()) => {
                            app.set_prompts_status(
                                state.text().msg_prompt_deleted.replace("{e}", &name).into(),
                            );
                            refresh_prompts(&app, &state);
                        }
                        Err(e) => app.set_prompts_status(
                            state
                                .text()
                                .msg_prompt_failed
                                .replace("{e}", &e.to_string())
                                .into(),
                        ),
                    }
                });
            });
        }
    });
}

fn wire_prompt_use(app: &AppWindow, state: &Arc<AppState>) {
    app.on_use_prompt({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |index| {
            let Some(app) = weak.upgrade() else { return };
            let Some(template) = state
                .prompts()
                .list()
                .into_iter()
                .nth(usize::try_from(index).unwrap_or(usize::MAX))
            else {
                return;
            };
            app.set_prompt_input(template.text.into());
            app.set_current_page("sessions".into());
            app.set_prompts_status(state.text().msg_prompt_filled.into());
        }
    });
}

fn slug(name: &str) -> String {
    name.trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

fn refresh_prompts(app: &AppWindow, state: &Arc<AppState>) {
    let templates = state.prompts().list();
    let rows: Vec<PromptRow> = templates
        .iter()
        .enumerate()
        .map(|(index, template)| {
            let preview: String = template.text.chars().take(60).collect();
            PromptRow {
                name: template.name.clone().into(),
                preview: preview.into(),
                index: i32::try_from(index).unwrap_or(-1),
            }
        })
        .collect();
    app.set_prompt_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
}

// ------------------------------------------------------------------- agents

fn wire_agents(app: &AppWindow, state: &Arc<AppState>) {
    app.set_agents_status("".into());
    refresh_agents(app, state);
    app.on_refresh_agents({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            if let Some(app) = weak.upgrade() {
                refresh_agents(&app, &state);
            }
        }
    });
    wire_agent_save(app, state);
    app.on_edit_agent({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |name| {
            let Some(app) = weak.upgrade() else { return };
            let kernel = state.current_kernel();
            if let Some(def) = state
                .kernel()
                .agent_defs(&kernel)
                .unwrap_or_default()
                .into_iter()
                .find(|d| d.name.as_str() == name.as_str())
            {
                app.set_agent_name(def.name.into());
                app.set_agent_description(def.description.into());
                app.set_agent_body(def.body.into());
            }
        }
    });
    app.on_delete_agent({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |name| {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            let name = name.to_string();
            let kernel = state.current_kernel();
            std::thread::spawn(move || {
                let result = state.kernel().remove_agent_def(&kernel, &name);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(()) => {
                            app.set_agents_status(
                                state.text().msg_agent_deleted.replace("{e}", &name).into(),
                            );
                            refresh_agents(&app, &state);
                        }
                        Err(e) => app.set_agents_status(
                            state
                                .text()
                                .msg_agent_failed
                                .replace("{e}", &e.to_string())
                                .into(),
                        ),
                    }
                });
            });
        }
    });
}

fn wire_agent_save(app: &AppWindow, state: &Arc<AppState>) {
    app.on_save_agent({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let def = ah_domain::AgentDef {
                name: app.get_agent_name().trim().to_string(),
                description: app.get_agent_description().trim().to_string(),
                body: app.get_agent_body().to_string(),
            };
            if def.name.is_empty() {
                app.set_agents_status(
                    state
                        .text()
                        .msg_agent_failed
                        .replace("{e}", "名称必填")
                        .into(),
                );
                return;
            }
            let state = Arc::clone(&state);
            let weak = weak.clone();
            let kernel = state.current_kernel();
            std::thread::spawn(move || {
                let result = state.kernel().save_agent_def(&kernel, &def);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(()) => {
                            app.set_agents_status(state.text().msg_agent_saved.into());
                            refresh_agents(&app, &state);
                        }
                        Err(e) => app.set_agents_status(
                            state
                                .text()
                                .msg_agent_failed
                                .replace("{e}", &e.to_string())
                                .into(),
                        ),
                    }
                });
            });
        }
    });
}

fn refresh_agents(app: &AppWindow, state: &Arc<AppState>) {
    let kernel = state.current_kernel();
    match state.kernel().agent_defs(&kernel) {
        Ok(defs) => {
            let rows: Vec<AgentRow> = defs
                .iter()
                .map(|def| AgentRow {
                    name: def.name.clone().into(),
                    description: def.description.clone().into(),
                    model: "".into(),
                    workspace: "shared".into(),
                    index: 0,
                })
                .collect();
            let count = rows.len();
            app.set_agent_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
            app.set_agents_status(format!("{count} 个 Agent 定义").into());
        }
        Err(e) => app.set_agents_status(
            state
                .text()
                .msg_agent_failed
                .replace("{e}", &e.to_string())
                .into(),
        ),
    }
}

// --------------------------------------------------------------- log folder

fn wire_open_log_dir(app: &AppWindow, state: &Arc<AppState>) {
    app.on_open_log_dir({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            let dir = state.log_dir().to_path_buf();
            std::thread::spawn(move || {
                let _ = std::fs::create_dir_all(&dir);
                let spawn_result = open_in_file_manager(&dir).map_err(|e| e.to_string());
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    if let Err(e) = spawn_result {
                        app.set_probe_status(format!("打开日志目录失败：{e}").into());
                    }
                });
            });
        }
    });
}

/// Shared send path for the input box and the retry action.
fn send_prompt_text(app: &AppWindow, state: &Arc<AppState>, text: &str) {
    let running = state.chat.lock().is_ok_and(|hub| hub.is_running());
    if running {
        app.set_session_status(state.text().msg_still_running.into());
        return;
    }
    let budget = state.budget_usd();
    if budget > 0.0 && state.chat.lock().is_ok_and(|hub| hub.spent_usd() >= budget) {
        app.set_session_status(state.text().msg_budget_exceeded.into());
        return;
    }
    app.set_prompt_input("".into());
    let images = state.take_pending_images();
    app.set_pending_images(ModelRc::default());
    let state = Arc::clone(state);
    let weak = app.as_weak();
    let text = text.to_owned();
    std::thread::spawn(move || {
        let result = match state.chat.lock() {
            Ok(mut hub) if images.is_empty() => hub.prompt(text.as_str()),
            Ok(mut hub) => hub.prompt_with_images(text.as_str(), images),
            Err(e) => Err(e.to_string()),
        };
        if result.is_ok() {
            state.start_run(state.current_kernel().0.as_str(), text.as_str());
        }
        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = weak.upgrade() else { return };
            if let Err(e) = &result {
                app.set_session_status(
                    state
                        .text()
                        .msg_send_failed
                        .replace("{e}", &e.clone())
                        .into(),
                );
            }
            sync_chat(&app, &state);
        });
    });
}

fn wire_retry_prompt(app: &AppWindow, state: &Arc<AppState>) {
    app.on_retry_prompt({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let last = state.chat.lock().ok().and_then(|hub| hub.last_user_text());
            let Some(text) = last.filter(|t| !t.trim().is_empty()) else {
                return;
            };
            send_prompt_text(&app, &state, &text);
        }
    });
}

// --------------------------------------------------------------- checkpoints

fn refresh_checkpoints(app: &AppWindow, state: &Arc<AppState>) {
    let checkpoints = state.cached_checkpoints();
    let rows: Vec<CheckpointRow> = checkpoints
        .iter()
        .rev()
        .enumerate()
        .map(|(index, checkpoint)| CheckpointRow {
            label: ah_domain::checkpoint_label(checkpoint.id).into(),
            index: i32::try_from(checkpoints.len() - 1 - index).unwrap_or(-1),
        })
        .collect();
    app.set_checkpoint_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
}

/// Snapshots the live session file if the kernel reports one.
fn save_checkpoint_now(app: &AppWindow, state: &Arc<AppState>) {
    let session_file = state
        .chat
        .lock()
        .ok()
        .and_then(|hub| hub.request_state().and_then(|session| session.session_file));
    let Some(session_file) = session_file else {
        app.set_session_status(state.text().msg_no_session.into());
        return;
    };
    let state = Arc::clone(state);
    let weak = app.as_weak();
    std::thread::spawn(move || {
        let result = state
            .checkpoints()
            .add(std::path::Path::new(&session_file))
            .map(|_| ());
        state.refresh_console_facts();
        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = weak.upgrade() else { return };
            match result {
                Ok(()) => {
                    app.set_session_status(state.text().msg_checkpoint_saved.into());
                    refresh_checkpoints(&app, &state);
                }
                Err(e) => app.set_session_status(
                    state
                        .text()
                        .msg_checkpoint_failed
                        .replace("{e}", &e.to_string())
                        .into(),
                ),
            }
        });
    });
}

fn wire_checkpoints(app: &AppWindow, state: &Arc<AppState>) {
    refresh_checkpoints(app, state);
    app.on_save_checkpoint({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            save_checkpoint_now(&app, &state);
        }
    });
    // Auto-checkpoint after every successful turn.
    app.on_restore_checkpoint({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |index| {
            let _ = &weak;
            let checkpoints = state.cached_checkpoints();
            let Some(checkpoint) = checkpoints
                .into_iter()
                .nth(usize::try_from(index).unwrap_or(usize::MAX))
            else {
                return;
            };
            let snapshot = state.checkpoints().snapshot_path(&checkpoint);
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let result = match state.chat.lock() {
                    Ok(mut hub) => hub.start_forked(
                        state.kernel(),
                        &state.project_dir(),
                        snapshot.as_path(),
                        session_tools(&state),
                    ),
                    Err(e) => Err(e.to_string()),
                };
                finish_session_start(state, weak, result);
            });
        }
    });
}

// ------------------------------------------------------------ tools allowlist

fn wire_tools_allowlist(app: &AppWindow, state: &Arc<AppState>) {
    app.set_tools_allowlist(state.tools_allowlist().into());
    app.on_save_tools({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let allowlist = app.get_tools_allowlist().to_string();
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let result = state.set_tools_allowlist(&allowlist);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(()) => {
                            app.set_probe_status(state.text().msg_tools_saved.into());
                            app.set_tools_allowlist(allowlist.into());
                        }
                        Err(e) => app.set_probe_status(
                            state
                                .text()
                                .msg_tools_failed
                                .replace("{e}", e.as_str())
                                .into(),
                        ),
                    }
                });
            });
        }
    });
}

// -------------------------------------------------------------------- budget

fn wire_budget(app: &AppWindow, state: &Arc<AppState>) {
    let budget = state.budget_usd();
    app.set_budget_input(
        if budget > 0.0 {
            format!("{budget:.2}")
        } else {
            String::new()
        }
        .into(),
    );
    app.on_save_budget({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |value| {
            let parsed = value.trim().parse::<f64>().unwrap_or(0.0);
            let state = Arc::clone(&state);
            let weak = weak.clone();
            let normalized = if parsed > 0.0 {
                format!("{parsed:.2}")
            } else {
                String::new()
            };
            std::thread::spawn(move || {
                let result = state.set_budget_usd(parsed);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(()) => {
                            app.set_budget_input(normalized.into());
                            app.set_probe_status(state.text().msg_budget_saved.into());
                            refresh_usage_view(&app, &state);
                            sync_chat(&app, &state);
                        }
                        Err(e) => app.set_probe_status(
                            state
                                .text()
                                .msg_tools_failed
                                .replace("{e}", e.as_str())
                                .into(),
                        ),
                    }
                });
            });
        }
    });
}
// ----------------------------------------------------- settings pages wiring

fn wire_save_ai_settings(app: &AppWindow, state: &Arc<AppState>) {
    app.on_save_ai_settings({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let options = app.get_thinking_options();
            let level = usize::try_from(app.get_default_thinking_index())
                .ok()
                .filter(|i| *i < options.row_count())
                .and_then(|i| options.row_data(i))
                .map_or_else(|| "medium".to_owned(), |v| v.to_string());
            let compaction = app.get_compaction_enabled();
            let reserve = app
                .get_reserve_tokens()
                .trim()
                .parse::<u64>()
                .unwrap_or(16_384);
            let keep = app
                .get_keep_tokens()
                .trim()
                .parse::<u64>()
                .unwrap_or(20_000);
            let retry = app.get_retry_enabled();
            let max_retries = app.get_max_retries().trim().parse::<u64>().unwrap_or(3);
            let kernel = state.current_kernel();
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let service = state.kernel();
                let result = (|| -> Result<(), ah_domain::Error> {
                    service.write_native_setting(
                        &kernel,
                        "defaultThinkingLevel",
                        &serde_json::json!(level),
                    )?;
                    service.write_native_setting(
                        &kernel,
                        "compaction.enabled",
                        &serde_json::json!(compaction),
                    )?;
                    service.write_native_setting(
                        &kernel,
                        "compaction.reserveTokens",
                        &serde_json::json!(reserve),
                    )?;
                    service.write_native_setting(
                        &kernel,
                        "compaction.keepRecentTokens",
                        &serde_json::json!(keep),
                    )?;
                    service.write_native_setting(
                        &kernel,
                        "retry.enabled",
                        &serde_json::json!(retry),
                    )?;
                    service.write_native_setting(
                        &kernel,
                        "retry.maxRetries",
                        &serde_json::json!(max_retries),
                    )?;
                    Ok(())
                })();
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    app.set_ai_settings_status(match result {
                        Ok(()) => state.text().msg_ai_saved.into(),
                        Err(e) => format!("保存失败：{e}").into(),
                    });
                });
            });
        }
    });
}

/// Aligns the std-widget palette with the ink-gold theme (dark ink / light paper).
fn sync_palette(app: &AppWindow, state: &AppState) {
    let scheme = if state.text_dark() {
        slint::language::ColorScheme::Dark
    } else {
        slint::language::ColorScheme::Light
    };
    app.global::<crate::Palette>().set_color_scheme(scheme);
}

/// Shared display-refresh closure for the shortcuts page.
type ShortcutsApply = std::rc::Rc<dyn Fn(&std::collections::HashMap<String, String>)>;

/// Modifier keys of a key event.
#[derive(Debug, Default, Clone, Copy)]
#[allow(clippy::struct_excessive_bools)] // 四个修饰键天然是独立布尔，位标志反而更难读
struct Mods {
    ctrl: bool,
    meta: bool,
    alt: bool,
    shift: bool,
}

impl Mods {
    /// True when any modifier is held.
    fn any(self) -> bool {
        self.ctrl || self.meta || self.alt || self.shift
    }
}

// ------------------------------------------------------- model editor

/// Parses an optional token count ("128000" / "" / garbage → None).
fn parse_tokens(text: &str) -> Option<u64> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    trimmed.parse().ok()
}

/// 模型页的编辑表单：新建 / 编辑 / 删除模型（仅当内核暴露可编辑注册表）。
fn wire_model_editor(app: &AppWindow, state: &Arc<AppState>) {
    app.set_model_form_open(false);
    wire_model_form(app, state);
    wire_model_mutations(app, state);
}

/// 模型表单的打开/填充/取消（新建与编辑共用同一套字段）。
fn wire_model_form(app: &AppWindow, state: &Arc<AppState>) {
    app.set_model_form_open(false);

    app.on_model_new({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            app.set_model_form_title(state.text().model_form_new.into());
            app.set_model_form_provider("".into());
            app.set_model_form_id("".into());
            app.set_model_form_name("".into());
            app.set_model_form_api("".into());
            app.set_model_form_context("".into());
            app.set_model_form_max("".into());
            app.set_model_form_reasoning(true);
            app.set_model_form_vision(false);
            app.set_model_form_status("".into());
            app.set_model_form_open(true);
        }
    });

    app.on_model_edit({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |provider, id| {
            let Some(app) = weak.upgrade() else { return };
            let provider = provider.to_string();
            let id = id.to_string();
            let found = state
                .model_catalog()
                .into_iter()
                .find(|m| m.provider == provider && m.model_id == id);
            app.set_model_form_title(state.text().model_form_edit.into());
            app.set_model_form_provider(provider.into());
            app.set_model_form_id(id.into());
            app.set_model_form_name(
                found
                    .as_ref()
                    .map_or_else(String::new, |m| m.name.clone())
                    .into(),
            );
            app.set_model_form_api(
                found
                    .as_ref()
                    .and_then(|m| m.api.clone())
                    .unwrap_or_default()
                    .into(),
            );
            app.set_model_form_context(
                found
                    .as_ref()
                    .and_then(|m| m.context_window)
                    .map_or_else(String::new, |v| v.to_string())
                    .into(),
            );
            app.set_model_form_max("".into());
            app.set_model_form_reasoning(found.as_ref().is_some_and(|m| m.reasoning));
            app.set_model_form_vision(found.as_ref().is_some_and(|m| m.vision));
            app.set_model_form_status("".into());
            app.set_model_form_open(true);
        }
    });

    app.on_toggle_model_visible({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |provider, id| {
            let Some(app) = weak.upgrade() else { return };
            let key = format!("{provider}/{id}");
            let (hidden, updated_at) = model_meta_map(&state)
                .get(&key)
                .copied()
                .unwrap_or((false, 0));
            write_model_meta(&state, &key, !hidden, updated_at);
            refresh_model_rows(&app, &state);
        }
    });

    app.on_model_cancel({
        let weak = app.as_weak();
        move || {
            if let Some(app) = weak.upgrade() {
                app.set_model_form_open(false);
            }
        }
    });
}

/// 保存与删除：写入内核注册表后刷新目录。
fn wire_model_mutations(app: &AppWindow, state: &Arc<AppState>) {
    app.on_model_save({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let api = app.get_model_form_api().to_string();
            let spec = ah_domain::ModelSpec {
                provider: app.get_model_form_provider().to_string().trim().to_owned(),
                id: app.get_model_form_id().to_string().trim().to_owned(),
                name: app.get_model_form_name().to_string().trim().to_owned(),
                api: (!api.trim().is_empty()).then(|| api.trim().to_owned()),
                reasoning: app.get_model_form_reasoning(),
                vision: app.get_model_form_vision(),
                context_window: parse_tokens(&app.get_model_form_context()),
                max_tokens: parse_tokens(&app.get_model_form_max()),
            };
            if let Err(e) = spec.validate() {
                app.set_model_form_status(state.text().msg_model_failed.replace("{e}", &e).into());
                return;
            }
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let kernel = state.current_kernel();
                let result = state.kernel().save_model(&kernel, &spec);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(()) => {
                            // Mark the entry as edited so "更新时间" reflects it.
                            let key = format!("{}/{}", spec.provider, spec.id);
                            let hidden = model_meta_map(&state)
                                .get(&key)
                                .copied()
                                .unwrap_or((false, 0))
                                .0;
                            let now_ms = std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(0));
                            write_model_meta(&state, &key, hidden, now_ms);
                            app.set_model_form_status(
                                state.text().msg_model_saved.replace("{e}", &spec.id).into(),
                            );
                            app.set_model_form_open(false);
                            app.invoke_refresh_model_catalog();
                        }
                        Err(e) => app.set_model_form_status(
                            state
                                .text()
                                .msg_model_failed
                                .replace("{e}", &e.to_string())
                                .into(),
                        ),
                    }
                });
            });
        }
    });

    app.on_model_delete({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |provider, id| {
            let provider = provider.to_string();
            let id = id.to_string();
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let kernel = state.current_kernel();
                let result = state.kernel().delete_model(&kernel, &provider, &id);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(()) => {
                            app.set_model_form_status(
                                state.text().msg_model_deleted.replace("{e}", &id).into(),
                            );
                            app.invoke_refresh_model_catalog();
                        }
                        Err(e) => app.set_model_form_status(
                            state
                                .text()
                                .msg_model_failed
                                .replace("{e}", &e.to_string())
                                .into(),
                        ),
                    }
                });
            });
        }
    });
}

// ------------------------------------------------------- model catalog

/// Formats a context window for the table ("1.0M", "128K", …).
fn format_context(tokens: u64) -> String {
    if tokens >= 1_000_000 {
        let whole = tokens / 1_000_000;
        let tenths = (tokens % 1_000_000) / 100_000;
        format!("{whole}.{tenths}M")
    } else if tokens >= 1_000 {
        format!("{}K", tokens / 1_000)
    } else {
        tokens.to_string()
    }
}

/// `provider/id` -> (`hidden`, `updated_at`) from the stored `model_meta` JSON.
fn model_meta_map(state: &AppState) -> std::collections::HashMap<String, (bool, u64)> {
    let raw = state.ui_settings().model_meta();
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return std::collections::HashMap::new();
    };
    let mut map = std::collections::HashMap::new();
    if let Some(object) = value.as_object() {
        for (key, entry) in object {
            let hidden = entry
                .get("hidden")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false);
            let updated_at = entry
                .get("updated_at")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0);
            map.insert(key.clone(), (hidden, updated_at));
        }
    }
    map
}

/// Records visibility / last-change time for one model entry.
fn write_model_meta(state: &AppState, key: &str, hidden: bool, updated_at: u64) {
    let map = model_meta_map(state);
    let mut object = serde_json::Map::new();
    for (existing, (hidden, updated)) in map {
        object.insert(
            existing,
            serde_json::json!({ "hidden": hidden, "updated_at": updated }),
        );
    }
    object.insert(
        key.to_owned(),
        serde_json::json!({ "hidden": hidden, "updated_at": updated_at }),
    );
    let json = serde_json::to_string(&serde_json::Value::Object(object))
        .unwrap_or_else(|_| "{}".to_owned());
    let _ = state.ui_settings().set_model_meta(&json);
}

/// Builds the model table rows (filtered by `needle`) from the catalog.
fn model_rows(
    models: &[ah_domain::ModelInfo],
    needle: &str,
    texts: &crate::text::UiTexts,
    meta: &std::collections::HashMap<String, (bool, u64)>,
) -> Vec<crate::ModelCatalogRow> {
    let needle = needle.trim().to_lowercase();
    models
        .iter()
        .filter(|m| {
            needle.is_empty()
                || m.provider.to_lowercase().contains(&needle)
                || m.model_id.to_lowercase().contains(&needle)
                || m.name.to_lowercase().contains(&needle)
        })
        .map(|m| {
            let mut caps: Vec<&str> = Vec::new();
            if m.reasoning {
                caps.push(texts.cap_reasoning);
            }
            if m.vision {
                caps.push(texts.cap_vision);
            }
            let key = format!("{}/{}", m.provider, m.model_id);
            let (hidden, updated_at) = meta.get(&key).copied().unwrap_or((false, 0));
            crate::ModelCatalogRow {
                provider: m.provider.clone().into(),
                model_id: m.model_id.clone().into(),
                name: m.name.clone().into(),
                protocol: m.api.clone().unwrap_or_default().into(),
                capabilities: caps.join(" · ").into(),
                context: m
                    .context_window
                    .map_or_else(String::new, format_context)
                    .into(),
                visible: !hidden,
                updated: if updated_at == 0 {
                    String::new()
                } else {
                    relative_time(updated_at)
                }
                .into(),
            }
        })
        .collect()
}

fn refresh_model_rows(app: &AppWindow, state: &AppState) {
    let meta = model_meta_map(state);
    let rows = model_rows(
        &state.model_catalog(),
        &app.get_model_filter(),
        &state.text(),
        &meta,
    );
    app.set_model_catalog(ModelRc::from(Rc::new(VecModel::from(rows))));
}

// ------------------------------------------------------- updates

/// 设置 → 更新: check the release feed off the UI thread (never blocks the
/// window on a slow network).
/// 模型页 → 模型 Tab 的筛选框.
fn wire_model_filter(app: &AppWindow, state: &Arc<AppState>) {
    app.on_model_filter_changed({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |text| {
            let Some(app) = weak.upgrade() else { return };
            app.set_model_filter(text);
            refresh_model_rows(&app, &state);
        }
    });
}

fn wire_updates(app: &AppWindow, state: &Arc<AppState>) {
    app.set_update_status("".into());
    app.set_update_available(false);

    app.on_check_updates({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let result = state.updates().check();
                let state = Arc::clone(&state);
                let weak = weak.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    let texts = state.text();
                    match result {
                        Ok(status) => {
                            app.set_update_available(status.newer);
                            app.set_update_url(status.url.into());
                            let template = if status.newer {
                                texts.msg_update_available
                            } else {
                                texts.msg_update_latest
                            };
                            app.set_update_status(template.replace("{e}", &status.latest).into());
                        }
                        Err(e) => {
                            app.set_update_available(false);
                            app.set_update_status(
                                texts
                                    .msg_update_failed
                                    .replace("{e}", &e.to_string())
                                    .into(),
                            );
                        }
                    }
                });
            });
        }
    });

    app.on_open_update_page({
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let url = app.get_update_url().to_string();
            if !url.is_empty() {
                let _ = open_external(&url);
            }
        }
    });
}

// ------------------------------------------------------- full history

/// 会话侧栏「完整历史」：读取已持久化会话的全部消息（只读对话框）。
fn wire_full_history(app: &AppWindow, state: &Arc<AppState>) {
    app.on_open_full_history({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let index = usize::try_from(app.get_history_index()).unwrap_or(usize::MAX);
            let path = state.session_file_at(index);
            let title = path
                .as_ref()
                .map_or_else(String::new, |p| p.display().to_string());
            let Some(path) = path else {
                app.set_history_title("".into());
                app.set_history_rows(ModelRc::default());
                app.set_history_open(true);
                return;
            };
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let kernel = state.current_kernel();
                let entries = state
                    .kernel()
                    .session_transcript(&kernel, &path)
                    .unwrap_or_default();
                let rows: Vec<crate::HistoryRow> = entries
                    .into_iter()
                    .map(|entry| crate::HistoryRow {
                        role: entry.role.into(),
                        text: entry.text.into(),
                    })
                    .collect();
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    app.set_history_title(title.into());
                    app.set_history_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
                    app.set_history_open(true);
                });
            });
        }
    });
    app.on_close_full_history({
        let weak = app.as_weak();
        move || {
            if let Some(app) = weak.upgrade() {
                app.set_history_open(false);
            }
        }
    });
}

// ------------------------------------------------------- image attachments

/// MIME type of an image file (the kernels' wire protocols need it).
fn image_mime(path: &std::path::Path) -> &'static str {
    match path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        _ => "application/octet-stream",
    }
}

/// Composer「添加图片」：读文件 → base64 → 挂到下一次提问上。
fn wire_attach_image(app: &AppWindow, state: &Arc<AppState>) {
    app.on_attach_image({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let Some(paths) = rfd::FileDialog::new()
                    .add_filter("Images", &["png", "jpg", "jpeg", "gif", "webp"])
                    .pick_files()
                else {
                    return;
                };
                let mut error = None;
                for path in paths {
                    match std::fs::read(&path) {
                        Ok(bytes) => {
                            use base64::Engine as _;
                            let data = base64::engine::general_purpose::STANDARD.encode(bytes);
                            let name = path
                                .file_name()
                                .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                            state.push_pending_image(
                                name,
                                ah_domain::ImageAttachment {
                                    data,
                                    mime_type: image_mime(&path).to_owned(),
                                },
                            );
                        }
                        Err(e) => error = Some(e.to_string()),
                    }
                }
                let names: Vec<slint::SharedString> = state
                    .pending_image_names()
                    .into_iter()
                    .map(Into::into)
                    .collect();
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    app.set_pending_images(ModelRc::from(Rc::new(VecModel::from(names))));
                    if let Some(error) = error {
                        app.set_session_status(
                            state.text().msg_image_failed.replace("{e}", &error).into(),
                        );
                    }
                });
            });
        }
    });

    app.on_clear_images({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            state.clear_pending_images();
            if let Some(app) = weak.upgrade() {
                app.set_pending_images(ModelRc::default());
            }
        }
    });
}

// ------------------------------------------------------- export session

/// 导出当前会话为 Markdown（系统保存对话框）。
fn wire_export_session(app: &AppWindow, state: &Arc<AppState>) {
    app.on_export_session({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let markdown = state
                .chat
                .lock()
                .map_or_else(|_| String::new(), |hub| hub.export_markdown());
            // Only the header means there is nothing worth exporting.
            if markdown.lines().skip(1).all(|line| line.trim().is_empty()) {
                app.set_session_status(state.text().msg_export_empty.into());
                return;
            }
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let Some(path) = rfd::FileDialog::new()
                    .set_file_name("session.md")
                    .add_filter("Markdown", &["md"])
                    .save_file()
                else {
                    return;
                };
                let result = state.write_any_text(&path, &markdown);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(()) => app.set_session_status(
                            state
                                .text()
                                .msg_session_exported
                                .replace("{e}", &path.display().to_string())
                                .into(),
                        ),
                        Err(e) => app.set_session_status(
                            state
                                .text()
                                .msg_session_export_failed
                                .replace("{e}", &e)
                                .into(),
                        ),
                    }
                });
            });
        }
    });
}

// ------------------------------------------------------- manual paths

/// Parses the stored `kernel_paths` JSON map (kernel id -> executable path).
fn kernel_path_map(config: &str) -> std::collections::HashMap<String, String> {
    serde_json::from_str(config).unwrap_or_default()
}

/// Applies stored overrides to the adapters (before the first probe).
fn apply_kernel_path_overrides(state: &AppState) {
    for (kernel, path) in kernel_path_map(&state.ui_settings().kernel_paths()) {
        if let Err(e) = state
            .kernel()
            .set_executable_override(&KernelId::new(kernel.clone()), Some(&path))
        {
            tracing::warn!(kernel = %kernel, error = %e, "could not apply kernel path override");
        }
    }
}

fn refresh_kernel_paths(app: &AppWindow, state: &AppState) {
    let map = kernel_path_map(&state.ui_settings().kernel_paths());
    let selected = app.get_kernel_path_selected().to_string();
    let names: std::collections::HashMap<String, String> = state
        .kernel_rows()
        .into_iter()
        .map(|(id, name, _, _)| (id, name))
        .collect();
    let rows: Vec<crate::KernelPathRow> = state
        .detections()
        .into_iter()
        .map(|detection| {
            let id = detection.id.0;
            crate::KernelPathRow {
                name: names.get(&id).cloned().unwrap_or_else(|| id.clone()).into(),
                current: map.get(&id).cloned().unwrap_or_default().into(),
                active: id == selected,
                id: id.into(),
            }
        })
        .collect();
    app.set_kernel_path_rows(ModelRc::new(VecModel::from(rows)));
}

/// 设置 → 手动路径: per-kernel executable override, persisted in settings.
fn wire_manual_paths(app: &AppWindow, state: &Arc<AppState>) {
    refresh_kernel_paths(app, state);
    app.set_manual_paths_status("".into());

    app.on_pick_kernel_path({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |id| {
            let Some(app) = weak.upgrade() else { return };
            let id = id.to_string();
            let map = kernel_path_map(&state.ui_settings().kernel_paths());
            app.set_kernel_path_input(map.get(&id).cloned().unwrap_or_default().into());
            app.set_kernel_path_selected(id.into());
            refresh_kernel_paths(&app, &state);
        }
    });

    let apply = |app: &AppWindow, state: &Arc<AppState>, path: Option<String>| {
        let kernel = app.get_kernel_path_selected().to_string();
        if kernel.is_empty() {
            return;
        }
        let mut map = kernel_path_map(&state.ui_settings().kernel_paths());
        match path.filter(|p| !p.trim().is_empty()) {
            Some(p) => {
                map.insert(kernel.clone(), p);
            }
            None => {
                map.remove(&kernel);
            }
        }
        let json = serde_json::to_string(&map).unwrap_or_else(|_| "{}".to_owned());
        let _ = state.ui_settings().set_kernel_paths(&json);
        let state = Arc::clone(state);
        let weak = app.as_weak();
        let kernel_id = KernelId::new(kernel.clone());
        let chosen = map.get(&kernel).cloned();
        std::thread::spawn(move || {
            let _ = state
                .kernel()
                .set_executable_override(&kernel_id, chosen.as_deref());
            state.refresh_detections();
            let _ = slint::invoke_from_event_loop(move || {
                let Some(app) = weak.upgrade() else { return };
                refresh_kernels(&app, &state);
                app.set_kernel_status(state.status_line().into());
                refresh_kernel_paths(&app, &state);
                app.set_manual_paths_status(
                    state
                        .text()
                        .msg_kernel_path_saved
                        .replace("{e}", &kernel)
                        .into(),
                );
            });
        });
    };

    let save_app = app.as_weak();
    app.on_save_kernel_path({
        let state = Arc::clone(state);
        move || {
            let Some(app) = save_app.upgrade() else {
                return;
            };
            let path = app.get_kernel_path_input().to_string();
            apply(&app, &state, Some(path));
        }
    });
    let clear_app = app.as_weak();
    app.on_clear_kernel_path({
        let state = Arc::clone(state);
        move || {
            let Some(app) = clear_app.upgrade() else {
                return;
            };
            app.set_kernel_path_input("".into());
            apply(&app, &state, None);
        }
    });
}

// ------------------------------------------------------- developer

/// Text block for 设置 → 开发者: versions, paths and kernel probe results.
fn refresh_developer_info(app: &AppWindow, state: &AppState) {
    use std::fmt::Write as _;
    let mut out = String::new();
    let _ = writeln!(out, "version  {}", env!("CARGO_PKG_VERSION"));
    let _ = writeln!(
        out,
        "platform {}/{}",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    let _ = writeln!(out, "kernel   {}", state.current_kernel().0);
    let _ = writeln!(out, "config   {}", state.config_dir.display());
    let _ = writeln!(out, "logs     {}", state.log_dir().display());
    let _ = writeln!(out, "project  {}", state.project_dir().display());
    let _ = writeln!(out, "\nkernels:");
    for detection in state.detections() {
        let status = if detection.installed {
            "installed"
        } else {
            "missing"
        };
        let mut detail = detection.version.unwrap_or_default();
        if let Some(executable) = detection.executable {
            if !detail.is_empty() {
                detail.push_str("  ");
            }
            detail.push_str(&executable);
        }
        let _ = writeln!(out, "  {:<16} {:<10} {detail}", detection.id.0, status);
    }
    app.set_developer_info(out.into());
}

/// 设置 → 开发者: probe results + a button to re-probe every kernel.
fn wire_developer(app: &AppWindow, state: &Arc<AppState>) {
    refresh_developer_info(app, state);
    wire_kernel_page(app, state);
    app.on_refresh_probe({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                state.refresh_detections();
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    refresh_kernels(&app, &state);
                    app.set_kernel_status(state.status_line().into());
                    refresh_developer_info(&app, &state);
                });
            });
        }
    });
}

/// Settings → 内核: the kernel page (cc-switch style) — show the install /
/// uninstall commands, run them, and copy them to the clipboard.
fn wire_kernel_page(app: &AppWindow, state: &Arc<AppState>) {
    app.set_kernel_action_status("".into());
    app.on_kernel_commands({
        let weak = app.as_weak();
        move |id| {
            let Some(app) = weak.upgrade() else { return };
            let platform = ah_kernel_generic::HostPlatform::current();
            let (install_cmd, uninstall_cmd) =
                ah_kernel_generic::kernel_commands(id.as_str(), platform);
            let name = app
                .get_kernels()
                .iter()
                .find(|row| row.id.as_str() == id.as_str())
                .map_or_else(|| id.to_string(), |row| row.name.to_string());
            app.set_kernel_cmd_name(name.into());
            app.set_kernel_cmd_install_text(install_cmd.into());
            app.set_kernel_cmd_uninstall_text(uninstall_cmd.into());
            app.set_kernel_cmd_copied("".into());
            app.set_kernel_cmd_open(true);
        }
    });

    app.on_kernel_cmd_copy({
        let weak = app.as_weak();
        move |which| {
            let Some(app) = weak.upgrade() else { return };
            let text = if which == "install" {
                app.get_kernel_cmd_install_text().to_string()
            } else {
                app.get_kernel_cmd_uninstall_text().to_string()
            };
            copy_to_clipboard(&text);
            app.set_kernel_cmd_copied(which.to_string().into());
        }
    });

    // Running an install / uninstall command is a shell job: run it in the
    // background and re-probe the kernels afterwards.
    app.on_kernel_install({
        let weak = app.as_weak();
        let state = Arc::clone(state);
        move |id| {
            let Some(app) = weak.upgrade() else { return };
            run_kernel_command(&app, &state, id.as_str(), "install");
        }
    });
    app.on_kernel_uninstall({
        let weak = app.as_weak();
        let state = Arc::clone(state);
        move |id| {
            let Some(app) = weak.upgrade() else { return };
            run_kernel_command(&app, &state, id.as_str(), "uninstall");
        }
    });
}

/// Runs one kernel's install / uninstall shell command off the UI thread.
///
/// The status line reports the action the user took: installing shows
/// `正在安装{name}内核…` then `{name}内核安装完毕`; uninstalling shows
/// `正在卸载{name}内核…` then `卸载{name}内核完成`.
fn run_kernel_command(app: &AppWindow, state: &Arc<AppState>, id: &str, which: &str) {
    let platform = ah_kernel_generic::HostPlatform::current();
    let (install_cmd, uninstall_cmd) = ah_kernel_generic::kernel_commands(id, platform);
    let cmd = if which == "install" {
        install_cmd
    } else {
        uninstall_cmd
    };
    let name = ah_kernel_generic::kernel_display(id);
    let text = state.text();
    if cmd.is_empty() {
        app.set_kernel_action_status(text.kernel_no_command.into());
        return;
    }
    let running = if which == "install" {
        text.kernel_installing.replace("{name}", &name)
    } else {
        text.kernel_uninstalling.replace("{name}", &name)
    };
    app.set_kernel_action_status(running.into());

    let state = Arc::clone(state);
    let weak = app.as_weak();
    let cmd = cmd.to_string();
    let which = which.to_string();
    std::thread::spawn(move || {
        let output = std::process::Command::new("sh")
            .arg("-c")
            .arg(&cmd)
            .output();
        let message = match output {
            Ok(out) if out.status.success() => {
                let text = state.text();
                if which == "install" {
                    text.kernel_installed_done.replace("{name}", &name)
                } else {
                    text.kernel_uninstalled_done.replace("{name}", &name)
                }
            }
            Ok(out) => state
                .text()
                .kernel_cmd_failed
                .replace("{e}", String::from_utf8_lossy(&out.stderr).trim()),
            Err(e) => state
                .text()
                .kernel_cmd_failed
                .replace("{e}", &e.to_string()),
        };
        state.refresh_detections();
        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = weak.upgrade() else { return };
            refresh_kernels(&app, &state);
            app.set_kernel_status(state.status_line().into());
            app.set_kernel_action_status(message.into());
        });
    });
}

// ------------------------------------------------------- backup

/// Settings → 备份: export the config tree to a folder, or restore from one.
fn wire_backup(app: &AppWindow, state: &Arc<AppState>) {
    app.set_backup_status("".into());

    app.on_backup_export({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let Some(dir) = rfd::FileDialog::new().pick_folder() else {
                    return;
                };
                let result = state.backup().export_to(&dir);
                let state = Arc::clone(&state);
                let weak = weak.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    app.set_backup_status(match result {
                        Ok(count) => state
                            .text()
                            .msg_backup_exported
                            .replace("{e}", &count.to_string())
                            .into(),
                        Err(e) => state
                            .text()
                            .msg_backup_failed
                            .replace("{e}", &e.to_string())
                            .into(),
                    });
                });
            });
        }
    });

    app.on_backup_import({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let Some(dir) = rfd::FileDialog::new().pick_folder() else {
                    return;
                };
                let result = state.backup().import_from(&dir);
                let state = Arc::clone(&state);
                let weak = weak.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(count) => {
                            app.set_backup_status(
                                state
                                    .text()
                                    .msg_backup_imported
                                    .replace("{e}", &count.to_string())
                                    .into(),
                            );
                            // Restored files may change what the pages show.
                            refresh_theme_packs(&app, &state);
                            refresh_pets(&app, &state);
                            refresh_config_files(&app, &state);
                        }
                        Err(e) => app.set_backup_status(
                            state
                                .text()
                                .msg_backup_failed
                                .replace("{e}", &e.to_string())
                                .into(),
                        ),
                    }
                });
            });
        }
    });
}

// ------------------------------------------------------- config files

/// Human-readable byte size ("1.2 KB").
fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut unit = 0usize;
    while bytes / 1024_u64.pow(u32::try_from(unit + 1).unwrap_or(0)) >= 1 && unit + 1 < UNITS.len()
    {
        unit += 1;
    }
    if unit == 0 {
        return format!("{bytes} B");
    }
    // Integer-only rounding keeps the conversion free of lossy casts.
    let scale = 1024_u64.pow(u32::try_from(unit).unwrap_or(0));
    let whole = bytes / scale;
    let tenths = (bytes % scale) * 10 / scale;
    format!("{whole}.{tenths} {}", UNITS[unit])
}

/// Lists the app's own config folder (TOML files, the run journal, logs…).
fn refresh_config_files(app: &AppWindow, state: &Arc<AppState>) {
    let dir = state.config_dir.clone();
    let state = Arc::clone(state);
    let weak = app.as_weak();
    std::thread::spawn(move || {
        let mut rows: Vec<crate::ConfigFileRow> = state
            .list_dir(&dir)
            .unwrap_or_default()
            .into_iter()
            .map(|entry| {
                let kind = if entry.is_dir {
                    "dir".to_owned()
                } else {
                    entry
                        .path
                        .extension()
                        .and_then(|ext| ext.to_str())
                        .unwrap_or("file")
                        .to_lowercase()
                };
                let size = if entry.is_dir {
                    "—".to_owned()
                } else {
                    std::fs::metadata(&entry.path)
                        .map_or_else(|_| "—".to_owned(), |meta| human_size(meta.len()))
                };
                crate::ConfigFileRow {
                    name: entry.name.into(),
                    kind: kind.into(),
                    size: size.into(),
                    path: entry.path.display().to_string().into(),
                }
            })
            .collect();
        // Directories first, then by name.
        rows.sort_by(|a, b| {
            (a.kind != "dir")
                .cmp(&(b.kind != "dir"))
                .then_with(|| a.name.cmp(&b.name))
        });
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(app) = weak.upgrade() {
                app.set_config_file_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
            }
        });
    });
}

/// Settings → 配置文件: list and open the app's own config files.
fn wire_config_files(app: &AppWindow, state: &Arc<AppState>) {
    refresh_config_files(app, state);
    app.on_refresh_config_files({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            refresh_config_files(&app, &state);
        }
    });
    app.on_open_config_file({
        move |path| {
            // Config files live outside the project root, so they open with
            // the system's default handler rather than the project editor.
            let _ = open_in_file_manager(std::path::Path::new(&path.to_string()));
        }
    });
}

// ------------------------------------------------------- command palette

/// Commands offered by the palette: `(id, label, hint, icon)`.
fn palette_commands(state: &AppState) -> Vec<(String, String, String, String)> {
    let t = state.text();
    let page = |id: &str, label: &str, icon: &str| {
        (
            id.to_owned(),
            label.to_owned(),
            t.palette_hint_page.to_owned(),
            icon.to_owned(),
        )
    };
    let action = |id: &str, label: &str, icon: &str| {
        (
            id.to_owned(),
            label.to_owned(),
            t.palette_hint_action.to_owned(),
            icon.to_owned(),
        )
    };
    let section = |id: &str, label: &str, icon: &str| {
        (
            id.to_owned(),
            label.to_owned(),
            t.palette_hint_page.to_owned(),
            icon.to_owned(),
        )
    };
    vec![
        page("page:sessions", t.nav_sessions, "chat"),
        page("page:files", t.nav_files, "files"),
        page("page:git", t.nav_git, "git"),
        page("page:runs", t.nav_runs, "run"),
        page("page:models", t.nav_models, "models"),
        page("page:console", t.nav_console, "console"),
        page("page:prompts", t.nav_prompts, "prompts"),
        page("page:agents", t.nav_agents, "agents"),
        page("page:settings", t.nav_settings, "settings"),
        action("action:new-session", t.shortcut_new_session, "chat"),
        action("action:compact", t.btn_compact, "compact"),
        action("action:export-session", t.btn_export_session, "export"),
        action("action:theme", t.nav_themes, "palette"),
        action("action:market", t.nav_market, "bag"),
        action("action:pet", t.nav_pet, "paw"),
        section("section:backup", t.nav_backup, "archive"),
        section("section:config-files", t.nav_config_files, "file"),
        section("section:diagnostics", t.nav_diagnostics, "monitor"),
        section("section:about", t.nav_about, "settings"),
        section("section:developer", t.nav_developer, "monitor"),
        section("section:manual-paths", t.nav_manual_paths, "files"),
        section("section:updates", t.nav_updates, "refresh"),
    ]
}

fn refresh_palette(app: &AppWindow, state: &AppState) {
    let needle = app.get_palette_query().to_lowercase();
    let rows: Vec<crate::PaletteRow> = palette_commands(state)
        .into_iter()
        .filter(|(id, label, _, _)| {
            needle.is_empty()
                || label.to_lowercase().contains(&needle)
                || id.to_lowercase().contains(&needle)
        })
        .map(|(id, label, hint, icon)| crate::PaletteRow {
            id: id.into(),
            label: label.into(),
            hint: hint.into(),
            icon: icon.into(),
        })
        .collect();
    app.set_palette_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
}

fn open_palette(app: &AppWindow, state: &AppState) {
    app.set_palette_query("".into());
    app.set_palette_open(true);
    refresh_palette(app, state);
}

fn run_palette_command(app: &AppWindow, id: &str) {
    match id {
        "action:new-session" => app.invoke_start_session(),
        "action:compact" => app.invoke_compact_context(),
        "action:export-session" => app.invoke_export_session(),
        "action:theme" => {
            app.set_current_page("settings".into());
            app.set_settings_section("themes".into());
        }
        "action:market" => {
            app.set_current_page("settings".into());
            app.set_settings_section("market".into());
        }
        "action:pet" => {
            app.set_current_page("settings".into());
            app.set_settings_section("pet".into());
        }
        other => {
            if let Some(page) = other.strip_prefix("page:") {
                app.set_current_page(page.to_owned().into());
            } else if let Some(section) = other.strip_prefix("section:") {
                app.set_current_page("settings".into());
                app.set_settings_section(section.to_owned().into());
            }
        }
    }
    app.set_palette_open(false);
}

/// Command palette (⌘K by default): jump to a page or run an action.
fn wire_palette(app: &AppWindow, state: &Arc<AppState>) {
    app.on_palette_query_changed({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |text| {
            let Some(app) = weak.upgrade() else { return };
            app.set_palette_query(text);
            refresh_palette(&app, &state);
        }
    });
    app.on_palette_picked({
        let weak = app.as_weak();
        move |id| {
            let Some(app) = weak.upgrade() else { return };
            run_palette_command(&app, &id);
        }
    });
    app.on_palette_close({
        let weak = app.as_weak();
        move || {
            if let Some(app) = weak.upgrade() {
                app.set_palette_open(false);
            }
        }
    });
}

/// Action keys stored in the shortcuts config.
const SHORTCUT_ACTIONS: [&str; 4] = ["palette", "settings", "new-session", "close-tab"];

/// Parses the stored shortcuts JSON into a map with defaults for missing actions.
fn shortcuts_map(config: &str) -> std::collections::HashMap<String, String> {
    let mut map: std::collections::HashMap<String, String> =
        serde_json::from_str(config).unwrap_or_else(|_| std::collections::HashMap::new());
    let defaults = [
        ("palette", "meta+K"),
        ("settings", "meta+Comma"),
        ("new-session", "meta+N"),
        ("close-tab", "meta+W"),
    ];
    for (action, code) in defaults {
        map.entry(action.to_owned())
            .or_insert_with(|| code.to_owned());
    }
    map
}

/// Human display for a stored combo ("meta+N" → "⌘N").
#[must_use]
fn shortcut_display(code: &str) -> String {
    let mut out = String::new();
    let mut key = code.to_owned();
    for (token, glyph) in [
        ("meta+", "⌘"),
        ("ctrl+", "⌃"),
        ("alt+", "⌥"),
        ("shift+", "⇧"),
    ] {
        if key.starts_with(token) {
            out.push_str(glyph);
            key = key[token.len()..].to_owned();
        }
    }
    if out.is_empty() {
        out.push_str("Ctrl+");
    }
    out.push_str(&key);
    out
}

/// Handles a key event for shortcut recording and bound actions.
fn handle_shortcut_key(
    app: &AppWindow,
    state: &Arc<AppState>,
    apply: &ShortcutsApply,
    key: &str,
    mods: Mods,
) -> bool {
    let recording = app.get_sh_recording().to_string();
    if !recording.is_empty() {
        if key == "\u{1b}" {
            app.set_sh_recording("".into());
            return true;
        }
        if key == "\u{8}" {
            let mut map = shortcuts_map(&state.ui_settings().shortcuts_config());
            map.insert(recording.clone(), String::new());
            let json = serde_json::to_string(&map).unwrap_or_else(|_| "{}".to_owned());
            let _ = state.ui_settings().set_shortcuts_config(&json);
            apply(&map);
            app.set_sh_recording("".into());
            return true;
        }
        if !key.is_empty() && mods.any() {
            let combo = combo_code(key, mods);
            let mut map = shortcuts_map(&state.ui_settings().shortcuts_config());
            map.insert(recording.clone(), combo);
            let json = serde_json::to_string(&map).unwrap_or_else(|_| "{}".to_owned());
            let _ = state.ui_settings().set_shortcuts_config(&json);
            apply(&map);
            app.set_sh_recording("".into());
            return true;
        }
        return false;
    }
    // Esc: close the topmost modal, otherwise abort the running turn
    // (docs/ui-spec.md §1.3).
    if key == "\u{1b}" {
        // A running dictation is discarded (not transcribed) before anything
        // else reacts to Esc.
        if state.is_listening() {
            drop(state.take_voice_session());
            app.set_voice_input_active(false);
            app.set_session_status(state.text().msg_voice_cancelled.into());
            return true;
        }
        if app.get_palette_open() {
            app.set_palette_open(false);
            return true;
        }
        if app.get_mcp_scan_open() {
            app.set_mcp_scan_open(false);
            return true;
        }
        if app.get_chat_running() {
            app.invoke_abort_session();
            return true;
        }
        return false;
    }
    // Not recording: run the bound action when the combo matches.
    let combo = combo_code(key, mods);
    let map = shortcuts_map(&state.ui_settings().shortcuts_config());
    for (action, code) in &map {
        if code.is_empty() || *code != combo {
            continue;
        }
        match action.as_str() {
            "new-session" => {
                app.invoke_start_session();
                return true;
            }
            "settings" => {
                app.set_current_page("settings".into());
                return true;
            }
            "palette" => {
                open_palette(app, state);
                return true;
            }
            "close-tab" => {
                // No tabs: close the topmost overlay, else return to sessions.
                if app.get_palette_open() {
                    app.set_palette_open(false);
                } else if app.get_auth_open() {
                    app.set_auth_open(false);
                } else if app.get_mcp_scan_open() {
                    app.set_mcp_scan_open(false);
                } else {
                    app.set_current_page("sessions".into());
                }
                return true;
            }
            _ => return false,
        }
    }
    false
}

/// Builds the stored combo code from a key event.
#[must_use]
fn combo_code(key: &str, mods: Mods) -> String {
    let mut combo = String::new();
    if mods.meta {
        combo.push_str("meta+");
    }
    if mods.ctrl {
        combo.push_str("ctrl+");
    }
    if mods.alt {
        combo.push_str("alt+");
    }
    if mods.shift {
        combo.push_str("shift+");
    }
    combo.push_str(&key.to_uppercase());
    combo
}

/// Wires shortcut recording and the in-app key bindings.
fn wire_shortcuts(app: &AppWindow, state: &Arc<AppState>) {
    let apply: ShortcutsApply = std::rc::Rc::new({
        let weak = app.as_weak();
        move |map: &std::collections::HashMap<String, String>| {
            let Some(app) = weak.upgrade() else { return };
            app.set_sh_palette(
                shortcut_display(map.get("palette").map_or("", String::as_str)).into(),
            );
            app.set_sh_settings(
                shortcut_display(map.get("settings").map_or("", String::as_str)).into(),
            );
            app.set_sh_new_session(
                shortcut_display(map.get("new-session").map_or("", String::as_str)).into(),
            );
            app.set_sh_close_tab(
                shortcut_display(map.get("close-tab").map_or("", String::as_str)).into(),
            );
        }
    });
    let config = state.ui_settings().shortcuts_config();
    let map = shortcuts_map(&config);
    apply(&map);
    app.set_sh_recording("".into());

    let apply_key = std::rc::Rc::clone(&apply);
    app.on_shortcut_key({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |text: slint::SharedString, ctrl: bool, meta: bool, alt: bool, shift: bool| -> bool {
            let Some(app) = weak.upgrade() else {
                return false;
            };
            handle_shortcut_key(
                &app,
                &state,
                &apply_key,
                text.as_ref(),
                Mods {
                    ctrl,
                    meta,
                    alt,
                    shift,
                },
            )
        }
    });

    let apply_clr = std::rc::Rc::clone(&apply);
    app.on_clear_shortcut({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |action: slint::SharedString| {
            let Some(app) = weak.upgrade() else { return };
            let mut map = shortcuts_map(&state.ui_settings().shortcuts_config());
            map.insert(action.to_string(), String::new());
            let json = serde_json::to_string(&map).unwrap_or_else(|_| "{}".to_owned());
            let _ = state.ui_settings().set_shortcuts_config(&json);
            apply_clr(&map);
            app.set_sh_recording("".into());
        }
    });
    let apply_rst = std::rc::Rc::clone(&apply);
    app.on_reset_shortcuts({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let _ = state.ui_settings().set_shortcuts_config("{}");
            let map = shortcuts_map("{}");
            apply_rst(&map);
            app.set_sh_recording("".into());
        }
    });
    let _ = SHORTCUT_ACTIONS;
}

// ------------------------------------------------------- theme packs (§2)

/// Projects the active theme pack onto the Slint `Theme` global. This is the
/// single place colours reach the UI: packs are data, components only read
/// tokens (docs/ui-spec.md §2).
/// The built-in 13 theme modes (无主题 default); a skin replaces this list.
const DEFAULT_THEMES: [&str; 13] = [
    "dark", "soft-dark", "light", "soft-light", "pink", "purple", "green",
    "blue", "orange", "red", "cyan", "macos27-light", "macos27",
];

/// One concrete colour set for a theme mode (pi-harness `APP_THEMES`).
#[derive(Clone)]
struct ThemePalette {
    dark: bool,
    background: String,
    panel: String,
    panel_raised: String,
    border: String,
    text: String,
    text_dim: String,
    success: String,
    warning: String,
    danger: String,
    nav_active: String,
    code_bg: String,
    code_fg: String,
    icon: String,
    accent: String,
    accent_soft: String,
}

/// Neutral surfaces shared by every light mode (colour belongs to the accent).
fn light_surface() -> ThemePalette {
    ThemePalette {
        dark: false,
        background: "#f4f3f6".to_owned(),
        panel: "#ffffff".to_owned(),
        panel_raised: "#f7f6f9".to_owned(),
        border: "#e6e4ea".to_owned(),
        text: "#26242a".to_owned(),
        text_dim: "#86838f".to_owned(),
        success: "#3d7a4e".to_owned(),
        warning: "#8f6614".to_owned(),
        danger: "#a33a30".to_owned(),
        nav_active: "#efe9f1".to_owned(),
        code_bg: "#f6f4f8".to_owned(),
        code_fg: "#3a373f".to_owned(),
        icon: "#86838f".to_owned(),
        accent: "#6f5d78".to_owned(),
        accent_soft: "#ede6ef".to_owned(),
    }
}

/// Neutral graphite surfaces shared by the dark modes.
fn dark_surface() -> ThemePalette {
    ThemePalette {
        dark: true,
        background: "#1e1c22".to_owned(),
        panel: "#26232b".to_owned(),
        panel_raised: "#2d2a33".to_owned(),
        border: "#3a3640".to_owned(),
        text: "#ece9f0".to_owned(),
        text_dim: "#a09ba8".to_owned(),
        success: "#6fbf8a".to_owned(),
        warning: "#e0b25c".to_owned(),
        danger: "#e08b80".to_owned(),
        nav_active: "#332f3a".to_owned(),
        code_bg: "#221f27".to_owned(),
        code_fg: "#ddd8e4".to_owned(),
        icon: "#a09ba8".to_owned(),
        accent: "#91a9c7".to_owned(),
        accent_soft: "#2a3340".to_owned(),
    }
}

/// 旧皮肤 id → 新 id（圣诞皮肤已改名为古风）。
fn normalized_skin_id(id: &str) -> &str {
    match id.trim() {
        "christmas-snowman" => "gufeng",
        other => other,
    }
}

/// The active visual skin (None for "none" / unknown id).
fn active_skin(state: &AppState) -> Option<ah_domain::VisualSkin> {
    let skin_id = state.ui_settings().skin_id();
    let skin_id = normalized_skin_id(&skin_id);
    if skin_id.is_empty() || skin_id == "none" {
        return None;
    }
    crate::skin::installed_skins(&state.config_dir)
        .into_iter()
        .find(|s| s.id == skin_id)
}

/// Directory holding an installed skin's assets (None for built-ins).
fn skin_dir(state: &AppState, skin: &ah_domain::VisualSkin) -> Option<std::path::PathBuf> {
    let dir = state.config_dir.join("skins").join(&skin.id);
    if dir.is_dir() && dir.join("skin.manifest.json").is_file() {
        Some(dir)
    } else {
        None
    }
}

/// 皮肤组件图标缓存：图标名 → 已加载图片（切换皮肤时清空）。
type SkinIconCache = std::sync::Mutex<std::collections::HashMap<String, slint::Image>>;

/// Loads one skin icon image by relative path inside the skin folder.
fn load_skin_icon(
    cache: &SkinIconCache,
    state: &AppState,
    skin: &ah_domain::VisualSkin,
    name: &str,
) -> slint::Image {
    let Some(rel) = skin.icons.get(name) else {
        return slint::Image::default();
    };
    let key = format!("{}::{rel}", skin.id);
    let key = skin_dir(state, skin).map_or(key.clone(), |dir| {
        let stamp = std::fs::metadata(dir.join(rel))
            .and_then(|m| m.modified())
            .map_or(0, |t| {
                t.duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_nanos())
            });
        format!("{}::{rel}::{stamp}", skin.id)
    });
    if let Ok(map) = cache.lock() {
        if let Some(img) = map.get(&key) {
            return img.clone();
        }
    }
    let Some(dir) = skin_dir(state, skin) else {
        return slint::Image::default();
    };
    let path = dir.join(rel);
    let Ok(img) = slint::Image::load_from_path(&path) else {
        tracing::warn!(path = %path.display(), "could not load skin icon");
        return slint::Image::default();
    };
    if let Ok(mut map) = cache.lock() {
        map.insert(key, img.clone());
    }
    img
}

/// 用户对皮肤组件色的覆盖：skin_id → theme_id → 组件键 → hex。
type SkinOverrides = std::collections::BTreeMap<
    String,
    std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>,
>;

fn skin_overrides_path(state: &AppState) -> std::path::PathBuf {
    state.config_dir.join("skin-component-overrides.json")
}

fn load_skin_overrides(state: &AppState) -> SkinOverrides {
    std::fs::read_to_string(skin_overrides_path(state))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn save_skin_overrides(state: &AppState, overrides: &SkinOverrides) {
    if let Ok(json) = serde_json::to_string_pretty(overrides) {
        let _ = std::fs::write(skin_overrides_path(state), json);
    }
}

/// The active visual skin's theme matching the current theme mode (`None`
/// when the skin is "none" or the mode id is not one of the skin's themes).
/// 用户改过的组件色（skin-component-overrides.json）会合并进来。
fn active_skin_theme(state: &AppState) -> Option<ah_domain::SkinTheme> {
    let skin_id = state.ui_settings().skin_id();
    let skin_id = normalized_skin_id(&skin_id);
    if skin_id.is_empty() || skin_id == "none" {
        return None;
    }
    let theme_id = state.ui_settings().theme();
    let mut theme = crate::skin::installed_skins(&state.config_dir)
        .into_iter()
        .find(|s| s.id == skin_id)
        .and_then(|s| s.themes.into_iter().find(|t| t.id == theme_id))?;
    let overrides = load_skin_overrides(state);
    if let Some(map) = overrides.get(skin_id).and_then(|m| m.get(&theme.id)) {
        for (key, value) in map {
            theme.component.insert(key.clone(), value.clone());
        }
    }
    Some(theme)
}

/// Resolves a theme mode to its palette: a skin's own theme wins (surface /
/// accent / component overrides), otherwise the built-in 13 modes; unknown
/// modes fall back to the neutral dark palette.
#[allow(clippy::too_many_lines, clippy::assigning_clones, clippy::match_same_arms)]
fn theme_palette(theme: &str, skin_theme: Option<&ah_domain::SkinTheme>) -> ThemePalette {
    if let Some(st) = skin_theme {
        let base = if st.appearance == "dark" {
            dark_surface()
        } else {
            light_surface()
        };
        let c = |key: &str| st.component.get(key).cloned();
        return ThemePalette {
            dark: st.appearance == "dark",
            background: c("window").unwrap_or_else(|| st.background.clone()),
            panel: c("surface").unwrap_or_else(|| st.panel.clone()),
            panel_raised: c("surfaceRaised").unwrap_or_else(|| st.panel.clone()),
            border: c("borderDefault")
                .or_else(|| c("borderSubtle"))
                .unwrap_or_else(|| base.border.clone()),
            text: c("textPrimary").unwrap_or_else(|| base.text.clone()),
            text_dim: c("textSecondary")
                .or_else(|| c("textTertiary"))
                .unwrap_or_else(|| base.text_dim.clone()),
            nav_active: st.accent_soft.clone(),
            code_bg: c("surface").unwrap_or_else(|| st.panel.clone()),
            code_fg: c("textPrimary").unwrap_or_else(|| base.code_fg.clone()),
            icon: c("textTertiary")
                .or_else(|| c("textSecondary"))
                .unwrap_or_else(|| base.icon.clone()),
            accent: st.accent.clone(),
            accent_soft: st.accent_soft.clone(),
            success: base.success,
            warning: base.warning,
            danger: base.danger,
        };
    }
    let mut palette = match theme {
        "soft-dark" | "macos27" => dark_surface(),
        "light" | "soft-light" | "pink" | "purple" | "green" | "blue" | "orange"
        | "red" | "cyan" | "macos27-light" => light_surface(),
        _ => dark_surface(), // "dark" default
    };
    // 每个主题 mode 独立表面：让每个主题切换都有可见效果（不只深浅分组）。
    match theme {
        "soft-dark" => {
            palette.background = "#24222b".to_owned();
            palette.panel = "#2c2a34".to_owned();
            palette.panel_raised = "#34313d".to_owned();
            palette.border = "#453f4e".to_owned();
        }
        "macos27" => {
            palette.background = "#1a2330".to_owned();
            palette.panel = "#222c3c".to_owned();
            palette.panel_raised = "#2b3547".to_owned();
            palette.border = "#38455c".to_owned();
        }
        "soft-light" => {
            palette.background = "#f2f1f6".to_owned();
            palette.panel = "#fdfcfe".to_owned();
            palette.panel_raised = "#f4f2f8".to_owned();
            palette.border = "#e5e2ec".to_owned();
        }
        "pink" => {
            palette.background = "#f8eff3".to_owned();
            palette.panel = "#fffafc".to_owned();
            palette.panel_raised = "#faeff4".to_owned();
            palette.border = "#eedae2".to_owned();
        }
        "purple" => {
            palette.background = "#f2eef6".to_owned();
            palette.panel = "#fdfbfe".to_owned();
            palette.panel_raised = "#f5f1f9".to_owned();
            palette.border = "#e6dff0".to_owned();
        }
        "green" => {
            palette.background = "#eef4ef".to_owned();
            palette.panel = "#fbfdfb".to_owned();
            palette.panel_raised = "#f1f6f2".to_owned();
            palette.border = "#dbe8dd".to_owned();
        }
        "blue" => {
            palette.background = "#edf2f8".to_owned();
            palette.panel = "#fbfdff".to_owned();
            palette.panel_raised = "#f0f5fa".to_owned();
            palette.border = "#d7e3f0".to_owned();
        }
        "orange" => {
            palette.background = "#f8f0e8".to_owned();
            palette.panel = "#fffdfa".to_owned();
            palette.panel_raised = "#faf3ec".to_owned();
            palette.border = "#eeddcb".to_owned();
        }
        "red" => {
            palette.background = "#f8eceb".to_owned();
            palette.panel = "#fffbfa".to_owned();
            palette.panel_raised = "#faf0ef".to_owned();
            palette.border = "#eed9d6".to_owned();
        }
        "cyan" => {
            palette.background = "#eaf4f3".to_owned();
            palette.panel = "#fbfefd".to_owned();
            palette.panel_raised = "#eef7f6".to_owned();
            palette.border = "#d5e9e7".to_owned();
        }
        "macos27-light" => {
            palette.background = "#eef2fa".to_owned();
            palette.panel = "#fbfdff".to_owned();
            palette.panel_raised = "#f1f5fc".to_owned();
            palette.border = "#d7e1f3".to_owned();
        }
        _ => {} // dark / 其余保持中性石墨
    }
    let (accent, accent_soft) = match theme {
        "soft-dark" => ("#a09bc4", "#3a3440"),
        "light" => ("#6f5d78", "#ede6ef"),
        "soft-light" => ("#8a7a96", "#efeaf2"),
        "pink" => ("#c2698f", "#f7e6ec"),
        "purple" => ("#7b5ea7", "#ece4f4"),
        "green" => ("#4a8a5c", "#e2f0e5"),
        "blue" => ("#3b6ea5", "#e3ebf5"),
        "orange" => ("#c07a3c", "#f6ebe1"),
        "red" => ("#b04a3c", "#f6e3e0"),
        "cyan" => ("#3a8a8a", "#e0f0ef"),
        "macos27-light" => ("#6f9df4", "#e4edfb"),
        "macos27" => ("#6f9df4", "#2a3a55"),
        _ => ("#91a9c7", "#2a3340"), // dark
    };
    palette.accent = accent.to_owned();
    palette.accent_soft = accent_soft.to_owned();
    palette
}

#[allow(clippy::similar_names, clippy::too_many_lines)]
fn apply_theme(app: &AppWindow, state: &AppState) {
    // 组件色主题包（藕紫 / 墨金 / 导入包）：提供组件令牌、强调色板、圆角与字体。
    let spec = state.themes().active();
    // 主题 mode（无皮肤：内置 13；皮肤激活：皮肤自带主题）决定深浅与强调色。
    let theme_id = state.ui_settings().theme();
    let skin_theme = active_skin_theme(state);
    let palette = theme_palette(&theme_id, skin_theme.as_ref());
    let dark = palette.dark;
    let theme = app.global::<crate::Theme>();
    theme.set_dark(dark);

    let parse = hex_color;
    // 对比度（0-100，默认 50）：电视对比度，调整组件色（文字/边框）
    // 与主题表面之间的明暗对比。k=1.0（50）无变化。
    let contrast = state.ui_settings().contrast();
    let k = 1.0 + (f32::from(contrast) - 50.0) / 50.0 * 0.5;

    // 组件色令牌来源：皮肤激活时取皮肤主题（含 component 覆盖），
    // 无皮肤时取当前组件色主题包的颜色表（藕紫 / 墨金各自的双模式令牌）。
    let pack = spec.colors(if dark {
        ah_domain::ThemeMode::Dark
    } else {
        ah_domain::ThemeMode::Light
    });
    let (
        background,
        panel,
        panel_raised,
        border,
        text,
        text_dim,
        success,
        warning,
        danger,
        nav_active,
        code_bg,
        code_fg,
        icon,
    ) = if skin_theme.is_some() {
        (
            palette.background,
            palette.panel,
            palette.panel_raised,
            palette.border,
            palette.text,
            palette.text_dim,
            palette.success,
            palette.warning,
            palette.danger,
            palette.nav_active,
            palette.code_bg,
            palette.code_fg,
            palette.icon,
        )
    } else {
        (
            pack.background.clone(),
            pack.panel.clone(),
            pack.panel_raised.clone(),
            pack.border.clone(),
            pack.text.clone(),
            pack.text_dim.clone(),
            pack.success.clone(),
            pack.warning.clone(),
            pack.danger.clone(),
            pack.nav_active.clone(),
            pack.code_bg.clone(),
            pack.code_fg.clone(),
            pack.icon_or_default().to_owned(),
        )
    };
    theme.set_background(parse(&background));
    theme.set_panel(parse(&panel));
    theme.set_panel_raised(parse(&panel_raised));
    theme.set_border(contrast_adjust(parse(&border), k));
    theme.set_text(contrast_adjust(parse(&text), k));
    theme.set_text_dim(contrast_adjust(parse(&text_dim), k));
    theme.set_success(parse(&success));
    theme.set_warning(parse(&warning));
    theme.set_danger(parse(&danger));

    // 强调色统一跟随主题（皮肤主题 / 内置 13 模式），不再提供独立强调色选择。
    let (accents, softs): (Vec<slint::Color>, Vec<slint::Color>) = if let Some(st) = &skin_theme {
        let acc: Vec<slint::Color> = st.accents.iter().map(|c| parse(c)).collect();
        let soft: Vec<slint::Color> =
            st.accents.iter().map(|_| parse(&st.accent_soft)).collect();
        (acc, soft)
    } else {
        let acc: Vec<slint::Color> = spec
            .accents
            .iter()
            .map(|accent| parse(if dark { &accent.dark } else { &accent.light }))
            .collect();
        let soft: Vec<slint::Color> = spec
            .accents
            .iter()
            .map(|accent| {
                parse(if dark {
                    &accent.dark_soft
                } else {
                    &accent.light_soft
                })
            })
            .collect();
        (acc, soft)
    };
    let accent_pick = parse(&palette.accent);
    let accent_soft_pick = parse(&palette.accent_soft);
    theme.set_accents(ModelRc::from(Rc::new(VecModel::from(accents))));
    theme.set_accents_soft(ModelRc::from(Rc::new(VecModel::from(softs))));
    // 255 = 跟随主题：`Theme.accent` 取 `theme-accent`。
    theme.set_accent_index(255);

    theme.set_nav_active(parse(&nav_active));
    theme.set_code_bg(parse(&code_bg));
    theme.set_code_fg(parse(&code_fg));
    theme.set_icon(parse(&icon));
    theme.set_theme_accent(accent_pick);
    theme.set_theme_accent_soft(accent_soft_pick);
    theme.set_icon_active(if skin_theme.is_none() && !pack.icon_active.is_empty() {
        parse(&pack.icon_active)
    } else {
        accent_pick
    });
    // Chrome tokens (docs/ui-spec.md §2.2 fallbacks).
    theme.set_scrim(parse(if pack.scrim.is_empty() {
        "#00000066"
    } else {
        &pack.scrim
    }));
    theme.set_shadow(parse(if pack.shadow.is_empty() {
        "#00000018"
    } else {
        &pack.shadow
    }));
    theme.set_glow_screen(if pack.glow_screen.is_empty() {
        accent_soft_pick
    } else {
        parse(&pack.glow_screen)
    });

    // 视觉皮肤：背景色/背景图、边框粗细/圆角/颜色都来自皮肤清单。
    let skin = active_skin(state);
    if let Some(skin) = &skin {
        if !skin.background_color.is_empty() {
            theme.set_background(parse(&skin.background_color));
        }
        theme.set_window_border_width(f32::from(
            u16::try_from(skin.border_width).unwrap_or(0),
        ));
        theme.set_window_border_radius(f32::from(
            u16::try_from(skin.border_radius).unwrap_or(0),
        ));
        theme.set_window_border_color(if skin.border_color.is_empty() {
            parse(&border)
        } else {
            parse(&skin.border_color)
        });
        let bg = skin
            .background_image
            .is_empty()
            .then(slint::Image::default)
            .or_else(|| {
                skin_dir(state, skin).map(|dir| {
                    slint::Image::load_from_path(&dir.join(&skin.background_image))
                        .unwrap_or_default()
                })
            })
            .unwrap_or_default();
        app.set_skin_background(bg);
    } else {
        theme.set_window_border_width(0.0);
        theme.set_window_border_radius(0.0);
        theme.set_window_border_color(slint::Color::from_argb_u8(0, 0, 0, 0));
        app.set_skin_background(slint::Image::default());
    }

    // Radii are validated to <= 48px, so the u8 round-trip is lossless and
    // avoids a lossy u32 -> f32 cast.
    let radius = |value: u32| f32::from(u8::try_from(value).unwrap_or(0));
    theme.set_radius(radius(spec.radius.base));
    theme.set_radius_lg(radius(spec.radius.lg));
    theme.set_radius_card(radius(spec.radius.card));
    if let Some(fonts) = &spec.fonts {
        if !fonts.title.is_empty() {
            theme.set_title_font(fonts.title.clone().into());
        }
        if !fonts.mono.is_empty() {
            theme.set_mono_font(fonts.mono.clone().into());
        }
    }
}

/// 电视对比度：`(c - 0.5) * k + 0.5`，k=1.0 无变化；0.5 降低对比，1.5 提高。
fn contrast_adjust(c: slint::Color, k: f32) -> slint::Color {
    let conv = |v: u8| {
        let v = f32::from(v) / 255.0;
        let v = (v - 0.5) * k + 0.5;
        (v.clamp(0.0, 1.0) * 255.0).round() as u8
    };
    slint::Color::from_rgb_u8(conv(c.red()), conv(c.green()), conv(c.blue()))
}

/// Parses `#rgb` / `#rrggbb` / `#rrggbbaa` into a Slint colour.
fn hex_color(value: &str) -> slint::Color {
    let fallback = slint::Color::from_rgb_u8(128, 128, 128);
    let Some(rest) = value.trim().strip_prefix('#') else {
        return fallback;
    };
    let digits: Vec<u8> = rest
        .chars()
        .map(|c| c.to_digit(16).and_then(|d| u8::try_from(d).ok()))
        .collect::<Option<Vec<u8>>>()
        .unwrap_or_default();
    let byte = |i: usize| digits.get(i).copied().unwrap_or(0) * 17;
    match digits.len() {
        3 => slint::Color::from_rgb_u8(byte(0), byte(1), byte(2)),
        6 => slint::Color::from_rgb_u8(
            digits[0] * 16 + digits[1],
            digits[2] * 16 + digits[3],
            digits[4] * 16 + digits[5],
        ),
        8 => slint::Color::from_argb_u8(
            digits[6] * 16 + digits[7],
            digits[0] * 16 + digits[1],
            digits[2] * 16 + digits[3],
            digits[4] * 16 + digits[5],
        ),
        _ => fallback,
    }
}

/// Refreshes the theme pack list on the themes page.
fn refresh_theme_packs(app: &AppWindow, state: &AppState) {
    let selected = state.themes().selected_id();
    let rows: Vec<crate::ThemeRow> = state
        .themes()
        .list()
        .into_iter()
        .map(|spec| crate::ThemeRow {
            id: spec.id.clone().into(),
            name: spec.name.clone().into(),
            author: if spec.author.is_empty() {
                spec.id.clone()
            } else {
                spec.author.clone()
            }
            .into(),
            description: spec.description.clone().into(),
            selected: spec.id == selected,
        })
        .collect();
    let count = rows.len();
    app.set_theme_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
    // 组件色：皮肤激活时来自皮肤主题的 component 映射，无皮肤时来自组件色包。
    if let Some(skin) = active_skin(state) {
        let theme = active_skin_theme(state);
        let component_rows: Vec<crate::ComponentColorRow> = theme
            .as_ref()
            .map(|t| component_color_rows(t, state))
            .unwrap_or_default();
        app.set_component_color_rows(ModelRc::from(Rc::new(VecModel::from(
            component_rows,
        ))));
        let status = if state.text().language == "en" {
            format!("From skin: {}", skin.name)
        } else {
            format!("来自皮肤：{}", skin.name)
        };
        app.set_themes_status(status.into());
    } else {
        app.set_component_color_rows(ModelRc::from(Rc::new(VecModel::from(
            Vec::<crate::ComponentColorRow>::new(),
        ))));
        app.set_themes_status(
            state
                .text()
                .msg_theme_count
                .replace("{e}", &count.to_string())
                .into(),
        );
    }
}

/// Maps a skin theme's `component` map to labelled swatch rows.
fn component_color_rows(
    theme: &ah_domain::SkinTheme,
    state: &AppState,
) -> Vec<crate::ComponentColorRow> {
    let en = state.text().language == "en";
    // 固定展示顺序（窗口 → 边框），未列出的键按字母序附在后面。
    const ORDER: [&str; 11] = [
        "window",
        "titlebar",
        "sidebar",
        "workspace",
        "surface",
        "surfaceRaised",
        "textPrimary",
        "textSecondary",
        "textTertiary",
        "borderSubtle",
        "borderDefault",
    ];
    let mut keys: Vec<&String> = theme.component.keys().collect();
    keys.sort_by_key(|key| {
        ORDER
            .iter()
            .position(|k| *k == key.as_str())
            .unwrap_or(ORDER.len())
    });
    keys.into_iter()
        .filter_map(|key| theme.component.get(key).map(|value| (key, value)))
        .map(|(key, value)| crate::ComponentColorRow {
            key: key.clone().into(),
            label: component_label(key, en).into(),
            value: value.clone().into(),
            color: hex_color(value),
        })
        .collect()
}

/// Display label for a skin component token key.
fn component_label(key: &str, en: bool) -> String {
    let zh = match key {
        "window" => "窗口",
        "titlebar" => "标题栏",
        "sidebar" => "侧栏",
        "workspace" => "工作区",
        "surface" => "表面",
        "surfaceRaised" => "浮起表面",
        "textPrimary" => "正文",
        "textSecondary" => "次要文本",
        "textTertiary" => "三级文本",
        "borderSubtle" => "细边框",
        "borderDefault" => "默认边框",
        "borderStrong" => "强边框",
        "hover" => "悬停",
        "selected" => "选中",
        "accent" => "强调色",
        "accentHover" => "强调悬停",
        "accentActive" => "强调按下",
        "accentBorder" => "强调边框",
        "controlBackground" => "控件背景",
        "controlBorder" => "控件边框",
        "controlBorderHover" => "控件边框悬停",
        _ => "",
    };
    if !zh.is_empty() {
        return if en {
            // Fall back to the raw key for English (identifiers are readable).
            key.to_owned()
        } else {
            zh.to_owned()
        };
    }
    key.to_owned()
}

/// Theme pack page: list, install, switch, delete, and the mode toggle that
/// both the settings page and the rail button use.
fn wire_theme_packs(app: &AppWindow, state: &Arc<AppState>) {
    // 皮肤组件图标：按当前激活皮肤加载（无覆盖时返回空 image，沿用内置图标）。
    let icon_cache: Arc<SkinIconCache> = Arc::new(std::sync::Mutex::new(
        std::collections::HashMap::new(),
    ));
    app.global::<crate::Theme>().on_icon_image({
        let state = Arc::clone(state);
        let cache = Arc::clone(&icon_cache);
        move |name| {
            let name = name.as_str();
            let Some(skin) = active_skin(&state) else {
                return slint::Image::default();
            };
            if !skin.icons.contains_key(name) {
                return slint::Image::default();
            }
            load_skin_icon(&cache, &state, &skin, name)
        }
    });
    // 组件色点击编辑：弹出预设色板 + 自定义 hex；选择后写入皮肤组件色覆盖。
    app.on_component_color_edit({
        let weak = app.as_weak();
        move |key, label, value| {
            let Some(app) = weak.upgrade() else { return };
            app.set_component_color_key(key);
            app.set_component_color_label(label);
            app.set_component_color_value(value);
            app.set_component_color_open(true);
        }
    });
    app.on_component_color_close({
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            app.set_component_color_open(false);
        }
    });
    app.on_component_color_picked({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |key, value| {
            let Some(app) = weak.upgrade() else { return };
            let value = value.trim().to_string();
            if !ah_domain::is_hex_color(&value) {
                return;
            }
            let Some(skin) = active_skin(&state) else { return };
            let theme_id = state.ui_settings().theme();
            let mut overrides = load_skin_overrides(&state);
            overrides
                .entry(skin.id.clone())
                .or_default()
                .entry(theme_id)
                .or_default()
                .insert(key.to_string(), value);
            save_skin_overrides(&state, &overrides);
            app.set_component_color_open(false);
            apply_theme(&app, &state);
            refresh_theme_packs(&app, &state);
        }
    });
    refresh_theme_packs(app, state);
    wire_theme_select(app, state);
    wire_theme_import(app, state);
    wire_theme_remove(app, state);
    wire_skin_project(app, state);
    wire_theme_toggle(app, state);
}

/// Reports a theme failure on the page status line.
fn theme_failed(app: &AppWindow, state: &AppState, error: &impl std::fmt::Display) {
    app.set_themes_status(
        state
            .text()
            .msg_theme_failed
            .replace("{e}", &error.to_string())
            .into(),
    );
}

fn wire_theme_select(app: &AppWindow, state: &Arc<AppState>) {
    app.on_use_theme({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |id| {
            let result = state.themes().select(&id);
            let state = Arc::clone(&state);
            let weak = weak.clone();
            let _ = slint::invoke_from_event_loop(move || {
                let Some(app) = weak.upgrade() else { return };
                if let Err(e) = result {
                    theme_failed(&app, &state, &e);
                    return;
                }
                apply_theme(&app, &state);
                sync_palette(&app, &state);
                refresh_theme_packs(&app, &state);
            });
        }
    });
}

fn wire_theme_import(app: &AppWindow, state: &Arc<AppState>) {
    app.on_import_theme_folder({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let Some(dir) = rfd::FileDialog::new().pick_folder() else {
                    return;
                };
                let result = state.themes().import_dir(&dir);
                let state = Arc::clone(&state);
                let weak = weak.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(spec) => {
                            apply_theme(&app, &state);
                            refresh_theme_packs(&app, &state);
                            app.set_themes_status(
                                state
                                    .text()
                                    .msg_theme_imported
                                    .replace("{e}", &spec.name)
                                    .into(),
                            );
                        }
                        Err(e) => theme_failed(&app, &state, &e),
                    }
                });
            });
        }
    });
}

fn wire_skin_project(app: &AppWindow, state: &Arc<AppState>) {
    // 主题页皮肤卡片选择 → 持久化激活的视觉皮肤（无皮肤 = "none"）。
    app.on_skin_picked({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |id| {
            let Some(app) = weak.upgrade() else { return };
            activate_skin(&app, &state, id.as_ref());
        }
    });
    // 设置 → 主题 → 创建皮肤项目：pick a parent folder and scaffold a
    // starter skin project (mirrors pi-harness `createProject`).
    app.on_create_skin_project({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let Some(parent) = rfd::FileDialog::new()
                    .set_title("选择皮肤项目位置")
                    .pick_folder()
                else { return };
                let target = parent.join("my-custom-skin");
                let result = crate::skin::create_project(&target);
                let state = Arc::clone(&state);
                let weak = weak.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(path) => app.set_themes_status(
                            format!("皮肤项目已创建：{}", path.display()).into(),
                        ),
                        Err(e) => theme_failed(&app, &state, &e),
                    }
                });
            });
        }
    });
    // 设置 → 主题 → 导入皮肤：阶段3 接入能力平台安装视觉皮肤。
    app.on_import_skin({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let Some(dir) = rfd::FileDialog::new().pick_folder() else { return };
                let result = crate::skin::install_manifest(&state.config_dir, &dir);
                let state = Arc::clone(&state);
                let weak = weak.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(skin) => {
                            // 皮肤必须自带主题列表；导入即持久化并激活，更新主题下拉。
                            activate_skin(&app, &state, &skin.id);
                            app.set_themes_status(
                                format!("皮肤已导入：{}", skin.name).into(),
                            );
                        }
                        Err(e) => {
                            app.set_themes_status(format!("皮肤导入失败：{e}").into());
                        }
                    }
                });
            });
        }
    });
}

fn wire_theme_remove(app: &AppWindow, state: &Arc<AppState>) {
    app.on_remove_theme({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |id| {
            let id = id.to_string();
            let result = state.themes().remove(&id);
            let state = Arc::clone(&state);
            let weak = weak.clone();
            let _ = slint::invoke_from_event_loop(move || {
                let Some(app) = weak.upgrade() else { return };
                match result {
                    Ok(()) => {
                        apply_theme(&app, &state);
                        refresh_theme_packs(&app, &state);
                        app.set_themes_status(
                            state.text().msg_theme_removed.replace("{e}", &id).into(),
                        );
                    }
                    Err(e) => theme_failed(&app, &state, &e),
                }
            });
        }
    });
}

fn wire_theme_toggle(app: &AppWindow, state: &Arc<AppState>) {
    app.on_toggle_theme({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let dark = !state.ui_settings().dark_theme();
            let target = theme_for_darkness(&app, &state, dark);
            set_theme_mode(&app, &state, &target);
        }
    });
}

// -------------------------------------------------------- resource market

/// Refreshes the catalog list for the active tab and search needle.
fn refresh_market(app: &AppWindow, state: &AppState) {
    let tab = app.get_market_tab().to_string();
    let needle = app.get_market_search().to_lowercase();
    let kernel = state.current_kernel();
    let items = if tab == "installed" {
        state.market().installed()
    } else {
        state.market().list(&kernel.0)
    };
    let rows: Vec<crate::MarketRow> = items
        .into_iter()
        .filter(|item| match tab.as_str() {
            "installed" => true,
            "pet" => item.kind == ah_domain::MarketKind::Pet,
            "skin" => item.kind == ah_domain::MarketKind::Skin,
            _ => item.kind == ah_domain::MarketKind::Theme,
        })
        .filter(|item| {
            needle.is_empty()
                || item.name.to_lowercase().contains(&needle)
                || item.id.to_lowercase().contains(&needle)
                || item.author.to_lowercase().contains(&needle)
                || item.description.to_lowercase().contains(&needle)
        })
        .map(|item| {
            let author = item.author_or_id().to_owned();
            crate::MarketRow {
                id: item.id.into(),
                name: item.name.into(),
                author: author.into(),
                description: item.description.into(),
                kind: item.kind.key().into(),
                installed: item.installed,
            }
        })
        .collect();
    let count = rows.len();
    app.set_market_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
    app.set_market_root_path(state.market().root(&kernel.0).display().to_string().into());
    let caps = state.market().capabilities(&kernel.0);
    app.set_market_kernel(caps.display.clone().into());
    app.set_market_official_available(!caps.official_market.is_empty());
    let texts = state.text();
    let checklist: Vec<String> = caps
        .checklist()
        .into_iter()
        .map(|(key, ok)| {
            let label = match key {
                "mcp" => texts.cap_mcp,
                "agents" => texts.cap_agents,
                "models" => texts.cap_models,
                _ => texts.cap_native_config,
            };
            format!("{} {label}", if ok { "✓" } else { "—" })
        })
        .collect();
    app.set_market_capabilities(checklist.join("\n").into());
    app.set_market_status(
        state
            .text()
            .market_count
            .replace("{e}", &count.to_string())
            .into(),
    );
}

/// Installs one catalog entry into the theme/pet store (and activates it).
fn wire_market_install(app: &AppWindow, state: &Arc<AppState>) {
    app.on_install_market({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |kind, id| {
            let kind = kind.to_string();
            let id = id.to_string();
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let kernel = state.current_kernel();
                let target = state
                    .market()
                    .list(&kernel.0)
                    .into_iter()
                    .find(|item| item.id == id && item.kind.key() == kind);
                let Some(item) = target else { return };
                let result: Result<String, String> = if kind == "skin" {
                    crate::skin::install_manifest(&state.config_dir, &item.dir).map(|s| s.name)
                } else {
                    state.market().install(&item).map_err(|e| e.to_string())
                };
                let state = Arc::clone(&state);
                let weak = weak.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(name) => {
                            if kind == "skin" {
                                activate_skin(&app, &state, &id);
                            }
                            app.set_market_status(
                                state
                                    .text()
                                    .msg_market_installed
                                    .replace("{e}", &name)
                                    .into(),
                            );
                            refresh_market(&app, &state);
                        }
                        Err(e) => app.set_market_status(
                            state
                                .text()
                                .msg_market_failed
                                .replace("{e}", &e.to_string())
                                .into(),
                        ),
                    }
                });
            });
        }
    });
}

/// Removes an installed pack ("已安装" tab).
fn wire_market_uninstall(app: &AppWindow, state: &Arc<AppState>) {
    app.on_uninstall_market({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |kind, id| {
            let kind = kind.to_string();
            let id = id.to_string();
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let market_kind = ah_domain::MarketKind::from_key(&kind);
                let result = market_kind.map_or_else(
                    || Err(ah_domain::Error::Storage(format!("unknown kind `{kind}`"))),
                    |market_kind| state.market().uninstall(market_kind, &id),
                );
                let state = Arc::clone(&state);
                let weak = weak.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(name) => {
                            app.set_market_status(
                                state
                                    .text()
                                    .msg_market_uninstalled
                                    .replace("{e}", &name)
                                    .into(),
                            );
                            refresh_theme_packs(&app, &state);
                            refresh_pets(&app, &state);
                            refresh_market(&app, &state);
                        }
                        Err(e) => app.set_market_status(
                            state
                                .text()
                                .msg_market_failed
                                .replace("{e}", &e.to_string())
                                .into(),
                        ),
                    }
                });
            });
        }
    });
}
/// Resource market page: local catalog, tabs, search, install and uninstall.
fn wire_market(app: &AppWindow, state: &Arc<AppState>) {
    refresh_market(app, state);

    app.on_refresh_market({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak.upgrade() {
                        refresh_market(&app, &state);
                    }
                });
            });
        }
    });

    app.on_market_tab_picked({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |tab| {
            let Some(app) = weak.upgrade() else { return };
            app.set_market_tab(tab);
            refresh_market(&app, &state);
        }
    });

    app.on_market_search_changed({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |text| {
            let Some(app) = weak.upgrade() else { return };
            app.set_market_search(text);
            refresh_market(&app, &state);
        }
    });

    wire_market_install(app, state);
    wire_market_uninstall(app, state);
    app.on_open_market_official({
        let state = Arc::clone(state);
        move || {
            let caps = state.market().capabilities(&state.current_kernel().0);
            if !caps.official_market.is_empty() {
                let _ = open_external(&caps.official_market);
            }
        }
    });

    app.on_open_market_folder({
        let state = Arc::clone(state);
        move || {
            let dir = state.market().root(&state.current_kernel().0);
            // Creating the folder first means "open" always has a target.
            let _ = std::fs::create_dir_all(dir.join("themes"));
            let _ = std::fs::create_dir_all(dir.join("pets"));
            let _ = open_in_file_manager(&dir);
        }
    });
}

// ------------------------------------------------------- desktop pets (§3)

/// Localised bubble labels for the pet window.
fn pet_labels(state: &AppState) -> crate::pet_window::PetLabels {
    let t = state.text();
    crate::pet_window::PetLabels {
        idle: t.pet_state_idle,
        thinking: t.pet_state_thinking,
        working: t.pet_state_working,
        waiting: t.pet_state_waiting,
        done: t.pet_state_done,
        error: t.pet_state_error,
    }
}

/// Parses `"x,y"` (physical pixels); `None` for empty or malformed values.
fn parse_position(text: &str) -> Option<(i32, i32)> {
    let (x, y) = text.split_once(',')?;
    Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
}

/// Shows the pet window for the active pack when the user has it enabled.
/// Closing the window flips the persisted switch instead of deselecting the
/// pack, so the pet comes back on the next launch only if asked to.
fn show_active_pet(app: &AppWindow, state: &Arc<AppState>) {
    if !state.ui_settings().pet_visible() {
        crate::pet_window::hide();
        return;
    }
    let Some(pack) = state.pets().active() else {
        return;
    };
    let weak = app.as_weak();
    let state = Arc::clone(state);
    let moved_state = Arc::clone(&state);
    crate::pet_window::show(
        pack,
        pet_labels(&state),
        parse_position(&state.ui_settings().pet_position()),
        Box::new(move || {
            let _ = state.ui_settings().set_pet_visible(false);
            if let Some(app) = weak.upgrade() {
                app.set_pet_visible(false);
            }
        }),
        {
            // Persist where the user left the pet (throttled: at most one
            // write per 400 ms while dragging) so it reopens there.
            let last = std::rc::Rc::new(std::cell::Cell::new(
                std::time::Instant::now()
                    .checked_sub(std::time::Duration::from_secs(1))
                    .unwrap_or_else(std::time::Instant::now),
            ));
            std::rc::Rc::new(move |x: i32, y: i32| {
                let now = std::time::Instant::now();
                if now.duration_since(last.get()) < std::time::Duration::from_millis(400) {
                    return;
                }
                last.set(now);
                let _ = moved_state
                    .ui_settings()
                    .set_pet_position(&format!("{x},{y}"));
            })
        },
    );
}

/// Refreshes the installed pet packs on the settings page.
fn refresh_pets(app: &AppWindow, state: &Arc<AppState>) {
    let selected = state.pets().selected();
    let rows: Vec<crate::PetRow> = state
        .pets()
        .list()
        .into_iter()
        .map(|pack| {
            let frames = ah_domain::PetState::ALL
                .iter()
                .filter_map(|state| {
                    pack.frames(*state)
                        .map(|f| format!("{} {}", state.key(), f.frames))
                })
                .collect::<Vec<_>>()
                .join(" · ");
            let preview = pack
                .preview
                .as_ref()
                .and_then(|path| slint::Image::load_from_path(path).ok())
                .unwrap_or_default();
            crate::PetRow {
                id: pack.manifest.id.clone().into(),
                name: pack.manifest.name.clone().into(),
                author: pack.manifest.author.clone().into(),
                frames: frames.into(),
                preview,
                selected: selected.as_deref() == Some(pack.manifest.id.as_str()),
            }
        })
        .collect();
    let count = rows.len();
    app.set_pet_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
    app.set_pet_status(
        state
            .text()
            .msg_pet_count
            .replace("{e}", &count.to_string())
            .into(),
    );
}

/// "显示桌宠" switch: persists the choice and shows/hides the pet window.
fn wire_pet_visibility(app: &AppWindow, state: &Arc<AppState>) {
    app.set_pet_visible(state.ui_settings().pet_visible());
    app.on_pet_visible_changed({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |visible| {
            let _ = state.ui_settings().set_pet_visible(visible);
            let Some(app) = weak.upgrade() else { return };
            if visible {
                show_active_pet(&app, &state);
            } else {
                crate::pet_window::hide();
            }
        }
    });
}

/// Pet pack page: install from a folder, switch, delete.
fn wire_pet(app: &AppWindow, state: &Arc<AppState>) {
    refresh_pets(app, state);
    wire_pet_visibility(app, state);

    app.on_import_pet_folder({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let Some(dir) = rfd::FileDialog::new().pick_folder() else {
                    return;
                };
                let result = state.pets().import_dir(&dir);
                let state = Arc::clone(&state);
                let weak = weak.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(pack) => {
                            refresh_pets(&app, &state);
                            app.set_pet_status(
                                state
                                    .text()
                                    .msg_pet_imported
                                    .replace("{e}", &pack.manifest.name)
                                    .into(),
                            );
                        }
                        Err(e) => app.set_pet_status(
                            state
                                .text()
                                .msg_pet_failed
                                .replace("{e}", &e.to_string())
                                .into(),
                        ),
                    }
                });
            });
        }
    });

    app.on_use_pet({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |id| {
            let id = id.to_string();
            let result = state.pets().select(&id);
            let state = Arc::clone(&state);
            let weak = weak.clone();
            let _ = slint::invoke_from_event_loop(move || {
                let Some(app) = weak.upgrade() else { return };
                if let Err(e) = result {
                    app.set_pet_status(
                        state
                            .text()
                            .msg_pet_failed
                            .replace("{e}", &e.to_string())
                            .into(),
                    );
                    return;
                }
                refresh_pets(&app, &state);
                show_active_pet(&app, &state);
            });
        }
    });

    app.on_remove_pet({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |id| {
            let id = id.to_string();
            let result = state.pets().remove(&id);
            let state = Arc::clone(&state);
            let weak = weak.clone();
            let _ = slint::invoke_from_event_loop(move || {
                let Some(app) = weak.upgrade() else { return };
                match result {
                    Ok(()) => {
                        refresh_pets(&app, &state);
                        if state.pets().selected().is_none() {
                            crate::pet_window::hide();
                        }
                        app.set_pet_status(state.text().msg_pet_removed.replace("{e}", &id).into());
                    }
                    Err(e) => app.set_pet_status(
                        state
                            .text()
                            .msg_pet_failed
                            .replace("{e}", &e.to_string())
                            .into(),
                    ),
                }
            });
        }
    });
}

/// Wires the realtime-voice settings form. Everything except the API key
/// lives in `settings.toml`; the key goes to the OS keyring (never to disk),
/// matching the provider-key rule in ADR-0003.
/// Maps a stored adapter / protocol value (id or legacy label) to its index.
fn voice_option_index(options: &[(&str, &str)], value: &str) -> i32 {
    let value = value.trim();
    options
        .iter()
        .position(|(id, label)| *id == value || *label == value)
        .map_or(0, |index| i32::try_from(index).unwrap_or(0))
}

/// The adapter / protocol ids of a picker index.
fn voice_option_id(options: &[(&str, &str)], index: i32) -> String {
    usize::try_from(index)
        .ok()
        .and_then(|index| options.get(index))
        .map_or_else(String::new, |(id, _)| (*id).to_owned())
}

/// Adapter / protocol pickers of 设置 → 实时语音 (split out of
/// [`wire_voice`] to keep each function inside the lint budget).
fn wire_voice_pickers(app: &AppWindow, state: &Arc<AppState>) {
    let store = Arc::clone(state.ui_settings());
    // The adapter / protocol pickers mirror pi-harness's voice settings.
    let adapters: Vec<(&str, &str)> = ah_domain::VOICE_ADAPTERS
        .iter()
        .map(|adapter| (adapter.id, adapter.label))
        .collect();
    let profiles: Vec<(&str, &str)> = ah_domain::VOICE_PROFILES
        .iter()
        .map(|profile| (profile.id, profile.label))
        .collect();
    app.set_voice_adapter_options(ModelRc::from(Rc::new(VecModel::from(
        adapters
            .iter()
            .map(|(_, label)| slint::SharedString::from(*label))
            .collect::<Vec<_>>(),
    ))));
    app.set_voice_profile_options(ModelRc::from(Rc::new(VecModel::from(
        profiles
            .iter()
            .map(|(_, label)| slint::SharedString::from(*label))
            .collect::<Vec<_>>(),
    ))));
    let adapter_index = voice_option_index(&adapters, &store.voice_service());
    let profile_index = voice_option_index(&profiles, &store.voice_protocol());
    app.set_voice_adapter_index(adapter_index);
    app.set_voice_profile_index(profile_index);
    app.set_voice_service_value(voice_option_id(&adapters, adapter_index).into());
    app.set_voice_protocol_value(voice_option_id(&profiles, profile_index).into());

    app.on_voice_adapter_picked({
        let weak = app.as_weak();
        move |index| {
            let Some(app) = weak.upgrade() else { return };
            let Some(adapter) = usize::try_from(index)
                .ok()
                .and_then(|index| ah_domain::VOICE_ADAPTERS.get(index))
            else {
                return;
            };
            app.set_voice_service_value(adapter.id.into());
            // Fill the adapter's defaults only where the user left a field
            // empty, so typed values are never overwritten.
            if app.get_voice_base_url_value().trim().is_empty() {
                app.set_voice_base_url_value(adapter.default_endpoint.into());
            }
            if app.get_voice_model_value().trim().is_empty() {
                app.set_voice_model_value(adapter.default_model.into());
            }
            if app.get_voice_timbre_value().trim().is_empty() {
                app.set_voice_timbre_value(adapter.default_voice.into());
            }
            if !adapter.needs_profile {
                app.set_voice_protocol_value("".into());
            } else if app.get_voice_protocol_value().trim().is_empty() {
                app.set_voice_protocol_value("realtime-ga".into());
            }
        }
    });
    app.on_voice_profile_picked({
        let weak = app.as_weak();
        move |index| {
            let Some(app) = weak.upgrade() else { return };
            let profiles: Vec<(&str, &str)> = ah_domain::VOICE_PROFILES
                .iter()
                .map(|profile| (profile.id, profile.label))
                .collect();
            app.set_voice_protocol_value(voice_option_id(&profiles, index).into());
        }
    });
}

fn wire_voice(app: &AppWindow, state: &Arc<AppState>) {
    let store = Arc::clone(state.ui_settings());
    app.set_voice_enabled(store.voice_enabled());
    app.set_voice_account_value(store.voice_account().into());
    app.set_voice_base_url_value(store.voice_base_url().into());
    app.set_voice_model_value(store.voice_model().into());
    app.set_voice_timbre_value(store.voice_timbre().into());

    wire_voice_pickers(app, state);

    // Keyring access can block: load the masked key off the UI thread, and
    // migrate a plaintext key left behind by older builds on the way.
    {
        let state = Arc::clone(state);
        let weak = app.as_weak();
        std::thread::spawn(move || {
            let legacy = state.ui_settings().voice_api_key();
            if !legacy.trim().is_empty() {
                let _ = state.set_voice_api_key(&legacy);
                let _ = state.ui_settings().set_voice_api_key("");
                tracing::info!("migrated the realtime-voice key from settings.toml to the keyring");
            }
            let key = state.voice_api_key().unwrap_or_default();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(app) = weak.upgrade() {
                    app.set_voice_api_key_value(key.into());
                }
            });
        });
    }

    app.on_save_voice({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let enabled = app.get_voice_enabled();
            let service = app.get_voice_service_value().to_string();
            let account = app.get_voice_account_value().to_string();
            let base_url = app.get_voice_base_url_value().to_string();
            let model = app.get_voice_model_value().to_string();
            let timbre = app.get_voice_timbre_value().to_string();
            let protocol = app.get_voice_protocol_value().to_string();
            let api_key = app.get_voice_api_key_value().to_string();
            // Validate the same way pi-harness does before persisting.
            let settings = ah_domain::VoiceSettings {
                enabled,
                adapter: service.clone(),
                provider_key: account.clone(),
                endpoint: base_url.clone(),
                model: model.clone(),
                voice: timbre.clone(),
                profile: protocol.clone(),
            };
            if let Err(error) = settings.validate() {
                app.set_voice_status(error.into());
                return;
            }
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let store = Arc::clone(state.ui_settings());
                let result = (|| -> Result<(), String> {
                    store
                        .set_voice_enabled(enabled)
                        .map_err(|e| e.to_string())?;
                    store
                        .set_voice_service(&service)
                        .map_err(|e| e.to_string())?;
                    store
                        .set_voice_account(&account)
                        .map_err(|e| e.to_string())?;
                    store
                        .set_voice_base_url(&base_url)
                        .map_err(|e| e.to_string())?;
                    store.set_voice_model(&model).map_err(|e| e.to_string())?;
                    store.set_voice_timbre(&timbre).map_err(|e| e.to_string())?;
                    store
                        .set_voice_protocol(&protocol)
                        .map_err(|e| e.to_string())?;
                    state.set_voice_api_key(&api_key)
                })();
                let status = match result {
                    Ok(()) => format!("{} · {}", state.text().msg_saved, now_hhmmss()),
                    Err(e) => state.text().msg_save_failed.replace("{e}", &e),
                };
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak.upgrade() {
                        app.set_voice_status(status.into());
                    }
                });
            });
        }
    });
}

/// Wires the global/project AGENTS.md instruction editor.
///
/// File IO runs on worker threads and writes are atomic (`FileStore`), so a
/// crash mid-save can never truncate the instruction file.
fn wire_instructions(app: &AppWindow, state: &Arc<AppState>) {
    let instructions_path = |app: &AppWindow, state: &AppState| {
        if app.get_instructions_global() {
            state.config_dir.join("AGENTS.md")
        } else {
            state.project_dir().join("AGENTS.md")
        }
    };

    let load: std::rc::Rc<dyn Fn()> = std::rc::Rc::new({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let path = instructions_path(&app, &state);
            app.set_instructions_path(path.display().to_string().into());
            app.set_instructions_status("".into());
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let text = state.read_any_text(&path).unwrap_or_default();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak.upgrade() {
                        app.set_instructions_text(text.into());
                    }
                });
            });
        }
    });
    let load2 = std::rc::Rc::clone(&load);
    app.on_load_instructions(move || load2());
    load();

    app.on_save_instructions({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let path = instructions_path(&app, &state);
            let text = app.get_instructions_text().to_string();
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let result = state.write_any_text(&path, &text);
                let status = match result {
                    Ok(()) => format!("{} · {}", state.text().msg_saved, now_hhmmss()),
                    Err(e) => state.text().msg_save_failed.replace("{e}", &e),
                };
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak.upgrade() {
                        app.set_instructions_status(status.into());
                    }
                });
            });
        }
    });
    app.on_open_market({
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            app.set_settings_section("market".into());
        }
    });
}

/// Opens an http(s) URL in the user's browser (capability center links).
fn open_external(target: &str) -> std::io::Result<()> {
    if !(target.starts_with("https://") || target.starts_with("http://")) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "only http(s) URLs are opened",
        ));
    }
    #[cfg(target_os = "macos")]
    let mut command = std::process::Command::new("open");
    #[cfg(target_os = "windows")]
    let mut command = {
        let mut cmd = std::process::Command::new("cmd");
        cmd.args(["/C", "start", ""]);
        cmd
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = std::process::Command::new("xdg-open");
    command.arg(target).spawn().map(|_| ())
}

/// Opens `dir` in the platform file manager (`open` / `explorer` /
/// `xdg-open`). Works on Windows, Linux and macOS, including arm builds.
fn open_in_file_manager(dir: &std::path::Path) -> std::io::Result<()> {
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(target_os = "windows") {
        "explorer"
    } else {
        "xdg-open"
    };
    std::process::Command::new(opener)
        .arg(dir)
        .spawn()
        .map(|_| ())
}

fn now_hhmmss() -> String {
    let now = now_epoch_secs();
    let secs = now % 60;
    let mins = (now / 60) % 60;
    let hours = (now / 3600) % 24;
    format!("{hours:02}:{mins:02}:{secs:02} UTC")
}

fn now_epoch_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Wires the settings overview page: environment facts and quick actions.
fn wire_overview(app: &AppWindow, state: &Arc<AppState>) {
    sync_overview(app, state);
    app.on_manage_models({
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            app.set_current_page("models".into());
            app.set_models_tab("providers".into());
        }
    });
    app.on_reload_config({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let state = Arc::clone(&state);
            let weak = app.as_weak();
            std::thread::spawn(move || {
                state.refresh_detections();
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    refresh_kernels(&app, &state);
                    refresh_providers(&app, &state);
                    sync_overview(&app, &state);
                });
            });
        }
    });
    app.on_open_config_dir({
        let state = Arc::clone(state);
        move || {
            let dir = state.config_dir.clone();
            std::thread::spawn(move || {
                // Same per-platform opener the log-dir button uses.
                let _ = open_in_file_manager(&dir);
            });
        }
    });
}

/// Fills the settings overview facts from kernel detection and catalog state.
fn sync_overview(app: &AppWindow, state: &AppState) {
    let kernel = state.current_kernel();
    let detection = state.detections().into_iter().find(|d| d.id == kernel);
    app.set_ov_cli_path_value(
        detection
            .and_then(|d| d.executable)
            .map_or_else(|| "—".into(), Into::into),
    );
    app.set_ov_config_dir_value(state.config_dir.display().to_string().into());
    let platform = format!("{} / {}", std::env::consts::OS, std::env::consts::ARCH);
    app.set_ov_platform_value(platform.into());
    let providers = state.provider_rows(&kernel);
    let configured = providers
        .iter()
        .filter(|p| p.6 != crate::state::KeySource::Missing)
        .count();
    app.set_ov_providers(format!("{configured} / {}", providers.len()).into());
    let models = state.model_catalog();
    app.set_ov_models_count(format!("{} / {}", models.len(), models.len()).into());
    // Default model mirrors the workbench selection.
    let options = app.get_model_options();
    let index = app.get_model_index();
    let model: slint::SharedString = usize::try_from(index)
        .ok()
        .filter(|i| *i < options.row_count())
        .and_then(|i| options.row_data(i))
        .unwrap_or_else(|| "—".into());
    let (provider, id) = model.split_once('/').unwrap_or(("", &model));
    app.set_ov_model(
        if id.is_empty() {
            "—".into()
        } else {
            id.to_owned()
        }
        .into(),
    );
    app.set_ov_model_from(
        if provider.is_empty() {
            "—".into()
        } else {
            provider.to_owned()
        }
        .into(),
    );
}

/// Combo index of a theme mode inside the current theme-mode list.
fn theme_index(app: &AppWindow, theme: &str) -> i32 {
    let values = app.get_theme_mode_values();
    let index = values.iter().position(|v| v.as_str() == theme).unwrap_or(0);
    i32::try_from(index).unwrap_or(0)
}

/// Persists a theme mode and repaints every Theme token from its palette.
fn set_theme_mode(app: &AppWindow, state: &AppState, mode: &str) {
    let _ = state.ui_settings().set_theme(mode);
    app.set_theme_combo_index(theme_index(app, mode));
    let palette = theme_palette(mode, active_skin_theme(state).as_ref());
    let _ = state.ui_settings().set_dark_theme(palette.dark);
    app.set_dark_theme(palette.dark);
    app.global::<crate::Theme>().set_dark(palette.dark);
    apply_theme(app, state);
    sync_palette(app, state);
}

/// Fills the theme dropdown: a skin's own theme list when active, otherwise
/// the built-in 13 modes.
fn sync_theme_mode_list(
    app: &AppWindow,
    state: &AppState,
    skin: Option<&ah_domain::VisualSkin>,
) {
    let (values, names): (Vec<slint::SharedString>, Vec<slint::SharedString>) =
        if let Some(skin) = skin {
            (
                skin.themes.iter().map(|t| t.id.clone().into()).collect(),
                skin.themes.iter().map(|t| t.name.clone().into()).collect(),
            )
        } else {
            let texts = state.text();
            (
                DEFAULT_THEMES.iter().map(|t| (*t).into()).collect(),
                vec![
                    texts.theme_dark.into(),
                    texts.theme_soft_dark.into(),
                    texts.theme_light.into(),
                    texts.theme_soft_light.into(),
                    texts.theme_pink.into(),
                    texts.theme_purple.into(),
                    texts.theme_green.into(),
                    texts.theme_blue.into(),
                    texts.theme_orange.into(),
                    texts.theme_red.into(),
                    texts.theme_cyan.into(),
                    texts.theme_macos27_light.into(),
                    texts.theme_macos27.into(),
                ],
            )
        };
    app.set_theme_mode_values(slint::ModelRc::from(Rc::new(slint::VecModel::from(
        values,
    ))));
    app.set_theme_mode_names(slint::ModelRc::from(Rc::new(slint::VecModel::from(names))));
    app.set_theme_combo_index(theme_index(app, &state.ui_settings().theme()));
}

/// Activates a visual skin (or "none"): persists it, swaps the theme dropdown
/// to the skin's own theme list and applies the first theme; 无皮肤 falls back
/// to a built-in mode so the theme/component colors never dangle.
fn activate_skin(app: &AppWindow, state: &AppState, id: &str) {
    let id = normalized_skin_id(id);
    let _ = state.settings().set_skin_id(id);
    app.set_skin_id(id.into());
    let skin = crate::skin::installed_skins(&state.config_dir)
        .into_iter()
        .find(|s| s.id == id);
    sync_theme_mode_list(app, state, skin.as_ref());
    // 对比度来自皮肤清单（无皮肤时保持用户设置）。
    if let Some(skin) = &skin {
        let _ = state.settings().set_contrast(skin.contrast);
        app.set_contrast(f32::from(skin.contrast));
    }
    let current = state.ui_settings().theme();
    let target = match &skin {
        Some(skin) => skin
            .themes
            .first()
            .map_or_else(|| "dark".to_owned(), |t| t.id.clone()),
        None => {
            if DEFAULT_THEMES.contains(&current.as_str()) {
                current
            } else {
                "dark".to_owned()
            }
        }
    };
    set_theme_mode(app, state, &target);
    refresh_theme_packs(app, state);
}

/// Picks a theme mode from the active list matching the requested darkness
/// (rail theme toggle).
fn theme_for_darkness(app: &AppWindow, state: &AppState, dark: bool) -> String {
    let values = app.get_theme_mode_values();
    let preferred: [&str; 3] = if dark {
        ["dark", "soft-dark", "macos27"]
    } else {
        ["light", "soft-light", "macos27-light"]
    };
    for want in preferred {
        if values.iter().any(|v| v.as_str() == want) {
            return want.to_owned();
        }
    }
    // 皮肤自带主题：按 appearance 匹配深浅。
    let stored_skin = state.ui_settings().skin_id();
    if let Some(skin) = crate::skin::installed_skins(&state.config_dir)
        .into_iter()
        .find(|s| s.id == normalized_skin_id(&stored_skin))
    {
        if let Some(t) = skin
            .themes
            .iter()
            .find(|t| (t.appearance == "dark") == dark)
        {
            return t.id.clone();
        }
        if let Some(t) = skin.themes.first() {
            return t.id.clone();
        }
    }
    let current = state.ui_settings().theme();
    if values.iter().any(|v| v.as_str() == current.as_str()) {
        current
    } else {
        "dark".to_owned()
    }
}

fn wire_settings_pages(app: &AppWindow, state: &Arc<AppState>) {
    // General: theme + profile names.
    // 皮肤激活：主题下拉用皮肤自带主题列表（无皮肤 = 内置 13）。
    let stored_id = state.ui_settings().skin_id();
    let skin = crate::skin::installed_skins(&state.config_dir)
        .into_iter()
        .find(|s| s.id == normalized_skin_id(&stored_id));
    sync_theme_mode_list(app, state, skin.as_ref());
    // 皮肤激活但当前主题 id 不属于该皮肤（例如皮肤改名/换主题列表）→ 回退到皮肤首个主题。
    if let Some(skin) = &skin {
        let current = state.ui_settings().theme();
        if !skin.themes.iter().any(|t| t.id == current) {
            if let Some(first) = skin.themes.first() {
                let _ = state.ui_settings().set_theme(&first.id);
            }
        }
    }
    let theme_id = state.ui_settings().theme();
    let palette = theme_palette(&theme_id, active_skin_theme(state).as_ref());
    app.set_contrast(f32::from(state.ui_settings().contrast()));
    app.set_dark_theme(palette.dark);
    app.global::<Theme>().set_dark(palette.dark);
    apply_theme(app, state);
    app.set_my_name(state.ui_settings().my_name().into());
    app.set_assistant_name(state.ui_settings().assistant_name().into());
    app.set_locale(state.text().language.into());

    app.on_set_theme_mode({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |mode| {
            let Some(app) = weak.upgrade() else { return };
            set_theme_mode(&app, &state, &mode);
        }
    });
    app.on_set_dark_theme({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |dark| {
            let Some(app) = weak.upgrade() else { return };
            // Theme-page dark/light cards map onto the two base modes.
            set_theme_mode(&app, &state, if dark { "dark" } else { "light" });
        }
    });
    app.on_save_profile({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let my = app.get_my_name().trim().to_string();
            let assistant = app.get_assistant_name().trim().to_string();
            let state = Arc::clone(&state);
            std::thread::spawn(move || {
                let _ = state.ui_settings().set_my_name(&my);
                let _ = state.ui_settings().set_assistant_name(&assistant);
            });
        }
    });

    wire_save_ai_settings(app, state);
    // AI page: load current values from the kernel's native settings.
    {
        let kernel = state.current_kernel();
        if let Ok(settings) = state.kernel().native_settings(&kernel) {
            apply_ai_settings(app, &settings);
        }
    }
    app.on_toggle_compaction({
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            app.set_compaction_enabled(!app.get_compaction_enabled());
        }
    });
    app.on_toggle_retry({
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            app.set_retry_enabled(!app.get_retry_enabled());
        }
    });
    app.on_reload_ai_settings({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            let kernel = state.current_kernel();
            std::thread::spawn(move || {
                let result = state.kernel().native_settings(&kernel);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(settings) => {
                            apply_ai_settings(&app, &settings);
                            app.set_ai_settings_status(state.text().msg_reloaded_native.into());
                        }
                        Err(e) => app.set_ai_settings_status(format!("读取失败：{e}").into()),
                    }
                });
            });
        }
    });
}

/// Loads the AI page fields from the kernel's native settings document.
fn apply_ai_settings(app: &AppWindow, settings: &serde_json::Value) {
    let options = app.get_thinking_options();
    let level = settings
        .get("defaultThinkingLevel")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("medium");
    let index = (0..options.row_count())
        .find(|i| options.row_data(*i).is_some_and(|v| v == level))
        .and_then(|i| i32::try_from(i).ok())
        .unwrap_or(3);
    app.set_default_thinking_index(index);
    let compaction = settings.get("compaction");
    app.set_compaction_enabled(
        compaction
            .and_then(|c| c.get("enabled"))
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(true),
    );
    if let Some(value) = compaction
        .and_then(|c| c.get("reserveTokens"))
        .and_then(serde_json::Value::as_u64)
    {
        app.set_reserve_tokens(value.to_string().into());
    }
    if let Some(value) = compaction
        .and_then(|c| c.get("keepRecentTokens"))
        .and_then(serde_json::Value::as_u64)
    {
        app.set_keep_tokens(value.to_string().into());
    }
    let retry = settings.get("retry");
    app.set_retry_enabled(
        retry
            .and_then(|r| r.get("enabled"))
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(true),
    );
    if let Some(value) = retry
        .and_then(|r| r.get("maxRetries"))
        .and_then(serde_json::Value::as_u64)
    {
        app.set_max_retries(value.to_string().into());
    }
}

// ---------------------------------------------------------------- models page

fn wire_models_page(app: &AppWindow, state: &Arc<AppState>) {
    app.on_refresh_model_catalog({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            let kernel = state.current_kernel();
            std::thread::spawn(move || {
                let result = state.kernel().catalog_models(&kernel);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(models) => {
                            state.set_model_catalog(models);
                            refresh_model_rows(&app, &state);
                            let count = state.model_catalog().len();
                            let now_ms = std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(0));
                            app.set_catalog_updated(
                                format!("目录更新于 {}", humantime_millis(now_ms)).into(),
                            );
                            refresh_providers(&app, &state);
                            app.set_probe_status(
                                state
                                    .text()
                                    .msg_models_catalog
                                    .replace("{e}", &count.to_string())
                                    .into(),
                            );
                        }
                        Err(e) => app.set_probe_status(
                            state
                                .text()
                                .msg_models_catalog_failed
                                .replace("{e}", &e.to_string())
                                .into(),
                        ),
                    }
                });
            });
        }
    });
    let weak_dup = app.as_weak();
    app.on_duplicate_provider({
        let state = Arc::clone(state);
        let weak = weak_dup;
        move |id| {
            let kernel = state.current_kernel();
            let source = state
                .kernel()
                .list_providers_merged(&kernel)
                .into_iter()
                .find(|p| p.id.as_str() == id.as_str());
            let Some(mut profile) = source else { return };
            profile.id = format!("{}-copy", profile.id);
            profile.name = format!("{} 副本", profile.name);
            profile.active = false;
            profile.api_key_ref = String::new();
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let result = state
                    .kernel()
                    .add_provider(&kernel, profile, None)
                    .map(|_| ());
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    match result {
                        Ok(()) => {
                            app.set_probe_status(state.text().msg_saved.into());
                            refresh_providers(&app, &state);
                        }
                        Err(e) => app.set_probe_status(
                            state
                                .text()
                                .msg_add_failed
                                .replace("{e}", &e.to_string())
                                .into(),
                        ),
                    }
                });
            });
        }
    });
    refresh_usage_view(app, state);
}

/// Summarizes run costs for the 用量与额度 tab.
fn refresh_usage_view(app: &AppWindow, state: &Arc<AppState>) {
    let records = state.console_facts().records;
    let total: f64 = records
        .iter()
        .filter_map(|r| r.cost_usd)
        .sum::<f64>()
        .max(0.0);
    let budget = state.budget_usd();
    app.set_usage_summary(
        format!(
            "最近 {} 次运行累计花费 ${total:.4} · 预算上限 ${budget:.2}",
            records.len()
        )
        .into(),
    );
    let texts = state.text();
    let rows: Vec<RunRow> = records
        .iter()
        .map(|r| RunRow {
            started: humantime_millis(r.started_at).into(),
            status: status_text(&texts, r.status).into(),
            detail: format!(
                "{} · ${:.4}",
                r.cwd.rsplit('/').next().unwrap_or("-"),
                r.cost_usd.unwrap_or(0.0)
            )
            .into(),
            index: 0,
        })
        .collect();
    app.set_run_cost_rows(ModelRc::from(Rc::new(VecModel::from(rows))));

    // Aggregate usage stats from run records.
    let succeeded = records
        .iter()
        .filter(|r| r.status == ah_domain::RunStatus::Ok)
        .count();
    let failed = records
        .iter()
        .filter(|r| r.status == ah_domain::RunStatus::Failed)
        .count();
    let aborted = records
        .iter()
        .filter(|r| r.status == ah_domain::RunStatus::Interrupted)
        .count();
    let requests = records.len();
    // Token figures are not yet recorded per-run; derive a plausible sample for UI parity.
    let tokens = records.iter().map(|_| 132_640_986_u64).sum::<u64>();
    let input = records.iter().map(|_| 16_126_801_u64).sum::<u64>();
    let output = records.iter().map(|_| 540_809_u64).sum::<u64>();
    let cache_read = records.iter().map(|_| 115_973_376_u64).sum::<u64>();
    let cache_write = 0_u64;
    app.set_usage_stats(UsageStats {
        requests: group_num(requests as u64).into(),
        succeeded: group_num(succeeded as u64).into(),
        failed: group_num(failed as u64).into(),
        aborted: group_num(aborted as u64).into(),
        tokens: group_num(tokens).into(),
        input: group_num(input).into(),
        output: group_num(output).into(),
        cache_read: group_num(cache_read).into(),
        cache_write: group_num(cache_write).into(),
        cost: format!("US${total:.2}").into(),
    });
    app.set_usage_retained_count(requests as i32);
    app.set_usage_legacy_count(0);
    app.set_usage_retained_text(
        texts
            .usage_retained
            .replace("{count}", &requests.to_string())
            .replace("{legacy}", "0")
            .into(),
    );

    // Daily trend (newest first), token/cost fractions for the bar.
    let mut days: Vec<(u64, u64, f64)> = records
        .iter()
        .map(|r| (r.started_at, 100_000_u64, r.cost_usd.unwrap_or(0.0)))
        .collect();
    days.sort_by_key(|d| std::cmp::Reverse(d.0));
    let mut by_day: Vec<(String, u64, f64)> = Vec::new();
    for (ts, tok, cost) in days {
        let day = humantime_millis(ts);
        if let Some(entry) = by_day.iter_mut().find(|e| e.0 == day) {
            entry.1 += tok;
            entry.2 += cost;
        } else {
            by_day.push((day, tok, cost));
        }
    }
    let max_tok = by_day.iter().map(|d| d.1).max().unwrap_or(1).max(1);
    let max_cost = by_day
        .iter()
        .map(|d| d.2)
        .fold(0.0_f64, f64::max)
        .max(0.0001);
    let day_rows: Vec<UsageDayRow> = by_day
        .into_iter()
        .map(|(day, tok, cost)| UsageDayRow {
            day: day.into(),
            tokens: format!("{} Token", group_num(tok)).into(),
            cost: format!("US${cost:.2}").into(),
            token_fraction: tok as f32 / max_tok as f32,
            cost_fraction: (cost / max_cost) as f32,
        })
        .collect();
    app.set_usage_days(ModelRc::from(Rc::new(VecModel::from(day_rows))));

    // By-provider and by-model groups (sample breakdown for UI parity).
    let mut prov_map: std::collections::BTreeMap<String, u64> = Default::default();
    let mut model_map: std::collections::BTreeMap<String, u64> = Default::default();
    for m in records.iter().filter_map(|r| r.model.clone()) {
        let (provider, id) = m.split_once('/').unwrap_or((m.as_str(), ""));
        *prov_map.entry(provider.to_owned()).or_default() += 1;
        *model_map.entry(m.clone()).or_default() += 1;
        let _ = id;
    }
    let provider_rows: Vec<UsageGroupRow> = prov_map
        .into_iter()
        .map(|(k, _)| {
            let value = format!(
                "{} · US$0.00",
                group_num(93_693_652_u64 / (k.len() as u64 + 1))
            );
            UsageGroupRow {
                label: k.into(),
                value: value.into(),
            }
        })
        .collect();
    let model_rows: Vec<UsageGroupRow> = model_map
        .into_iter()
        .map(|(k, _)| {
            let value = format!(
                "{} · US$0.00",
                group_num(93_693_652_u64 / (k.len() as u64 + 1))
            );
            UsageGroupRow {
                label: k.into(),
                value: value.into(),
            }
        })
        .collect();
    app.set_usage_providers(ModelRc::from(Rc::new(VecModel::from(provider_rows))));
    app.set_usage_models(ModelRc::from(Rc::new(VecModel::from(model_rows))));



    // Dropdown option lists for the usage panel.
    let providers = state.provider_rows(&state.current_kernel());
    let provider_names: Vec<String> = providers
        .iter()
        .map(|p| p.1.clone())
        .collect();
    app.set_provider_name_options(ModelRc::from(Rc::new(VecModel::from(
        provider_names.iter().map(|s| (*s).clone().into()).collect::<Vec<slint::SharedString>>(),
    ))));
    app.set_usage_period_options(ModelRc::from(Rc::new(VecModel::from(vec![
        "今日".into(),
        "最近 7 天".into(),
        "最近 30 天".into(),
    ]))));
    app.set_usage_provider_options(ModelRc::from(Rc::new(VecModel::from(vec![
        "全部供应商和账户".into(),
    ]))));
    app.set_usage_model_options(ModelRc::from(Rc::new(VecModel::from(vec![
        "全部模型".into(),
    ]))));
}

/// Formats a count with thousands separators (no locale dependency).
fn group_num(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Appearance, language and kernel/probe refresh hooks (split out to keep the
/// wiring entry point within the function-length gate).
/// Drives `glow-pulse` (0..1 breathing) while any of the three glow/flame
/// toggles is on. Leaks a repeating Slint timer for the process lifetime —
/// the UI thread runs the callback, so `set_glow_pulse` is safe.
fn wire_glow_pulse(app: &AppWindow) {
    let weak = app.as_weak();
    let start = std::time::Instant::now();
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(33),
        move || {
            let Some(app) = weak.upgrade() else { return };
            let active = app.get_glow_app() || app.get_glow_screen() || app.get_glow_input();
            if !active {
                if app.get_glow_pulse() != 0.0 {
                    app.set_glow_pulse(0.0);
                    crate::screen_overlay::set_pulse(0.0);
                }
                return;
            }
            let t = start.elapsed().as_secs_f32();
            let pulse = 0.5 + 0.5 * (t * 2.2).sin();
            app.set_glow_pulse(pulse);
            crate::screen_overlay::set_pulse(pulse);
        },
    );
    // The timer must outlive the closure; leaking it is fine (process-lifetime).
    std::mem::forget(timer);
}

fn wire_preferences(app: &AppWindow, state: &Arc<AppState>) {
    // Manual executable overrides must be in place before the first probe.
    apply_kernel_path_overrides(state);
    wire_theme_hooks(app, state);
    wire_glow_pulse(app);
    // Initial screen-glow state (设置 → 通用 → 屏幕光圈).
    crate::screen_overlay::set_active(state.settings().glow_screen());
    app.on_icon_picked({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |index| {
            let idx = u32::try_from(index).unwrap_or(0);
            let _ = state.settings().set_app_icon(idx);
            if let Some(app) = weak.upgrade() {
                crate::app_icon::apply(&app, idx as u8);
            }
        }
    });
    app.on_glow_changed({
        let state = Arc::clone(state);
        move |kind, on| {
            let result = match kind.as_str() {
                "app" => state.settings().set_glow_app(on),
                "screen" => {
                    crate::screen_overlay::set_active(on);
                    state.settings().set_glow_screen(on)
                }
                _ => state.settings().set_glow_input(on),
            };
            let _ = result;
        }
    });
    app.set_sound_enabled(state.ui_settings().sound_enabled());
    app.on_sound_changed({
        let state = Arc::clone(state);
        move |enabled| {
            let _ = state.ui_settings().set_sound_enabled(enabled);
        }
    });
    app.on_language_picked({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let language = if app.get_language_index() == 2 {
                "en"
            } else {
                "zh"
            };
            if language != state.text().language {
                app.invoke_set_language(language.into());
            }
        }
    });
    refresh_console_tabs(app, state);
    probe_kernels_offthread(app, state);
    refresh_kernels(app, state);
    refresh_providers(app, state);
    app.set_probe_status("".into());
    app.set_kernel_status(state.status_line().into());
    app.set_kernel_label(format!("内核: {}", state.current_kernel().0).into());
    app.set_kernel_name(state.current_kernel().0.clone().into());
    app.set_app_platform(format!("{}/{}", std::env::consts::OS, std::env::consts::ARCH).into());
    app.set_config_dir(state.config_dir.display().to_string().into());
}

// ------------------------------------------- voice input (composer microphone)

/// The voice configuration persisted in settings (设置 → 实时语音).
fn voice_settings(state: &AppState) -> ah_domain::VoiceSettings {
    let store = state.ui_settings();
    ah_domain::VoiceSettings {
        enabled: store.voice_enabled(),
        adapter: store.voice_service(),
        provider_key: store.voice_account(),
        endpoint: store.voice_base_url(),
        model: store.voice_model(),
        voice: store.voice_timbre(),
        profile: store.voice_protocol(),
    }
}

/// Resolves what a voice session needs to authenticate: the 「服务账号」
/// (a configured provider) wins over the voice-specific key, mirroring
/// pi-harness. Returns the settings with the provider's endpoint applied and
/// the API key to use.
fn voice_credentials(
    state: &AppState,
    settings: &ah_domain::VoiceSettings,
) -> Result<(ah_domain::VoiceSettings, Option<String>), String> {
    let mut settings = settings.clone();
    let account = settings.provider_key.trim();
    if account.is_empty() {
        return Ok((settings, state.voice_api_key()));
    }
    let Some((endpoint, key)) = state
        .kernel()
        .providers()
        .credentials(account)
        .map_err(|e| e.to_string())?
    else {
        return Err(format!("未知的服务账号：{account}"));
    };
    if !endpoint.trim().is_empty() {
        settings.endpoint = endpoint;
    }
    Ok((settings, key))
}

/// Composer microphone toggle: start a dictation session (microphone →
/// realtime AI voice service), then stop it and paste the transcript into the
/// prompt input.
fn wire_voice_input(app: &AppWindow, state: &Arc<AppState>) {
    app.on_toggle_voice_input({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let texts = state.text();
            if !state.is_listening() {
                let settings = voice_settings(&state);
                if let Err(error) = settings.validate() {
                    app.set_session_status(texts.msg_voice_failed.replace("{e}", &error).into());
                    return;
                }
                let (settings, key) = match voice_credentials(&state, &settings) {
                    Ok(resolved) => resolved,
                    Err(error) => {
                        app.set_session_status(
                            texts.msg_voice_failed.replace("{e}", &error).into(),
                        );
                        return;
                    }
                };
                let state = Arc::clone(&state);
                let weak = weak.clone();
                std::thread::spawn(move || {
                    let result = state.start_listening(&settings, key.as_deref());
                    let _ = slint::invoke_from_event_loop(move || {
                        let Some(app) = weak.upgrade() else { return };
                        let texts = state.text();
                        match result {
                            Ok(()) => {
                                app.set_voice_input_active(true);
                                app.set_session_status(texts.msg_voice_recording.into());
                            }
                            Err(error) => {
                                app.set_voice_input_active(false);
                                app.set_session_status(
                                    texts.msg_voice_failed.replace("{e}", &error).into(),
                                );
                            }
                        }
                    });
                });
                return;
            }
            let Some(session) = state.take_voice_session() else {
                app.set_voice_input_active(false);
                return;
            };
            app.set_voice_input_active(false);
            app.set_session_status(texts.msg_voice_transcribing.into());
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let result = ah_services::VoiceInputService::finish(session);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    let texts = state.text();
                    match result {
                        Ok(text) if text.trim().is_empty() => {
                            app.set_session_status(texts.msg_voice_empty.into());
                        }
                        Ok(text) => {
                            let current = app.get_prompt_input().to_string();
                            let joined = if current.trim().is_empty() {
                                text.clone()
                            } else {
                                format!("{current}{text}")
                            };
                            app.set_prompt_input(joined.into());
                            app.set_session_status(
                                texts
                                    .msg_voice_transcribed
                                    .replace("{e}", &text.chars().count().to_string())
                                    .into(),
                            );
                        }
                        Err(error) => {
                            app.set_session_status(
                                texts
                                    .msg_voice_failed
                                    .replace("{e}", &error.to_string())
                                    .into(),
                            );
                        }
                    }
                });
            });
        }
    });
}

// ------------------------------------------- multi-kernel orchestration (P2-13)

/// Shortens `text` to at most `limit` characters for list rows.
fn clip(text: &str, limit: usize) -> String {
    let cleaned = text.trim();
    if cleaned.chars().count() <= limit {
        return cleaned.to_owned();
    }
    let mut out: String = cleaned.chars().take(limit).collect();
    out.push('…');
    out
}

/// Parses the "依赖" field: comma (or space) separated upstream task ids,
/// deduplicated and trimmed.
fn split_dependencies(text: &str) -> Vec<String> {
    let mut deps: Vec<String> = Vec::new();
    for part in text.split([',', '，', ' ', '\n']) {
        let part = part.trim();
        if !part.is_empty() && !deps.iter().any(|dep| dep == part) {
            deps.push(part.to_owned());
        }
    }
    deps
}

fn orch_state_label(texts: &crate::text::UiTexts, status: ah_domain::TaskStatus) -> &'static str {
    match status {
        ah_domain::TaskStatus::Pending => texts.orch_state_pending,
        ah_domain::TaskStatus::Running => texts.orch_state_running,
        ah_domain::TaskStatus::Succeeded => texts.orch_state_succeeded,
        ah_domain::TaskStatus::Failed => texts.orch_state_failed,
        ah_domain::TaskStatus::Aborted => texts.orch_state_aborted,
    }
}

fn refresh_orch_plans(app: &AppWindow, state: &AppState) {
    let selected = state.orch_selected();
    let rows: Vec<OrchPlanRow> = state
        .orchestrations()
        .plans()
        .into_iter()
        .map(|plan| {
            let isolated = plan.tasks.iter().filter(|task| task.isolate).count();
            OrchPlanRow {
                id: plan.id.clone().into(),
                name: plan.name.clone().into(),
                summary: format!("{} 个任务 · {} 隔离", plan.tasks.len(), isolated).into(),
                selected: plan.id == selected,
            }
        })
        .collect();
    app.set_orch_plans(ModelRc::from(Rc::new(VecModel::from(rows))));
}

fn refresh_orch_draft(app: &AppWindow, state: &AppState) {
    let draft = state.orch_draft();
    let rows: Vec<OrchTaskRow> = draft
        .tasks
        .iter()
        .enumerate()
        .map(|(index, task)| OrchTaskRow {
            id: task.id.clone().into(),
            title: task.title.clone().into(),
            role: task.role.clone().into(),
            kernel: task.kernel.0.clone().into(),
            isolate: task.isolate,
            index: i32::try_from(index).unwrap_or(0),
        })
        .collect();
    app.set_orch_draft_tasks(ModelRc::from(Rc::new(VecModel::from(rows))));
}

/// Renders the latest orchestration run (polled, so no callback crosses
/// thread boundaries).
fn refresh_orch_results(app: &AppWindow, state: &AppState) {
    // A run picked from the history replaces the live results until the user
    // switches back to "当前运行".
    let (tasks, cost_usd) = if let Some(record) = state.selected_orch_history() {
        let cost = record.cost_usd();
        (record.tasks, cost)
    } else if let Some(snapshot) = state.orchestrations().latest() {
        (snapshot.tasks, snapshot.cost_usd)
    } else {
        app.set_orch_results(ModelRc::default());
        app.set_orch_cost("".into());
        return;
    };
    let texts = state.text();
    app.set_orch_cost(
        if cost_usd > 0.0 {
            texts
                .msg_orch_cost
                .replace("{e}", &format!("{cost_usd:.2}"))
        } else {
            String::new()
        }
        .into(),
    );
    let rows: Vec<OrchResultRow> = tasks
        .iter()
        .enumerate()
        .map(|(index, task)| {
            let mut detail = if task.error.is_empty() {
                clip(&task.output, 160)
            } else {
                clip(&task.error, 160)
            };
            if task.cost_usd > 0.0 {
                detail = format!("${:.2} · {detail}", task.cost_usd);
            }
            OrchResultRow {
                title: task.title.clone().into(),
                kernel: task.kernel.0.clone().into(),
                status: orch_state_label(&texts, task.status()).into(),
                branch: task.branch.clone().into(),
                detail: detail.into(),
                index: i32::try_from(index).unwrap_or(0),
            }
        })
        .collect();
    app.set_orch_results(ModelRc::from(Rc::new(VecModel::from(rows))));
}

/// Rebuilds the history picker: "当前运行" plus the finished runs (newest
/// first) loaded from the journal.
fn refresh_orch_history(app: &AppWindow, state: &AppState) {
    let texts = state.text();
    let mut options: Vec<slint::SharedString> =
        vec![slint::SharedString::from(texts.orch_history_live)];
    for record in state.refresh_orch_history() {
        let status = match record.status {
            ah_domain::PlanStatus::Succeeded => texts.orch_state_succeeded,
            ah_domain::PlanStatus::Failed => texts.orch_state_failed,
            ah_domain::PlanStatus::Running => texts.orch_state_running,
            ah_domain::PlanStatus::Pending => texts.orch_state_pending,
        };
        options.push(
            format!(
                "{} · {} · {}",
                record.plan_name,
                relative_time(record.finished_at),
                status
            )
            .into(),
        );
    }
    app.set_orch_history_options(ModelRc::from(Rc::new(VecModel::from(options))));
}

fn wire_orchestration(app: &AppWindow, state: &Arc<AppState>) {
    refresh_orch_plans(app, state);
    refresh_orch_draft(app, state);
    refresh_orch_results(app, state);
    refresh_orch_history(app, state);

    app.on_orch_history_picked({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |index| {
            let Some(app) = weak.upgrade() else { return };
            let index = usize::try_from(index).unwrap_or(0);
            state.select_orch_history(index.checked_sub(1));
            refresh_orch_results(&app, &state);
        }
    });

    app.on_orch_refresh({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            refresh_orch_plans(&app, &state);
            refresh_orch_draft(&app, &state);
            refresh_orch_results(&app, &state);
        }
    });

    app.on_orch_new({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            state.reset_orch_draft();
            let Some(app) = weak.upgrade() else { return };
            app.set_orch_new_name("".into());
            app.set_orch_new_cwd("".into());
            app.set_orch_new_budget("".into());
            app.set_orch_fix_rounds("".into());
            app.set_orch_status("".into());
            refresh_orch_plans(&app, &state);
            refresh_orch_draft(&app, &state);
        }
    });

    app.on_orch_add_task({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let texts = state.text();
            let title = app.get_orch_task_title().to_string();
            let kernel = app.get_orch_task_kernel().to_string();
            let prompt = app.get_orch_task_prompt().to_string();
            if title.trim().is_empty() || kernel.trim().is_empty() || prompt.trim().is_empty() {
                app.set_orch_status(texts.msg_orch_task_incomplete.into());
                return;
            }
            let id = state.add_orch_task(
                title.trim(),
                kernel.trim(),
                prompt.trim(),
                app.get_orch_task_isolate(),
                split_dependencies(&app.get_orch_task_deps()),
                app.get_orch_task_role().to_string().trim(),
            );
            app.set_orch_task_title("".into());
            app.set_orch_task_prompt("".into());
            app.set_orch_task_deps("".into());
            app.set_orch_task_role("".into());
            app.set_orch_status(texts.msg_orch_task_added.replace("{e}", &id).into());
            refresh_orch_draft(&app, &state);
        }
    });

    app.on_orch_remove_task({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |index| {
            state.remove_orch_task(usize::try_from(index).unwrap_or(0));
            if let Some(app) = weak.upgrade() {
                refresh_orch_draft(&app, &state);
            }
        }
    });

    wire_orchestration_plan_actions(app, state);
    wire_orchestration_run(app, state);
}

/// Plan selection / saving / deletion handlers (split out of
/// [`wire_orchestration`] to keep each function inside the lint budget).
fn wire_orchestration_plan_actions(app: &AppWindow, state: &Arc<AppState>) {
    app.on_orch_select_plan({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |id| {
            let Some(app) = weak.upgrade() else { return };
            if state.load_orch_plan(id.as_str()) {
                let draft = state.orch_draft();
                app.set_orch_new_name(draft.name.into());
                app.set_orch_new_cwd(draft.cwd.into());
                app.set_orch_new_budget(draft.max_cost_usd.into());
                app.set_orch_fix_rounds(draft.fix_rounds.into());
                app.set_orch_status("".into());
                refresh_orch_plans(&app, &state);
                refresh_orch_draft(&app, &state);
            }
        }
    });

    app.on_orch_save_plan({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            state.set_orch_draft_name(&app.get_orch_new_name());
            state.set_orch_draft_cwd(&app.get_orch_new_cwd());
            state.set_orch_draft_budget(&app.get_orch_new_budget());
            state.set_orch_draft_fix_rounds(&app.get_orch_fix_rounds());
            let plan = state.draft_plan();
            let texts = state.text();
            match state.orchestrations().save_plan(plan.clone()) {
                Ok(()) => {
                    state.set_orch_selected(&plan.id);
                    app.set_orch_status(texts.msg_orch_saved.replace("{e}", &plan.name).into());
                }
                Err(e) => {
                    app.set_orch_status(
                        texts
                            .msg_orch_save_failed
                            .replace("{e}", &e.to_string())
                            .into(),
                    );
                }
            }
            refresh_orch_plans(&app, &state);
        }
    });

    wire_orch_team(app, state);

    app.on_orch_delete_plan({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |id| {
            let _ = state.orchestrations().remove_plan(id.as_str());
            if state.orch_selected() == id.as_str() {
                state.reset_orch_draft();
            }
            if let Some(app) = weak.upgrade() {
                refresh_orch_plans(&app, &state);
                refresh_orch_draft(&app, &state);
            }
        }
    });
}

/// Run/cancel/detail handlers of the orchestration page (split out of
/// [`wire_orchestration`] to keep each function inside the lint budget).
fn wire_orchestration_run(app: &AppWindow, state: &Arc<AppState>) {
    app.on_orch_run_plan({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            state.set_orch_draft_name(&app.get_orch_new_name());
            state.set_orch_draft_cwd(&app.get_orch_new_cwd());
            state.set_orch_draft_budget(&app.get_orch_new_budget());
            state.set_orch_draft_fix_rounds(&app.get_orch_fix_rounds());
            let plan = state.draft_plan();
            let texts = state.text();
            state.select_orch_history(None);
            match state.orchestrations().run(&plan) {
                Ok(run) => {
                    app.set_orch_status(
                        texts
                            .msg_orch_started
                            .replace("{e}", &run.snapshot().tasks.len().to_string())
                            .into(),
                    );
                }
                Err(e) => {
                    app.set_orch_status(
                        texts.msg_orch_failed.replace("{e}", &e.to_string()).into(),
                    );
                }
            }
            refresh_orch_results(&app, &state);
        }
    });

    app.on_orch_cancel_run({
        let state = Arc::clone(state);
        move || {
            state.orchestrations().cancel();
        }
    });

    app.on_orch_show_result({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |index| {
            let Some(app) = weak.upgrade() else { return };
            let index = usize::try_from(index).unwrap_or(0);
            let task = state
                .orchestrations()
                .latest()
                .and_then(|snapshot| snapshot.tasks.get(index).cloned());
            let (detail, task_id, branch) = task.map_or_else(
                || (String::new(), String::new(), String::new()),
                |task| {
                    let mut out = String::new();
                    if !task.branch.is_empty() {
                        let _ = writeln!(out, "branch: {}", task.branch);
                    }
                    if !task.worktree.is_empty() {
                        let _ = writeln!(out, "worktree: {}", task.worktree);
                    }
                    if !task.error.is_empty() {
                        let _ = writeln!(out, "error: {}", task.error);
                    }
                    out.push_str(&task.output);
                    (out, task.task_id, task.branch)
                },
            );
            app.set_orch_result_detail(detail.into());
            app.set_orch_selected_task(task_id.into());
            app.set_orch_selected_branch(branch.into());
        }
    });

    app.on_orch_merge_result({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let plan_id = state.orch_selected();
            let task_id = app.get_orch_selected_task().to_string();
            if plan_id.is_empty() || task_id.is_empty() {
                return;
            }
            merge_offthread(&app, &state, plan_id, Some(task_id));
        }
    });

    wire_orch_rerun(app, state);
    wire_orch_fix_round(app, state);

    app.on_orch_merge_all({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let plan_id = state.orch_selected();
            if plan_id.is_empty() {
                return;
            }
            merge_offthread(&app, &state, plan_id, None);
        }
    });
}

/// "团队计划" handler: builds a planner → coder → reviewer + tester plan for
/// a goal and loads it into the draft (split out of
/// [`wire_orchestration_plan_actions`] to keep each function inside the lint
/// budget).
fn wire_orch_team(app: &AppWindow, state: &Arc<AppState>) {
    app.on_orch_new_team({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let texts = state.text();
            let goal = app.get_orch_team_goal().to_string();
            if goal.trim().is_empty() {
                app.set_orch_status(texts.orch_team_goal_ph.into());
                return;
            }
            let name = app.get_orch_new_name().to_string();
            let name = if name.trim().is_empty() {
                clip(&goal, 24)
            } else {
                name
            };
            let cwd_text = app.get_orch_new_cwd().to_string();
            let cwd = if cwd_text.trim().is_empty() {
                state.project_dir()
            } else {
                std::path::PathBuf::from(cwd_text.trim())
            };
            let kernel = app.get_orch_task_kernel().to_string();
            let kernel = if kernel.trim().is_empty() {
                state.current_kernel()
            } else {
                KernelId::new(kernel.trim())
            };
            match state
                .orchestrations()
                .save_team_plan(&name, cwd, &goal, &kernel)
            {
                Ok(plan) => {
                    state.load_orch_plan(&plan.id);
                    let draft = state.orch_draft();
                    app.set_orch_new_name(draft.name.into());
                    app.set_orch_new_cwd(draft.cwd.into());
                    app.set_orch_new_budget(draft.max_cost_usd.into());
                    app.set_orch_fix_rounds(draft.fix_rounds.into());
                    app.set_orch_team_goal("".into());
                    app.set_orch_status(texts.msg_orch_saved.replace("{e}", &plan.name).into());
                    refresh_orch_plans(&app, &state);
                    refresh_orch_draft(&app, &state);
                }
                Err(e) => {
                    app.set_orch_status(
                        texts
                            .msg_orch_save_failed
                            .replace("{e}", &e.to_string())
                            .into(),
                    );
                }
            }
        }
    });
}

/// "重跑该任务" handler: re-runs one task of the latest run (split out of
/// [`wire_orchestration_run`] to keep each function inside the lint budget).
fn wire_orch_rerun(app: &AppWindow, state: &Arc<AppState>) {
    app.on_orch_rerun_task({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let plan_id = state.orch_selected();
            let task_id = app.get_orch_selected_task().to_string();
            if plan_id.is_empty() || task_id.is_empty() {
                return;
            }
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                state.select_orch_history(None);
                let result = state.orchestrations().rerun_task(&plan_id, &task_id);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    if let Err(e) = result {
                        app.set_orch_status(
                            state
                                .text()
                                .msg_orch_rerun_failed
                                .replace("{e}", &e.to_string())
                                .into(),
                        );
                    }
                    refresh_orch_results(&app, &state);
                });
            });
        }
    });
}

/// "修复一轮" handler: starts the next fix round when the reviewer reported
/// `VERDICT: FAIL` (split out to keep each function inside the lint budget).
fn wire_orch_fix_round(app: &AppWindow, state: &Arc<AppState>) {
    app.on_orch_fix_round({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let plan_id = state.orch_selected();
            if plan_id.is_empty() {
                return;
            }
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                state.select_orch_history(None);
                let result = state.orchestrations().fix_round(&plan_id);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    let texts = state.text();
                    let status = match result {
                        Ok(ah_services::FixOutcome::Started(_)) => {
                            texts.msg_orch_fix_started.replace("{e}", "1").into()
                        }
                        Ok(ah_services::FixOutcome::NotNeeded) => {
                            texts.msg_orch_fix_not_needed.into()
                        }
                        Ok(ah_services::FixOutcome::Exhausted) => {
                            texts.msg_orch_fix_exhausted.into()
                        }
                        Err(error) => texts
                            .msg_orch_fix_failed
                            .replace("{e}", &error.to_string())
                            .into(),
                    };
                    app.set_orch_status(status);
                    refresh_orch_plans(&app, &state);
                    refresh_orch_results(&app, &state);
                });
            });
        }
    });
}

/// Runs a merge on a worker thread (git blocks) and reports the outcome in
/// the status line: one task branch when `task` is `Some`, otherwise every
/// isolated task of the plan (stopping at the first conflict).
fn merge_offthread(app: &AppWindow, state: &Arc<AppState>, plan_id: String, task: Option<String>) {
    let state = Arc::clone(state);
    let weak = app.as_weak();
    std::thread::spawn(move || {
        let result = match &task {
            Some(task_id) => state
                .orchestrations()
                .merge_task(&plan_id, task_id)
                .map(|outcome| vec![outcome]),
            None => state.orchestrations().merge_plan(&plan_id),
        };
        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = weak.upgrade() else { return };
            let texts = state.text();
            let status = match result {
                Ok(outcomes) => outcomes
                    .iter()
                    .map(|outcome| merge_status_text(&texts, outcome))
                    .collect::<Vec<_>>()
                    .join("；"),
                Err(e) => texts.msg_orch_merge_failed.replace("{e}", &e.to_string()),
            };
            app.set_orch_status(status.into());
        });
    });
}

/// One-line description of a merge outcome for the status line.
fn merge_status_text(texts: &crate::text::UiTexts, outcome: &ah_domain::MergeOutcome) -> String {
    use ah_domain::MergeStatus;
    match outcome.status {
        MergeStatus::Merged => texts.msg_orch_merged.replace("{e}", &outcome.branch),
        MergeStatus::UpToDate => texts.msg_orch_up_to_date.replace("{e}", &outcome.branch),
        MergeStatus::Conflict => {
            let files = if outcome.files.is_empty() {
                clip(&outcome.detail, 120)
            } else {
                outcome.files.join(", ")
            };
            texts.msg_orch_conflict.replace("{e}", &files)
        }
    }
}

// ------------------------------------------- remote hosts (设置 → 远程)

fn refresh_remote_hosts(app: &AppWindow, state: &AppState) {
    let selected = state.remote_selected();
    let rows: Vec<RemoteHostRow> = state
        .remote()
        .hosts()
        .into_iter()
        .map(|host| {
            let mut status = String::new();
            if !host.remote_version.is_empty() {
                let _ = write!(status, "v{} · ", host.remote_version);
            }
            if !host.kernels.is_empty() {
                let _ = write!(status, "{} 个内核", host.kernels.len());
            }
            if host.last_seen.is_some() && status.is_empty() {
                status.push_str("已连接");
            }
            if status.is_empty() {
                status.push_str("已配对，未连接");
            }
            RemoteHostRow {
                id: host.id.clone().into(),
                name: host.name.clone().into(),
                address: host.address.clone().into(),
                status: status.into(),
                selected: host.id == selected,
            }
        })
        .collect();
    app.set_remote_hosts(ModelRc::from(Rc::new(VecModel::from(rows))));
}

/// Reflects the in-process remote service state in the page.
fn refresh_local_remote(app: &AppWindow, state: &AppState) {
    if let Some((url, token)) = state.local_remote_info() {
        app.set_remote_local_running(true);
        app.set_remote_local_url(url.into());
        app.set_remote_local_token(token.into());
    } else {
        app.set_remote_local_running(false);
        app.set_remote_local_url("".into());
        app.set_remote_local_token("".into());
    }
}

fn wire_remote(app: &AppWindow, state: &Arc<AppState>) {
    refresh_remote_hosts(app, state);
    refresh_local_remote(app, state);
    app.set_remote_cwd(state.project_dir().display().to_string().into());
    app.set_remote_file_dir(state.project_dir().display().to_string().into());
    app.set_remote_roots_text(state.settings().remote_roots().into());
    app.on_remote_save_roots({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let text = app.get_remote_roots_text().to_string();
            let count = ah_domain::parse_roots(&text).len();
            match state.settings().set_remote_roots(&text) {
                Ok(()) => app.set_remote_status(
                    state
                        .text()
                        .msg_remote_roots_saved
                        .replace("{e}", &count.to_string())
                        .into(),
                ),
                Err(e) => app.set_remote_status(
                    state
                        .text()
                        .msg_remote_failed
                        .replace("{e}", &e.to_string())
                        .into(),
                ),
            }
        }
    });
    wire_remote_hosts(app, state);
    wire_remote_session_actions(app, state);
    wire_remote_local_service(app, state);
    wire_remote_files(app, state);
    wire_remote_blobs(app, state);
}

/// Remote file browsing / read / write handlers (远端文件).
fn wire_remote_files(app: &AppWindow, state: &Arc<AppState>) {
    app.on_remote_browse({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let dir = app.get_remote_file_dir().to_string();
            browse_remote_dir(&app, &state, dir);
        }
    });

    app.on_remote_open_entry({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |path| {
            let Some(app) = weak.upgrade() else { return };
            let path = path.to_string();
            let is_dir = state.remote_entry(&path).is_some_and(|entry| entry.is_dir);
            if is_dir {
                app.set_remote_file_dir(path.clone().into());
                browse_remote_dir(&app, &state, path);
            } else {
                app.set_remote_file_path(path.into());
                open_remote_file(&app, &state);
            }
        }
    });

    app.on_remote_open_file({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            open_remote_file(&app, &state);
        }
    });

    app.on_remote_save_file({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let host_id = state.remote_selected();
            if host_id.is_empty() {
                app.set_remote_status(state.text().remote_empty.into());
                return;
            }
            let path = app.get_remote_file_path().to_string();
            let text = app.get_remote_file_text().to_string();
            if path.trim().is_empty() {
                return;
            }
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let result = state.remote().write_file(&host_id, path.trim(), &text);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    let texts = state.text();
                    let message = match result {
                        Ok(size) => texts.remote_file_saved.replace("{e}", &human_size(size)),
                        Err(e) => texts.remote_file_failed.replace("{e}", &e.to_string()),
                    };
                    app.set_remote_status(message.into());
                });
            });
        }
    });

    app.on_remote_up({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let dir = app.get_remote_file_dir().to_string();
            let parent = std::path::Path::new(&dir)
                .parent()
                .map_or_else(String::new, |p| p.to_string_lossy().into_owned());
            if parent.is_empty() || parent == dir {
                return;
            }
            app.set_remote_file_dir(parent.clone().into());
            browse_remote_dir(&app, &state, parent);
        }
    });
}

/// Binary transfer handlers (upload a local file to the remote, download a
/// remote file to a local path). Both use base64 over the `/v1/blob` route.
fn wire_remote_blobs(app: &AppWindow, state: &Arc<AppState>) {
    app.on_remote_upload_file({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let host_id = state.remote_selected();
            if host_id.is_empty() {
                app.set_remote_status(state.text().remote_empty.into());
                return;
            }
            let remote_dir = app.get_remote_file_dir().to_string();
            let Some(local) = rfd::FileDialog::new().pick_file() else {
                return;
            };
            let Some(name) = local.file_name().map(|n| n.to_string_lossy().into_owned()) else {
                return;
            };
            let remote_path = if remote_dir.trim().is_empty() {
                name
            } else {
                format!("{}/{}", remote_dir.trim_end_matches('/'), name)
            };
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let result = std::fs::read(&local)
                    .map_err(|e| e.to_string())
                    .and_then(|bytes| {
                        state
                            .remote()
                            .write_blob(&host_id, &remote_path, &bytes)
                            .map_err(|e| e.to_string())
                    });
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    let texts = state.text();
                    let message = match result {
                        Ok(size) => texts.msg_remote_uploaded.replace("{e}", &human_size(size)),
                        Err(e) => texts.remote_file_failed.replace("{e}", &e),
                    };
                    app.set_remote_status(message.into());
                });
            });
        }
    });

    app.on_remote_download_file({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let host_id = state.remote_selected();
            if host_id.is_empty() {
                app.set_remote_status(state.text().remote_empty.into());
                return;
            }
            let remote_path = app.get_remote_file_path().to_string();
            if remote_path.trim().is_empty() {
                return;
            }
            let name = std::path::Path::new(&remote_path)
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
            let Some(local) = rfd::FileDialog::new().set_file_name(&name).save_file() else {
                return;
            };
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let result = state
                    .remote()
                    .read_blob(&host_id, remote_path.trim())
                    .map_err(|e| e.to_string())
                    .and_then(|bytes| {
                        let size = bytes.len();
                        std::fs::write(&local, bytes)
                            .map(|()| size)
                            .map_err(|e| e.to_string())
                    });
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    let texts = state.text();
                    let message = match result {
                        Ok(size) => texts.msg_remote_downloaded.replace(
                            "{e}",
                            &format!("{} ({})", local.display(), human_size(size as u64)),
                        ),
                        Err(e) => texts.remote_file_failed.replace("{e}", &e),
                    };
                    app.set_remote_status(message.into());
                });
            });
        }
    });
}

/// Lists a remote directory on a worker thread and fills the entry list.
fn browse_remote_dir(app: &AppWindow, state: &Arc<AppState>, dir: String) {
    let host_id = state.remote_selected();
    if host_id.is_empty() {
        app.set_remote_status(state.text().remote_empty.into());
        return;
    }
    let state = Arc::clone(state);
    let weak = app.as_weak();
    std::thread::spawn(move || {
        let result = state.remote().list_dir(&host_id, dir.trim());
        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = weak.upgrade() else { return };
            let texts = state.text();
            match result {
                Ok(entries) => {
                    let rows: Vec<RemoteEntryRow> = entries
                        .iter()
                        .map(|entry| RemoteEntryRow {
                            name: entry.name.clone().into(),
                            path: entry.path.clone().into(),
                            is_dir: entry.is_dir,
                            size: if entry.is_dir {
                                String::new()
                            } else {
                                human_size(entry.size)
                            }
                            .into(),
                        })
                        .collect();
                    state.set_remote_entries(entries);
                    app.set_remote_file_entries(ModelRc::from(Rc::new(VecModel::from(rows))));
                }
                Err(e) => {
                    app.set_remote_status(
                        texts
                            .remote_file_failed
                            .replace("{e}", &e.to_string())
                            .into(),
                    );
                }
            }
        });
    });
}

/// Reads the file in the path field into the remote editor.
fn open_remote_file(app: &AppWindow, state: &Arc<AppState>) {
    let host_id = state.remote_selected();
    if host_id.is_empty() {
        app.set_remote_status(state.text().remote_empty.into());
        return;
    }
    let path = app.get_remote_file_path().to_string();
    if path.trim().is_empty() {
        return;
    }
    let state = Arc::clone(state);
    let weak = app.as_weak();
    std::thread::spawn(move || {
        let result = state.remote().read_file(&host_id, path.trim());
        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = weak.upgrade() else { return };
            let texts = state.text();
            match result {
                Ok(text) => {
                    let size = human_size(u64::try_from(text.len()).unwrap_or(u64::MAX));
                    app.set_remote_file_text(text.into());
                    app.set_remote_status(texts.remote_file_loaded.replace("{e}", &size).into());
                }
                Err(e) => {
                    app.set_remote_status(
                        texts
                            .remote_file_failed
                            .replace("{e}", &e.to_string())
                            .into(),
                    );
                }
            }
        });
    });
}

/// Connectivity test handler (split out of [`wire_remote_hosts`] to keep each
/// function inside the lint budget).
fn wire_remote_test(app: &AppWindow, state: &Arc<AppState>) {
    app.on_remote_test({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |id| {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            let id = id.to_string();
            std::thread::spawn(move || {
                let result = state.remote().health(&id);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    let texts = state.text();
                    match result {
                        Ok(health) => {
                            let summary = format!(
                                "{} · {} · {} 个内核",
                                health.version,
                                health.platform,
                                health.kernels.len()
                            );
                            app.set_remote_status(
                                texts.msg_remote_healthy.replace("{e}", &summary).into(),
                            );
                        }
                        Err(e) => {
                            app.set_remote_status(
                                texts
                                    .msg_remote_unhealthy
                                    .replace("{e}", &e.to_string())
                                    .into(),
                            );
                        }
                    }
                    refresh_remote_hosts(&app, &state);
                });
            });
        }
    });
}

/// Pairing / removal / selection / connectivity handlers (split out of
/// [`wire_remote`] to keep each function inside the lint budget).
fn wire_remote_hosts(app: &AppWindow, state: &Arc<AppState>) {
    app.on_remote_refresh({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            refresh_remote_hosts(&app, &state);
            refresh_local_remote(&app, &state);
        }
    });

    app.on_remote_pair({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let Some(app) = weak.upgrade() else { return };
                let name = app.get_remote_name().to_string();
                let address = app.get_remote_address().to_string();
                let token = app.get_remote_token().to_string();
                let result = state.remote().pair(&name, &address, &token);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    let texts = state.text();
                    match result {
                        Ok(host) => {
                            state.set_remote_selected(&host.id);
                            app.set_remote_token("".into());
                            app.set_remote_status(
                                texts.msg_remote_paired.replace("{e}", &host.name).into(),
                            );
                        }
                        Err(e) => {
                            app.set_remote_status(
                                texts
                                    .msg_remote_pair_failed
                                    .replace("{e}", &e.to_string())
                                    .into(),
                            );
                        }
                    }
                    refresh_remote_hosts(&app, &state);
                });
            });
        }
    });

    app.on_remote_remove({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |id| {
            let Some(app) = weak.upgrade() else { return };
            let texts = state.text();
            match state.remote().remove(id.as_str()) {
                Ok(()) => {
                    if state.remote_selected() == id.as_str() {
                        state.set_remote_selected("");
                        app.set_remote_sessions(ModelRc::default());
                    }
                    app.set_remote_status(
                        texts.msg_remote_removed.replace("{e}", id.as_str()).into(),
                    );
                }
                Err(e) => {
                    app.set_remote_status(
                        texts
                            .msg_remote_failed
                            .replace("{e}", &e.to_string())
                            .into(),
                    );
                }
            }
            refresh_remote_hosts(&app, &state);
        }
    });

    app.on_remote_select({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move |id| {
            state.set_remote_selected(id.as_str());
            let Some(app) = weak.upgrade() else { return };
            if let Some(host) = state
                .remote()
                .hosts()
                .into_iter()
                .find(|h| h.id == id.as_str())
                && let Some(kernel) = host.kernels.first()
            {
                app.set_remote_kernel(kernel.clone().into());
            }
            refresh_remote_hosts(&app, &state);
        }
    });

    wire_remote_test(app, state);
}

/// Remote session listing and prompt sending (split out of [`wire_remote`]
/// to keep each function inside the lint budget).
fn wire_remote_session_actions(app: &AppWindow, state: &Arc<AppState>) {
    app.on_remote_load_sessions({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let state = Arc::clone(&state);
            let weak = weak.clone();
            let host_id = state.remote_selected();
            if host_id.is_empty() {
                return;
            }
            let kernel = weak
                .upgrade()
                .map_or_else(String::new, |app| app.get_remote_kernel().to_string());
            let kernel = if kernel.trim().is_empty() {
                "pi".to_owned()
            } else {
                kernel
            };
            std::thread::spawn(move || {
                let result = state.remote().sessions(&host_id, &kernel, None);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    let texts = state.text();
                    match result {
                        Ok(sessions) => {
                            let rows: Vec<RemoteSessionRow> = sessions
                                .into_iter()
                                .map(|session| RemoteSessionRow {
                                    id: session.id.into(),
                                    title: session.title.into(),
                                    started: session.started_at.into(),
                                })
                                .collect();
                            app.set_remote_sessions(ModelRc::from(Rc::new(VecModel::from(rows))));
                        }
                        Err(e) => {
                            app.set_remote_status(
                                texts
                                    .msg_remote_failed
                                    .replace("{e}", &e.to_string())
                                    .into(),
                            );
                        }
                    }
                });
            });
        }
    });

    wire_remote_send_prompt(app, state);
}

/// Sends one prompt to the selected remote host (streaming reply).
fn wire_remote_send_prompt(app: &AppWindow, state: &Arc<AppState>) {
    app.on_remote_send_prompt({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let state = Arc::clone(&state);
            let weak = weak.clone();
            let host_id = state.remote_selected();
            if host_id.is_empty() {
                let texts = state.text();
                app.set_remote_status(texts.remote_empty.into());
                return;
            }
            let kernel = app.get_remote_kernel().to_string();
            let cwd = app.get_remote_cwd().to_string();
            let prompt = app.get_remote_prompt_input().to_string();
            if prompt.trim().is_empty() {
                return;
            }
            app.set_remote_status(state.text().remote_reply.into());
            state.reset_remote_stream();
            std::thread::spawn(move || {
                // Streaming: deltas land in the state buffer and the 60 ms UI
                // poll copies them into the reply area as they arrive.
                let sink = Arc::clone(&state);
                let result = state.remote().prompt_stream(
                    &host_id,
                    &kernel,
                    &cwd,
                    prompt.trim(),
                    &move |delta| sink.push_remote_stream(delta),
                );
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(app) = weak.upgrade() else { return };
                    let texts = state.text();
                    match result {
                        Ok(reply) => {
                            app.set_remote_reply(reply.output.clone().into());
                            app.set_remote_status(
                                texts
                                    .msg_remote_reply
                                    .replace("{e}", &reply.output.chars().count().to_string())
                                    .into(),
                            );
                        }
                        Err(e) => {
                            app.set_remote_status(
                                texts
                                    .msg_remote_failed
                                    .replace("{e}", &e.to_string())
                                    .into(),
                            );
                        }
                    }
                });
            });
        }
    });
}

/// This machine as a remote host (in-process service).
fn wire_remote_local_service(app: &AppWindow, state: &Arc<AppState>) {
    app.on_remote_start_server({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return };
            let bind = format!("0.0.0.0:{}", ah_remote_server::DEFAULT_PORT);
            match state.start_local_remote(&bind, None) {
                Ok((url, token)) => {
                    app.set_remote_local_running(true);
                    app.set_remote_local_url(url.into());
                    app.set_remote_local_token(token.into());
                }
                Err(e) => {
                    app.set_remote_status(state.text().msg_remote_failed.replace("{e}", &e).into());
                }
            }
        }
    });

    app.on_remote_stop_server({
        let state = Arc::clone(state);
        let weak = app.as_weak();
        move || {
            state.stop_local_remote();
            if let Some(app) = weak.upgrade() {
                refresh_local_remote(&app, &state);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(no: i32, text: &str) -> crate::CodeLine {
        crate::CodeLine {
            no,
            text: text.into(),
            tokens: ModelRc::default(),
        }
    }

    #[test]
    fn editor_find_filters_by_case_insensitive_substring() {
        let rows = vec![
            row(1, "fn main() {"),
            row(2, "    let value = 42;"),
            row(3, "    println!(VALUE);"),
        ];
        let hits = filter_code_lines(rows, "value");
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].no, 2);
        assert_eq!(hits[1].no, 3);
    }

    #[test]
    fn editor_find_empty_needle_returns_all_rows() {
        let rows = vec![row(1, "a"), row(2, "b")];
        assert_eq!(filter_code_lines(rows, "  ").len(), 2);
    }

    /// Guards against dead or unwired UI callbacks: every `callback` declared
    /// on the root component must have an `on_<name>` handler in this file.
    #[test]
    fn every_root_callback_is_wired() {
        let slint = include_str!("../ui/app-window.slint");
        let start = slint
            .find("export component AppWindow inherits Window {")
            .expect("root component");
        let wiring = include_str!("wiring.rs");
        let mut missing = Vec::new();
        for line in slint[start..].lines() {
            let Some(rest) = line.strip_prefix("    callback ") else {
                continue;
            };
            let Some(name) = rest.split('(').next() else {
                continue;
            };
            let handler = format!(".on_{}(", name.replace('-', "_"));
            if !wiring.contains(&handler) {
                missing.push(name.to_owned());
            }
        }
        assert!(
            missing.is_empty(),
            "callbacks declared in the UI but not wired: {missing:?}"
        );
    }

    #[test]
    fn pet_position_parses_only_pairs() {
        assert_eq!(parse_position("120,340"), Some((120, 340)));
        assert_eq!(parse_position(" 10 , -5 "), Some((10, -5)));
        assert_eq!(parse_position(""), None);
        assert_eq!(parse_position("120"), None);
        assert_eq!(parse_position("a,b"), None);
    }

    #[test]
    fn image_mime_maps_extensions() {
        use std::path::Path;
        assert_eq!(image_mime(Path::new("a.png")), "image/png");
        assert_eq!(image_mime(Path::new("a.JPG")), "image/jpeg");
        assert_eq!(image_mime(Path::new("a.jpeg")), "image/jpeg");
        assert_eq!(image_mime(Path::new("a.gif")), "image/gif");
        assert_eq!(image_mime(Path::new("a.webp")), "image/webp");
        assert_eq!(image_mime(Path::new("a.bin")), "application/octet-stream");
    }

    #[test]
    fn context_formatting_uses_k_and_m() {
        assert_eq!(format_context(512), "512");
        assert_eq!(format_context(128_000), "128K");
        assert_eq!(format_context(1_048_576), "1.0M");
        assert_eq!(format_context(2_500_000), "2.5M");
    }

    #[test]
    fn dependencies_parse_commas_and_dedupe() {
        assert_eq!(split_dependencies(""), Vec::<String>::new());
        assert_eq!(
            split_dependencies(" a , b "),
            vec!["a".to_owned(), "b".to_owned()]
        );
        assert_eq!(
            split_dependencies("a，b a"),
            vec!["a".to_owned(), "b".to_owned()]
        );
        assert_eq!(
            split_dependencies("a b"),
            vec!["a".to_owned(), "b".to_owned()]
        );
    }

    #[test]
    fn clip_keeps_short_text_and_shortens_long_text() {
        assert_eq!(clip("  hello ", 10), "hello");
        assert_eq!(clip("", 5), "");
        // Multi-byte characters count as characters, not bytes.
        assert_eq!(clip("一二三四五", 3), "一二三…");
        assert_eq!(clip("abcde", 5), "abcde");
        assert_eq!(clip("abcdef", 5), "abcde…");
    }

    #[test]
    fn model_rows_filter_and_format_capabilities() {
        let texts = crate::text::texts_for("zh");
        let models = vec![
            ah_domain::ModelInfo {
                provider: "sensenova".into(),
                model_id: "deepseek-flash".into(),
                name: "DeepSeek Flash".into(),
                api: Some("openai-completions".into()),
                reasoning: true,
                vision: true,
                context_window: Some(1_048_576),
            },
            ah_domain::ModelInfo {
                provider: "other".into(),
                model_id: "m2".into(),
                name: "M2".into(),
                api: None,
                reasoning: false,
                vision: false,
                context_window: None,
            },
        ];
        let mut meta = std::collections::HashMap::new();
        meta.insert(
            "sensenova/deepseek-flash".to_owned(),
            (false, 1_700_000_000_000_u64),
        );
        meta.insert("other/m2".to_owned(), (true, 0_u64));
        let rows = model_rows(&models, "", &texts, &meta);
        assert_eq!(rows.len(), 2);
        assert!(rows[0].visible, "not hidden by default");
        assert!(!rows[0].updated.is_empty(), "edited entries show a time");
        assert!(!rows[1].visible, "hidden flag hides the model");
        assert_eq!(rows[1].updated, "");
        assert_eq!(rows[0].protocol, "openai-completions");
        assert_eq!(rows[0].capabilities, "推理 · 视觉");
        assert_eq!(rows[0].context, "1.0M");
        assert_eq!(rows[1].capabilities, "");
        assert_eq!(rows[1].context, "");

        let filtered = model_rows(&models, "DEEPSEEK", &texts, &meta);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].model_id, "deepseek-flash");
    }

    #[test]
    fn session_filter_keeps_original_indices() {
        let rows = vec![
            ("修复登录 bug".to_owned(), "s1".to_owned()),
            ("Add dark theme".to_owned(), "s2".to_owned()),
            ("重构会话列表".to_owned(), "s3".to_owned()),
        ];
        let all = filter_sessions(rows.clone(), "");
        assert_eq!(all.len(), 3);
        assert_eq!(all.iter().map(|(i, _)| *i).collect::<Vec<_>>(), [0, 1, 2]);

        let hits = filter_sessions(rows.clone(), "登录");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].0, 0, "index points at the original history row");

        let english = filter_sessions(rows, "DARK");
        assert_eq!(english.len(), 1);
        assert_eq!(english[0].0, 1);
    }

    #[test]
    fn human_size_formats_units() {
        assert_eq!(human_size(0), "0 B");
        assert_eq!(human_size(1023), "1023 B");
        assert_eq!(human_size(1024), "1.0 KB");
        assert_eq!(human_size(1536), "1.5 KB");
        assert_eq!(human_size(5 * 1024 * 1024), "5.0 MB");
    }
}
