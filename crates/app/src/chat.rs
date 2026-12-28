//! Chat presentation state: the view model (pure, unit-tested) and the hub
//! that owns one live session (controller + event stream + view model).

use std::collections::HashMap;
use std::path::Path;

use ah_domain::{KernelEvent, KernelState, ModelInfo, ToolSpan};
use ah_ports::KernelSession;
use ah_services::KernelService;

fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(0))
}

/// One rendered block in the transcript.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatBlockData {
    pub kind: BlockKind,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockKind {
    User,
    Assistant,
    Thinking,
    Tool,
    Error,
}

/// One markdown-rendered segment of a transcript block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MdSeg {
    pub code: bool,
    pub heading: bool,
    pub text: String,
}

/// Splits a transcript block into markdown segments: fenced code blocks,
/// headings and plain paragraphs (with `**`/backtick markers stripped and
/// `- ` bullets turned into `• `). Pure and unit-testable.
#[must_use]
pub fn split_markdown(text: &str) -> Vec<MdSeg> {
    let mut segs: Vec<MdSeg> = Vec::new();
    let mut in_code = false;
    let mut text_buf = String::new();
    let mut code_buf = String::new();
    for line in text.lines() {
        if line.trim().starts_with("```") {
            if in_code {
                if !code_buf.trim().is_empty() {
                    segs.push(MdSeg {
                        code: true,
                        heading: false,
                        text: code_buf.trim_end().to_owned(),
                    });
                }
                code_buf.clear();
            } else if !text_buf.trim().is_empty() {
                push_text(&mut segs, &text_buf);
                text_buf.clear();
            }
            in_code = !in_code;
            continue;
        }
        if in_code {
            code_buf.push_str(line);
            code_buf.push('\n');
        } else {
            text_buf.push_str(line);
            text_buf.push('\n');
        }
    }
    if in_code && !code_buf.trim().is_empty() {
        segs.push(MdSeg {
            code: true,
            heading: false,
            text: code_buf.trim_end().to_owned(),
        });
    }
    if !text_buf.trim().is_empty() {
        push_text(&mut segs, &text_buf);
    }
    segs
}

fn push_text(segs: &mut Vec<MdSeg>, buf: &str) {
    for line in buf.lines() {
        let trimmed = line.trim_end();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with('#') {
            let level = trimmed.chars().take_while(|c| *c == '#').count();
            if (1..=6).contains(&level) {
                let title = trimmed.trim_start_matches('#').trim();
                segs.push(MdSeg {
                    code: false,
                    heading: true,
                    text: title.to_owned(),
                });
                continue;
            }
        }
        let mut t = trimmed.to_owned();
        if let Some(rest) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
            t = format!("• {rest}");
        }
        t = t.replace("**", "");
        t = t.replace('`', "");
        segs.push(MdSeg {
            code: false,
            heading: false,
            text: t,
        });
    }
}

/// Context-compaction state machine (keeps the view model free of extra
/// booleans).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Compaction {
    #[default]
    Idle,
    Running,
    Done,
}

/// Pure view model: applies kernel events to transcript blocks. No I/O, no
/// threading — fully unit-testable.
#[derive(Debug, Default)]
pub struct ChatViewModel {
    blocks: Vec<ChatBlockData>,
    running: bool,
    open_assistant: Option<usize>,
    open_thinking: Option<usize>,
    tool_blocks: HashMap<String, usize>,
    turn_error: Option<String>,
    turn_finished: bool,
    /// Tool spans of the current run (waterfall source data).
    tool_spans: Vec<ToolSpan>,
    /// Open tool calls awaiting their finish event.
    open_tools: HashMap<String, usize>,
    /// Wall-clock epoch (ms) of the current run for span offsets.
    run_epoch_ms: u64,
    /// Files changed during the current run (artifacts source data).
    artifacts: Vec<ah_domain::Artifact>,
    /// Context compaction in flight / finished (consumed by the status line).
    compaction: Compaction,
}

