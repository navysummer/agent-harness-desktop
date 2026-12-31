//! UI strings and the active language (M5 i18n). Static chrome is applied
//! to the Slint `Texts` global; dynamic statuses read `AppState::text()`.

use slint::ComponentHandle;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiTexts {
    pub language: &'static str,
    pub nav_home: &'static str,
    pub nav_image: &'static str,
    pub nav_sessions: &'static str,
    pub nav_files: &'static str,
    pub nav_git: &'static str,
    pub nav_runs: &'static str,
    pub nav_settings: &'static str,
    pub page_sessions: &'static str,
    pub page_files: &'static str,
    pub page_runs: &'static str,
    pub page_settings: &'static str,
    pub btn_new_session: &'static str,
    pub btn_new_prompt: &'static str,
    pub btn_new_agent: &'static str,
    pub btn_attach: &'static str,
    pub btn_replay: &'static str,
    pub msg_replay_started: &'static str,
    pub msg_replay_no_prompt: &'static str,
    pub msg_attach_failed: &'static str,
    pub label_project: &'static str,
    pub label_sessions_group: &'static str,
    pub ph_search_sessions: &'static str,
    pub msg_no_matching_sessions: &'static str,
    pub msg_session_selected: &'static str,
    pub side_workspace: &'static str,
    pub side_tools: &'static str,
    pub msg_no_sessions: &'static str,
    pub msg_no_prompts: &'static str,
    pub msg_no_agents: &'static str,
    pub hint_no_sessions: &'static str,
    pub msg_empty_chat: &'static str,
    pub hint_empty_chat: &'static str,
    pub btn_search: &'static str,
    pub btn_import_project: &'static str,
    pub btn_more: &'static str,
    pub label_permission: &'static str,
    pub label_network: &'static str,
    pub hint_keys: &'static str,
    pub hint_kernel: &'static str,
    pub btn_sound_on: &'static str,
    pub btn_sound_off: &'static str,
    pub th_name: &'static str,
    pub th_protocol: &'static str,
    pub th_models: &'static str,
    pub th_badge: &'static str,
    pub th_updated: &'static str,
    pub th_gateway: &'static str,
    pub th_actions: &'static str,
    pub badge_keyring: &'static str,
    pub badge_expr: &'static str,
    pub badge_missing: &'static str,
    pub ph_filter_providers: &'static str,
    pub btn_mask_accounts: &'static str,
    pub btn_new_provider: &'static str,
    pub page_models_subtitle: &'static str,
    pub label_local_gateway: &'static str,
    pub icon_classic: &'static str,
    pub icon_daming: &'static str,
    pub icon_quantum: &'static str,
    pub icon_yunwei: &'static str,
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
    pub themes_packs: &'static str,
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
    pub harness_title: &'static str,
    pub harness_powered_by: &'static str,
    pub harness_inspect_current: &'static str,
    pub harness_no_session_hint: &'static str,
    pub harness_status: &'static str,
    pub harness_context: &'static str,
    pub msg_coming_soon: &'static str,
    pub btn_ok: &'static str,
    pub btn_save_changes: &'static str,
    pub hint_compaction: &'static str,
    pub hint_moved_to_settings: &'static str,
    pub hint_profile_name: &'static str,
    pub label_assistant_name: &'static str,
    pub label_compaction: &'static str,
    pub label_keep_tokens: &'static str,
    pub label_language: &'static str,
    pub label_max_retries: &'static str,
    pub label_my_name: &'static str,
    pub label_reserve_tokens: &'static str,
    pub label_retry: &'static str,
    pub label_theme: &'static str,
    pub label_skin: &'static str,
    pub label_thinking_level: &'static str,
    pub opt_all_tools: &'static str,
    pub page_git: &'static str,
    pub page_settings_agents: &'static str,
    pub page_settings_agents_sub: &'static str,
    pub btn_new_subagent: &'static str,
    pub btn_reload_agents: &'static str,
    pub agent_search_ph: &'static str,
    pub agent_empty: &'static str,
    pub agent_inherit_model: &'static str,
    pub agent_shared_ws: &'static str,
    pub agent_isolated_ws: &'static str,
    pub btn_run_task: &'static str,
    pub btn_open_workspace: &'static str,
    pub page_settings_prompts: &'static str,
    pub page_settings_workspace: &'static str,
    pub section_diff: &'static str,
    pub section_project: &'static str,
    pub settings_agents: &'static str,
    pub settings_prefs: &'static str,
    pub settings_workspace: &'static str,
    pub shortcuts_custom_hint: &'static str,
    pub theme_soft_dark: &'static str,
    pub theme_pink: &'static str,
    pub theme_purple: &'static str,
    pub theme_green: &'static str,
    pub theme_blue: &'static str,
    pub theme_orange: &'static str,
    pub theme_red: &'static str,
    pub theme_cyan: &'static str,
    pub theme_macos27_light: &'static str,
    pub theme_macos27: &'static str,
    pub skin_none: &'static str,
    pub skin_none_hint: &'static str,
    pub skin_import: &'static str,
    pub skin_create_project: &'static str,
    pub skin_hint: &'static str,
    pub skin_christmas: &'static str,
    pub skin_christmas_hint: &'static str,
    pub theme_dark: &'static str,
    pub theme_light: &'static str,
    pub toggle_off: &'static str,
    pub toggle_on: &'static str,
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
    pub pet_empty: &'static str,
    pub msg_theme_count: &'static str,
    pub msg_theme_failed: &'static str,
    pub msg_theme_imported: &'static str,
    pub msg_theme_removed: &'static str,
    pub msg_pet_count: &'static str,
    pub theme_use: &'static str,
    pub theme_remove: &'static str,
    pub theme_import_folder: &'static str,
    pub theme_empty: &'static str,
    pub theme_hint: &'static str,
    pub pet_use: &'static str,
    pub pet_remove: &'static str,
    pub pet_hint: &'static str,
    pub msg_pet_imported: &'static str,
    pub msg_pet_removed: &'static str,
    pub msg_pet_failed: &'static str,
    pub pet_frames: &'static str,
    pub pet_import_zip: &'static str,
    pub pet_import_folder: &'static str,
    pub market_sub: &'static str,
    pub market_tab_themes: &'static str,
    pub market_tab_installed: &'static str,
    pub market_tab_skin: &'static str,
    pub market_search_ph: &'static str,
    pub market_loading: &'static str,
    pub market_root: &'static str,
    pub market_empty: &'static str,
    pub market_hint: &'static str,
    pub market_install: &'static str,
    pub market_uninstall: &'static str,
    pub msg_market_uninstalled: &'static str,
    pub market_installed: &'static str,
    pub market_open_folder: &'static str,
    pub market_count: &'static str,
    pub market_official: &'static str,
    pub market_kernel_label: &'static str,
    pub market_capabilities_title: &'static str,
    pub market_official_missing: &'static str,
    pub cap_mcp: &'static str,
    pub cap_agents: &'static str,
    pub cap_models: &'static str,
    pub cap_native_config: &'static str,
    pub auth_title: &'static str,
    pub tray_show: &'static str,
    pub msg_provider_authorized: &'static str,
    pub pet_state_idle: &'static str,
    pub pet_visible_label: &'static str,
    pub palette_title: &'static str,
    pub palette_ph: &'static str,
    pub palette_empty: &'static str,
    pub palette_hint_page: &'static str,
    pub palette_hint_action: &'static str,
    pub settings_system: &'static str,
    pub nav_diagnostics: &'static str,
    pub nav_about: &'static str,
    pub btn_open: &'static str,
    pub nav_backup: &'static str,
    pub nav_developer: &'static str,
    pub nav_manual_paths: &'static str,
    pub nav_updates: &'static str,
    pub updates_sub: &'static str,
    pub btn_check_updates: &'static str,
    pub btn_open_release: &'static str,
    pub updates_hint: &'static str,
    pub msg_update_available: &'static str,
    pub msg_update_latest: &'static str,
    pub msg_update_failed: &'static str,
    pub manual_paths_sub: &'static str,
    pub manual_paths_hint: &'static str,
    pub btn_clear: &'static str,
    pub btn_compact: &'static str,
    pub btn_export_session: &'static str,
    pub btn_attach_image: &'static str,
    pub btn_full_history: &'static str,
    pub msg_full_history_empty: &'static str,
    pub history_role_user: &'static str,
    pub history_role_assistant: &'static str,
    pub history_role_tool: &'static str,
    pub msg_image_failed: &'static str,
    pub msg_session_exported: &'static str,
    pub msg_session_export_failed: &'static str,
    pub msg_export_empty: &'static str,
    pub label_sound: &'static str,
    pub label_branch: &'static str,
    pub ph_branch_name: &'static str,
    pub btn_create_branch: &'static str,
    pub msg_branch_created: &'static str,
    pub msg_branch_failed: &'static str,
    pub hint_sound: &'static str,
    pub msg_compacting: &'static str,
    pub msg_compacted: &'static str,
    pub msg_compact_failed: &'static str,
    pub msg_kernel_path_saved: &'static str,
    pub developer_sub: &'static str,
    pub kernel_col_name: &'static str,
    pub kernel_col_status: &'static str,
    pub kernel_col_version: &'static str,
    pub kernel_col_actions: &'static str,
    pub kernel_use: &'static str,
    pub kernel_in_use: &'static str,
    pub kernel_install: &'static str,
    pub kernel_uninstall: &'static str,
    pub kernel_commands: &'static str,
    pub kernel_installed: &'static str,
    pub kernel_not_installed: &'static str,
    pub kernel_cmd_title: &'static str,
    pub kernel_cmd_install: &'static str,
    pub kernel_cmd_uninstall: &'static str,
    pub kernel_cmd_copy: &'static str,
    pub kernel_cmd_copied: &'static str,
    pub kernel_cmd_close: &'static str,
    pub kernel_action_status: &'static str,
    pub kernel_installing: &'static str,
    pub kernel_installed_done: &'static str,
    pub kernel_uninstalling: &'static str,
    pub kernel_uninstalled_done: &'static str,
    pub kernel_switched: &'static str,
    pub kernel_no_command: &'static str,
    pub kernel_cmd_failed: &'static str,
    pub btn_refresh_probe: &'static str,
    pub backup_sub: &'static str,
    pub backup_export: &'static str,
    pub backup_import: &'static str,
    pub backup_hint: &'static str,
    pub msg_backup_exported: &'static str,
    pub msg_backup_imported: &'static str,
    pub msg_backup_failed: &'static str,
    pub nav_config_files: &'static str,
    pub config_files_sub: &'static str,
    pub config_files_empty: &'static str,
    pub diagnostics_sub: &'static str,
    pub about_sub: &'static str,
    pub about_version: &'static str,
    pub about_platform: &'static str,
    pub about_config_dir: &'static str,
    pub pet_state_thinking: &'static str,
    pub pet_state_working: &'static str,
    pub pet_state_waiting: &'static str,
    pub pet_state_done: &'static str,
    pub pet_state_error: &'static str,
    pub tray_quit: &'static str,
    pub auth_hint: &'static str,
    pub auth_empty: &'static str,
    pub auth_not_installed: &'static str,
    pub auth_none_selected: &'static str,
    pub msg_authorized: &'static str,
    pub msg_authorize_failed: &'static str,
    pub msg_market_installed: &'static str,
    pub msg_market_failed: &'static str,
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
    pub kind_created: &'static str,
    pub kind_modified: &'static str,
    pub kind_deleted: &'static str,
    pub lbl_project_dir: &'static str,
    pub lbl_session_count: &'static str,
    pub lbl_recent_runs: &'static str,
    pub lbl_policy_budget: &'static str,
    pub lbl_policy_tools: &'static str,
    pub lbl_unlimited: &'static str,
    pub lbl_no_restriction: &'static str,
    pub lbl_eval_ok_failed: &'static str,
    pub lbl_eval_rate: &'static str,
    pub lbl_eval_avg_time: &'static str,
    pub lbl_eval_avg_cost: &'static str,
    pub lbl_eval_samples: &'static str,
    pub lbl_config_dir: &'static str,
    pub lbl_log_dir: &'static str,
    pub lbl_kernel: &'static str,
    pub lbl_finished: &'static str,
    pub lbl_message: &'static str,
    pub lbl_context_state: &'static str,
    pub lbl_context_tokens: &'static str,
    pub lbl_context_spend: &'static str,
    pub state_running: &'static str,
    pub state_idle: &'static str,
    pub status_run_running: &'static str,
    pub status_run_ok: &'static str,
    pub status_run_failed: &'static str,
    pub status_run_interrupted: &'static str,
    pub unit_seconds: &'static str,
    pub msg_mcp_unsupported: &'static str,
    pub msg_project_switched: &'static str,
    pub msg_project_switch_failed: &'static str,
    pub msg_agents_count: &'static str,
    pub msg_budget_exceeded_send: &'static str,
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
    pub btn_cancel: &'static str,
    pub btn_refresh: &'static str,
    pub btn_stage_all: &'static str,
    pub btn_commit: &'static str,
    pub btn_test: &'static str,
    pub btn_edit: &'static str,
    pub btn_use: &'static str,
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
    pub mcp_sub: &'static str,
    pub mcp_tab_all: &'static str,
    pub mcp_tab_global: &'static str,
    pub mcp_tab_project: &'static str,
    pub btn_mcp_scan: &'static str,
    pub btn_mcp_market: &'static str,
    pub btn_mcp_choose_project: &'static str,
    pub ph_mcp_search: &'static str,
    pub btn_mcp_add: &'static str,
    pub btn_mcp_reload: &'static str,
    pub btn_reload: &'static str,
    pub ph_editor_find: &'static str,
    pub page_settings_ai: &'static str,
    pub page_settings_general: &'static str,
    pub mcp_empty: &'static str,
    pub mcp_footer: &'static str,
    pub mcp_scan_hint: &'static str,
    pub mcp_scan_empty: &'static str,
    pub btn_close: &'static str,
    pub msg_mcp_imported: &'static str,
    pub nav_prompts: &'static str,
    pub page_prompts: &'static str,
    pub ph_prompt_name: &'static str,
    pub msg_editing_hint: &'static str,
    pub msg_provider_editing: &'static str,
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
    pub models_catalog_unsupported: &'static str,
    pub th_provider: &'static str,
    pub th_model: &'static str,
    pub th_model_id: &'static str,
    pub th_capabilities: &'static str,
    pub th_context: &'static str,
    pub th_visible: &'static str,
    pub ph_filter_models: &'static str,
    pub cap_reasoning: &'static str,
    pub cap_vision: &'static str,
    pub btn_new_model: &'static str,
    pub btn_save_model: &'static str,
    pub ph_model_provider: &'static str,
    pub ph_model_id: &'static str,
    pub ph_model_name: &'static str,
    pub ph_model_api: &'static str,
    pub ph_model_context: &'static str,
    pub ph_model_max: &'static str,
    pub lbl_model_reasoning: &'static str,
    pub lbl_model_vision: &'static str,
    pub model_form_new: &'static str,
    pub model_form_edit: &'static str,
    pub msg_model_saved: &'static str,
    pub msg_model_deleted: &'static str,
    pub msg_model_failed: &'static str,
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
    pub tools_empty: &'static str,
    pub msg_tools_saved: &'static str,
    pub msg_tools_failed: &'static str,
    pub msg_budget_exceeded: &'static str,
    pub section_budget: &'static str,
    pub ph_budget: &'static str,
    pub btn_save_budget: &'static str,
    pub usage_balance: &'static str,
    pub usage_provider: &'static str,
    pub usage_refresh_quota: &'static str,
    pub usage_auto: &'static str,
    pub usage_subscription: &'static str,
    pub usage_open_chatgpt: &'static str,
    pub usage_local: &'static str,
    pub usage_range: &'static str,
    pub usage_refresh: &'static str,
    pub usage_clear: &'static str,
    pub usage_provider_filter: &'static str,
    pub usage_model_filter: &'static str,
    pub usage_retained: &'static str,
    pub usage_trend: &'static str,
    pub usage_by_provider: &'static str,
    pub usage_by_model: &'static str,
    pub metric_requests: &'static str,
    pub metric_succeeded: &'static str,
    pub metric_failed: &'static str,
    pub metric_aborted: &'static str,
    pub metric_tokens: &'static str,
    pub metric_input: &'static str,
    pub metric_output: &'static str,
    pub metric_cache_read: &'static str,
    pub metric_cache_write: &'static str,
    pub metric_cost: &'static str,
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
    pub label_api_format: &'static str,
    pub btn_fetch_models: &'static str,
    pub provider_models_title: &'static str,
    pub msg_fetching_models: &'static str,
    pub msg_fetch_models_failed: &'static str,
    pub msg_fetch_models_empty: &'static str,
    pub msg_provider_models_saved: &'static str,
    pub ph_url: &'static str,
    pub ph_model: &'static str,
    pub label_model: &'static str,
    pub label_thinking: &'static str,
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
    pub msg_edit_missing: &'static str,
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

    // ---- multi-kernel orchestration (P2-13) ----
    pub nav_orchestrate: &'static str,
    pub page_orchestrate: &'static str,
    pub orch_sub: &'static str,
    pub orch_plans: &'static str,
    pub orch_tasks: &'static str,
    pub orch_new_plan: &'static str,
    pub orch_plan_name: &'static str,
    pub orch_plan_cwd: &'static str,
    pub orch_task_title: &'static str,
    pub orch_task_kernel: &'static str,
    pub orch_task_prompt: &'static str,
    pub orch_task_isolate: &'static str,
    pub orch_task_deps: &'static str,
    pub orch_add_task: &'static str,
    pub orch_save_plan: &'static str,
    pub orch_run_plan: &'static str,
    pub orch_cancel_run: &'static str,
    pub orch_results: &'static str,
    pub orch_empty: &'static str,
    pub orch_no_tasks: &'static str,
    pub orch_no_results: &'static str,
    pub orch_state_pending: &'static str,
    pub orch_state_running: &'static str,
    pub orch_state_succeeded: &'static str,
    pub orch_state_failed: &'static str,
    pub orch_state_aborted: &'static str,
    pub orch_branch: &'static str,
    pub orch_task_role: &'static str,
    pub orch_team_plan: &'static str,
    pub orch_team_goal_ph: &'static str,
    pub orch_budget_ph: &'static str,
    pub msg_orch_cost: &'static str,
    pub orch_fix_round: &'static str,
    pub orch_fix_rounds_ph: &'static str,
    pub msg_orch_fix_started: &'static str,
    pub msg_orch_fix_not_needed: &'static str,
    pub msg_orch_fix_exhausted: &'static str,
    pub msg_orch_fix_failed: &'static str,
    pub orch_history: &'static str,
    pub orch_history_live: &'static str,
    pub orch_rerun_task: &'static str,
    pub msg_orch_rerun_failed: &'static str,
    pub orch_merge_branch: &'static str,
    pub orch_merge_all: &'static str,
    pub msg_orch_merged: &'static str,
    pub msg_orch_up_to_date: &'static str,
    pub msg_orch_conflict: &'static str,
    pub msg_orch_merge_failed: &'static str,
    pub msg_orch_saved: &'static str,
    pub msg_orch_save_failed: &'static str,
    pub msg_orch_started: &'static str,
    pub msg_orch_failed: &'static str,
    pub msg_orch_task_added: &'static str,
    pub msg_orch_task_incomplete: &'static str,

    // ---- remote hosts ----
    pub nav_remote: &'static str,
    pub remote_sub: &'static str,
    pub remote_pair: &'static str,
    pub remote_name_ph: &'static str,
    pub remote_address_ph: &'static str,
    pub remote_token_ph: &'static str,
    pub remote_hosts: &'static str,
    pub remote_empty: &'static str,
    pub remote_test: &'static str,
    pub remote_sessions: &'static str,
    pub remote_load_sessions: &'static str,
    pub remote_prompt_ph: &'static str,
    pub remote_reply: &'static str,
    pub remote_local_title: &'static str,
    pub remote_local_hint: &'static str,
    pub remote_start_server: &'static str,
    pub remote_stop_server: &'static str,
    pub remote_local_running: &'static str,
    pub remote_local_stopped: &'static str,
    pub remote_address: &'static str,
    pub remote_token_label: &'static str,
    pub remote_files: &'static str,
    pub remote_browse: &'static str,
    pub remote_file_save: &'static str,
    pub remote_file_open: &'static str,
    pub remote_file_saved: &'static str,
    pub remote_file_loaded: &'static str,
    pub remote_file_failed: &'static str,
    pub remote_up: &'static str,
    pub remote_roots: &'static str,
    pub remote_roots_hint: &'static str,
    pub remote_save_roots: &'static str,
    pub btn_voice_input: &'static str,
    pub msg_voice_recording: &'static str,
    pub msg_voice_transcribing: &'static str,
    pub msg_voice_transcribed: &'static str,
    pub msg_voice_failed: &'static str,
    pub msg_voice_empty: &'static str,
    pub msg_voice_cancelled: &'static str,
    pub remote_upload: &'static str,
    pub remote_download: &'static str,
    pub msg_remote_uploaded: &'static str,
    pub msg_remote_downloaded: &'static str,
    pub msg_remote_roots_saved: &'static str,
    pub msg_remote_paired: &'static str,
    pub msg_remote_pair_failed: &'static str,
    pub msg_remote_healthy: &'static str,
    pub msg_remote_unhealthy: &'static str,
    pub msg_remote_reply: &'static str,
    pub msg_remote_failed: &'static str,
    pub msg_remote_removed: &'static str,
}

