//! Syntax highlighting for the read-only code preview (M5): syntect
//! parses each line and tokens are classified into a small palette of
//! kinds that the Slint theme maps to colors.

use syntect::parsing::{ParseState, ScopeStack, SyntaxSet};

pub const MAX_PREVIEW_LINES: usize = 5000;

/// Classifies a scope stack into a palette kind the theme knows.
fn classify(stack: &ScopeStack) -> &'static str {
    let joined = stack
        .as_slice()
        .iter()
        .map(std::string::ToString::to_string)
        .collect::<Vec<_>>()
        .join(" ");
    let has = |needle: &str| joined.contains(needle);
    if has("comment") {
        "comment"
    } else if has("string") {
        "str"
    } else if has("constant.numeric") {
        "num"
    } else if has("keyword") {
        "kw"
    } else if has("entity.name.function") || has("support.function") {
        "fn"
    } else {
        "other"
    }
}

/// Highlights `text` (language guessed from `extension`, e.g. `rs`) into
/// per-line token lists; long files are truncated at [`MAX_PREVIEW_LINES`].
#[must_use]
pub fn highlight(extension: &str, text: &str) -> Vec<Vec<(&'static str, String)>> {
    let syntax_set = SyntaxSet::load_defaults_newlines();
    let syntax = syntax_set
        .find_syntax_by_extension(extension)
        .unwrap_or_else(|| syntax_set.find_syntax_plain_text());
    let mut parse_state = ParseState::new(syntax);
    let mut out: Vec<Vec<(&'static str, String)>> = Vec::new();
    let mut stack = ScopeStack::new();

    for line in text.split_inclusive('\n').take(MAX_PREVIEW_LINES) {
        let mut line_tokens: Vec<(&'static str, String)> = Vec::new();
        let Ok(ops) = parse_state.parse_line(line, &syntax_set) else {
            out.push(line_tokens);
            continue;
        };
        let mut offset = 0usize;
        for (pos, op) in ops {
            let pos = usize::min(pos, line.len());
            if pos > offset {
                let kind = classify(&stack);
                let slice = line.get(offset..pos).unwrap_or_default();
                if let Some(last) = line_tokens.last_mut().filter(|(k, _)| *k == kind) {
                    last.1.push_str(slice);
                } else if !slice.is_empty() {
                    line_tokens.push((kind, slice.to_owned()));
                }
                offset = pos;
            }
            let _ = stack.apply(&op);
        }
        if offset < line.len()
            && let Some(slice) = line.get(offset..)
        {
            line_tokens.push((classify(&stack), slice.to_owned()));
        }
        // The trailing newline is not content: rendering it as its own token
        // makes the preview row explode horizontally (a Text holding "\n"
        // reserves a whole extra column), so drop it.
        if let Some(last) = line_tokens.last_mut()
            && last.1.ends_with('\n')
        {
            while last.1.ends_with('\n') {
                last.1.pop();
            }
            if last.1.is_empty() {
                line_tokens.pop();
            }
        }
        out.push(line_tokens);
    }
    if text.split_inclusive('\n').count() > MAX_PREVIEW_LINES {
        out.push(vec![(
            "comment",
            "…（预览截断，编辑器中可见全文）".to_owned(),
        )]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_code_classifies_function_and_string() {
        let lines = highlight("rs", "fn main() {\n    let s = \"hi\";\n}\n");
        let flat = lines.iter().flatten().cloned().collect::<Vec<_>>();
        assert!(
            flat.iter()
                .any(|(kind, text)| *kind == "fn" && text.contains("main"))
        );
        assert!(
            flat.iter()
                .any(|(kind, text)| *kind == "str" && text.contains("hi"))
        );
    }

    #[test]
    fn plain_fallback_never_panics_on_unknown_extension() {
        let lines = highlight("doesnotexist", "just text\n");
        assert_eq!(lines.len(), 1);
    }
}