impl ChatViewModel {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_user(&mut self, text: &str) {
        self.tool_spans.clear();
        self.open_tools.clear();
        self.artifacts.clear();
        self.run_epoch_ms = now_millis();
        // A new user message closes any open streaming blocks.
        self.open_assistant = None;
        self.open_thinking = None;
        self.turn_error = None;
        self.turn_finished = false;
        self.blocks.push(ChatBlockData {
            kind: BlockKind::User,
            text: text.to_owned(),
        });
        self.running = true;
    }

    pub fn apply(&mut self, event: &KernelEvent) {
        match event {
            KernelEvent::TextDelta(delta) => self.append_delta(BlockKind::Assistant, delta),
            KernelEvent::ThinkingDelta(delta) => self.append_delta(BlockKind::Thinking, delta),
            KernelEvent::ToolCallStarted { id, name, .. } => {
                self.open_assistant = None;
                if self.run_epoch_ms == 0 {
                    self.run_epoch_ms = now_millis();
                }
                self.open_tools.insert(id.clone(), self.tool_spans.len());
                self.tool_spans.push(ToolSpan {
                    name: name.clone(),
                    start_offset_ms: now_millis().saturating_sub(self.run_epoch_ms),
                    duration_ms: 0,
                    ok: false,
                });
                let index = self.blocks.len();
                self.blocks.push(ChatBlockData {
                    kind: BlockKind::Tool,
                    text: format!("▶ {name}"),
                });
                self.tool_blocks.insert(id.clone(), index);
            }
            KernelEvent::ToolCallFinished {
                id,
                ok,
                output_summary,
            } => {
                if let Some(&index) = self.tool_blocks.get(id) {
                    let mark = if *ok { "✓" } else { "✗" };
                    let block = &mut self.blocks[index];
                    let name = block.text.trim_start_matches('▶').trim().to_owned();
                    block.text = if output_summary.is_empty() {
                        format!("▶ {name} {mark}")
                    } else {
                        format!("▶ {name} {mark}  {output_summary}")
                    };
                }
                if let Some(span) = self
                    .open_tools
                    .remove(id)
                    .and_then(|span_index| self.tool_spans.get_mut(span_index))
                {
                    span.duration_ms =
                        now_millis().saturating_sub(self.run_epoch_ms) - span.start_offset_ms;
                    span.ok = *ok;
                }
            }
            KernelEvent::Error { message } => {
                self.turn_error = Some(message.clone());
                self.blocks.push(ChatBlockData {
                    kind: BlockKind::Error,
                    text: message.clone(),
                });
            }
            KernelEvent::TurnFinished => {
                self.running = false;
                self.turn_finished = true;
                // The turn is over: no block may stay "open", otherwise the
                // pet would keep showing "thinking" until the next prompt.
                self.open_assistant = None;
                self.open_thinking = None;
            }
            KernelEvent::Exited { code, .. } => {
                self.running = false;
                self.blocks.push(ChatBlockData {
                    kind: BlockKind::Error,
                    text: match code {
                        Some(c) if *c != 0 => format!("内核进程退出（code {c}）"),
                        _ => "内核进程已退出".to_owned(),
                    },
                });
            }
            KernelEvent::FileChange { path, kind } => {
                if !self.artifacts.iter().any(|a| a.path() == path) {
                    self.artifacts.push(ah_domain::Artifact::Entry {
                        path: path.clone(),
                        kind: *kind,
                    });
                }
            }
            KernelEvent::CompactionStarted => self.compaction = Compaction::Running,
            KernelEvent::CompactionFinished { ok } => {
                self.compaction = if *ok {
                    Compaction::Done
                } else {
                    Compaction::Idle
                };
            }
            KernelEvent::UsageReported { .. } | KernelEvent::SessionStarted(_) => {}
        }
    }

