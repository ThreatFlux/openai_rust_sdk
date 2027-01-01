//! YARA processing utilities for batch results

use regex::{Captures, Match, Regex};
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
    /// such as `rule name { condition: true }`, it is `None`. A rule is never put together from a
    /// block and the text around it.
    pub fn extract_yara_rule(content: &str) -> Option<String> {
        let mut parts = fenced_blocks(content);
        if parts.blocks.is_empty() && parts.unclosed.is_none() {
            parts = split_code_blocks(content);
        }
        let (marked, others): (Vec<_>, Vec<_>) = parts
            .blocks
            .into_iter()
            .partition(|(mark, _)| is_yara(mark));
        // A rule in a string or a comment of code is no rule.
        let in_code = |code| {
            let code = without_introduction(code);
            first_rules(code, blank_literals(code).into())
        };
        let mut blocks = marked
            .into_iter()
            .chain(others)
            .map(|(_, code)| code.trim());
        blocks
            .find_map(|code| {
                if Self::validate_yara_rule(code) {
                    Some(code)
                } else {
                    in_code(code)
                }
            })
            // Quotes and slashes in prose aren't literals.
            .or_else(|| {
                let mut text = parts.text.iter();
                text.find_map(|text| first_rules(text, (*text).into()))
            })
            .or_else(|| parts.unclosed.and_then(in_code))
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
    blank(code, |_| true)
}

