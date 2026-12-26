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
    pub btn_attach: &'static str,
    pub btn_replay: &'static str,
    pub msg_replay_started: &'static str,
    pub msg_replay_no_prompt: &'static str,
    pub msg_attach_failed: &'static str,
    pub label_project: &'static str,
    pub label_sessions_group: &'static str,
    pub msg_session_selected: &'static str,
    pub side_workspace: &'static str,
    pub side_tools: &'static str,
    pub msg_no_sessions: &'static str,
    pub hint_no_sessions: &'static str,
    pub hint_keys: &'static str,
    pub th_name: &'static str,
    pub th_protocol: &'static str,
    pub th_models: &'static str,
    pub th_badge: &'static str,
    pub th_updated: &'static str,
    pub th_gateway: &'static str,
    pub th_actions: &'static str,
    pub ph_filter_providers: &'static str,
    pub btn_mask_accounts: &'static str,
    pub btn_new_provider: &'static str,
    pub page_models_subtitle: &'static str,
    pub label_local_gateway: &'static str,
    pub icon_classic: &'static str,
    pub icon_daming: &'static str,
    pub icon_quantum: &'static str,
    pub ph_search_settings: &'static str,
    pub page_settings_general_sub: &'static str,
    pub nav_settings_overview: &'static str,
    pub ov_subtitle: &'static str,
    pub ov_default_model: &'static str,
    pub ov_default_model_hint: &'static str,
    pub ov_from: &'static str,
    pub ov_manage_models: &'static str,
    pub ov_environment: &'static str,
    pub ov_cli_path: &'static str,
    pub ov_config_dir: &'static str,
    pub ov_platform: &'static str,
    pub ov_providers_label: &'static str,
    pub ov_models_label: &'static str,
    pub ov_quick_actions: &'static str,
    pub btn_manage_providers: &'static str,
    pub btn_reload_config: &'static str,
    pub btn_open_config_dir: &'static str,
    pub nav_settings_general: &'static str,
    pub nav_settings_ai: &'static str,
    pub nav_settings_providers: &'static str,
    pub nav_settings_prompts: &'static str,
    pub nav_settings_agents: &'static str,
    pub nav_settings_workspace: &'static str,
    pub nav_voice: &'static str,
    pub nav_shortcuts: &'static str,
    pub nav_menu_order: &'static str,
    pub nav_themes: &'static str,
    pub nav_pet: &'static str,
    pub nav_market: &'static str,
    pub label_app_icon: &'static str,
    pub hint_icon_theme: &'static str,
    pub label_glow_app: &'static str,
    pub label_glow_screen: &'static str,
    pub label_glow_input: &'static str,
    pub lang_system: &'static str,
    pub theme_soft_light: &'static str,
    pub section_defaults: &'static str,
    pub label_default_tools: &'static str,
    pub label_default_perms: &'static str,
    pub label_default_agent: &'static str,
    pub page_settings_ai_sub: &'static str,
    pub page_console_title: &'static str,
    pub page_console_sub: &'static str,
    pub console_unavailable: &'static str,
    pub console_unavailable_hint: &'static str,
    pub opt_tools_all: &'static str,
    pub opt_tools_allowlist: &'static str,
    pub shortcuts_sub: &'static str,
    pub shortcut_send: &'static str,
    pub shortcut_queue: &'static str,
    pub shortcut_newline: &'static str,
    pub shortcut_stop: &'static str,
    pub themes_sub: &'static str,
    pub label_accent: &'static str,
    pub themes_hint: &'static str,
    pub menu_order_sub: &'static str,
    pub opt_full_access: &'static str,
    pub opt_agent_mode: &'static str,
    pub label_waterfall_run: &'static str,
    pub artifact_created: &'static str,
    pub artifact_modified: &'static str,
    pub artifact_deleted: &'static str,
    pub msg_no_run_selected: &'static str,
    pub nav_console: &'static str,
    pub page_console: &'static str,
    pub msg_console_todo: &'static str,
    pub msg_coming_soon: &'static str,
    pub shortcut_palette: &'static str,
    pub shortcut_open_settings: &'static str,
    pub shortcut_new_session: &'static str,
    pub shortcut_close_tab: &'static str,
    pub shortcuts_recording_hint: &'static str,
    pub shortcuts_recording_badge: &'static str,
    pub btn_reset_defaults: &'static str,
    pub voice_sub: &'static str,
    pub voice_enable: &'static str,
    pub voice_service: &'static str,
    pub voice_account: &'static str,
    pub voice_account_ph: &'static str,
    pub voice_base_url: &'static str,
    pub voice_model: &'static str,
    pub voice_timbre: &'static str,
    pub voice_protocol: &'static str,
    pub voice_api_key: &'static str,
    pub voice_key_ph: &'static str,
    pub pet_sub: &'static str,
    pub pet_banner: &'static str,
    pub pet_packs: &'static str,
    pub pet_import_zip: &'static str,
    pub pet_import_folder: &'static str,
    pub market_sub: &'static str,
    pub market_tab_themes: &'static str,
    pub market_tab_installed: &'static str,
    pub market_search_ph: &'static str,
    pub market_loading: &'static str,
    pub prompts_sub: &'static str,
    pub instructions_global_tab: &'static str,
    pub instructions_project_tab: &'static str,
    pub instructions_hint: &'static str,
    pub instructions_new_session_hint: &'static str,
    pub console_tabs: &'static str,
    pub lbl_ov_runs: &'static str,
    pub lbl_ov_spend: &'static str,
    pub lbl_ov_checkpoints: &'static str,
    pub lbl_ov_prompts: &'static str,
    pub lbl_stats_avg: &'static str,
    pub msg_queued: &'static str,
    pub hint_queue: &'static str,
    pub btn_abort: &'static str,
    pub btn_retry: &'static str,
    pub btn_fork: &'static str,
    pub btn_checkpoint: &'static str,
    pub checkpoints_title: &'static str,
    pub checkpoints_restore: &'static str,
    pub msg_checkpoint_saved: &'static str,
    pub msg_checkpoint_failed: &'static str,
    pub btn_resume: &'static str,
    pub btn_send: &'static str,
    pub btn_up: &'static str,
    pub btn_save: &'static str,
    pub btn_refresh: &'static str,
    pub btn_stage_all: &'static str,
    pub btn_commit: &'static str,
    pub btn_test: &'static str,
    pub btn_edit: &'static str,
    pub btn_duplicate: &'static str,
    pub btn_import: &'static str,
    pub btn_delete: &'static str,
    pub btn_preview: &'static str,
    pub btn_switch: &'static str,
    pub ph_project: &'static str,
    pub ph_mcp_name: &'static str,
    pub ph_mcp_target: &'static str,
    pub btn_add: &'static str,
    pub msg_mcp_added: &'static str,
    pub msg_mcp_removed: &'static str,
    pub msg_mcp_failed: &'static str,
    pub nav_prompts: &'static str,
    pub page_prompts: &'static str,
    pub ph_prompt_name: &'static str,
    pub msg_editing_hint: &'static str,
    pub msg_prompt_saved: &'static str,
    pub msg_prompt_deleted: &'static str,
    pub msg_prompt_failed: &'static str,
    pub msg_prompt_filled: &'static str,
    pub prompts_hint: &'static str,
    pub nav_agents: &'static str,
    pub nav_models: &'static str,
    pub page_models: &'static str,
    pub page_models_title: &'static str,
    pub models_tab_providers: &'static str,
    pub models_tab_models: &'static str,
    pub models_tab_usage: &'static str,
    pub models_catalog_hint: &'static str,
    pub msg_models_catalog: &'static str,
    pub msg_models_catalog_failed: &'static str,
    pub page_agents: &'static str,
    pub ph_agent_name: &'static str,
    pub ph_agent_description: &'static str,
    pub msg_agent_saved: &'static str,
    pub msg_agent_deleted: &'static str,
    pub msg_agent_failed: &'static str,
    pub agents_hint: &'static str,
    pub btn_open_logs: &'static str,
    pub section_tools: &'static str,
    pub ph_tools: &'static str,
    pub btn_save_tools: &'static str,
    pub tools_hint: &'static str,
    pub msg_tools_saved: &'static str,
    pub msg_tools_failed: &'static str,
    pub msg_budget_exceeded: &'static str,
    pub section_budget: &'static str,
    pub ph_budget: &'static str,
    pub btn_save_budget: &'static str,
    pub msg_budget_saved: &'static str,
    pub msg_ai_saved: &'static str,
    pub msg_reloaded_native: &'static str,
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
    pub msg_written: &'static str,
    pub msg_switch_kernel_failed: &'static str,
    pub msg_activate_failed: &'static str,
    pub msg_editing: &'static str,
    pub msg_imported: &'static str,
    pub msg_import_failed: &'static str,
    pub msg_delete_failed: &'static str,
    pub msg_probing: &'static str,
    pub msg_probe_result: &'static str,
    pub msg_probe_failed: &'static str,
    pub msg_name_url_required: &'static str,
    pub msg_saved: &'static str,
    pub msg_add_failed: &'static str,
    pub msg_no_session: &'static str,
    pub msg_model_failed: &'static str,
    pub msg_thinking_failed: &'static str,
    pub msg_start_failed: &'static str,
    pub msg_still_running: &'static str,
    pub msg_send_failed: &'static str,
    pub msg_abort_failed: &'static str,
    pub msg_dir_unreadable: &'static str,
    pub msg_file_unreadable: &'static str,
    pub msg_save_ok: &'static str,
    pub msg_save_failed: &'static str,
    pub msg_not_a_repo: &'static str,
    pub msg_diff_failed: &'static str,
    pub msg_stage_failed: &'static str,
    pub msg_commit_empty: &'static str,
    pub msg_commit_ok: &'static str,
    pub msg_commit_failed: &'static str,
    pub msg_tree_clean: &'static str,
    pub msg_change_count: &'static str,
    pub msg_git_failed: &'static str,
    pub msg_runs_count: &'static str,
    pub msg_reloaded: &'static str,
    pub msg_externally_modified: &'static str,
    pub msg_file_deleted: &'static str,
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
    btn_attach: "附件",
    btn_replay: "重放",
    msg_replay_started: "已重放该运行的提示词（新会话）",
    msg_replay_no_prompt: "该运行没有记录原始提示词，无法重放",
    msg_attach_failed: "选择文件失败：{e}",
    label_project: "项目",
    label_sessions_group: "会话",
    msg_session_selected: "已选择会话，可继续或分叉",
    side_workspace: "工作区",
    side_tools: "工具",
    msg_no_sessions: "暂无会话",
    hint_no_sessions: "无需打开项目，直接发送消息即可创建。",
    hint_keys: "Enter 发送 · ⌘+Enter 加入队列 · Shift+Enter 换行 · Esc 终止",
    th_name: "名称",
    th_protocol: "协议",
    th_models: "模型数",
    th_badge: "标识",
    th_updated: "更新时间",
    th_gateway: "网关",
    th_actions: "操作",
    ph_filter_providers: "筛选提供商...",
    btn_mask_accounts: "账号打码",
    btn_new_provider: "新建提供商",
    page_models_subtitle: "统一管理提供商、访问凭证与模型能力",
    label_local_gateway: "本地网关",
    icon_classic: "经典",
    icon_daming: "大明",
    icon_quantum: "量子",
    ph_search_settings: "搜索设置...",
    page_settings_general_sub: "语言、主题、对话名称与光圈",
    nav_settings_overview: "概览",
    ov_subtitle: "查看当前模型、内核环境与常用操作",
    ov_default_model: "默认模型",
    ov_default_model_hint: "用于未单独选择模型的会话；已选模型以工作台为准。",
    ov_from: "来自",
    ov_manage_models: "管理模型",
    ov_environment: "环境信息",
    ov_cli_path: "CLI 路径",
    ov_config_dir: "配置目录",
    ov_platform: "平台",
    ov_providers_label: "提供商",
    ov_models_label: "模型",
    ov_quick_actions: "快捷操作",
    btn_manage_providers: "管理提供商",
    btn_reload_config: "重载配置",
    btn_open_config_dir: "打开配置目录",
    nav_settings_general: "通用",
    nav_settings_ai: "AI",
    nav_settings_providers: "提供商",
    nav_settings_prompts: "指令",
    nav_settings_agents: "子智能体",
    nav_settings_workspace: "项目与日志",
    nav_voice: "实时语音",
    nav_shortcuts: "快捷键",
    nav_menu_order: "更多菜单顺序",
    nav_themes: "主题",
    nav_pet: "桌宠",
    nav_market: "资源市场",
    label_app_icon: "应用图标",
    hint_icon_theme: "跟随主题 · 大明主题使用红金图标",
    label_glow_app: "程序光圈",
    label_glow_screen: "屏幕光圈",
    label_glow_input: "输入框火焰效果",
    lang_system: "跟随系统",
    theme_soft_light: "柔和浅色",
    section_defaults: "新会话默认设置",
    label_default_tools: "默认工具预设",
    label_default_perms: "默认权限模式",
    label_default_agent: "默认智能体模式",
    page_settings_ai_sub: "设置助手的思考方式、上下文使用和错误重试。",
    page_console_title: "HARNESS 控制台",
    page_console_sub: "由当前智能体内核驱动",
    console_unavailable: "Harness 状态暂不可用",
    console_unavailable_hint: "启动或继续该会话，然后刷新 Inspector。",
    opt_tools_all: "全部工具",
    opt_tools_allowlist: "遵循工具白名单",
    shortcuts_sub: "会话输入与运行控制的内置快捷键",
    shortcut_send: "发送消息",
    shortcut_queue: "加入队列",
    shortcut_newline: "输入框换行",
    shortcut_stop: "终止运行",
    themes_sub: "选择界面的强调色调",
    label_accent: "强调色",
    themes_hint: "立即生效并持久化",
    menu_order_sub: "控制左侧导航栏显示哪些入口",
    opt_full_access: "完全访问权限",
    opt_agent_mode: "智能体",
    label_waterfall_run: "选择运行",
    artifact_created: "新建",
    artifact_modified: "修改",
    artifact_deleted: "删除",
    msg_no_run_selected: "先选择一次运行",
    nav_console: "控制台",
    page_console: "Harness 控制台",
    msg_console_todo: "该视图暂未实现",
    msg_coming_soon: "该功能即将上线，敬请期待",
    shortcut_palette: "打开命令面板",
    shortcut_open_settings: "打开设置",
    shortcut_new_session: "新建会话",
    shortcut_close_tab: "关闭当前标签页",
    shortcuts_recording_hint: "按下新组合键（含修饰键）。Esc 取消，退格清除。",
    shortcuts_recording_badge: "按键…",
    btn_reset_defaults: "恢复默认",
    voice_sub: "与语音模型实时交谈，并查看对话记录。",
    voice_enable: "启用实时语音",
    voice_service: "语音服务",
    voice_account: "服务账号",
    voice_account_ph: "使用独立 API 密钥",
    voice_base_url: "API 基础地址",
    voice_model: "语音模型",
    voice_timbre: "音色",
    voice_protocol: "协议",
    voice_api_key: "API 密钥",
    voice_key_ph: "请先添加 API 密钥。",
    pet_sub: "大肥鱼桌面宠物：窗口、同步与气泡",
    pet_banner: "已保留这只桌宠，但对应资源包尚未安装。可打开资源市场获取。",
    pet_packs: "宠物包",
    pet_import_zip: "导入 ZIP…",
    pet_import_folder: "导入文件夹…",
    market_sub: "从资源清单安装主题与桌面宠物",
    market_tab_themes: "主题",
    market_tab_installed: "已安装",
    market_search_ph: "搜索资源包",
    market_loading: "资源包列表暂不可用，稍后刷新重试。",
    prompts_sub: "设置助手在所有任务或指定项目中遵循的指令。",
    instructions_global_tab: "全局",
    instructions_project_tab: "选择项目",
    instructions_hint: "助手在每个项目中都会遵循这些指令。",
    instructions_new_session_hint: "更改对新会话生效。请新建会话以使用更新后的指令。",
    console_tabs: "插件,概览,运行,运行详情,运行树,运行对比,时间线,轨迹瀑布图,产物,策略,检查点,恢复,评估,诊断,项目,上下文,工具,会话,统计",
    lbl_ov_runs: "运行次数",
    lbl_ov_spend: "累计花费",
    lbl_ov_checkpoints: "检查点",
    lbl_ov_prompts: "提示词模板",
    lbl_stats_avg: "平均单次花费",
    msg_queued: "已加入队列（⌘+Enter），当前轮结束后自动发送 · 待发 {e} 条",
    hint_queue: "运行中 · ⌘+Enter 加入队列",
    btn_abort: "中断",
    btn_retry: "重试",
    btn_fork: "副本",
    btn_checkpoint: "存检查点",
    checkpoints_title: "检查点",
    checkpoints_restore: "从此恢复",
    msg_checkpoint_saved: "已保存检查点",
    msg_checkpoint_failed: "检查点失败：{e}",
    btn_resume: "恢复",
    btn_send: "发送",
    btn_up: "上级",
    btn_save: "保存",
    btn_refresh: "刷新",
    btn_stage_all: "全部暂存",
    btn_commit: "提交",
    btn_test: "测试",
    btn_edit: "编辑",
    btn_duplicate: "复制",
    btn_import: "导入",
    btn_delete: "删除",
    btn_preview: "预览",
    btn_switch: "切换",
    ph_project: "项目目录路径",
    ph_mcp_name: "名称",
    ph_mcp_target: "命令或 URL",
    btn_add: "添加",
    msg_mcp_added: "已添加 {e}",
    msg_mcp_removed: "已删除 {e}",
    msg_mcp_failed: "MCP 操作失败：{e}",
    nav_prompts: "提示词",
    page_prompts: "提示词",
    ph_prompt_name: "模板名称",
    msg_editing_hint: "正在编辑已有模板，保存将覆盖",
    msg_prompt_saved: "已保存模板",
    msg_prompt_deleted: "已删除 {e}",
    msg_prompt_failed: "提示词操作失败：{e}",
    msg_prompt_filled: "已填入会话输入框",
    prompts_hint: "",
    nav_agents: "Agents",
    nav_models: "模型",
    page_models: "模型",
    page_models_title: "模型",
    models_tab_providers: "提供商",
    models_tab_models: "模型",
    models_tab_usage: "用量与额度",
    models_catalog_hint: "从内核目录加载可用模型（无需启动会话）",
    msg_models_catalog: "共 {e} 个模型",
    msg_models_catalog_failed: "模型目录加载失败：{e}",
    page_agents: "Agents",
    ph_agent_name: "名称（英文短横线）",
    ph_agent_description: "一句话描述",
    msg_agent_saved: "已保存 Agent 定义",
    msg_agent_deleted: "已删除 {e}",
    msg_agent_failed: "Agent 操作失败：{e}",
    agents_hint: "保存为 <名称>.md（frontmatter + 正文）",
    btn_open_logs: "打开日志目录",
    section_tools: "工具白名单",
    ph_tools: "逗号分隔，如 read,edit（留空不限制）",
    btn_save_tools: "保存白名单",
    tools_hint: "下次新建会话生效",
    msg_tools_saved: "工具白名单已保存",
    msg_tools_failed: "保存失败：{e}",
    msg_budget_exceeded: "已达到预算上限，发送已停止；可在设置页调整或清零",
    section_budget: "预算上限（美元/会话）",
    ph_budget: "如 0.50（0 = 不限制）",
    btn_save_budget: "保存预算",
    msg_budget_saved: "预算已保存",
    msg_ai_saved: "已写入内核设置",
    msg_reloaded_native: "已从内核重新加载",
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
    msg_written: "已写入内核配置",
    msg_switch_kernel_failed: "切换内核失败：{e}",
    msg_activate_failed: "启用失败：{e}",
    msg_editing: "正在编辑 {id}，改完点“保存修改”",
    msg_imported: "已导入，可编辑后启用",
    msg_import_failed: "导入失败：{e}",
    msg_delete_failed: "删除失败：{e}",
    msg_probing: "正在检测 {id} …",
    msg_probe_result: "{id}：{e}",
    msg_probe_failed: "检测失败：{e}",
    msg_name_url_required: "名称与 Base URL 必填",
    msg_saved: "已保存",
    msg_add_failed: "添加失败：{e}",
    msg_no_session: "没有可恢复的会话",
    msg_model_failed: "切换模型失败：{e}",
    msg_thinking_failed: "设置思考等级失败：{e}",
    msg_start_failed: "启动失败：{e}",
    msg_still_running: "正在运行，请先中断或等待完成",
    msg_send_failed: "发送失败：{e}",
    msg_abort_failed: "中断失败：{e}",
    msg_dir_unreadable: "打开失败：目录不可读",
    msg_file_unreadable: "打开失败：文件不可读",
    msg_save_ok: "已保存 {e}",
    msg_save_failed: "保存失败：{e}",
    msg_not_a_repo: "当前目录不是 Git 仓库",
    msg_diff_failed: "diff 失败：{e}",
    msg_stage_failed: "暂存失败：{e}",
    msg_commit_empty: "提交信息不能为空",
    msg_commit_ok: "已提交 {e}",
    msg_commit_failed: "提交失败：{e}",
    msg_tree_clean: "工作区干净",
    msg_change_count: "{e} 处变更",
    msg_git_failed: "git 失败：{e}",
    msg_runs_count: "最近 {e} 条运行记录",
    msg_reloaded: "文件已被外部修改，已重新加载",
    msg_externally_modified: "文件已被外部修改，保存将覆盖外部更改",
    msg_file_deleted: "文件已被删除",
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
    btn_attach: "Attach",
    btn_replay: "Replay",
    msg_replay_started: "Replayed this run's prompt in a new session",
    msg_replay_no_prompt: "This run has no recorded prompt to replay",
    msg_attach_failed: "Could not pick file: {e}",
    label_project: "Project",
    label_sessions_group: "Sessions",
    msg_session_selected: "Session selected; resume or fork it",
    side_workspace: "Workspace",
    side_tools: "Tools",
    msg_no_sessions: "No sessions yet",
    hint_no_sessions: "Just send a message to start one — no need to open a project.",
    hint_keys: "Enter to send · ⌘+Enter to queue · Shift+Enter newline · Esc to stop",
    th_name: "Name",
    th_protocol: "Protocol",
    th_models: "Models",
    th_badge: "Storage",
    th_updated: "Updated",
    th_gateway: "Gateway",
    th_actions: "Actions",
    ph_filter_providers: "Filter providers...",
    btn_mask_accounts: "Mask accounts",
    btn_new_provider: "New provider",
    page_models_subtitle: "Manage providers, credentials and model capabilities",
    label_local_gateway: "Local gateway",
    icon_classic: "Classic",
    icon_daming: "Damming",
    icon_quantum: "Quantum",
    ph_search_settings: "Search settings...",
    page_settings_general_sub: "Language, theme, chat names and glow",
    nav_settings_overview: "Overview",
    ov_subtitle: "Current model, kernel environment and quick actions",
    ov_default_model: "Default model",
    ov_default_model_hint: "Used by sessions without their own model choice; the workbench wins when set.",
    ov_from: "from",
    ov_manage_models: "Manage models",
    ov_environment: "Environment",
    ov_cli_path: "CLI path",
    ov_config_dir: "Config dir",
    ov_platform: "Platform",
    ov_providers_label: "Providers",
    ov_models_label: "Models",
    ov_quick_actions: "Quick actions",
    btn_manage_providers: "Manage providers",
    btn_reload_config: "Reload config",
    btn_open_config_dir: "Open config dir",
    nav_settings_general: "General",
    nav_settings_ai: "AI",
    nav_settings_providers: "Providers",
    nav_settings_prompts: "Instructions",
    nav_settings_agents: "Subagents",
    nav_settings_workspace: "Project & logs",
    nav_voice: "Live voice",
    nav_shortcuts: "Shortcuts",
    nav_menu_order: "Menu order",
    nav_themes: "Themes",
    nav_pet: "Desktop pet",
    nav_market: "Marketplace",
    label_app_icon: "App icon",
    hint_icon_theme: "Follows theme · Damming theme uses red-gold icons",
    label_glow_app: "App glow",
    label_glow_screen: "Screen glow",
    label_glow_input: "Input flame effect",
    lang_system: "Follow system",
    theme_soft_light: "Soft light",
    section_defaults: "New session defaults",
    label_default_tools: "Default tool preset",
    label_default_perms: "Default permission mode",
    label_default_agent: "Default agent mode",
    page_settings_ai_sub: "How the assistant thinks, uses context and retries",
    page_console_title: "HARNESS CONSOLE",
    page_console_sub: "Powered by the active agent kernel",
    console_unavailable: "Harness status unavailable",
    console_unavailable_hint: "Start or resume a session, then refresh the inspector.",
    opt_tools_all: "All tools",
    opt_tools_allowlist: "Follow tool allowlist",
    shortcuts_sub: "Built-in shortcuts for the composer and run control",
    shortcut_send: "Send message",
    shortcut_queue: "Queue prompt",
    shortcut_newline: "Newline in composer",
    shortcut_stop: "Stop run",
    themes_sub: "Pick the accent hue of the interface",
    label_accent: "Accent color",
    themes_hint: "Applies immediately and persists",
    menu_order_sub: "Choose which rail entries are shown",
    opt_full_access: "Full access",
    opt_agent_mode: "Agent",
    label_waterfall_run: "Pick a run",
    artifact_created: "Created",
    artifact_modified: "Modified",
    artifact_deleted: "Deleted",
    msg_no_run_selected: "Pick a run first",
    nav_console: "Console",
    page_console: "Harness Console",
    msg_console_todo: "This view is not implemented yet",
    msg_coming_soon: "Coming soon",
    shortcut_palette: "Open command palette",
    shortcut_open_settings: "Open settings",
    shortcut_new_session: "New session",
    shortcut_close_tab: "Close current tab",
    shortcuts_recording_hint: "Press the new combo (with modifiers). Esc cancels, backspace clears.",
    shortcuts_recording_badge: "Press keys…",
    btn_reset_defaults: "Reset to defaults",
    voice_sub: "Talk to a voice model in real time and review transcripts.",
    voice_enable: "Enable realtime voice",
    voice_service: "Voice service",
    voice_account: "Service account",
    voice_account_ph: "Use a dedicated API key",
    voice_base_url: "API base URL",
    voice_model: "Voice model",
    voice_timbre: "Timbre",
    voice_protocol: "Protocol",
    voice_api_key: "API key",
    voice_key_ph: "Add an API key first.",
    pet_sub: "Desktop pet: window, sync and speech bubbles",
    pet_banner: "The pet is remembered, but its resource pack is not installed. Open the market to get it.",
    pet_packs: "Pet packs",
    pet_import_zip: "Import ZIP…",
    pet_import_folder: "Import folder…",
    market_sub: "Install themes and desktop pets from the catalog",
    market_tab_themes: "Themes",
    market_tab_installed: "Installed",
    market_search_ph: "Search packs",
    market_loading: "Pack catalog is unavailable right now; refresh later.",
    prompts_sub: "Instructions the assistant follows in all tasks or a chosen project.",
    instructions_global_tab: "Global",
    instructions_project_tab: "Choose project",
    instructions_hint: "The assistant follows these instructions in every project.",
    instructions_new_session_hint: "Changes apply to new sessions. Start a new session to pick them up.",
    console_tabs: "Plugins,Overview,Runs,Run detail,Run tree,Run compare,Timeline,Trace waterfall,Artifacts,Policies,Checkpoints,Restore,Evals,Diagnostics,Project,Context,Tools,Sessions,Stats",
    lbl_ov_runs: "Runs",
    lbl_ov_spend: "Total spend",
    lbl_ov_checkpoints: "Checkpoints",
    lbl_ov_prompts: "Prompt templates",
    lbl_stats_avg: "Average cost per run",
    msg_queued: "Queued (⌘+Enter); sends after the current turn · {e} waiting",
    hint_queue: "Running · press ⌘+Enter to queue",
    btn_abort: "Abort",
    btn_retry: "Retry",
    btn_fork: "Fork",
    btn_checkpoint: "Checkpoint",
    checkpoints_title: "Checkpoints",
    checkpoints_restore: "Restore",
    msg_checkpoint_saved: "Checkpoint saved",
    msg_checkpoint_failed: "Checkpoint failed: {e}",
    btn_resume: "Resume",
    btn_send: "Send",
    btn_up: "Up",
    btn_save: "Save",
    btn_refresh: "Refresh",
    btn_stage_all: "Stage all",
    btn_commit: "Commit",
    btn_test: "Test",
    btn_edit: "Edit",
    btn_duplicate: "Duplicate",
    btn_import: "Import",
    btn_delete: "Delete",
    btn_preview: "Preview",
    btn_switch: "Switch",
    ph_project: "Project directory path",
    ph_mcp_name: "Name",
    ph_mcp_target: "Command or URL",
    btn_add: "Add",
    msg_mcp_added: "Added {e}",
    msg_mcp_removed: "Removed {e}",
    msg_mcp_failed: "MCP operation failed: {e}",
    nav_prompts: "Prompts",
    page_prompts: "Prompts",
    ph_prompt_name: "Template name",
    msg_editing_hint: "Editing an existing template; saving overwrites it",
    msg_prompt_saved: "Template saved",
    msg_prompt_deleted: "Removed {e}",
    msg_prompt_failed: "Prompt operation failed: {e}",
    msg_prompt_filled: "Filled into the session input",
    prompts_hint: "",
    nav_agents: "Agents",
    nav_models: "Models",
    page_models: "Models",
    page_models_title: "Models",
    models_tab_providers: "Providers",
    models_tab_models: "Models",
    models_tab_usage: "Usage & quota",
    models_catalog_hint: "Load the kernel model catalog (no session needed)",
    msg_models_catalog: "{e} models available",
    msg_models_catalog_failed: "Model catalog failed: {e}",
    page_agents: "Agents",
    ph_agent_name: "Name (english-dashed)",
    ph_agent_description: "One-line description",
    msg_agent_saved: "Agent definition saved",
    msg_agent_deleted: "Removed {e}",
    msg_agent_failed: "Agent operation failed: {e}",
    agents_hint: "Saved as <name>.md (frontmatter + body)",
    btn_open_logs: "Open log folder",
    section_tools: "Tool allowlist",
    ph_tools: "Comma separated, e.g. read,edit (empty = no limit)",
    btn_save_tools: "Save allowlist",
    tools_hint: "Applies to future sessions",
    msg_tools_saved: "Tool allowlist saved",
    msg_tools_failed: "Save failed: {e}",
    msg_budget_exceeded: "Budget reached; sending stopped. Adjust or clear it in Settings",
    section_budget: "Budget (USD per session)",
    ph_budget: "e.g. 0.50 (0 = no limit)",
    btn_save_budget: "Save budget",
    msg_budget_saved: "Budget saved",
    msg_ai_saved: "Written to kernel settings",
    msg_reloaded_native: "Reloaded from kernel",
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
    msg_written: "Written to the kernel config",
    msg_switch_kernel_failed: "Kernel switch failed: {e}",
    msg_activate_failed: "Activate failed: {e}",
    msg_editing: "Editing {id}; change the fields and click Save",
    msg_imported: "Imported; edit then activate",
    msg_import_failed: "Import failed: {e}",
    msg_delete_failed: "Delete failed: {e}",
    msg_probing: "Probing {id}…",
    msg_probe_result: "{id}: {e}",
    msg_probe_failed: "Probe failed: {e}",
    msg_name_url_required: "Name and Base URL are required",
    msg_saved: "Saved",
    msg_add_failed: "Add failed: {e}",
    msg_no_session: "No session to resume",
    msg_model_failed: "Model switch failed: {e}",
    msg_thinking_failed: "Setting thinking level failed: {e}",
    msg_start_failed: "Start failed: {e}",
    msg_still_running: "Still running; abort or wait for it to finish",
    msg_send_failed: "Send failed: {e}",
    msg_abort_failed: "Abort failed: {e}",
    msg_dir_unreadable: "Open failed: directory unreadable",
    msg_file_unreadable: "Open failed: file unreadable",
    msg_save_ok: "Saved {e}",
    msg_save_failed: "Save failed: {e}",
    msg_not_a_repo: "Current directory is not a git repository",
    msg_diff_failed: "Diff failed: {e}",
    msg_stage_failed: "Stage failed: {e}",
    msg_commit_empty: "Commit message must not be empty",
    msg_commit_ok: "Committed {e}",
    msg_commit_failed: "Commit failed: {e}",
    msg_tree_clean: "Working tree clean",
    msg_change_count: "{e} changes",
    msg_git_failed: "git failed: {e}",
    msg_runs_count: "Last {e} runs",
    msg_reloaded: "File changed externally; reloaded",
    msg_externally_modified: "File changed externally; saving will overwrite it",
    msg_file_deleted: "File was deleted",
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
    global.set_nav_console(t.nav_console.into());
    global.set_page_console(t.page_console.into());
    global.set_msg_console_todo(t.msg_console_todo.into());
    global.set_hint_queue(t.hint_queue.into());
    global.set_label_project(t.label_project.into());
    global.set_btn_attach(t.btn_attach.into());
    global.set_side_workspace(t.side_workspace.into());
    global.set_side_tools(t.side_tools.into());
    global.set_msg_no_sessions(t.msg_no_sessions.into());
    global.set_hint_no_sessions(t.hint_no_sessions.into());
    global.set_hint_keys(t.hint_keys.into());
    global.set_th_name(t.th_name.into());
    global.set_th_protocol(t.th_protocol.into());
    global.set_th_models(t.th_models.into());
    global.set_th_badge(t.th_badge.into());
    global.set_th_updated(t.th_updated.into());
    global.set_th_gateway(t.th_gateway.into());
    global.set_th_actions(t.th_actions.into());
    global.set_ph_filter_providers(t.ph_filter_providers.into());
    global.set_btn_mask_accounts(t.btn_mask_accounts.into());
    global.set_btn_new_provider(t.btn_new_provider.into());
    global.set_page_models_subtitle(t.page_models_subtitle.into());
    global.set_label_local_gateway(t.label_local_gateway.into());
    global.set_icon_classic(t.icon_classic.into());
    global.set_icon_daming(t.icon_daming.into());
    global.set_icon_quantum(t.icon_quantum.into());
    global.set_ph_search_settings(t.ph_search_settings.into());
    global.set_page_settings_general_sub(t.page_settings_general_sub.into());
    global.set_nav_settings_overview(t.nav_settings_overview.into());
    global.set_nav_settings_general(t.nav_settings_general.into());
    apply_overview_texts(app, t);
    global.set_nav_settings_ai(t.nav_settings_ai.into());
    global.set_nav_settings_providers(t.nav_settings_providers.into());
    global.set_nav_settings_prompts(t.nav_settings_prompts.into());
    global.set_nav_settings_agents(t.nav_settings_agents.into());
    global.set_nav_settings_workspace(t.nav_settings_workspace.into());
    global.set_nav_voice(t.nav_voice.into());
    global.set_nav_shortcuts(t.nav_shortcuts.into());
    global.set_nav_menu_order(t.nav_menu_order.into());
    global.set_nav_themes(t.nav_themes.into());
    global.set_nav_pet(t.nav_pet.into());
    global.set_nav_market(t.nav_market.into());
    global.set_label_app_icon(t.label_app_icon.into());
    global.set_hint_icon_theme(t.hint_icon_theme.into());
    global.set_label_glow_app(t.label_glow_app.into());
    global.set_label_glow_screen(t.label_glow_screen.into());
    global.set_label_glow_input(t.label_glow_input.into());
    global.set_lang_system(t.lang_system.into());
    global.set_theme_soft_light(t.theme_soft_light.into());
    global.set_section_defaults(t.section_defaults.into());
    global.set_label_default_tools(t.label_default_tools.into());
    global.set_label_default_perms(t.label_default_perms.into());
    global.set_label_default_agent(t.label_default_agent.into());
    global.set_page_settings_ai_sub(t.page_settings_ai_sub.into());
    global.set_page_console_title(t.page_console_title.into());
    global.set_page_console_sub(t.page_console_sub.into());
    global.set_console_unavailable(t.console_unavailable.into());
    global.set_console_unavailable_hint(t.console_unavailable_hint.into());
    global.set_opt_tools_all(t.opt_tools_all.into());
    global.set_opt_tools_allowlist(t.opt_tools_allowlist.into());
    global.set_shortcuts_sub(t.shortcuts_sub.into());
    global.set_shortcut_send(t.shortcut_send.into());
    global.set_shortcut_queue(t.shortcut_queue.into());
    global.set_shortcut_newline(t.shortcut_newline.into());
    global.set_shortcut_stop(t.shortcut_stop.into());
    global.set_themes_sub(t.themes_sub.into());
    global.set_label_accent(t.label_accent.into());
    global.set_themes_hint(t.themes_hint.into());
    global.set_menu_order_sub(t.menu_order_sub.into());
    global.set_opt_full_access(t.opt_full_access.into());
    global.set_opt_agent_mode(t.opt_agent_mode.into());
    global.set_label_waterfall_run(t.label_waterfall_run.into());
    global.set_artifact_created(t.artifact_created.into());
    global.set_artifact_modified(t.artifact_modified.into());
    global.set_artifact_deleted(t.artifact_deleted.into());
    global.set_msg_no_run_selected(t.msg_no_run_selected.into());
    global.set_btn_replay(t.btn_replay.into());
    global.set_label_sessions_group(t.label_sessions_group.into());
    global.set_nav_files(t.nav_files.into());
    global.set_nav_runs(t.nav_runs.into());
    global.set_nav_settings(t.nav_settings.into());
    global.set_page_sessions(t.page_sessions.into());
    global.set_page_files(t.page_files.into());
    global.set_page_runs(t.page_runs.into());
    global.set_page_settings(t.page_settings.into());
    global.set_btn_new_session(t.btn_new_session.into());
    global.set_btn_abort(t.btn_abort.into());
    apply_texts_rest(app, t);
}