    /// Appends a delta to the currently open streaming block of `kind`,
    /// opening a new one when none is open (or the open one is of another
    /// kind, which happens when the model interleaves thinking and text).
    fn append_delta(&mut self, kind: BlockKind, delta: &str) {
        let slot = match kind {
            BlockKind::Assistant => &mut self.open_assistant,
            _ => &mut self.open_thinking,
        };
        if let Some(index) = *slot
            && self.blocks.get(index).is_some_and(|b| b.kind == kind)
        {
            self.blocks[index].text.push_str(delta);
            return;
        }
        let index = self.blocks.len();
        self.blocks.push(ChatBlockData {
            kind,
            text: delta.to_owned(),
        });
        *slot = Some(index);
    }

    /// Stops the run marker without emitting events (used when a command
    /// fails before reaching the kernel).
    pub fn force_stop(&mut self) {
        self.running = false;
        self.open_assistant = None;
        self.open_thinking = None;
    }

    #[must_use]
    pub fn is_running(&self) -> bool {
        self.running
    }

    /// True while a thinking block is streaming (drives the pet's
    /// "thinking" state).
    #[must_use]
    pub fn is_thinking(&self) -> bool {
        self.open_thinking.is_some()
    }

    /// True while the kernel is compacting the context.
    #[must_use]
    pub fn is_compacting(&self) -> bool {
        self.compaction == Compaction::Running
    }

    /// Returns (and clears) "compaction finished" once.
    pub fn take_compaction_done(&mut self) -> bool {
        let done = self.compaction == Compaction::Done;
        if done {
            self.compaction = Compaction::Idle;
        }
        done
    }

    #[must_use]
    pub fn blocks(&self) -> &[ChatBlockData] {
        &self.blocks
    }

    /// The most recent user prompt, for the retry action.
    #[must_use]
    pub fn last_user_text(&self) -> Option<String> {
        self.blocks
            .iter()
            .rev()
            .find(|b| b.kind == BlockKind::User)
            .map(|b| b.text.clone())
    }

    /// The most recent assistant block text, for run-trace excerpts.
    #[must_use]
    pub fn last_assistant_text(&self) -> Option<String> {
        self.blocks
            .iter()
            .rev()
            .find(|b| b.kind == BlockKind::Assistant)
            .map(|b| b.text.clone())
    }

    /// Consumes the completed-turn outcome recorded since the last user
    /// prompt: `(ok, error message)`. `None` while a turn is still open.
    pub fn take_turn_outcome(&mut self) -> Option<(bool, Option<String>)> {
        if !self.turn_finished {
            return None;
        }
        self.turn_finished = false;
        Some((self.turn_error.is_none(), self.turn_error.take()))
    }

    /// Consumes the tool spans and artifacts collected for the last run.
    pub fn take_run_data(&mut self) -> (Vec<ToolSpan>, Vec<ah_domain::Artifact>) {
        (
            std::mem::take(&mut self.tool_spans),
            std::mem::take(&mut self.artifacts),
        )
    }
}

/// Owns one live session: the control side, the event stream and the view
/// model it feeds. Shared behind a mutex in `AppState`.
pub struct ChatHub {
    controller: SessionController,
    receiver: Option<std::sync::mpsc::Receiver<KernelEvent>>,
    vm: ChatViewModel,
    spent_usd: f64,
    turn_cost_usd: f64,
    queue: Vec<String>,
    tokens_in: u64,
    tokens_out: u64,
}

impl ChatHub {
    #[must_use]
    pub fn new() -> Self {
        Self {
            controller: SessionController::new(),
            receiver: None,
            vm: ChatViewModel::new(),
            spent_usd: 0.0,
            turn_cost_usd: 0.0,
            queue: Vec::new(),
            tokens_in: 0,
            tokens_out: 0,
        }
    }

    /// Starts a session on the active kernel, optionally resuming a
    /// persisted session file. The previous session (if any) is shut down
    /// first.
    pub fn start(
        &mut self,
        service: &KernelService,
        cwd: &Path,
        resume: Option<&Path>,
        tools: Option<String>,
    ) -> Result<(), String> {
        self.receiver = None;
        self.controller.stop();
        let rx = self.controller.start(service, cwd, resume, None, tools)?;
        self.receiver = Some(rx);
        self.vm = ChatViewModel::new();
        self.spent_usd = 0.0;
        self.turn_cost_usd = 0.0;
        self.queue.clear();
        Ok(())
    }