/// The same as [`blank_literals`] for the literals that `is_literal` accepts by their position
fn blank(code: &str, is_literal: impl Fn(Match<'_>) -> bool) -> String {
    let mut blank = String::with_capacity(code.len());
    let mut position = 0;
    while let Some(literal) = LITERAL.captures_at(code, position) {
        let all = literal.get_match();
        if !is_literal(all) {
            // The next one can start inside of this one.
            let end = all.start() + 2;
            blank.push_str(&code[position..end]);
            position = end;
            continue;
        }
        blank.push_str(&code[position..all.start()]);
        position = all.end();
        // What comes before a regular expression isn't a part of it, but can have comments.
        let before = literal.get(1).map_or("", |before| before.as_str());
        blank += &COMMENT.replace_all(before, |c: &Captures<'_>| " ".repeat(c[0].len()));
        let text = &all.as_str()[before.len()..];
        if text.starts_with("//") || text.starts_with("/*") || text.len() < 2 {
            blank += &" ".repeat(text.len());
        } else {
            let mark = &text[..1];
            blank.extend([mark, &" ".repeat(text.len() - 2), mark]);
        }
    }
    blank + &code[position..]
}

/// Code without the sentences before it, such as `It scans src/*:`, in which a path starts no
/// comment
fn without_introduction(code: &str) -> &str {
    let mut start = 0;
    for line in code.split_inclusive('\n') {
        let sentence = line.trim();
        let is_sentence = sentence.starts_with(|c: char| c.is_ascii_uppercase())
            && sentence.ends_with(['.', ':'])
            && !sentence.contains(['{', '}', '=', '$', '"'])
            && line
                .match_indices("/*")
                .all(|(open, _)| is_path(code, start + open));
        if !is_sentence && !sentence.is_empty() {
            break;
        }
        start += line.len();
    }
    &code[start..]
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

/// Whether the prose at this position is in a comment. `//` in an address doesn't start one, and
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
/// outside of inner braces. `None` if the body isn't closed, or only after a fence. The code has no
/// literals any more.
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
            // No rule goes on after the end of its code block.
            let has_fence = ["```", "~~~"].iter().any(|f| code[body..i].contains(f));
            return (!has_fence).then_some((section, has_condition));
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

/// The first word or comment of code that follows the mark of a block on its line
static CODE_AFTER_MARK: LazyLock<Regex> = LazyLock::new(|| {
    let keyword = r"\b(?:import|include|private|global|rule)(?:\s|/|$)";
    Regex::new(&format!(r"/\*|(?:^|\s)//|{keyword}")).expect("the pattern is valid")
});

/// Where code starts on the line of a mark, if it does. Attributes such as `title="rule a"` are
/// none.
fn code_after_mark(line: &str) -> Option<usize> {
    let line = blank(line, |literal| !literal.as_str().starts_with('/'));
    Some(CODE_AFTER_MARK.find(&line)?.start())
}

/// A line that opens or closes a code block
struct Fence<'a> {
    /// Its backticks or tildes
    marks: &'a str,
    /// Where it starts
    start: usize,
    /// The rest of the line
    rest: &'a str,
}

impl<'a> Fence<'a> {
    /// The fence on a line that starts at `start`
    fn on_line(line: &'a str, start: usize) -> Option<Self> {
        let marks_on = line.trim_start();
        let mark = if marks_on.starts_with('~') { '~' } else { '`' };
        let rest = marks_on.trim_start_matches(mark);
        let marks = &marks_on[..marks_on.len() - rest.len()];
        (marks.len() >= 3).then_some(Self {
            marks,
            start: start + line.len() - marks_on.len(),
            rest,
        })
    }
}

/// A code block that is not closed yet
struct Block<'a> {
    /// The fence that opens it
    fence: Fence<'a>,
    /// Its mark, which can be empty
    language: &'a str,
    /// Where its code starts
    code: usize,
    /// Where a fence on the line of the last code would close it
    inline_end: Option<usize>,
}

impl<'a> Block<'a> {
    /// The block that a fence opens. Only code can follow its mark on the line.
    fn open(content: &str, fence: Fence<'a>) -> Self {
        let mark = fence.rest;
        let rest = fence.start + fence.marks.len();
        let code = code_after_mark(mark);
        let language = mark[..code.unwrap_or(mark.len())].trim();
        let code = rest + code.unwrap_or(mark.len());
        let inline_end = blank_literals(&content[code..])
            .find(fence.marks)
            .map(|end| code + end);
        Self {
            fence,
            language,
            code,
            inline_end,
        }
    }
}

/// The code blocks of a text whose opening fences have lines of their own. The closing one can also
/// follow the code directly, but isn't in a string or comment then.
fn fenced_blocks(content: &str) -> Parts<'_> {
    let (mut blocks, mut text) = (Vec::new(), Vec::new());
    let mut open: Option<Block<'_>> = None;
    let (mut position, mut text_start) = (0, 0);
    while position < content.len() {
        let rest = &content[position..];
        let line = &rest[..rest.find('\n').map_or(rest.len(), |end| end + 1)];
        let line_end = position + line.len();
        let fence = Fence::on_line(line, position);
        let Some(block) = open.take() else {
            open = fence
                .filter(|fence| !fence.rest.contains('`'))
                .map(|fence| Block::open(content, fence));
            // The block can end on the line that opens it.
            let end = open.as_ref().and_then(|block| block.inline_end);
            if end.is_none_or(|end| end >= line_end) {
                position = line_end;
            }
            continue;
        };
        let closing = fence
            .filter(|f| f.rest.trim().is_empty() && f.marks.starts_with(block.fence.marks))
            .map(|_| (position, line_end));
        let inline = block.inline_end.filter(|end| *end < line_end);
        let Some((end, next)) = closing.or_else(|| inline.map(|end| (end, end))) else {
            open = Some(block);
            position = line_end;
            continue;
        };
        text.push(&content[text_start..block.fence.start]);
        blocks.push((block.language, &content[block.code..end]));
        // The fence that ends the code can open the next block.
        let opens_next = content[position..end].trim().is_empty() && end == next;
        text_start = if opens_next { end } else { next };
        position = if opens_next { position } else { line_end };
        if end == next && !opens_next {
            text_start +=
                content[end..].len() - content[end..].trim_start_matches(['`', '~']).len();
        }
    }
    let unclosed = open.as_ref().map(|block| &content[block.code..]);
    text.push(&content[text_start..open.map_or(content.len(), |block| block.fence.start)]);
    Parts {
        blocks,
        text,
        unclosed,
    }
}

/// The same as [`fenced_blocks`] for a text whose fences have no line of their own. Backticks in
/// strings and comments are no fences, though neither an address nor a path starts a comment.
fn split_code_blocks(content: &str) -> Parts<'_> {
    let is_literal = |literal: Match<'_>| {
        let (text, start) = (literal.as_str(), literal.start());
        if text.starts_with("//") {
            !content[..start].ends_with(':')
        } else {
            !text.starts_with("/*") || text.ends_with("*/") && !is_path(content, start)
        }
    };
    let mut parts = Vec::new();
    let mut start = 0;
    for (fence, mark) in blank(content, is_literal).match_indices("```") {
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
        .map(|part| {
            let line = part.lines().next().unwrap_or_default();
            if let Some(code) = code_after_mark(line) {
                return (part[..code].trim(), &part[code..]);
            }
            match part.split_once('\n') {
                Some((language, code)) if !language.trim().contains([' ', '{']) => {
                    (language.trim(), code)
                }
                _ => ("", *part),
            }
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
