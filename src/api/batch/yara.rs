//! YARA processing utilities for batch results

use regex::{Captures, Regex};
use std::borrow::Cow;
use std::sync::LazyLock;

/// Space or a comment. Each comment is matched to its end, so that nothing in it counts as code.
const GAP: &str = r"(?:\s|//[^\n]*\n|/\*[^*]*\*+(?:[^/*][^*]*\*+)*/)";

/// Start of a rule, with the imports, includes and comments before it. The first group is the name
/// of the rule.
static RULE_START: LazyLock<Regex> = LazyLock::new(|| {
    let imports = format!(r#"(?:\b(?:import|include){GAP}+"[^"]+"{GAP}+)*"#);
    let keywords = format!(r"\b(?:(?:private|global){GAP}+)*rule{GAP}+");
    let rule = format!(r"{keywords}([A-Za-z_]\w*){GAP}*(?::(?:\w|{GAP})+)?\{{");
    Regex::new(&format!("{imports}{rule}")).expect("the pattern is valid")
});

/// YARA processing utilities
pub struct YaraProcessor;

impl YaraProcessor {
    /// Extracts YARA rule content from AI response text.
    ///
    /// This is the first Markdown code block with a rule, one marked as `yara` before others, or
    /// else the first rule in the text, with the rules that follow it directly. Without a rule,
    /// such as `rule name { condition: true }`, it is `None`.
    pub fn extract_yara_rule(content: &str) -> Option<String> {
        let mut parts = fenced_blocks(content);
        if parts.blocks.is_empty() {
            parts = split_code_blocks(content);
        }
        let (marked, others): (Vec<_>, Vec<_>) = parts
            .blocks
            .into_iter()
            .partition(|(mark, _)| is_yara(mark));
        let mut blocks = marked.into_iter().chain(others);
        // A rule in a string or a comment of code is no rule.
        let in_code = |code| first_rules(code, blank_literals(code).into());
        blocks
            .find_map(|(_, code)| {
                let code = code.trim();
                if Self::validate_yara_rule(code) {
                    Some(code)
                } else {
                    in_code(code)
                }
            })
            // Quotes and slashes in prose aren't literals.
            .or_else(|| {
                parts
                    .text
                    .iter()
                    .find_map(|text| first_rules(text, (*text).into()))
            })
            .or_else(|| parts.unclosed.and_then(in_code))
            // The backticks may be in a string of the rule, though no rule goes on after a block.
            // In a path such as `/tmp/*` before a rule, no comment starts.
            .or_else(|| {
                first_rules(content, blank(content, false).into())
                    .filter(|rule| !blank_literals(rule).contains("```"))
            })
            .map(ToString::to_string)
    }

    /// Validate YARA rule syntax (basic validation): one or more rules, each with a name, a closed
    /// body and a condition in it, and nothing else but imports, includes and comments. Text in
    /// comments and strings doesn't count.
    pub fn validate_yara_rule(rule_content: &str) -> bool {
        let code = blank_literals(rule_content);
        let mut end = 0;
        while let Some(start) = RULE_START.find_at(&code, end) {
            match rule_end(&code, start.end()) {
                Some((rule_end, true)) if is_between_rules(&code[end..start.start()]) => {
                    end = rule_end;
                }
                _ => return false,
            }
        }
        end > 0 && is_between_rules(&code[end..])
    }

    /// Extract rule name from YARA rule content
    pub fn extract_rule_name(rule_content: &str) -> Option<String> {
        let code = blank_literals(rule_content);
        let name = RULE_START.captures(&code)?.get(1)?;
        Some(name.as_str().to_string())
    }
}

/// Comments, strings and regular expressions of a rule. One that isn't closed ends with the line,
/// or with the text for a block comment.
static LITERAL: LazyLock<Regex> = LazyLock::new(|| {
    let comment = r"//[^\n]*|/\*(?s:.*?)(?:\*/|\z)";
    let string = r#""(?:\\[^\n]|[^"\\\n])*"?"#;
    // Another slash is a division.
    let before = format!(r"((?:[=(,]|\bmatches\b){GAP}*)");
    let regex = format!(r"{before}/(?:\\[^\n]|[^/*\\\n])(?:\\[^\n]|[^/\\\n])*/?");
    Regex::new(&format!("{comment}|{string}|{regex}")).expect("the pattern is valid")
});

/// A comment in code without strings and regular expressions
static COMMENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"//[^\n]*|/\*(?s:.*?)\*/").expect("the pattern is valid"));