    /// Starts a session as a fork of `fork_from` (new session, same history).
    pub fn start_forked(
        &mut self,
        service: &KernelService,
        cwd: &Path,
        fork_from: &Path,
        tools: Option<String>,
    ) -> Result<(), String> {
        self.receiver = None;
        self.controller.stop();
        let rx = self
            .controller
            .start(service, cwd, None, Some(fork_from), tools)?;
        self.receiver = Some(rx);
        self.vm = ChatViewModel::new();
        self.spent_usd = 0.0;
        self.turn_cost_usd = 0.0;
        self.queue.clear();
        Ok(())
    }

    /// Live session snapshot; `None` when no session is running.
    #[must_use]
    pub fn request_state(&self) -> Option<KernelState> {
        self.controller.request_state().ok()
    }

    /// Models the running kernel offers; empty on error.
    #[must_use]
    pub fn available_models(&self) -> Vec<ModelInfo> {
        self.controller.available_models().unwrap_or_default()
    }

    pub fn set_model(&self, provider: &str, model_id: &str) -> Result<(), String> {
        self.controller.set_model(provider, model_id)
    }

    pub fn set_thinking(&self, level: &str) -> Result<(), String> {
        self.controller.set_thinking_level(level)
    }

    pub fn prompt(&mut self, text: &str) -> Result<(), String> {
        self.vm.push_user(text);
        match self.controller.prompt(text) {
            Ok(()) => Ok(()),
            Err(e) => {
                // The user block stays; surface the failure and stop running.
                self.vm.force_stop();
                self.vm.apply(&KernelEvent::Error { message: e.clone() });
                Err(e)
            }
        }
    }

    /// Sends a prompt with attached images (kernels without image input
    /// reject the call, and the failure is surfaced as an error block).
    pub fn prompt_with_images(
        &mut self,
        text: &str,
        images: Vec<ah_domain::ImageAttachment>,
    ) -> Result<(), String> {
        self.vm.push_user(text);
        match self.controller.prompt_with_images(text, images) {
            Ok(()) => Ok(()),
            Err(e) => {
                self.vm.force_stop();
                self.vm.apply(&KernelEvent::Error { message: e.clone() });
                Err(e)
            }
        }
    }

    pub fn abort(&self) -> Result<(), String> {
        self.controller.abort()
    }

    /// Asks the kernel to compact the conversation context (manual compaction).
    pub fn compact(&self) -> Result<(), String> {
        self.controller.compact()
    }

    /// True while a compaction is running.
    #[must_use]
    pub fn is_compacting(&self) -> bool {
        self.vm.is_compacting()
    }

    /// Consumes the "compaction finished" flag (status line).
    pub fn take_compaction_done(&mut self) -> bool {
        self.vm.take_compaction_done()
    }

    /// Drains pending events into the view model; returns whether anything
    /// changed. Called from the UI thread's poll timer.
    pub fn poll(&mut self) -> bool {
        let Some(receiver) = &self.receiver else {
            return false;
        };
        let mut changed = false;
        while let Ok(event) = receiver.try_recv() {
            if let KernelEvent::UsageReported {
                cost_usd,
                total_tokens: _,
                input_tokens,
                output_tokens,
            } = &event
            {
                self.spent_usd += cost_usd;
                self.turn_cost_usd += cost_usd;
                self.tokens_in += input_tokens;
                self.tokens_out += output_tokens;
            }
            self.vm.apply(&event);
            changed = true;
        }
        changed
    }

    /// Cumulative spend of the live session.
    #[must_use]
    pub fn spent_usd(&self) -> f64 {
        self.spent_usd
    }

    /// Consumes the accumulated cost of the last turn.
    pub fn take_turn_cost(&mut self) -> f64 {
        std::mem::take(&mut self.turn_cost_usd)
    }