const ZH: UiTexts = UiTexts {
    language: "zh",
    nav_home: "首页",
    nav_image: "图片",
    nav_sessions: "会话",
    nav_files: "文件",
    nav_git: "Git",
    nav_runs: "运行",
    nav_settings: "设置",
    page_sessions: "会话",
    page_files: "文件",
    page_runs: "运行",
    page_settings: "设置",
    btn_new_session: "新建会话",
    btn_new_prompt: "新建指令",
    btn_new_agent: "新建子智能体",
    btn_attach: "附件",
    btn_replay: "重放",
    msg_replay_started: "已重放该运行的提示词（新会话）",
    msg_replay_no_prompt: "该运行没有记录原始提示词，无法重放",
    msg_attach_failed: "选择文件失败：{e}",
    label_project: "项目",
    label_sessions_group: "会话",
    ph_search_sessions: "搜索会话…",
    msg_no_matching_sessions: "没有匹配的会话",
    msg_session_selected: "已选择会话，可继续或分叉",
    side_workspace: "工作区",
    side_tools: "工具",
    msg_no_sessions: "暂无会话",
    msg_no_prompts: "还没有指令模板，点「新建指令」添加第一条。",
    msg_no_agents: "还没有子智能体定义，点「新建子智能体」添加第一个。",
    hint_no_sessions: "无需打开项目，直接发送消息即可创建。",
    msg_empty_chat: "还没有消息",
    hint_empty_chat: "配置好模型后，直接向 Pi Coding Agent 发送提示。",
    btn_search: "搜索",
    btn_import_project: "导入项目",
    btn_more: "更多",
    label_permission: "权限模式",
    label_network: "网络",
    hint_keys: "Enter 发送 · ⌘+Enter 加入队列 · Shift+Enter 换行 · Esc 终止",
    hint_kernel: "当前运行内核",
    btn_sound_on: "开启完成提示音",
    btn_sound_off: "关闭完成提示音",
    th_name: "名称",
    th_protocol: "协议",
    th_models: "模型数",
    th_badge: "标识",
    th_updated: "更新时间",
    th_gateway: "网关",
    th_actions: "操作",
    badge_keyring: "已配置（钥匙串）",
    badge_expr: "已配置（命令表达式）",
    badge_missing: "未配置密钥",
    ph_filter_providers: "筛选提供商...",
    btn_mask_accounts: "账号打码",
    btn_new_provider: "新建提供商",
    page_models_subtitle: "统一管理提供商、访问凭证与模型能力",
    label_local_gateway: "本地网关",
    icon_classic: "经典",
    icon_daming: "大明",
    icon_quantum: "量子",
    icon_yunwei: "韵味",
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
    hint_icon_theme: "经典跟随当前主题色，其余为固定配色",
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
    themes_packs: "组件色",
    menu_order_sub: "用上下按钮调整“更多”菜单中的入口顺序",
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
    harness_title: "Harness 控制台",
    harness_powered_by: "由当前智能体内核驱动",
    harness_inspect_current: "查看当前会话的 Runtime、上下文、工具和事件。",
    harness_no_session_hint: "选择或启动一个会话后，即可检查 Harness 状态。",
    harness_status: "状态",
    harness_context: "上下文",
    msg_coming_soon: "该功能即将上线，敬请期待",
    btn_ok: "确定",
    btn_save_changes: "保存更改",
    hint_compaction: "上下文接近上限时自动总结较早的消息",
    hint_moved_to_settings: "该功能已移入设置的对应分区；主界面入口保留在导航中。",
    hint_profile_name: "名称保存在应用设置中",
    label_assistant_name: "助手名称",
    label_compaction: "自动压缩上下文",
    label_keep_tokens: "保留最近令牌数",
    label_language: "语言",
    label_max_retries: "最大重试次数",
    label_my_name: "我的名称",
    label_reserve_tokens: "预留令牌数",
    label_retry: "自动重试临时错误",
    label_theme: "主题",
    label_skin: "皮肤",
    label_thinking_level: "默认思考级别",
    opt_all_tools: "全部",
    page_git: "Git",
    page_settings_agents: "子智能体",
    page_settings_agents_sub: "创建专门的助手，并让它们执行任务。",
    btn_new_subagent: "新建子智能体",
    btn_reload_agents: "重新加载",
    agent_search_ph: "搜索子智能体…",
    agent_empty: "还没有子智能体定义，点「新建子智能体」添加第一个。",
    agent_inherit_model: "使用会话默认模型",
    agent_shared_ws: "共享项目目录",
    agent_isolated_ws: "独立工作树",
    btn_run_task: "运行任务",
    btn_open_workspace: "打开工作区",
    page_settings_prompts: "指令",
    page_settings_workspace: "工作区",
    section_diff: "Diff",
    section_project: "项目",
    settings_agents: "智能体",
    settings_prefs: "偏好",
    settings_workspace: "工作区",
    shortcuts_custom_hint: "点击右侧键帽后按下新组合键；Esc 取消，退格清除。",
    theme_soft_dark: "柔和深色",
    theme_pink: "粉色",
    theme_purple: "紫色",
    theme_green: "绿色",
    theme_blue: "蓝色",
    theme_orange: "橙色",
    theme_red: "红色",
    theme_cyan: "青色",
    theme_macos27_light: "浅色 macOS27",
    theme_macos27: "深色 macOS27",
    skin_none: "无皮肤",
    skin_none_hint: "关闭皮肤背景与角色显示",
    skin_import: "导入皮肤",
    skin_create_project: "创建皮肤项目",
    skin_hint: "支持外部声明式项目；可交给 Codex 或 Pi 按项目规范生成。",
    skin_christmas: "古风",
    skin_christmas_hint: "水墨金玉：墨色山水、金线朱砂",
    theme_dark: "深色",
    theme_light: "浅色",
    toggle_off: "关",
    toggle_on: "开",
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
    voice_account_ph: "提供商 id（留空则使用独立 API 密钥）",
    voice_base_url: "API 基础地址",
    voice_model: "语音模型",
    voice_timbre: "音色",
    voice_protocol: "协议",
    voice_api_key: "API 密钥",
    voice_key_ph: "请先添加 API 密钥。",
    pet_sub: "大肥鱼桌面宠物：窗口、同步与气泡",
    pet_banner: "已保留这只桌宠，但对应资源包尚未安装。可打开资源市场获取。",
    pet_packs: "宠物包",
    pet_empty: "还没有安装桌宠资源包。资源包是一个包含 pet.toml 与 sheet.png 的文件夹。",
    msg_theme_count: "{e} 个组件色",
    msg_theme_failed: "主题操作失败：{e}",
    msg_theme_imported: "已导入主题 {e}",
    msg_theme_removed: "已删除主题 {e}",
    msg_pet_count: "{e} 个桌宠包",
    theme_use: "使用",
    theme_remove: "删除",
    theme_import_folder: "导入主题文件夹…",
    theme_empty: "还没有安装主题包，内置主题仍在生效。",
    theme_hint: "主题包是纯数据的 theme.toml（见 docs/ui-spec.md §2），只允许改令牌，不允许写组件。",
    pet_use: "使用",
    pet_remove: "删除",
    pet_hint: "资源包规范见 docs/ui-spec.md §3：只允许图片与清单，导入后立即生效。",
    msg_pet_imported: "已导入 {e}",
    msg_pet_removed: "已删除 {e}",
    msg_pet_failed: "桌宠操作失败：{e}",
    pet_frames: "动画",
    pet_import_zip: "导入 ZIP…",
    pet_import_folder: "导入文件夹…",
    market_sub: "从资源清单安装主题与桌面宠物",
    market_tab_themes: "主题",
    market_tab_installed: "已安装",
    market_tab_skin: "皮肤",
    market_search_ph: "搜索资源包",
    market_loading: "资源包列表暂不可用，稍后刷新重试。",
    market_root: "市场目录",
    market_empty: "市场目录里还没有资源包。",
    market_hint: "把主题包（含 theme.toml）或桌宠包（含 pet.toml 与精灵表）文件夹放进市场目录的 themes/ 或 pets/ 下，然后刷新。安装即启用。",
    market_install: "安装",
    market_uninstall: "卸载",
    msg_market_uninstalled: "已卸载 {e}",
    market_installed: "已安装",
    market_open_folder: "打开市场目录",
    market_count: "{e} 个资源包",
    market_official: "官方市场",
    market_kernel_label: "当前内核",
    market_capabilities_title: "该内核支持的能力",
    market_official_missing: "该内核暂无官方市场入口",
    cap_mcp: "MCP 配置管理",
    cap_agents: "子智能体定义",
    cap_models: "模型目录",
    cap_native_config: "写入内核原生配置",
    auth_title: "授权到智能体",
    tray_show: "显示主窗口",
    msg_provider_authorized: "已授权 {e} 个智能体",
    pet_state_idle: "空闲",
    pet_visible_label: "显示桌宠",
    palette_title: "命令面板",
    palette_ph: "输入命令或搜索…",
    palette_empty: "没有匹配的命令",
    palette_hint_page: "页面",
    palette_hint_action: "动作",
    settings_system: "系统",
    nav_diagnostics: "诊断",
    nav_about: "关于",
    btn_open: "打开",
    nav_backup: "备份",
    nav_developer: "内核",
    nav_manual_paths: "手动路径",
    nav_updates: "更新",
    updates_sub: "检查是否有新版本发布",
    btn_check_updates: "检查更新",
    btn_open_release: "打开发布页",
    updates_hint: "更新包需从发布页手动下载安装；密钥与配置不受影响。",
    msg_update_available: "发现新版本 {e}",
    msg_update_latest: "已是最新版本 {e}",
    msg_update_failed: "检查更新失败：{e}",
    manual_paths_sub: "为某个内核指定可执行文件；留空则按 PATH 与常见安装位置自动探测",
    manual_paths_hint: "保存后会重新探测该内核，并用于之后启动的会话。",
    btn_clear: "清除",
    btn_compact: "压缩上下文",
    btn_export_session: "导出会话",
    btn_attach_image: "添加图片",
    btn_full_history: "完整历史",
    msg_full_history_empty: "该会话没有可显示的消息",
    history_role_user: "用户",
    history_role_assistant: "助手",
    history_role_tool: "工具",
    msg_image_failed: "添加图片失败：{e}",
    msg_session_exported: "已导出到 {e}",
    msg_session_export_failed: "导出失败：{e}",
    msg_export_empty: "当前会话为空，无法导出",
    label_sound: "完成提示音",
    label_branch: "当前分支",
    ph_branch_name: "新分支名，如 feat/xxx",
    btn_create_branch: "新建分支",
    msg_branch_created: "已创建并切换到 {e}",
    msg_branch_failed: "创建分支失败：{e}",
    hint_sound: "回合结束时播放提示音",
    msg_compacting: "正在压缩上下文…",
    msg_compacted: "上下文已压缩",
    msg_compact_failed: "压缩失败：{e}",
    msg_kernel_path_saved: "已保存 {e} 的路径",
    developer_sub: "管理各个智能体内核：安装、升级、卸载，或切换为当前运行的内核。",
    kernel_col_name: "内核",
    kernel_col_status: "状态",
    kernel_col_version: "版本",
    kernel_col_actions: "操作",
    kernel_use: "使用",
    kernel_in_use: "当前使用",
    kernel_install: "安装",
    kernel_uninstall: "卸载",
    kernel_commands: "命令",
    kernel_installed: "已安装",
    kernel_not_installed: "未安装",
    kernel_cmd_title: "安装与卸载命令",
    kernel_cmd_install: "安装 / 升级",
    kernel_cmd_uninstall: "卸载",
    kernel_cmd_copy: "复制",
    kernel_cmd_copied: "已复制",
    kernel_cmd_close: "关闭",
    kernel_action_status: "{e}",
    kernel_installing: "正在安装{name}内核…",
    kernel_installed_done: "{name}内核安装完毕",
    kernel_uninstalling: "正在卸载{name}内核…",
    kernel_uninstalled_done: "卸载{name}内核完成",
    kernel_switched: "已切换到{name}内核",
    kernel_no_command: "该内核没有登记安装命令",
    kernel_cmd_failed: "命令执行失败：{e}",
    btn_refresh_probe: "重新探测内核",
    backup_sub: "导出或恢复应用配置（TOML、主题包、桌宠包、检查点、运行日志）",
    backup_export: "导出到文件夹…",
    backup_import: "从文件夹恢复…",
    backup_hint: "备份不包含 API 密钥：密钥只存在系统钥匙串里，换机后需要重新填写。",
    msg_backup_exported: "已导出 {e} 个文件",
    msg_backup_imported: "已恢复 {e} 个文件",
    msg_backup_failed: "备份失败：{e}",
    nav_config_files: "配置文件",
    config_files_sub: "应用自己的配置与运行日志（TOML / JSONL）",
    config_files_empty: "配置目录为空",
    diagnostics_sub: "内核状态、配置目录与日志目录",
    about_sub: "版本、平台与配置位置",
    about_version: "版本",
    about_platform: "平台",
    about_config_dir: "配置目录",
    pet_state_thinking: "思考中",
    pet_state_working: "工作中",
    pet_state_waiting: "等待",
    pet_state_done: "完成",
    pet_state_error: "出错",
    tray_quit: "退出",
    auth_hint: "选择一个或多个已安装的智能体，确定后会把该供应商写入它们的原生配置。",
    auth_empty: "没有已安装的智能体。",
    auth_not_installed: "未安装",
    auth_none_selected: "请至少选择一个已安装的智能体",
    msg_authorized: "已授权到 {e}",
    msg_authorize_failed: "授权失败：{e}",
    msg_market_installed: "已安装 {e}",
    msg_market_failed: "资源市场操作失败：{e}",
    prompts_sub: "设置助手在所有任务或指定项目中遵循的指令。",
    instructions_global_tab: "全局",
    instructions_project_tab: "选择项目",
    instructions_hint: "助手在每个项目中都会遵循这些指令。",
    instructions_new_session_hint: "更改对新会话生效。请新建会话以使用更新后的指令。",
    console_tabs: "概览,运行,运行详情,运行树,运行对比,时间线,轨迹瀑布图,产物,策略,检查点,恢复,评估,诊断,项目,上下文,工具,会话,统计",
    lbl_ov_runs: "运行次数",
    lbl_ov_spend: "累计花费",
    lbl_ov_checkpoints: "检查点",
    lbl_ov_prompts: "提示词模板",
    lbl_stats_avg: "平均单次花费",
    kind_created: "新建",
    kind_modified: "修改",
    kind_deleted: "删除",
    lbl_project_dir: "项目目录",
    lbl_session_count: "会话数",
    lbl_recent_runs: "最近运行",
    lbl_policy_budget: "花费上限",
    lbl_policy_tools: "工具白名单",
    lbl_unlimited: "（不限制）",
    lbl_no_restriction: "未限制（内核全部工具可用）",
    lbl_eval_ok_failed: "成功/失败",
    lbl_eval_rate: "成功率",
    lbl_eval_avg_time: "平均耗时",
    lbl_eval_avg_cost: "平均花费",
    lbl_eval_samples: "样本数",
    lbl_config_dir: "配置目录",
    lbl_log_dir: "日志目录",
    lbl_kernel: "内核",
    lbl_finished: "结束",
    lbl_message: "信息",
    lbl_context_state: "会话状态",
    lbl_context_tokens: "令牌",
    lbl_context_spend: "已花费",
    state_running: "运行中",
    state_idle: "空闲",
    status_run_running: "运行中",
    status_run_ok: "完成",
    status_run_failed: "失败",
    status_run_interrupted: "中断",
    unit_seconds: "秒",
    msg_mcp_unsupported: "当前内核不支持 MCP 配置管理，请切换到 Pi 内核",
    msg_project_switched: "已切换项目，请新建会话",
    msg_project_switch_failed: "切换失败：{e}",
    msg_agents_count: "{e} 个 Agent 定义",
    msg_budget_exceeded_send: "已达花费上限，请调高预算或清空后继续",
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
    btn_cancel: "取消",
    btn_refresh: "刷新",
    btn_stage_all: "全部暂存",
    btn_commit: "提交",
    btn_test: "测试",
    btn_edit: "编辑",
    btn_use: "使用",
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
    mcp_sub: "为智能体连接工具和数据来源。",
    mcp_tab_all: "全部",
    mcp_tab_global: "全局",
    mcp_tab_project: "项目",
    btn_mcp_scan: "从其他工具扫描",
    btn_mcp_market: "市场",
    btn_mcp_choose_project: "选择项目",
    ph_mcp_search: "搜索...",
    btn_mcp_add: "添加 MCP 服务器",
    btn_mcp_reload: "重新加载",
    btn_reload: "重新加载",
    ph_editor_find: "在文件中查找…",
    page_settings_ai: "AI",
    page_settings_general: "通用",
    mcp_empty: "此作用范围内还没有 MCP 服务器。",
    mcp_footer: "更改对新会话生效。请新建会话以使用更新后的工具和指令。",
    mcp_scan_hint: "扫描常用工具的配置文件，逐项预览并导入。",
    mcp_scan_empty: "未在其他工具中发现 MCP 服务器。",
    btn_close: "关闭",
    msg_mcp_imported: "已导入 {e}",
    nav_prompts: "提示词",
    page_prompts: "提示词",
    ph_prompt_name: "模板名称",
    msg_editing_hint: "正在编辑已有模板，保存将覆盖",
    msg_provider_editing: "正在编辑该提供商，保存将覆盖原有配置",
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
    models_catalog_unsupported: "当前内核不支持模型目录（仅 Pi 内核提供）。",
    th_provider: "提供商",
    th_model: "模型",
    th_model_id: "模型 ID",
    th_capabilities: "能力",
    th_context: "上下文",
    th_visible: "可见",
    ph_filter_models: "筛选模型…",
    cap_reasoning: "推理",
    cap_vision: "视觉",
    btn_new_model: "新建模型",
    btn_save_model: "保存模型",
    ph_model_provider: "提供商（如 sensenova）",
    ph_model_id: "模型 ID",
    ph_model_name: "显示名称",
    ph_model_api: "协议（如 openai-completions）",
    ph_model_context: "上下文窗口（tokens）",
    ph_model_max: "最大输出（tokens）",
    lbl_model_reasoning: "推理",
    lbl_model_vision: "视觉",
    model_form_new: "新建模型",
    model_form_edit: "编辑模型",
    msg_model_saved: "已保存模型 {e}",
    msg_model_deleted: "已删除模型 {e}",
    msg_model_failed: "模型操作失败：{e}",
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
    tools_empty: "未设置工具白名单（不限制工具）",
    msg_tools_saved: "工具白名单已保存",
    msg_tools_failed: "保存失败：{e}",
    msg_budget_exceeded: "已达到预算上限，发送已停止；可在设置页调整或清零",
    section_budget: "预算上限（美元/会话）",
    ph_budget: "如 0.50（0 = 不限制）",
    btn_save_budget: "保存预算",
    usage_balance: "API 余额与额度",
    usage_provider: "提供商",
    usage_refresh_quota: "刷新额度",
    usage_auto: "每 15 分钟刷新",
    usage_subscription: "订阅额度",
    usage_open_chatgpt: "在 ChatGPT 中查看额度",
    usage_local: "Pi-Harness 本地用量",
    usage_range: "最近 7 天",
    usage_refresh: "刷新",
    usage_clear: "清理用量历史",
    usage_provider_filter: "供应商或账户",
    usage_model_filter: "模型",
    usage_retained: "范围内保留的运行记录 {count} 条，其中 {legacy} 条缺少请求明细。",
    usage_trend: "每日用量和估算成本",
    usage_by_provider: "按供应商和账户",
    usage_by_model: "按模型",
    metric_requests: "已记录请求",
    metric_succeeded: "成功",
    metric_failed: "失败",
    metric_aborted: "已中断",
    metric_tokens: "Token",
    metric_input: "输入",
    metric_output: "输出",
    metric_cache_read: "缓存读取",
    metric_cache_write: "缓存写入",
    metric_cost: "估算成本",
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
    label_api_format: "接口格式",
    btn_fetch_models: "获取模型",
    provider_models_title: "选择模型",
    msg_fetching_models: "正在获取模型列表…",
    msg_fetch_models_failed: "获取模型失败：{e}",
    msg_fetch_models_empty: "该接口没有返回任何模型",
    msg_provider_models_saved: "已保存 {e} 个模型",
    ph_url: "API 基础地址（https://…）",
    ph_model: "模型",
    label_model: "模型",
    label_thinking: "思考",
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
    msg_edit_missing: "未找到要编辑的提供商 {id}",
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
    nav_orchestrate: "编排",
    page_orchestrate: "多内核编排",
    orch_sub: "把一个计划拆成多个任务，每个任务可以选不同内核并行执行；勾选“隔离”的任务会在独立的 git worktree 与分支中运行。",
    orch_plans: "计划",
    orch_tasks: "任务",
    orch_new_plan: "新建计划",
    orch_plan_name: "计划名称",
    orch_plan_cwd: "项目目录",
    orch_task_title: "任务标题",
    orch_task_kernel: "内核",
    orch_task_prompt: "提示词",
    orch_task_isolate: "隔离（worktree）",
    orch_task_deps: "依赖（上游任务 id，逗号分隔）",
    orch_add_task: "添加任务",
    orch_save_plan: "保存计划",
    orch_run_plan: "运行",
    orch_cancel_run: "取消运行",
    orch_results: "运行结果",
    orch_empty: "还没有编排计划。",
    orch_no_tasks: "还没有添加任务。",
    orch_no_results: "还没有运行结果；保存计划后点击“运行”。",
    orch_state_pending: "等待中",
    orch_state_running: "运行中",
    orch_state_succeeded: "成功",
    orch_state_failed: "失败",
    orch_state_aborted: "已取消",
    orch_branch: "分支",
    orch_task_role: "角色（可选：planner / coder / reviewer / tester）",
    orch_team_plan: "团队计划",
    orch_team_goal_ph: "团队目标：生成 规划 → 实现 → 审查 + 测试",
    orch_budget_ph: "花费上限 USD（0 = 不限制）",
    msg_orch_cost: "花费 ${e}",
    orch_fix_round: "修复一轮",
    orch_fix_rounds_ph: "修复轮数（0 = 不自动修复）",
    msg_orch_fix_started: "已开始第 {e} 轮修复",
    msg_orch_fix_not_needed: "审查未发现需要修复的问题",
    msg_orch_fix_exhausted: "已达到修复轮数上限",
    msg_orch_fix_failed: "修复轮失败：{e}",
    orch_history: "历史",
    orch_history_live: "当前运行",
    orch_rerun_task: "重跑该任务",
    msg_orch_rerun_failed: "重跑失败：{e}",
    orch_merge_branch: "合并分支",
    orch_merge_all: "合并全部",
    msg_orch_merged: "已合并 {e}",
    msg_orch_up_to_date: "{e} 已是最新，无需合并",
    msg_orch_conflict: "合并冲突：{e}（仓库已还原）",
    msg_orch_merge_failed: "合并失败：{e}",
    msg_orch_saved: "已保存计划 {e}",
    msg_orch_save_failed: "保存失败：{e}",
    msg_orch_started: "已并行启动 {e} 个任务",
    msg_orch_failed: "编排启动失败：{e}",
    msg_orch_task_added: "已添加任务 {e}",
    msg_orch_task_incomplete: "任务的标题、内核与提示词都要填写",
    nav_remote: "远程",
    remote_sub: "配对另一台运行本应用（--remote-serve）的机器，在本机查看它的会话并向它的内核发送提示词。",
    remote_pair: "配对",
    remote_name_ph: "主机名称，如 构建机",
    remote_address_ph: "http://host:7788",
    remote_token_ph: "配对令牌（≥16 位）",
    remote_hosts: "已配对主机",
    remote_empty: "还没有配对的远程主机。",
    remote_test: "测试连接",
    remote_sessions: "远端会话",
    remote_load_sessions: "加载会话",
    remote_prompt_ph: "发送到远程内核的提示词",
    remote_reply: "远端回复",
    remote_local_title: "本机作为远程主机",
    remote_local_hint: "在另一台机器上运行 agent-harness --remote-serve 也可以用同样的方式配对；也可以直接在这里启动本机服务，把地址与令牌告诉另一台机器。",
    remote_start_server: "启动本机服务",
    remote_stop_server: "停止",
    remote_local_running: "本机服务运行中",
    remote_local_stopped: "本机服务未启动",
    remote_address: "地址",
    remote_token_label: "配对令牌",
    remote_files: "远端文件",
    remote_browse: "浏览",
    remote_file_save: "保存到远端",
    remote_file_open: "打开",
    remote_file_saved: "已写入远端 {e}",
    remote_file_loaded: "已读取 {e}",
    remote_file_failed: "远端文件操作失败：{e}",
    remote_up: "上级",
    remote_roots: "允许访问的目录",
    remote_roots_hint: "每行一个目录（或分号分隔）；留空 = 不限制。本机服务启动后生效，修改后需重启服务。",
    remote_save_roots: "保存目录限制",
    btn_voice_input: "语音输入",
    msg_voice_recording: "正在录音，再点一次结束",
    msg_voice_transcribing: "正在转写…",
    msg_voice_transcribed: "已转写 {e} 字",
    msg_voice_failed: "语音输入失败：{e}",
    msg_voice_empty: "没有识别到语音内容",
    msg_voice_cancelled: "已取消录音",
    remote_upload: "上传…",
    remote_download: "下载…",
    msg_remote_uploaded: "已上传 {e} 到远端",
    msg_remote_downloaded: "已下载到 {e}",
    msg_remote_roots_saved: "已保存目录限制（{e} 个目录）",
    msg_remote_paired: "已配对 {e}",
    msg_remote_pair_failed: "配对失败：{e}",
    msg_remote_healthy: "连接正常：{e}",
    msg_remote_unhealthy: "连接失败：{e}",
    msg_remote_reply: "远端回复（{e} 字符）",
    msg_remote_failed: "远程请求失败：{e}",
    msg_remote_removed: "已删除 {e}",
};