/// The condition of a rule, with the start of its expression
static CONDITION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\bcondition\s*:\s*[^\s}]").expect("the pattern is valid"));

/// The code with spaces in place of comments and of the text in strings and regular expressions.
/// The rest stays where it is.
pub(crate) fn blank_literals(code: &str) -> String {
    blank(code, true)
}

/// The code with spaces in place of the text in strings and regular expressions, and of comments
/// if `comments` says so
fn blank(code: &str, comments: bool) -> String {
    LITERAL
        .replace_all(code, |literal: &Captures<'_>| {
            // What comes before a regular expression isn't a part of it, but can have comments.
            let before = literal.get(1).map_or("", |before| before.as_str());
            let text = &literal[0][before.len()..];
            let before = COMMENT.replace_all(before, |c: &Captures<'_>| " ".repeat(c[0].len()));
            let mark = &text[..1];
            let is_comment = text.starts_with("//") || text.starts_with("/*");
            if is_comment && !comments {
                text.to_string()
            } else if is_comment || text.len() < 2 {
                " ".repeat(text.len())
            } else {
                format!("{before}{mark}{}{mark}", " ".repeat(text.len() - 2))
            }
        })
        .into_owned()
}

/// Imports and includes
static IMPORT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"\b(?:import|include)\s+"[^"]*""#).expect("the pattern is valid")
});

/// Whether code without literals can stand before, between or after rules
fn is_between_rules(code: &str) -> bool {
    IMPORT.replace_all(code, "").trim().is_empty()
}

/// The first complete rule in the code and the complete rules directly after it, which can refer to
/// it. The start is searched for in `searched`, which is the code or has the same length.
fn first_rules<'a>(code: &'a str, mut searched: Cow<'_, str>) -> Option<&'a str> {
    let mut from = 0;
    while let Some(start) = RULE_START.find_at(&searched, from) {
        if is_commented(&searched, start.start()) {
            // A rule can follow an import that is commented out.
            from = start.start() + 1;
            continue;
        }
        let rule = &code[start.start()..];
        let blank = blank_literals(rule);
        from = match rule_end(&blank, start.len()) {
            Some((end, true)) => return Some(&rule[..last_rule_end(&blank, end)]),
            // What is inside of a rule is no rule.
            Some((end, false)) => start.start() + end,
            None => {
                // The rule is cut off. What follows can be in one of its strings.
                let end = start.end();
                searched = format!("{}{blank}", &code[..start.start()]).into();
                end
            }
        };
    }
    None
}

/// The end of the last complete rule that follows a rule, with only imports and comments in between.
/// The code has no literals any more.
fn last_rule_end(code: &str, mut end: usize) -> usize {
    while let Some(next) = RULE_START.find_at(code, end) {
        match rule_end(code, next.end()) {
            Some((next_end, true)) if is_between_rules(&code[end..next.start()]) => end = next_end,
            _ => break,
        }
    }
    end
}

/// Whether the text at this position is in a comment. `//` in an address doesn't start one, and
/// neither does the end of a path such as `src/*`.
fn is_commented(text: &str, position: usize) -> bool {
    let before = &text[..position];
    let line = before.rsplit('\n').next().unwrap_or_default();
    let in_line = line
        .match_indices("//")
        .any(|(i, _)| !line[..i].ends_with(':'));
    let in_block = before
        .rmatch_indices("/*")
        .find(|(open, _)| !is_path(text, *open))
        .is_some_and(|(open, _)| !before[open..].contains("*/"));
    in_line || in_block
}

/// Whether the `/*` at this position is the end of a path. A comment ends before the next one
/// starts.
fn is_path(text: &str, open: usize) -> bool {
    let after = &text[open + 2..];
    let is_closed = after
        .find("*/")
        .is_some_and(|close| !after[..close].contains("/*"));
    !is_closed && text[..open].ends_with(|c: char| c.is_alphanumeric() || c == '/')
}