    /// Queues a prompt while the current turn is still running.
    pub fn enqueue(&mut self, text: String) {
        self.queue.push(text);
    }

    /// Number of prompts waiting in the queue.
    #[must_use]
    pub fn queue_len(&self) -> usize {
        self.queue.len()
    }

    /// Takes the next queued prompt, if any.
    pub fn pop_queued(&mut self) -> Option<String> {
        if self.queue.is_empty() {
            None
        } else {
            Some(self.queue.remove(0))
        }
    }

    /// Cumulative prompt tokens (↑) of the live session.
    #[must_use]
    pub fn tokens_in(&self) -> u64 {
        self.tokens_in
    }

    /// Cumulative completion tokens (↓) of the live session.
    #[must_use]
    pub fn tokens_out(&self) -> u64 {
        self.tokens_out
    }

    #[must_use]
    pub fn is_running(&self) -> bool {
        self.vm.is_running() || self.controller.is_active()
    }

    /// True while the model is streaming a thinking block.
    #[must_use]
    pub fn is_thinking(&self) -> bool {
        self.vm.is_thinking()
    }

    pub fn take_turn_outcome(&mut self) -> Option<(bool, Option<String>)> {
        self.vm.take_turn_outcome()
    }

    /// Consumes the tool spans and artifacts collected for the last run.
    pub fn take_run_data(&mut self) -> (Vec<ToolSpan>, Vec<ah_domain::Artifact>) {
        self.vm.take_run_data()
    }

    #[must_use]
    pub fn last_assistant_text(&self) -> Option<String> {
        self.vm.last_assistant_text()
    }

    #[must_use]
    pub fn last_user_text(&self) -> Option<String> {
        self.vm.last_user_text()
    }

    #[must_use]
    pub fn blocks(&self) -> &[ChatBlockData] {
        self.vm.blocks()
    }

    /// Renders the current transcript as Markdown (会话导出).
    #[must_use]
    pub fn export_markdown(&self) -> String {
        render_markdown(self.vm.blocks())
    }
}

/// Renders transcript blocks as Markdown (会话导出).
#[must_use]
pub fn render_markdown(blocks: &[ChatBlockData]) -> String {
    let mut out = String::from("# Agent Harness 会话\n\n");
    for block in blocks {
        let text = block.text.trim();
        if text.is_empty() {
            continue;
        }
        match block.kind {
            BlockKind::User => {
                out.push_str("## 用户\n\n");
                out.push_str(text);
                out.push_str("\n\n");
            }
            BlockKind::Assistant => {
                out.push_str("## 助手\n\n");
                out.push_str(text);
                out.push_str("\n\n");
            }
            BlockKind::Thinking => {
                out.push_str("<details><summary>思考</summary>\n\n");
                out.push_str(text);
                out.push_str("\n\n</details>\n\n");
            }
            BlockKind::Tool => {
                out.push_str("### 工具\n\n```text\n");
                out.push_str(text);
                out.push_str("\n```\n\n");
            }
            BlockKind::Error => {
                out.push_str("> 错误：");
                out.push_str(&text.replace('\n', "\n> "));
                out.push_str("\n\n");
            }
        }
    }
    out
}

/// Control side wrapper keeping the port type out of the rest of the app.
struct SessionController {
    session: Option<Box<dyn KernelSession>>,
}

impl SessionController {
    fn new() -> Self {
        Self { session: None }
    }

    fn start(
        &mut self,
        service: &KernelService,
        cwd: &Path,
        resume: Option<&Path>,
        fork: Option<&Path>,
        tools: Option<String>,
    ) -> Result<std::sync::mpsc::Receiver<KernelEvent>, String> {
        let (_kernel, session) = service
            .start_session(
                cwd,
                resume.map(Path::to_path_buf),
                fork.map(Path::to_path_buf),
                tools,
            )
            .map_err(|e| e.to_string())?;
        // Subscribe before the first prompt so no early event is missed.
        let receiver = session.subscribe().map_err(|e| e.to_string())?;
        self.session = Some(session);
        Ok(receiver)
    }