const EN: UiTexts = UiTexts {
    language: "en",
    nav_home: "Home",
    nav_image: "Images",
    nav_sessions: "Sessions",
    nav_files: "Files",
    nav_git: "Git",
    nav_runs: "Runs",
    nav_settings: "Settings",
    page_sessions: "Sessions",
    page_files: "Files",
    page_runs: "Runs",
    page_settings: "Settings",
    btn_new_session: "New session",
    btn_new_prompt: "New instruction",
    btn_new_agent: "New subagent",
    btn_attach: "Attach",
    btn_replay: "Replay",
    msg_replay_started: "Replayed this run's prompt in a new session",
    msg_replay_no_prompt: "This run has no recorded prompt to replay",
    msg_attach_failed: "Could not pick file: {e}",
    label_project: "Project",
    label_sessions_group: "Sessions",
    ph_search_sessions: "Search sessions…",
    msg_no_matching_sessions: "No matching sessions",
    msg_session_selected: "Session selected; resume or fork it",
    side_workspace: "Workspace",
    side_tools: "Tools",
    msg_no_sessions: "No sessions yet",
    msg_no_prompts: "No instruction templates yet — click “New instruction” to add one.",
    msg_no_agents: "No subagent definitions yet — click “New subagent” to add one.",
    hint_no_sessions: "Just send a message to start one — no need to open a project.",
    msg_empty_chat: "No messages yet",
    hint_empty_chat: "Once a model is configured, send a prompt straight to Pi Coding Agent.",
    btn_search: "Search",
    btn_import_project: "Import project",
    btn_more: "More",
    label_permission: "Permission mode",
    label_network: "Network",
    hint_keys: "Enter to send · ⌘+Enter to queue · Shift+Enter newline · Esc to stop",
    hint_kernel: "Current kernel",
    btn_sound_on: "Enable completion sound",
    btn_sound_off: "Disable completion sound",
    th_name: "Name",
    th_protocol: "Protocol",
    th_models: "Models",
    th_badge: "Storage",
    th_updated: "Updated",
    th_gateway: "Gateway",
    th_actions: "Actions",
    badge_keyring: "Configured (keychain)",
    badge_expr: "Configured (command expression)",
    badge_missing: "No key",
    ph_filter_providers: "Filter providers...",
    btn_mask_accounts: "Mask accounts",
    btn_new_provider: "New provider",
    page_models_subtitle: "Manage providers, credentials and model capabilities",
    label_local_gateway: "Local gateway",
    icon_classic: "Classic",
    icon_daming: "Damming",
    icon_quantum: "Quantum",
    icon_yunwei: "Charm",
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
    hint_icon_theme: "Classic follows the current theme; the others use fixed colours",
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
    themes_packs: "Component colors",
    menu_order_sub: "Reorder entries in the More menu",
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
    harness_title: "Harness console",
    harness_powered_by: "Powered by the active kernel",
    harness_inspect_current: "Inspect the current session's runtime, context, tools and events.",
    harness_no_session_hint: "Pick or start a session to inspect the harness.",
    harness_status: "Status",
    harness_context: "Context",
    msg_coming_soon: "Coming soon",
    btn_ok: "OK",
    btn_save_changes: "Save changes",
    hint_compaction: "Summarise older messages automatically when context nears the limit",
    hint_moved_to_settings: "This lives in the matching Settings section; the main entry stays in the rail.",
    hint_profile_name: "Names are stored in the app settings",
    label_assistant_name: "Assistant name",
    label_compaction: "Auto-compact context",
    label_keep_tokens: "Keep recent tokens",
    label_language: "Language",
    label_max_retries: "Max retries",
    label_my_name: "My name",
    label_reserve_tokens: "Reserve tokens",
    label_retry: "Auto-retry transient errors",
    label_theme: "Theme",
    label_skin: "Skin",
    label_thinking_level: "Default thinking level",
    opt_all_tools: "All",
    page_git: "Git",
    page_settings_agents: "Subagents",
    page_settings_agents_sub: "Create specialized assistants and run tasks with them.",
    btn_new_subagent: "New subagent",
    btn_reload_agents: "Reload",
    agent_search_ph: "Search subagents…",
    agent_empty: "No subagent definitions yet — click “New subagent” to add one.",
    agent_inherit_model: "Use conversation default",
    agent_shared_ws: "Shared project",
    agent_isolated_ws: "Separate worktree",
    btn_run_task: "Run task",
    btn_open_workspace: "Open workspace",
    page_settings_prompts: "Instructions",
    page_settings_workspace: "Workspace",
    section_diff: "Diff",
    section_project: "Project",
    settings_agents: "Agents",
    settings_prefs: "Preferences",
    settings_workspace: "Workspace",
    shortcuts_custom_hint: "Click a key cap, then press the new combo; Esc cancels, Backspace clears.",
    theme_soft_dark: "Soft dark",
    theme_pink: "Pink",
    theme_purple: "Purple",
    theme_green: "Green",
    theme_blue: "Blue",
    theme_orange: "Orange",
    theme_red: "Red",
    theme_cyan: "Cyan",
    theme_macos27_light: "macOS27 light",
    theme_macos27: "macOS27 dark",
    skin_none: "No skin",
    skin_none_hint: "Disable skin background and character display",
    skin_import: "Import skin",
    skin_create_project: "Create skin project",
    skin_hint: "Supports external declarative projects; hand to Codex or Pi to generate.",
    skin_christmas: "Gufeng",
    skin_christmas_hint: "Ink-wash landscape with gold and cinnabar",
    theme_dark: "Dark",
    theme_light: "Light",
    toggle_off: "Off",
    toggle_on: "On",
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
    voice_account_ph: "Provider id (empty = use the dedicated key)",
    voice_base_url: "API base URL",
    voice_model: "Voice model",
    voice_timbre: "Timbre",
    voice_protocol: "Protocol",
    voice_api_key: "API key",
    voice_key_ph: "Add an API key first.",
    pet_sub: "Desktop pet: window, sync and speech bubbles",
    pet_banner: "The pet is remembered, but its resource pack is not installed. Open the market to get it.",
    pet_packs: "Pet packs",
    pet_empty: "No pet pack installed yet. A pack is a folder with pet.toml and sheet.png.",
    msg_theme_count: "{e} component colors",
    msg_theme_failed: "Theme operation failed: {e}",
    msg_theme_imported: "Imported theme {e}",
    msg_theme_removed: "Deleted theme {e}",
    msg_pet_count: "{e} pet packs",
    theme_use: "Use",
    theme_remove: "Delete",
    theme_import_folder: "Import theme folder…",
    theme_empty: "No theme pack installed; the built-in theme is active.",
    theme_hint: "A theme pack is a data-only theme.toml (docs/ui-spec.md §2): tokens only, no components.",
    pet_use: "Use",
    pet_remove: "Delete",
    pet_hint: "Pack format: docs/ui-spec.md §3 — images and a manifest only; import applies immediately.",
    msg_pet_imported: "Imported {e}",
    msg_pet_removed: "Deleted {e}",
    msg_pet_failed: "Pet operation failed: {e}",
    pet_frames: "Frames",
    pet_import_zip: "Import ZIP…",
    pet_import_folder: "Import folder…",
    market_sub: "Install themes and desktop pets from the catalog",
    market_tab_themes: "Themes",
    market_tab_installed: "Installed",
    market_tab_skin: "Skins",
    market_search_ph: "Search packs",
    market_loading: "Pack catalog is unavailable right now; refresh later.",
    market_root: "Catalog folder",
    market_empty: "No packs in the catalog yet.",
    market_hint: "Drop theme folders (theme.toml) or pet folders (pet.toml + sheet) into themes/ or pets/ inside the catalog, then refresh. Installing also activates.",
    market_install: "Install",
    market_uninstall: "Uninstall",
    msg_market_uninstalled: "Uninstalled {e}",
    market_installed: "Installed",
    market_open_folder: "Open catalog folder",
    market_count: "{e} packs",
    market_official: "Official market",
    market_kernel_label: "Current kernel",
    market_capabilities_title: "Capabilities of this kernel",
    market_official_missing: "This kernel has no official market yet",
    cap_mcp: "MCP configuration",
    cap_agents: "Subagent definitions",
    cap_models: "Model catalog",
    cap_native_config: "Native config writing",
    auth_title: "Authorize to agents",
    tray_show: "Show window",
    msg_provider_authorized: "Authorized to {e} agents",
    pet_state_idle: "Idle",
    pet_visible_label: "Show pet",
    palette_title: "Command palette",
    palette_ph: "Type a command or search…",
    palette_empty: "No matching commands",
    palette_hint_page: "Page",
    palette_hint_action: "Action",
    settings_system: "System",
    nav_diagnostics: "Diagnostics",
    nav_about: "About",
    btn_open: "Open",
    nav_backup: "Backup",
    nav_developer: "Kernels",
    nav_manual_paths: "Manual paths",
    nav_updates: "Updates",
    updates_sub: "Check whether a new release is available",
    btn_check_updates: "Check for updates",
    btn_open_release: "Open release page",
    updates_hint: "Installers are downloaded manually from the release page; keys and config are untouched.",
    msg_update_available: "New version {e} available",
    msg_update_latest: "You are on the latest version {e}",
    msg_update_failed: "Update check failed: {e}",
    manual_paths_sub: "Point a kernel at a specific executable; leave empty for the PATH / install-dir search",
    manual_paths_hint: "Saving re-probes that kernel and applies to sessions started afterwards.",
    btn_clear: "Clear",
    btn_compact: "Compact context",
    btn_export_session: "Export session",
    btn_attach_image: "Attach image",
    btn_full_history: "Full history",
    msg_full_history_empty: "This session has no messages to show",
    history_role_user: "User",
    history_role_assistant: "Assistant",
    history_role_tool: "Tool",
    msg_image_failed: "Could not attach image: {e}",
    msg_session_exported: "Exported to {e}",
    msg_session_export_failed: "Export failed: {e}",
    msg_export_empty: "The session is empty; nothing to export",
    label_sound: "Completion sound",
    label_branch: "Branch",
    ph_branch_name: "New branch name, e.g. feat/xxx",
    btn_create_branch: "New branch",
    msg_branch_created: "Created and switched to {e}",
    msg_branch_failed: "Branch creation failed: {e}",
    hint_sound: "Play a sound when a turn finishes",
    msg_compacting: "Compacting context…",
    msg_compacted: "Context compacted",
    msg_compact_failed: "Compaction failed: {e}",
    msg_kernel_path_saved: "Saved path for {e}",
    developer_sub: "Manage agent kernels: install, upgrade, uninstall, or switch the running kernel.",
    kernel_col_name: "Kernel",
    kernel_col_status: "Status",
    kernel_col_version: "Version",
    kernel_col_actions: "Actions",
    kernel_use: "Use",
    kernel_in_use: "In use",
    kernel_install: "Install",
    kernel_uninstall: "Uninstall",
    kernel_commands: "Commands",
    kernel_installed: "Installed",
    kernel_not_installed: "Not installed",
    kernel_cmd_title: "Install & uninstall commands",
    kernel_cmd_install: "Install / upgrade",
    kernel_cmd_uninstall: "Uninstall",
    kernel_cmd_copy: "Copy",
    kernel_cmd_copied: "Copied",
    kernel_cmd_close: "Close",
    kernel_action_status: "{e}",
    kernel_installing: "Installing {name} kernel…",
    kernel_installed_done: "{name} kernel installed",
    kernel_uninstalling: "Uninstalling {name} kernel…",
    kernel_uninstalled_done: "{name} kernel uninstalled",
    kernel_switched: "Switched to {name} kernel",
    kernel_no_command: "This kernel has no registered install command",
    kernel_cmd_failed: "Command failed: {e}",
    btn_refresh_probe: "Re-probe kernels",
    backup_sub: "Export or restore the app config (TOML, theme packs, pet packs, checkpoints, run journal)",
    backup_export: "Export to folder…",
    backup_import: "Restore from folder…",
    backup_hint: "Backups never contain API keys: secrets live in the OS keyring and must be re-entered on a new machine.",
    msg_backup_exported: "Exported {e} files",
    msg_backup_imported: "Restored {e} files",
    msg_backup_failed: "Backup failed: {e}",
    nav_config_files: "Config files",
    config_files_sub: "The app's own config and run journal (TOML / JSONL)",
    config_files_empty: "The config folder is empty",
    diagnostics_sub: "Kernel state, config and log directories",
    about_sub: "Version, platform and config location",
    about_version: "Version",
    about_platform: "Platform",
    about_config_dir: "Config folder",
    pet_state_thinking: "Thinking",
    pet_state_working: "Working",
    pet_state_waiting: "Waiting",
    pet_state_done: "Done",
    pet_state_error: "Error",
    tray_quit: "Quit",
    auth_hint: "Pick one or more installed agents; confirming writes this provider into their native config.",
    auth_empty: "No installed agents.",
    auth_not_installed: "Not installed",
    auth_none_selected: "Select at least one installed agent",
    msg_authorized: "Authorized to {e}",
    msg_authorize_failed: "Authorization failed: {e}",
    msg_market_installed: "Installed {e}",
    msg_market_failed: "Market operation failed: {e}",
    prompts_sub: "Instructions the assistant follows in all tasks or a chosen project.",
    instructions_global_tab: "Global",
    instructions_project_tab: "Choose project",
    instructions_hint: "The assistant follows these instructions in every project.",
    instructions_new_session_hint: "Changes apply to new sessions. Start a new session to pick them up.",
    console_tabs: "Overview,Runs,Run detail,Run tree,Run compare,Timeline,Trace waterfall,Artifacts,Policies,Checkpoints,Restore,Evals,Diagnostics,Project,Context,Tools,Sessions,Stats",
    lbl_ov_runs: "Runs",
    lbl_ov_spend: "Total spend",
    lbl_ov_checkpoints: "Checkpoints",
    lbl_ov_prompts: "Prompt templates",
    lbl_stats_avg: "Average cost per run",
    kind_created: "created",
    kind_modified: "modified",
    kind_deleted: "deleted",
    lbl_project_dir: "Project",
    lbl_session_count: "Sessions",
    lbl_recent_runs: "Recent runs",
    lbl_policy_budget: "Spend ceiling",
    lbl_policy_tools: "Tool allowlist",
    lbl_unlimited: " (no limit)",
    lbl_no_restriction: "Unrestricted (all kernel tools)",
    lbl_eval_ok_failed: "Ok/Failed",
    lbl_eval_rate: "Success rate",
    lbl_eval_avg_time: "Avg duration",
    lbl_eval_avg_cost: "Avg cost",
    lbl_eval_samples: "Samples",
    lbl_config_dir: "Config dir",
    lbl_log_dir: "Log dir",
    lbl_kernel: "Kernel",
    lbl_finished: "Finished",
    lbl_message: "Message",
    lbl_context_state: "Session",
    lbl_context_tokens: "Tokens",
    lbl_context_spend: "Spent",
    state_running: "Running",
    state_idle: "Idle",
    status_run_running: "running",
    status_run_ok: "done",
    status_run_failed: "failed",
    status_run_interrupted: "interrupted",
    unit_seconds: "s",
    msg_mcp_unsupported: "This kernel has no MCP config management; switch to the Pi kernel",
    msg_project_switched: "Project switched; start a new session",
    msg_project_switch_failed: "Switch failed: {e}",
    msg_agents_count: "{e} agent definitions",
    msg_budget_exceeded_send: "Budget reached; raise or clear the ceiling to continue",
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
    btn_cancel: "Cancel",
    btn_refresh: "Refresh",
    btn_stage_all: "Stage all",
    btn_commit: "Commit",
    btn_test: "Test",
    btn_edit: "Edit",
    btn_use: "Use",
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
    mcp_sub: "Connect tools and data sources for agents.",
    mcp_tab_all: "All",
    mcp_tab_global: "Global",
    mcp_tab_project: "Project",
    btn_mcp_scan: "Scan other tools",
    btn_mcp_market: "Market",
    btn_mcp_choose_project: "Choose project",
    ph_mcp_search: "Search...",
    btn_mcp_add: "Add MCP server",
    btn_mcp_reload: "Reload",
    btn_reload: "Reload",
    ph_editor_find: "Find in file…",
    page_settings_ai: "AI",
    page_settings_general: "General",
    mcp_empty: "No MCP servers in this scope yet.",
    mcp_footer: "Changes apply to new sessions. Start a new session to pick them up.",
    mcp_scan_hint: "Scans config files of common tools; preview and import each entry.",
    mcp_scan_empty: "No MCP servers found in other tools.",
    btn_close: "Close",
    msg_mcp_imported: "Imported {e}",
    nav_prompts: "Prompts",
    page_prompts: "Prompts",
    ph_prompt_name: "Template name",
    msg_editing_hint: "Editing an existing template; saving overwrites it",
    msg_provider_editing: "Editing this provider; saving overwrites the stored profile",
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
    models_catalog_unsupported: "This kernel does not expose a model catalog (Pi only).",
    th_provider: "Provider",
    th_model: "Model",
    th_model_id: "Model ID",
    th_capabilities: "Capabilities",
    th_context: "Context",
    th_visible: "Visible",
    ph_filter_models: "Filter models…",
    cap_reasoning: "Reasoning",
    cap_vision: "Vision",
    btn_new_model: "New model",
    btn_save_model: "Save model",
    ph_model_provider: "Provider (e.g. sensenova)",
    ph_model_id: "Model ID",
    ph_model_name: "Display name",
    ph_model_api: "Protocol (e.g. openai-completions)",
    ph_model_context: "Context window (tokens)",
    ph_model_max: "Max output (tokens)",
    lbl_model_reasoning: "Reasoning",
    lbl_model_vision: "Vision",
    model_form_new: "New model",
    model_form_edit: "Edit model",
    msg_model_saved: "Saved model {e}",
    msg_model_deleted: "Deleted model {e}",
    msg_model_failed: "Model operation failed: {e}",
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
    tools_empty: "No tool allowlist set (all tools allowed)",
    msg_tools_saved: "Tool allowlist saved",
    msg_tools_failed: "Save failed: {e}",
    msg_budget_exceeded: "Budget reached; sending stopped. Adjust or clear it in Settings",
    section_budget: "Budget (USD per session)",
    ph_budget: "e.g. 0.50 (0 = no limit)",
    btn_save_budget: "Save budget",
    usage_balance: "API balance and limits",
    usage_provider: "Provider",
    usage_refresh_quota: "Refresh quota",
    usage_auto: "Refresh every 15 minutes",
    usage_subscription: "Subscription quota",
    usage_open_chatgpt: "View quota in ChatGPT",
    usage_local: "Pi-Harness usage",
    usage_range: "Last 7 days",
    usage_refresh: "Refresh",
    usage_clear: "Clear usage history",
    usage_provider_filter: "Provider or account",
    usage_model_filter: "Model",
    usage_retained: "Retained runs in range · {count}. Runs without request details · {legacy}.",
    usage_trend: "Daily usage and estimated cost",
    usage_by_provider: "By provider and account",
    usage_by_model: "By model",
    metric_requests: "Recorded requests",
    metric_succeeded: "Succeeded",
    metric_failed: "Failed",
    metric_aborted: "Aborted",
    metric_tokens: "Tokens",
    metric_input: "Input",
    metric_output: "Output",
    metric_cache_read: "Cache read",
    metric_cache_write: "Cache write",
    metric_cost: "Estimated cost",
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
    label_api_format: "API format",
    btn_fetch_models: "Fetch models",
    provider_models_title: "Select models",
    msg_fetching_models: "Fetching model list…",
    msg_fetch_models_failed: "Failed to fetch models: {e}",
    msg_fetch_models_empty: "This endpoint returned no models",
    msg_provider_models_saved: "Saved {e} models",
    ph_url: "API base URL (https://…)",
    ph_model: "Model",
    label_model: "Model",
    label_thinking: "Thinking",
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
    msg_edit_missing: "Provider {id} no longer exists",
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
    nav_orchestrate: "Orchestrate",
    page_orchestrate: "Multi-kernel orchestration",
    orch_sub: "Split one plan into tasks, each on its own kernel, running in parallel; tasks marked isolated run in their own git worktree and branch.",
    orch_plans: "Plans",
    orch_tasks: "Tasks",
    orch_new_plan: "New plan",
    orch_plan_name: "Plan name",
    orch_plan_cwd: "Project directory",
    orch_task_title: "Task title",
    orch_task_kernel: "Kernel",
    orch_task_prompt: "Prompt",
    orch_task_isolate: "Isolate (worktree)",
    orch_task_deps: "Depends on (upstream task ids, comma separated)",
    orch_add_task: "Add task",
    orch_save_plan: "Save plan",
    orch_run_plan: "Run",
    orch_cancel_run: "Cancel run",
    orch_results: "Results",
    orch_empty: "No orchestration plans yet.",
    orch_no_tasks: "No tasks added yet.",
    orch_no_results: "No results yet; save the plan and press Run.",
    orch_state_pending: "Pending",
    orch_state_running: "Running",
    orch_state_succeeded: "Succeeded",
    orch_state_failed: "Failed",
    orch_state_aborted: "Aborted",
    orch_branch: "Branch",
    orch_task_role: "Role (optional: planner / coder / reviewer / tester)",
    orch_team_plan: "Team plan",
    orch_team_goal_ph: "Team goal: planner → implementer → reviewer + tester",
    orch_budget_ph: "Spend ceiling USD (0 = no limit)",
    msg_orch_cost: "Spend ${e}",
    orch_fix_round: "Fix round",
    orch_fix_rounds_ph: "Fix rounds (0 = off)",
    msg_orch_fix_started: "Fix round {e} started",
    msg_orch_fix_not_needed: "The review found nothing to fix",
    msg_orch_fix_exhausted: "All fix rounds were used",
    msg_orch_fix_failed: "Fix round failed: {e}",
    orch_history: "History",
    orch_history_live: "Current run",
    orch_rerun_task: "Re-run task",
    msg_orch_rerun_failed: "Re-run failed: {e}",
    orch_merge_branch: "Merge branch",
    orch_merge_all: "Merge all",
    msg_orch_merged: "Merged {e}",
    msg_orch_up_to_date: "{e} is already up to date",
    msg_orch_conflict: "Merge conflict: {e} (repository restored)",
    msg_orch_merge_failed: "Merge failed: {e}",
    msg_orch_saved: "Saved plan {e}",
    msg_orch_save_failed: "Save failed: {e}",
    msg_orch_started: "Started {e} tasks in parallel",
    msg_orch_failed: "Could not start the plan: {e}",
    msg_orch_task_added: "Added task {e}",
    msg_orch_task_incomplete: "A task needs a title, a kernel and a prompt",
    nav_remote: "Remote",
    remote_sub: "Pair another machine running this app (--remote-serve) to browse its sessions and send prompts to its kernels.",
    remote_pair: "Pair",
    remote_name_ph: "Host name, e.g. build-box",
    remote_address_ph: "http://host:7788",
    remote_token_ph: "Pairing token (16+ chars)",
    remote_hosts: "Paired hosts",
    remote_empty: "No paired remote hosts yet.",
    remote_test: "Test connection",
    remote_sessions: "Remote sessions",
    remote_load_sessions: "Load sessions",
    remote_prompt_ph: "Prompt to send to the remote kernel",
    remote_reply: "Remote reply",
    remote_local_title: "This machine as a remote host",
    remote_local_hint: "Run agent-harness --remote-serve on another machine to pair the same way; or start the local service here and hand the address and token to the other machine.",
    remote_start_server: "Start local service",
    remote_stop_server: "Stop",
    remote_local_running: "Local service running",
    remote_local_stopped: "Local service stopped",
    remote_address: "Address",
    remote_token_label: "Pairing token",
    remote_files: "Remote files",
    remote_browse: "Browse",
    remote_file_save: "Save to remote",
    remote_file_open: "Open",
    remote_file_saved: "Wrote {e} on the remote",
    remote_file_loaded: "Loaded {e}",
    remote_file_failed: "Remote file operation failed: {e}",
    remote_up: "Up",
    remote_roots: "Allowed directories",
    remote_roots_hint: "One directory per line (or separated by `;`); empty = unrestricted. Applies when the local service starts; restart it after changing.",
    remote_save_roots: "Save directory limits",
    btn_voice_input: "Voice input",
    msg_voice_recording: "Recording — click again to stop",
    msg_voice_transcribing: "Transcribing…",
    msg_voice_transcribed: "Transcribed {e} characters",
    msg_voice_failed: "Voice input failed: {e}",
    msg_voice_empty: "No speech was recognized",
    msg_voice_cancelled: "Recording cancelled",
    remote_upload: "Upload…",
    remote_download: "Download…",
    msg_remote_uploaded: "Uploaded {e} to the remote",
    msg_remote_downloaded: "Downloaded to {e}",
    msg_remote_roots_saved: "Saved directory limits ({e} directories)",
    msg_remote_paired: "Paired {e}",
    msg_remote_pair_failed: "Pairing failed: {e}",
    msg_remote_healthy: "Connection ok: {e}",
    msg_remote_unhealthy: "Connection failed: {e}",
    msg_remote_reply: "Remote reply ({e} chars)",
    msg_remote_failed: "Remote request failed: {e}",
    msg_remote_removed: "Removed {e}",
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
    global.set_nav_home(t.nav_home.into());
    global.set_nav_image(t.nav_image.into());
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
    global.set_msg_empty_chat(t.msg_empty_chat.into());
    global.set_hint_empty_chat(t.hint_empty_chat.into());
    global.set_btn_search(t.btn_search.into());
    global.set_btn_import_project(t.btn_import_project.into());
    global.set_btn_more(t.btn_more.into());
    global.set_label_permission(t.label_permission.into());
    global.set_label_network(t.label_network.into());
    global.set_hint_no_sessions(t.hint_no_sessions.into());
    global.set_hint_keys(t.hint_keys.into());
    global.set_hint_kernel(t.hint_kernel.into());
    global.set_btn_sound_on(t.btn_sound_on.into());
    global.set_btn_sound_off(t.btn_sound_off.into());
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
    global.set_icon_yunwei(t.icon_yunwei.into());
    global.set_ph_search_settings(t.ph_search_settings.into());
    global.set_page_settings_general_sub(t.page_settings_general_sub.into());
    global.set_nav_settings_overview(t.nav_settings_overview.into());
    global.set_nav_settings_general(t.nav_settings_general.into());
    apply_overview_texts(app, t);
    global.set_nav_settings_ai(t.nav_settings_ai.into());
    global.set_nav_settings_prompts(t.nav_settings_prompts.into());
    global.set_nav_settings_agents(t.nav_settings_agents.into());
    global.set_nav_settings_workspace(t.nav_settings_workspace.into());
    global.set_nav_voice(t.nav_voice.into());
    global.set_nav_shortcuts(t.nav_shortcuts.into());
    global.set_nav_menu_order(t.nav_menu_order.into());
    global.set_nav_themes(t.nav_themes.into());
    global.set_nav_pet(t.nav_pet.into());
    global.set_nav_market(t.nav_market.into());
    apply_market_texts(app, t);
    apply_orch_remote_texts(app, t);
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
    global.set_themes_packs(t.themes_packs.into());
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
    global.set_ph_search_sessions(t.ph_search_sessions.into());
    global.set_msg_no_matching_sessions(t.msg_no_matching_sessions.into());
    global.set_nav_files(t.nav_files.into());
    global.set_nav_git(t.nav_git.into());
    global.set_nav_runs(t.nav_runs.into());
    global.set_nav_settings(t.nav_settings.into());
    global.set_page_sessions(t.page_sessions.into());
    global.set_page_files(t.page_files.into());
    global.set_page_runs(t.page_runs.into());
    global.set_page_settings(t.page_settings.into());
    global.set_btn_new_session(t.btn_new_session.into());
    global.set_btn_new_prompt(t.btn_new_prompt.into());
    global.set_btn_new_agent(t.btn_new_agent.into());
    global.set_btn_abort(t.btn_abort.into());
    apply_texts_rest(app, t);
}