/// Second half of the static-chrome strings.
fn apply_texts_rest(app: &crate::AppWindow, t: &UiTexts) {
    let global = app.global::<crate::Texts>();
    global.set_btn_retry(t.btn_retry.into());
    global.set_btn_fork(t.btn_fork.into());
    global.set_btn_checkpoint(t.btn_checkpoint.into());
    global.set_checkpoints_title(t.checkpoints_title.into());
    global.set_checkpoints_restore(t.checkpoints_restore.into());
    global.set_btn_resume(t.btn_resume.into());
    global.set_btn_send(t.btn_send.into());
    global.set_btn_up(t.btn_up.into());
    global.set_btn_save(t.btn_save.into());
    global.set_btn_refresh(t.btn_refresh.into());
    global.set_btn_stage_all(t.btn_stage_all.into());
    global.set_btn_commit(t.btn_commit.into());
    global.set_btn_edit(t.btn_edit.into());
    global.set_btn_duplicate(t.btn_duplicate.into());
    global.set_btn_import(t.btn_import.into());
    global.set_btn_delete(t.btn_delete.into());
    global.set_btn_preview(t.btn_preview.into());
    global.set_btn_switch(t.btn_switch.into());
    global.set_ph_project(t.ph_project.into());
    global.set_ph_mcp_name(t.ph_mcp_name.into());
    global.set_ph_mcp_target(t.ph_mcp_target.into());
    global.set_btn_add(t.btn_add.into());
    global.set_nav_prompts(t.nav_prompts.into());
    global.set_page_prompts(t.page_prompts.into());
    global.set_ph_prompt_name(t.ph_prompt_name.into());
    global.set_msg_editing_hint(t.msg_editing_hint.into());
    global.set_nav_agents(t.nav_agents.into());
    global.set_nav_models(t.nav_models.into());
    global.set_page_models(t.page_models.into());
    global.set_page_models_title(t.page_models_title.into());
    global.set_models_tab_providers(t.models_tab_providers.into());
    global.set_models_tab_models(t.models_tab_models.into());
    global.set_models_tab_usage(t.models_tab_usage.into());
    global.set_models_catalog_hint(t.models_catalog_hint.into());
    global.set_page_agents(t.page_agents.into());
    global.set_ph_agent_name(t.ph_agent_name.into());
    global.set_ph_agent_description(t.ph_agent_description.into());
    global.set_agents_hint(t.agents_hint.into());
    global.set_btn_open_logs(t.btn_open_logs.into());
    global.set_section_tools(t.section_tools.into());
    global.set_ph_tools(t.ph_tools.into());
    global.set_btn_save_tools(t.btn_save_tools.into());
    global.set_tools_hint(t.tools_hint.into());
    global.set_section_budget(t.section_budget.into());
    global.set_ph_budget(t.ph_budget.into());
    global.set_btn_save_budget(t.btn_save_budget.into());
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

/// Applies the settings-overview strings.
fn apply_overview_texts(app: &crate::AppWindow, t: &UiTexts) {
    let global = app.global::<crate::Texts>();
    global.set_ov_subtitle(t.ov_subtitle.into());
    global.set_ov_default_model(t.ov_default_model.into());
    global.set_ov_default_model_hint(t.ov_default_model_hint.into());
    global.set_ov_from(t.ov_from.into());
    global.set_ov_manage_models(t.ov_manage_models.into());
    global.set_ov_environment(t.ov_environment.into());
    global.set_ov_cli_path(t.ov_cli_path.into());
    global.set_ov_config_dir(t.ov_config_dir.into());
    global.set_ov_platform(t.ov_platform.into());
    global.set_ov_providers_label(t.ov_providers_label.into());
    global.set_ov_models_label(t.ov_models_label.into());
    global.set_ov_quick_actions(t.ov_quick_actions.into());
    global.set_btn_manage_providers(t.btn_manage_providers.into());
    global.set_btn_reload_config(t.btn_reload_config.into());
    global.set_btn_open_config_dir(t.btn_open_config_dir.into());
}