    fn prompt(&self, message: &str) -> Result<(), String> {
        match &self.session {
            Some(session) => session
                .prompt(message.to_owned())
                .map_err(|e| e.to_string()),
            None => Err("会话未启动".into()),
        }
    }

    fn prompt_with_images(
        &self,
        message: &str,
        images: Vec<ah_domain::ImageAttachment>,
    ) -> Result<(), String> {
        match &self.session {
            Some(session) => session
                .prompt_with_images(message.to_owned(), images)
                .map_err(|e| e.to_string()),
            None => Err("会话未启动".into()),
        }
    }

    fn abort(&self) -> Result<(), String> {
        match &self.session {
            Some(session) => session.abort().map_err(|e| e.to_string()),
            None => Err("会话未启动".into()),
        }
    }

    fn compact(&self) -> Result<(), String> {
        match &self.session {
            Some(session) => session.compact().map_err(|e| e.to_string()),
            None => Err("会话未启动".into()),
        }
    }

    fn stop(&mut self) {
        if let Some(mut session) = self.session.take() {
            session.shutdown();
        }
    }

    fn is_active(&self) -> bool {
        self.session.is_some()
    }

    fn request_state(&self) -> Result<KernelState, String> {
        match &self.session {
            Some(session) => session.request_state().map_err(|e| e.to_string()),
            None => Err("会话未启动".into()),
        }
    }

    fn available_models(&self) -> Result<Vec<ModelInfo>, String> {
        match &self.session {
            Some(session) => session.available_models().map_err(|e| e.to_string()),
            None => Err("会话未启动".into()),
        }
    }

    fn set_model(&self, provider: &str, model_id: &str) -> Result<(), String> {
        match &self.session {
            Some(session) => session
                .set_model(provider, model_id)
                .map_err(|e| e.to_string()),
            None => Err("会话未启动".into()),
        }
    }