/// Where a rule ends whose body starts at `body`, after the brace, and whether it has a condition
/// outside of inner braces. `None` if the body isn't closed. The code has no literals any more.
fn rule_end(code: &str, body: usize) -> Option<(usize, bool)> {
    let mut depth = 1;
    let mut section = body;
    let mut has_condition = false;
    for (i, brace) in code[body..].match_indices(['{', '}']) {
        let i = body + i;
        has_condition |= depth == 1 && CONDITION.is_match(&code[section..i]);
        section = i + 1;
        if brace == "{" {
            depth += 1;
            continue;
        }
        depth -= 1;
        if depth == 0 {
            return Some((section, has_condition));
        }
    }
    None
}

/// Whether the mark of a code block, such as `yara` or `yara-x title="a.yar"`, says it has rules
fn is_yara(mark: &str) -> bool {
    // Attributes can follow in braces too, as in `yara{title="a.yar"}`.
    let mut words = mark.split(|c: char| c.is_whitespace() || "{,:".contains(c));
    let language = words.next().unwrap_or_default();
    ["yara", "yar", "yara-x", "yarax"]
        .iter()
        .any(|name| language.eq_ignore_ascii_case(name))
}

/// A text with Markdown code blocks
struct Parts<'a> {
    /// The mark, which can be empty, and the code of each closed block
    blocks: Vec<(&'a str, &'a str)>,
    /// The text around the blocks
    text: Vec<&'a str>,
    /// What follows a fence that is never closed
    unclosed: Option<&'a str>,
}

/// The code blocks of a text. A fence has a line of its own, so three backticks in a string don't
/// end the block.
fn fenced_blocks(content: &str) -> Parts<'_> {
    let (mut blocks, mut text) = (Vec::new(), Vec::new());
    // The fence, the mark, the start of its line and the start of the code
    let mut open: Option<(&str, &str, usize, usize)> = None;
    let (mut position, mut text_start) = (0, 0);
    for line in content.split_inclusive('\n') {
        let line_start = position;
        position += line.len();
        let line = line.trim();
        let mark = line.trim_start_matches(['`', '~']);
        let fence = &line[..line.len() - mark.len()];
        match open {
            Some((opened, language, start, code)) => {
                if mark.is_empty() && fence.starts_with(opened) {
                    text.push(&content[text_start..start]);
                    blocks.push((language, &content[code..line_start]));
                    text_start = position;
                    open = None;
                }
            }
            None if ["```", "~~~"].iter().any(|start| fence.starts_with(start))
                && !mark.contains('`') =>
            {
                open = Some((fence, mark.trim(), line_start, position));
            }
            None => {}
        }
    }
    let text_end = open.map_or(content.len(), |(_, _, start, _)| start);
    text.push(&content[text_start..text_end]);
    Parts {
        blocks,
        text,
        unclosed: open.map(|(_, _, _, code)| &content[code..]),
    }
}

/// The same as [`fenced_blocks`] for a text whose fences have no line of their own. Backticks in
/// strings are no fences.
fn split_code_blocks(content: &str) -> Parts<'_> {
    let mut parts = Vec::new();
    let mut start = 0;
    for (fence, mark) in blank(content, false).match_indices("```") {
        parts.push(&content[start..fence]);
        start = fence + mark.len();
    }
    parts.push(&content[start..]);
    // Every second part is inside of a block. The last one is never closed.
    let unclosed = if parts.len() % 2 == 0 {
        parts.pop()
    } else {
        None
    };
    let text = parts.iter().copied().step_by(2).collect();
    let blocks = parts
        .iter()
        .skip(1)
        .step_by(2)
        .map(|part| match part.split_once('\n') {
            Some((language, code)) if !language.trim().contains([' ', '{']) => {
                (language.trim(), code)
            }
            _ => ("", *part),
        })
        .collect();
    Parts {
        blocks,
        text,
        unclosed,
    }
}

#[cfg(test)]
mod tests;