/// Second half of the static-chrome strings.
/// Kernel page texts (kept out of `apply_texts_rest` to stay under the line limit).
fn apply_kernel_texts(app: &crate::AppWindow, t: &UiTexts) {
    let global = app.global::<crate::Texts>();
    global.set_kernel_installing(t.kernel_installing.into());
    global.set_kernel_installed_done(t.kernel_installed_done.into());
    global.set_kernel_uninstalling(t.kernel_uninstalling.into());
    global.set_kernel_uninstalled_done(t.kernel_uninstalled_done.into());
    global.set_kernel_switched(t.kernel_switched.into());
    global.set_kernel_no_command(t.kernel_no_command.into());
    global.set_kernel_cmd_failed(t.kernel_cmd_failed.into());
}

/// Git / settings-form texts (kept out of `apply_texts_rest` to stay under
/// the line limit).
fn apply_git_settings_texts(app: &crate::AppWindow, t: &UiTexts) {
    let global = app.global::<crate::Texts>();
    global.set_btn_open_logs(t.btn_open_logs.into());
    global.set_section_tools(t.section_tools.into());
    global.set_ph_tools(t.ph_tools.into());
    global.set_btn_save_tools(t.btn_save_tools.into());
    global.set_tools_hint(t.tools_hint.into());
    global.set_tools_empty(t.tools_empty.into());
    global.set_section_budget(t.section_budget.into());
    global.set_ph_budget(t.ph_budget.into());
    global.set_btn_save_budget(t.btn_save_budget.into());
    global.set_usage_balance(t.usage_balance.into());
    global.set_usage_provider(t.usage_provider.into());
    global.set_usage_refresh_quota(t.usage_refresh_quota.into());
    global.set_usage_auto(t.usage_auto.into());
    global.set_usage_subscription(t.usage_subscription.into());
    global.set_usage_open_chatgpt(t.usage_open_chatgpt.into());
    global.set_usage_local(t.usage_local.into());
    global.set_usage_range(t.usage_range.into());
    global.set_usage_refresh(t.usage_refresh.into());
    global.set_usage_clear(t.usage_clear.into());
    global.set_usage_provider_filter(t.usage_provider_filter.into());
    global.set_usage_model_filter(t.usage_model_filter.into());
    global.set_usage_retained(t.usage_retained.into());
    global.set_usage_trend(t.usage_trend.into());
    global.set_usage_by_provider(t.usage_by_provider.into());
    global.set_usage_by_model(t.usage_by_model.into());
    global.set_metric_requests(t.metric_requests.into());
    global.set_metric_succeeded(t.metric_succeeded.into());
    global.set_metric_failed(t.metric_failed.into());
    global.set_metric_aborted(t.metric_aborted.into());
    global.set_metric_tokens(t.metric_tokens.into());
    global.set_metric_input(t.metric_input.into());
    global.set_metric_output(t.metric_output.into());
    global.set_metric_cache_read(t.metric_cache_read.into());
    global.set_metric_cache_write(t.metric_cache_write.into());
    global.set_metric_cost(t.metric_cost.into());
    global.set_section_changes(t.section_changes.into());
    global.set_section_history(t.section_history.into());
    global.set_section_kernel(t.section_kernel.into());
    global.set_section_providers(t.section_providers.into());
    global.set_section_language(t.section_language.into());
    global.set_kernel_hint(t.kernel_hint.into());
    global.set_ph_commit(t.ph_commit.into());
    global.set_ph_name(t.ph_name.into());
    global.set_label_api_format(t.label_api_format.into());
    global.set_btn_fetch_models(t.btn_fetch_models.into());
    global.set_provider_models_title(t.provider_models_title.into());
    global.set_msg_fetching_models(t.msg_fetching_models.into());
    global.set_msg_fetch_models_failed(t.msg_fetch_models_failed.into());
    global.set_msg_fetch_models_empty(t.msg_fetch_models_empty.into());
    global.set_msg_provider_models_saved(t.msg_provider_models_saved.into());
    global.set_ph_url(t.ph_url.into());
    global.set_ph_model(t.ph_model.into());
    global.set_label_model(t.label_model.into());
    global.set_label_thinking(t.label_thinking.into());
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

fn apply_texts_rest(app: &crate::AppWindow, t: &UiTexts) {
    {
        let global = app.global::<crate::Texts>();
        global.set_harness_title(t.harness_title.into());
        global.set_harness_powered_by(t.harness_powered_by.into());
        global.set_harness_inspect_current(t.harness_inspect_current.into());
        global.set_harness_no_session_hint(t.harness_no_session_hint.into());
        global.set_harness_status(t.harness_status.into());
        global.set_harness_context(t.harness_context.into());
    }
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
    global.set_btn_cancel(t.btn_cancel.into());
    global.set_btn_refresh(t.btn_refresh.into());
    global.set_btn_stage_all(t.btn_stage_all.into());
    global.set_btn_commit(t.btn_commit.into());
    global.set_btn_edit(t.btn_edit.into());
    global.set_btn_use(t.btn_use.into());
    global.set_btn_duplicate(t.btn_duplicate.into());
    global.set_btn_import(t.btn_import.into());
    global.set_btn_delete(t.btn_delete.into());
    global.set_btn_preview(t.btn_preview.into());
    global.set_btn_switch(t.btn_switch.into());
    global.set_ph_project(t.ph_project.into());
    global.set_ph_mcp_name(t.ph_mcp_name.into());
    global.set_ph_mcp_target(t.ph_mcp_target.into());
    global.set_btn_add(t.btn_add.into());
    global.set_mcp_sub(t.mcp_sub.into());
    global.set_mcp_tab_all(t.mcp_tab_all.into());
    global.set_mcp_tab_global(t.mcp_tab_global.into());
    global.set_mcp_tab_project(t.mcp_tab_project.into());
    global.set_pet_empty(t.pet_empty.into());
    global.set_theme_use(t.theme_use.into());
    global.set_theme_remove(t.theme_remove.into());
    global.set_theme_import_folder(t.theme_import_folder.into());
    global.set_theme_empty(t.theme_empty.into());
    global.set_theme_hint(t.theme_hint.into());
    global.set_pet_use(t.pet_use.into());
    global.set_pet_remove(t.pet_remove.into());
    global.set_pet_hint(t.pet_hint.into());
    global.set_pet_frames(t.pet_frames.into());
    global.set_pet_visible_label(t.pet_visible_label.into());
    apply_palette_texts(app, t);
    apply_system_texts(app, t);
    global.set_btn_mcp_scan(t.btn_mcp_scan.into());
    global.set_btn_mcp_market(t.btn_mcp_market.into());
    global.set_btn_mcp_choose_project(t.btn_mcp_choose_project.into());
    global.set_ph_mcp_search(t.ph_mcp_search.into());
    global.set_btn_mcp_add(t.btn_mcp_add.into());
    global.set_btn_mcp_reload(t.btn_mcp_reload.into());
    global.set_btn_reload(t.btn_reload.into());
    global.set_ph_editor_find(t.ph_editor_find.into());
    global.set_page_settings_ai(t.page_settings_ai.into());
    global.set_page_settings_general(t.page_settings_general.into());
    global.set_voice_enable(t.voice_enable.into());
    global.set_mcp_empty(t.mcp_empty.into());
    global.set_mcp_footer(t.mcp_footer.into());
    global.set_mcp_scan_hint(t.mcp_scan_hint.into());
    global.set_mcp_scan_empty(t.mcp_scan_empty.into());
    global.set_btn_close(t.btn_close.into());
    global.set_msg_mcp_imported(t.msg_mcp_imported.into());
    global.set_msg_mcp_unsupported(t.msg_mcp_unsupported.into());
    global.set_nav_prompts(t.nav_prompts.into());
    global.set_page_prompts(t.page_prompts.into());
    global.set_ph_prompt_name(t.ph_prompt_name.into());
    global.set_msg_editing_hint(t.msg_editing_hint.into());
    global.set_msg_provider_editing(t.msg_provider_editing.into());
    global.set_nav_agents(t.nav_agents.into());
    global.set_nav_models(t.nav_models.into());
    global.set_page_models(t.page_models.into());
    global.set_page_models_title(t.page_models_title.into());
    global.set_models_tab_providers(t.models_tab_providers.into());
    global.set_models_tab_models(t.models_tab_models.into());
    global.set_models_tab_usage(t.models_tab_usage.into());
    global.set_models_catalog_hint(t.models_catalog_hint.into());
    global.set_models_catalog_unsupported(t.models_catalog_unsupported.into());
    apply_models_texts(app, t);
    global.set_page_agents(t.page_agents.into());
    global.set_ph_agent_name(t.ph_agent_name.into());
    global.set_ph_agent_description(t.ph_agent_description.into());
    global.set_agents_hint(t.agents_hint.into());
    apply_git_settings_texts(app, t);
    apply_missing_texts(app, t);
}

/// Remaining static chrome strings (kept out of `apply_texts_rest` to stay
/// under the line limit).
fn apply_missing_texts(app: &crate::AppWindow, t: &UiTexts) {
    let global = app.global::<crate::Texts>();
    global.set_btn_reset_defaults(t.btn_reset_defaults.into());
    global.set_btn_test(t.btn_test.into());
    global.set_instructions_global_tab(t.instructions_global_tab.into());
    global.set_instructions_hint(t.instructions_hint.into());
    global.set_instructions_new_session_hint(t.instructions_new_session_hint.into());
    global.set_instructions_project_tab(t.instructions_project_tab.into());
    global.set_market_loading(t.market_loading.into());
    global.set_market_search_ph(t.market_search_ph.into());
    global.set_market_sub(t.market_sub.into());
    global.set_market_tab_installed(t.market_tab_installed.into());
    global.set_market_tab_skin(t.market_tab_skin.into());
    global.set_market_tab_themes(t.market_tab_themes.into());
    global.set_msg_coming_soon(t.msg_coming_soon.into());
    global.set_pet_banner(t.pet_banner.into());
    global.set_pet_import_folder(t.pet_import_folder.into());
    global.set_pet_import_zip(t.pet_import_zip.into());
    global.set_pet_packs(t.pet_packs.into());
    global.set_pet_sub(t.pet_sub.into());
    global.set_prompts_sub(t.prompts_sub.into());
    global.set_shortcut_close_tab(t.shortcut_close_tab.into());
    global.set_shortcut_new_session(t.shortcut_new_session.into());
    global.set_shortcut_open_settings(t.shortcut_open_settings.into());
    global.set_shortcut_palette(t.shortcut_palette.into());
    global.set_shortcuts_recording_badge(t.shortcuts_recording_badge.into());
    global.set_shortcuts_recording_hint(t.shortcuts_recording_hint.into());
    global.set_voice_account_ph(t.voice_account_ph.into());
    global.set_voice_key_ph(t.voice_key_ph.into());
    global.set_voice_sub(t.voice_sub.into());
    global.set_msg_no_prompts(t.msg_no_prompts.into());
    global.set_msg_no_agents(t.msg_no_agents.into());
    global.set_btn_ok(t.btn_ok.into());
    global.set_btn_save_changes(t.btn_save_changes.into());
    global.set_hint_compaction(t.hint_compaction.into());
    global.set_hint_moved_to_settings(t.hint_moved_to_settings.into());
    global.set_hint_profile_name(t.hint_profile_name.into());
    global.set_label_assistant_name(t.label_assistant_name.into());
    global.set_label_compaction(t.label_compaction.into());
    global.set_label_keep_tokens(t.label_keep_tokens.into());
    global.set_label_language(t.label_language.into());
    global.set_label_max_retries(t.label_max_retries.into());
    global.set_label_my_name(t.label_my_name.into());
    global.set_label_reserve_tokens(t.label_reserve_tokens.into());
    global.set_label_retry(t.label_retry.into());
    global.set_label_theme(t.label_theme.into());
    global.set_label_skin(t.label_skin.into());
    global.set_label_thinking_level(t.label_thinking_level.into());
    global.set_opt_all_tools(t.opt_all_tools.into());
    global.set_page_git(t.page_git.into());
    global.set_page_settings_agents(t.page_settings_agents.into());
    global.set_page_settings_agents_sub(t.page_settings_agents_sub.into());
    global.set_btn_new_subagent(t.btn_new_subagent.into());
    global.set_btn_reload_agents(t.btn_reload_agents.into());
    global.set_agent_search_ph(t.agent_search_ph.into());
    global.set_agent_empty(t.agent_empty.into());
    global.set_agent_inherit_model(t.agent_inherit_model.into());
    global.set_agent_shared_ws(t.agent_shared_ws.into());
    global.set_agent_isolated_ws(t.agent_isolated_ws.into());
    global.set_btn_run_task(t.btn_run_task.into());
    global.set_btn_open_workspace(t.btn_open_workspace.into());
    global.set_page_settings_prompts(t.page_settings_prompts.into());
    global.set_page_settings_workspace(t.page_settings_workspace.into());
    global.set_section_diff(t.section_diff.into());
    global.set_section_project(t.section_project.into());
    global.set_settings_agents(t.settings_agents.into());
    global.set_settings_prefs(t.settings_prefs.into());
    global.set_settings_workspace(t.settings_workspace.into());
    global.set_shortcuts_custom_hint(t.shortcuts_custom_hint.into());
    global.set_theme_soft_dark(t.theme_soft_dark.into());
    global.set_theme_pink(t.theme_pink.into());
    global.set_theme_purple(t.theme_purple.into());
    global.set_theme_green(t.theme_green.into());
    global.set_theme_blue(t.theme_blue.into());
    global.set_theme_orange(t.theme_orange.into());
    global.set_theme_red(t.theme_red.into());
    global.set_theme_cyan(t.theme_cyan.into());
    global.set_theme_macos27_light(t.theme_macos27_light.into());
    global.set_theme_macos27(t.theme_macos27.into());
    global.set_skin_none(t.skin_none.into());
    global.set_skin_none_hint(t.skin_none_hint.into());
    global.set_skin_import(t.skin_import.into());
    global.set_skin_create_project(t.skin_create_project.into());
    global.set_skin_hint(t.skin_hint.into());
    global.set_skin_christmas(t.skin_christmas.into());
    global.set_skin_christmas_hint(t.skin_christmas_hint.into());
    global.set_theme_dark(t.theme_dark.into());
    global.set_theme_light(t.theme_light.into());
    global.set_toggle_off(t.toggle_off.into());
    global.set_toggle_on(t.toggle_on.into());
}

/// Applies the settings-overview strings.
/// Capability-center / market strings (kept separate to keep `apply_texts`
/// within the lint budget).
/// Model table strings.
fn apply_models_texts(app: &crate::AppWindow, t: &UiTexts) {
    let global = app.global::<crate::Texts>();
    global.set_th_provider(t.th_provider.into());
    global.set_th_model(t.th_model.into());
    global.set_th_model_id(t.th_model_id.into());
    global.set_th_capabilities(t.th_capabilities.into());
    global.set_th_context(t.th_context.into());
    global.set_th_visible(t.th_visible.into());
    global.set_ph_filter_models(t.ph_filter_models.into());
    global.set_cap_reasoning(t.cap_reasoning.into());
    global.set_cap_vision(t.cap_vision.into());
    global.set_btn_new_model(t.btn_new_model.into());
    global.set_btn_save_model(t.btn_save_model.into());
    global.set_ph_model_provider(t.ph_model_provider.into());
    global.set_ph_model_id(t.ph_model_id.into());
    global.set_ph_model_name(t.ph_model_name.into());
    global.set_ph_model_api(t.ph_model_api.into());
    global.set_ph_model_context(t.ph_model_context.into());
    global.set_ph_model_max(t.ph_model_max.into());
    global.set_lbl_model_reasoning(t.lbl_model_reasoning.into());
    global.set_lbl_model_vision(t.lbl_model_vision.into());
}

/// Command palette strings.
fn apply_palette_texts(app: &crate::AppWindow, t: &UiTexts) {
    let global = app.global::<crate::Texts>();
    global.set_palette_title(t.palette_title.into());
    global.set_palette_ph(t.palette_ph.into());
    global.set_palette_empty(t.palette_empty.into());
}

/// Settings → system pages (diagnostics / about).
fn apply_system_texts(app: &crate::AppWindow, t: &UiTexts) {
    let global = app.global::<crate::Texts>();
    global.set_settings_system(t.settings_system.into());
    global.set_nav_diagnostics(t.nav_diagnostics.into());
    global.set_nav_about(t.nav_about.into());
    global.set_diagnostics_sub(t.diagnostics_sub.into());
    global.set_about_sub(t.about_sub.into());
    global.set_about_version(t.about_version.into());
    global.set_about_platform(t.about_platform.into());
    global.set_about_config_dir(t.about_config_dir.into());
    global.set_btn_open(t.btn_open.into());
    global.set_nav_config_files(t.nav_config_files.into());
    global.set_nav_backup(t.nav_backup.into());
    global.set_nav_developer(t.nav_developer.into());
    global.set_nav_manual_paths(t.nav_manual_paths.into());
    global.set_nav_updates(t.nav_updates.into());
    global.set_updates_sub(t.updates_sub.into());
    global.set_btn_check_updates(t.btn_check_updates.into());
    global.set_btn_open_release(t.btn_open_release.into());
    global.set_updates_hint(t.updates_hint.into());
    global.set_manual_paths_sub(t.manual_paths_sub.into());
    global.set_manual_paths_hint(t.manual_paths_hint.into());
    global.set_btn_clear(t.btn_clear.into());
    global.set_btn_compact(t.btn_compact.into());
    global.set_btn_export_session(t.btn_export_session.into());
    global.set_btn_attach_image(t.btn_attach_image.into());
    global.set_btn_full_history(t.btn_full_history.into());
    global.set_msg_full_history_empty(t.msg_full_history_empty.into());
    global.set_history_role_user(t.history_role_user.into());
    global.set_history_role_assistant(t.history_role_assistant.into());
    global.set_history_role_tool(t.history_role_tool.into());
    global.set_label_sound(t.label_sound.into());
    global.set_label_branch(t.label_branch.into());
    global.set_ph_branch_name(t.ph_branch_name.into());
    global.set_btn_create_branch(t.btn_create_branch.into());
    global.set_hint_sound(t.hint_sound.into());
    global.set_developer_sub(t.developer_sub.into());
    global.set_kernel_col_name(t.kernel_col_name.into());
    global.set_kernel_col_status(t.kernel_col_status.into());
    global.set_kernel_col_version(t.kernel_col_version.into());
    global.set_kernel_col_actions(t.kernel_col_actions.into());
    global.set_kernel_use(t.kernel_use.into());
    global.set_kernel_in_use(t.kernel_in_use.into());
    global.set_kernel_install(t.kernel_install.into());
    global.set_kernel_uninstall(t.kernel_uninstall.into());
    global.set_kernel_commands(t.kernel_commands.into());
    global.set_kernel_installed(t.kernel_installed.into());
    global.set_kernel_not_installed(t.kernel_not_installed.into());
    global.set_kernel_cmd_title(t.kernel_cmd_title.into());
    global.set_kernel_cmd_install(t.kernel_cmd_install.into());
    global.set_kernel_cmd_uninstall(t.kernel_cmd_uninstall.into());
    global.set_kernel_cmd_copy(t.kernel_cmd_copy.into());
    global.set_kernel_cmd_copied(t.kernel_cmd_copied.into());
    global.set_kernel_cmd_close(t.kernel_cmd_close.into());
    global.set_kernel_action_status(t.kernel_action_status.into());
    apply_kernel_texts(app, t);
    global.set_btn_refresh_probe(t.btn_refresh_probe.into());
    global.set_backup_sub(t.backup_sub.into());
    global.set_backup_export(t.backup_export.into());
    global.set_backup_import(t.backup_import.into());
    global.set_backup_hint(t.backup_hint.into());
    global.set_config_files_sub(t.config_files_sub.into());
    global.set_config_files_empty(t.config_files_empty.into());
}

/// Multi-kernel orchestration + remote host strings.
fn apply_orch_remote_texts(app: &crate::AppWindow, t: &UiTexts) {
    let global = app.global::<crate::Texts>();
    global.set_nav_orchestrate(t.nav_orchestrate.into());
    global.set_page_orchestrate(t.page_orchestrate.into());
    global.set_orch_sub(t.orch_sub.into());
    global.set_orch_plans(t.orch_plans.into());
    global.set_orch_tasks(t.orch_tasks.into());
    global.set_orch_new_plan(t.orch_new_plan.into());
    global.set_orch_plan_name(t.orch_plan_name.into());
    global.set_orch_plan_cwd(t.orch_plan_cwd.into());
    global.set_orch_task_title(t.orch_task_title.into());
    global.set_orch_task_kernel(t.orch_task_kernel.into());
    global.set_orch_task_prompt(t.orch_task_prompt.into());
    global.set_orch_task_isolate(t.orch_task_isolate.into());
    global.set_orch_task_deps(t.orch_task_deps.into());
    global.set_orch_add_task(t.orch_add_task.into());
    global.set_orch_save_plan(t.orch_save_plan.into());
    global.set_orch_run_plan(t.orch_run_plan.into());
    global.set_orch_cancel_run(t.orch_cancel_run.into());
    global.set_orch_results(t.orch_results.into());
    global.set_orch_empty(t.orch_empty.into());
    global.set_orch_no_tasks(t.orch_no_tasks.into());
    global.set_orch_no_results(t.orch_no_results.into());
    global.set_orch_state_pending(t.orch_state_pending.into());
    global.set_orch_state_running(t.orch_state_running.into());
    global.set_orch_state_succeeded(t.orch_state_succeeded.into());
    global.set_orch_state_failed(t.orch_state_failed.into());
    global.set_orch_state_aborted(t.orch_state_aborted.into());
    global.set_orch_branch(t.orch_branch.into());
    global.set_orch_merge_branch(t.orch_merge_branch.into());
    global.set_orch_rerun_task(t.orch_rerun_task.into());
    global.set_orch_history(t.orch_history.into());
    global.set_orch_history_live(t.orch_history_live.into());
    global.set_orch_fix_round(t.orch_fix_round.into());
    global.set_orch_fix_rounds_ph(t.orch_fix_rounds_ph.into());
    global.set_orch_task_role(t.orch_task_role.into());
    global.set_orch_team_plan(t.orch_team_plan.into());
    global.set_orch_team_goal_ph(t.orch_team_goal_ph.into());
    global.set_orch_budget_ph(t.orch_budget_ph.into());
    global.set_orch_merge_all(t.orch_merge_all.into());
    global.set_nav_remote(t.nav_remote.into());
    global.set_remote_sub(t.remote_sub.into());
    global.set_remote_pair(t.remote_pair.into());
    global.set_remote_name_ph(t.remote_name_ph.into());
    global.set_remote_address_ph(t.remote_address_ph.into());
    global.set_remote_token_ph(t.remote_token_ph.into());
    global.set_remote_hosts(t.remote_hosts.into());
    global.set_remote_empty(t.remote_empty.into());
    global.set_remote_test(t.remote_test.into());
    global.set_remote_sessions(t.remote_sessions.into());
    global.set_remote_load_sessions(t.remote_load_sessions.into());
    global.set_remote_prompt_ph(t.remote_prompt_ph.into());
    global.set_remote_reply(t.remote_reply.into());
    global.set_remote_local_title(t.remote_local_title.into());
    global.set_remote_local_hint(t.remote_local_hint.into());
    global.set_remote_start_server(t.remote_start_server.into());
    global.set_remote_stop_server(t.remote_stop_server.into());
    global.set_remote_local_running(t.remote_local_running.into());
    global.set_remote_local_stopped(t.remote_local_stopped.into());
    global.set_remote_address(t.remote_address.into());
    global.set_remote_token_label(t.remote_token_label.into());
    global.set_remote_files(t.remote_files.into());
    global.set_remote_browse(t.remote_browse.into());
    global.set_remote_file_save(t.remote_file_save.into());
    global.set_remote_file_open(t.remote_file_open.into());
    global.set_remote_up(t.remote_up.into());
    global.set_remote_roots(t.remote_roots.into());
    global.set_remote_roots_hint(t.remote_roots_hint.into());
    global.set_remote_save_roots(t.remote_save_roots.into());
    global.set_remote_upload(t.remote_upload.into());
    global.set_btn_voice_input(t.btn_voice_input.into());
    global.set_remote_download(t.remote_download.into());
}

fn apply_market_texts(app: &crate::AppWindow, t: &UiTexts) {
    let global = app.global::<crate::Texts>();
    global.set_market_root(t.market_root.into());
    global.set_market_empty(t.market_empty.into());
    global.set_market_hint(t.market_hint.into());
    global.set_market_install(t.market_install.into());
    global.set_market_uninstall(t.market_uninstall.into());
    global.set_market_installed(t.market_installed.into());
    global.set_market_open_folder(t.market_open_folder.into());
    global.set_market_official(t.market_official.into());
    global.set_market_kernel_label(t.market_kernel_label.into());
    global.set_market_capabilities_title(t.market_capabilities_title.into());
    global.set_market_official_missing(t.market_official_missing.into());
    global.set_cap_mcp(t.cap_mcp.into());
    global.set_cap_agents(t.cap_agents.into());
    global.set_cap_models(t.cap_models.into());
    global.set_cap_native_config(t.cap_native_config.into());
    global.set_auth_title(t.auth_title.into());
    global.set_auth_hint(t.auth_hint.into());
    global.set_auth_empty(t.auth_empty.into());
    global.set_auth_not_installed(t.auth_not_installed.into());
}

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