    fn set_thinking_level(&self, level: &str) -> Result<(), String> {
        match &self.session {
            Some(session) => session.set_thinking_level(level).map_err(|e| e.to_string()),
            None => Err("会话未启动".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blocks(vm: &ChatViewModel) -> Vec<(BlockKind, String)> {
        vm.blocks()
            .iter()
            .map(|b| (b.kind, b.text.clone()))
            .collect()
    }

    #[test]
    fn deltas_accumulate_in_one_assistant_block() {
        let mut vm = ChatViewModel::new();
        vm.push_user("hi");
        vm.apply(&KernelEvent::TextDelta("Hello ".into()));
        vm.apply(&KernelEvent::TextDelta("world".into()));
        let b = blocks(&vm);
        assert_eq!(
            b,
            vec![
                (BlockKind::User, "hi".into()),
                (BlockKind::Assistant, "Hello world".into()),
            ]
        );
        assert!(vm.is_running());
    }

    #[test]
    fn export_markdown_renders_every_block_kind() {
        let mut vm = ChatViewModel::new();
        vm.push_user("你好");
        vm.apply(&KernelEvent::ThinkingDelta("想一想".into()));
        vm.apply(&KernelEvent::TextDelta("答案".into()));
        vm.apply(&KernelEvent::Error {
            message: "boom".into(),
        });
        let md = render_markdown(vm.blocks());
        assert!(md.contains("## 用户\n\n你好"), "{md}");
        assert!(md.contains("<details><summary>思考</summary>\n\n想一想"));
        assert!(md.contains("## 助手\n\n答案"));
        assert!(md.contains("> 错误：boom"));
    }

    #[test]
    fn compaction_state_machine() {
        let mut vm = ChatViewModel::new();
        assert!(!vm.is_compacting());
        vm.apply(&KernelEvent::CompactionStarted);
        assert!(vm.is_compacting());
        vm.apply(&KernelEvent::CompactionFinished { ok: true });
        assert!(!vm.is_compacting());
        assert!(vm.take_compaction_done());
        assert!(!vm.take_compaction_done(), "flag is consumed once");

        vm.apply(&KernelEvent::CompactionStarted);
        vm.apply(&KernelEvent::CompactionFinished { ok: false });
        assert!(
            !vm.take_compaction_done(),
            "failed compaction is not reported"
        );
    }

    #[test]
    fn thinking_flag_tracks_the_open_thinking_block() {
        let mut vm = ChatViewModel::new();
        assert!(!vm.is_thinking());
        vm.push_user("hi");
        vm.apply(&ah_domain::KernelEvent::ThinkingDelta("hmm".into()));
        assert!(vm.is_thinking(), "a streaming thinking block sets the flag");
        vm.apply(&ah_domain::KernelEvent::TurnFinished);
        assert!(!vm.is_thinking(), "turn end closes the block");
    }

    #[test]
    fn thinking_and_text_split_into_separate_blocks() {
        let mut vm = ChatViewModel::new();
        vm.push_user("q");
        vm.apply(&KernelEvent::ThinkingDelta("pondering".into()));
        vm.apply(&KernelEvent::TextDelta("answer".into()));
        vm.apply(&KernelEvent::ThinkingDelta("more".into()));
        let b = blocks(&vm);
        assert_eq!(b.len(), 3);
        assert_eq!(b[1], (BlockKind::Thinking, "ponderingmore".into()));
        assert_eq!(b[2], (BlockKind::Assistant, "answer".into()));
    }

    #[test]
    fn tool_lifecycle_updates_the_same_block() {
        let mut vm = ChatViewModel::new();
        vm.push_user("do it");
        vm.apply(&KernelEvent::ToolCallStarted {
            id: "t1".into(),
            name: "bash".into(),
            summary: String::new(),
        });
        vm.apply(&KernelEvent::ToolCallFinished {
            id: "t1".into(),
            ok: true,
            output_summary: "total 48".into(),
        });
        let b = blocks(&vm);
        assert_eq!(
            b.last(),
            Some(&(BlockKind::Tool, "▶ bash ✓  total 48".into()))
        );
    }

    #[test]
    fn turn_finish_clears_running() {
        let mut vm = ChatViewModel::new();
        vm.push_user("q");
        vm.apply(&KernelEvent::TurnFinished);
        assert!(!vm.is_running());
    }

    #[test]
    fn exit_reports_nonzero_code() {
        let mut vm = ChatViewModel::new();
        vm.apply(&KernelEvent::Exited {
            code: Some(2),
            message: String::new(),
        });
        assert_eq!(
            blocks(&vm).last().map(|(_, t)| t.clone()),
            Some("内核进程退出（code 2）".into())
        );
        assert!(!vm.is_running());
    }
}

#[cfg(test)]
mod md_tests {
    use super::split_markdown;

    #[test]
    fn plain_text_is_one_segment() {
        let segs = split_markdown("你好\n世界");
        assert_eq!(segs.len(), 2);
        assert!(!segs[0].code && !segs[0].heading);
    }

    #[test]
    fn fenced_code_becomes_code_segment() {
        let segs = split_markdown("前文\n```rs\nfn main() {}\n```\n后文");
        assert_eq!(segs.len(), 3);
        assert!(segs[1].code);
        assert_eq!(segs[1].text, "fn main() {}");
        assert!(!segs[2].code);
    }

    #[test]
    fn unterminated_fence_tails_as_code() {
        let segs = split_markdown("```\nlet x = 1;\n");
        assert_eq!(segs.len(), 1);
        assert!(segs[0].code);
    }

    #[test]
    fn headings_and_bullets_are_styled() {
        let segs = split_markdown("## 标题\n- 第一项\n**粗体** 与 `代码`");
        assert!(segs[0].heading);
        assert_eq!(segs[0].text, "标题");
        assert!(segs[1].text.starts_with("• "));
        assert!(!segs[2].text.contains("**"));
        assert!(!segs[2].text.contains('`'));
    }
}
