//! YARA processing utilities for batch results

use regex::{Captures, Regex};
use std::sync::LazyLock;

/// Start of a rule, with the imports, includes and comments before it. The first group is the name
/// of the rule.
static RULE_START: LazyLock<Regex> = LazyLock::new(|| {
    // Each comment is matched to its end, so that nothing in it counts as the rule.
    let gap = r"(?:\s|//[^\n]*\n|/\*[^*]*\*+(?:[^/*][^*]*\*+)*/)";
    let imports = format!(r#"(?:\b(?:import|include){gap}+"[^"]+"{gap}+)*"#);
    let keywords = format!(r"\b(?:(?:private|global){gap}+)*rule{gap}+");
    let rule = format!(r"{keywords}([A-Za-z_]\w*){gap}*(?::(?:\w|{gap})+)?\{{");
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
        let (mut blocks, mut text) = fenced_blocks(content);
        let inline_fallback = blocks.is_empty();
        if inline_fallback {
            (blocks, text) = split_code_blocks(content);
        }
        let (marked, others): (Vec<_>, Vec<_>) =
            blocks.into_iter().partition(|(mark, _)| is_yara(mark));
        let mut blocks = marked.into_iter().chain(others);
        blocks
            .find_map(|(_, code)| {
                let code = code.trim();
                if Self::validate_yara_rule(code) {
                    Some(code)
                } else {
                    first_rules(code, &blank_fenced_literals(code))
                }
            })
            // Quotes and slashes in prose aren't literals.
            .or_else(|| text.iter().find_map(|text| first_rules(text, text)))
            // The inline splitter can cut through a string in a raw rule. Recover only that
            // case, never rescan rejected line-fenced bodies as unmasked prose.
            .or_else(|| {
                if !inline_fallback {
                    return None;
                }
                first_rules(content, content)
                    .filter(|rule| rule.contains("```") && !blank_literals(rule).contains("```"))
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
    let gap = r"(?:\s|//[^\n]*\n|/\*[^*]*\*+(?:[^/*][^*]*\*+)*/)";
    let regex =
        format!(r"((?:[=(,]|\bmatches\b){gap}*)/(?:\\[^\n]|[^/*\\\n])(?:\\[^\n]|[^/\\\n])*/?");
    Regex::new(&format!("{comment}|{string}|{regex}")).expect("the pattern is valid")
});

/// The condition of a rule, with the start of its expression
static CONDITION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\bcondition\s*:\s*[^\s}]").expect("the pattern is valid"));

/// The code with spaces in place of comments and of the text in strings and regular expressions.
/// The rest stays where it is.
pub(crate) fn blank_literals(code: &str) -> String {
    LITERAL
        .replace_all(code, |literal: &Captures<'_>| {
            // What comes before a regular expression isn't a part of it.
            let before = literal.get(1).map_or("", |before| before.as_str());
            let text = &literal[0][before.len()..];
            let mark = &text[..1];
            if text.starts_with("//") || text.starts_with("/*") || text.len() < 2 {
                " ".repeat(text.len())
            } else {
                // A comment between the operator and the regex is not code either.
                let before = blank_literals(before);
                format!("{before}{mark}{}{mark}", " ".repeat(text.len() - 2))
            }
        })
        .into_owned()
}

/// A path glob, such as `src/*` or `/tmp/*`, in prose before a rule.
static PATH_GLOB: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:^|\s)(?:[A-Za-z0-9_.-]+/|/)(?:[A-Za-z0-9_.-]+/)*\*")
        .expect("the pattern is valid")
});

/// Mask the code block as YARA, but do not mistake a prose path glob before the first candidate
/// rule for an opening block comment. The original text and all its byte offsets are preserved.
fn blank_fenced_literals(code: &str) -> String {
    let Some(first) = RULE_START.find(code) else {
        return blank_literals(code);
    };
    let (prefix, rule) = code.split_at(first.start());
    let prefix = PATH_GLOB.replace_all(prefix, |glob: &Captures<'_>| {
        let path = &glob[0];
        format!("{} ", &path[..path.len() - 1])
    });
    blank_literals(&format!("{prefix}{rule}"))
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
fn first_rules<'a>(code: &'a str, searched: &str) -> Option<&'a str> {
    let mut from = 0;
    while let Some(start) = RULE_START.find_at(searched, from) {
        if is_commented(searched, start.start()) {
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
            None => start.end(),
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
/// `/*` only does if the comment is closed and it isn't the end of a path such as `src/*`.
fn is_commented(text: &str, position: usize) -> bool {
    let (before, after) = text.split_at(position);
    let line = before.rsplit('\n').next().unwrap_or_default();
    let in_line = line
        .match_indices("//")
        .any(|(i, _)| !line[..i].ends_with(':'));
    let in_block = before
        .rmatch_indices("/*")
        .find(|(open, _)| !before[..*open].ends_with(|c: char| c.is_alphanumeric() || c == '/'))
        .is_some_and(|(open, _)| !before[open..].contains("*/") && after.contains("*/"));
    in_line || in_block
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

/// The closed Markdown code blocks of a text, each with its mark, which can be empty, and the text
/// around them. A fence has a line of its own, so three backticks in a string don't end the block.
fn fenced_blocks(content: &str) -> (Vec<(&str, &str)>, Vec<&str>) {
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
    text.push(&content[text_start..]);
    (blocks, text)
}

/// The same as [`fenced_blocks`] for a text whose fences have no line of their own
fn split_code_blocks(content: &str) -> (Vec<(&str, &str)>, Vec<&str>) {
    let parts: Vec<_> = content.split("```").collect();
    // Every second part is inside of a block. The last one is never closed.
    let last = parts.len() - 1;
    let text = (0..=last).filter(|i| i % 2 == 0 || *i == last);
    let text = text.map(|i| parts[i]).collect();
    let blocks = (1..last)
        .step_by(2)
        .map(|i| match parts[i].split_once('\n') {
            Some((language, code)) if !language.trim().contains([' ', '{']) => {
                (language.trim(), code)
            }
            _ => ("", parts[i]),
        })
        .collect();
    (blocks, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_real_rule_is_extracted() {
        let rule = "rule a : tag\n{\n  condition: true\n}";
        for text in [
            format!("```yara\n{rule}\n```"),
            format!("```YARA\n{rule}\n```\nDone."),
            format!("```\n{rule}\n```"),
            format!("Here it is: {rule} Good luck."),
            format!(
                "This rule needs the module:\n```yara\nimport \"pe\"\n```\n```yara\n{rule}\n```"
            ),
            format!("```text\nrule b {{ condition: false }}\n```\n```yara\n{rule}\n```"),
            format!("The rule x {{is short}}: {rule}"),
            // Only the rule is saved, not the text around it.
            format!("```yara {rule} ```"),
            format!("```yara\n{rule}\nrule b\n```"),
            format!("```yara\n{rule}\nrule my-rule {{ condition: true }}\n```"),
            format!("```\nHere is the rule:\n{rule}\nHope it helps.\n```"),
            format!("```yara\n{rule}"),
            // Not in a code block, after a rule in a comment
            format!("// rule demo {{ condition: true }}\n{rule}"),
            format!("  // private rule demo {{ condition: true }}\r\n{rule}"),
            format!("/* rule demo {{\n condition: true\n}} */\n{rule}"),
            format!("From https://example.com/rules: {rule}"),
            format!("For src/* and a/b: {rule}"),
            // The second rule is cut off, and the first one is only a comment.
            format!("```yara\n// rule b {{ condition: true }}\n{rule}\nrule c {{ condition:\n```"),
            format!("```yara\nrule b {{ strings: $a = \"condition: x\" }}\n```\n{rule}"),
        ] {
            let found = YaraProcessor::extract_yara_rule(&text);
            assert_eq!(found.as_deref(), Some(rule), "{text}");
        }
    }

    #[test]
    fn comments_between_the_words_of_a_rule_belong_to_it() {
        for rule in [
            "private /* note */ rule Example { condition: true }",
            "global /* note */ rule Example { condition: true }",
            "global // everywhere\n  private /**/ rule /* { */ Example { condition: true }",
            "rule Example /* } */ : tag /* a */ other // b\n { condition: true }",
            "import /* a */ \"pe\"\nprivate/**/rule Example { condition: pe.is_pe }",
        ] {
            assert!(YaraProcessor::validate_yara_rule(rule), "{rule}");
            let name = YaraProcessor::extract_rule_name(rule);
            assert_eq!(name.as_deref(), Some("Example"), "{rule}");
            for text in [
                format!("Here it is: {rule} Good luck."),
                format!("```yara\n{rule}\n```"),
            ] {
                let found = YaraProcessor::extract_yara_rule(&text);
                assert_eq!(found.as_deref(), Some(rule), "{text}");
            }
        }
        // The words before the rule are only a comment.
        let rule = "rule Example { condition: true }";
        for before in ["/* private */ ", "// global\n", "// private /* a */\n"] {
            let found = YaraProcessor::extract_yara_rule(&format!("Rule:\n{before}{rule}"));
            assert_eq!(found.as_deref(), Some(rule), "{before}");
        }
    }

    #[test]
    fn text_without_a_complete_rule_is_none() {
        for text in [
            "",
            "```yara\nI can't write that rule.\n```",
            "The rule body would be:\n```yara\nstrings:\n $a = { 4D 5A }\n```",
            "I can't write a rule for that. Fill in {your indicators} first. No condition.",
            "```yara\nrule a { strings: $a = \"x\"\n```",
            "rule a { condition:",
            "```yara\nrule outer { strings: $a = \"rule inner { condition: true }\"\n```",
            "```yara rule outer { strings: $a = \"rule inner { condition: true }\" ```",
            "// rule demo { condition: true }",
            "Such as this one:\n// rule demo { condition: true }\nGood luck.",
            "/*\nrule demo { condition: true }\n*/",
            "Look: rule demo { strings: $a = \"rule x { condition: true }\" }",
            // The word only looks like the condition.
            "```yara\nrule demo { strings: $a = \"condition\" }\n```",
            "```yara\nrule demo { strings: $a = \"condition: \\\" true\" }\n```",
            "```yara\nrule demo { strings: $a = /condition: \\/ x/ }\n```",
            "```yara\nrule demo {\n  // condition: true\n  /* condition:\n true */\n}\n```",
            "```yara\nrule demo { strings: $a = { condition: 4D } }\n```",
            "```yara\nrule demo { condition: }\n```",
            "```yara\nrule demo { condition: // none\n }\n```",
            "```yara\n// rule demo { condition: true }\n```",
            // Only an inner block is closed.
            "```yara\nrule demo { strings: $h = { 4D 5A } condition: $h\n```",
            "```yara\nrule demo { strings: $h = \"}\" condition: $h\n```",
            "```yara\nrule demo { condition: true\n```\nThe set {a} is missing }",
        ] {
            assert_eq!(YaraProcessor::extract_yara_rule(text), None, "{text}");
        }
    }

    #[test]
    fn imports_belong_to_the_rule() {
        let rule = "rule a : tag\n{\n  condition: true\n}";
        let file = format!(
            "import \"pe\"\ninclude \"b.yar\"\n/* {rule} */\n{rule}\nprivate {rule} // done"
        );
        let found = YaraProcessor::extract_yara_rule(&format!("```yara\n{file}\n```"));
        assert_eq!(found, Some(file));
        let with_import = format!("Use this: import \"pe\"\nprivate {rule}");
        let found = YaraProcessor::extract_yara_rule(&with_import).unwrap();
        assert_eq!(found, with_import["Use this: ".len()..]);
        assert_eq!(YaraProcessor::extract_rule_name(&found).unwrap(), "a");

        // In a code block or not, comments between them change nothing.
        for (before, imports) in [
            ("", "import \"pe\"\n// Checks the header\n"),
            (
                "",
                "import \"pe\" // for pe.is_pe\nimport \"math\"\n\n/* a\n * b **/\n",
            ),
            ("", "include \"b.yar\"\r\n// one\r\n// two\r\n"),
            ("", "import \"pe\"\n// rule b { condition: false }\n"),
            ("// import \"pe\"\n", ""),
            ("/* import \"pe\" */ ", ""),
        ] {
            let expected = format!("{imports}{rule}");
            let text = format!("Use this:\n{before}{expected}\nIt needs the module.");
            for text in [text.clone(), format!("```yara\n{text}\n```")] {
                let found = YaraProcessor::extract_yara_rule(&text);
                assert_eq!(found.as_deref(), Some(&*expected), "{text}");
            }
        }
        // A rule comes with those after it, which can need it or its import.
        let rules = "import \"pe\"\nprivate rule b { condition: pe.is_pe }\n\n// c\nrule c { condition: b }";
        for text in [
            rules.to_string(),
            format!("Two rules:\n{rules}\nThe first one is private."),
            format!("~~~yara\n{rules}\n~~~"),
            format!("```yara\n{rules}"),
            format!("```yara\nTwo rules:\n{rules}\n```"),
        ] {
            let found = YaraProcessor::extract_yara_rule(&text);
            assert_eq!(found.as_deref(), Some(rules), "{text}");
        }
        let commented = "import \"pe\"\n// rule b { condition: true }";
        assert_eq!(YaraProcessor::extract_yara_rule(commented), None);
    }

    #[test]
    fn a_marked_block_comes_first() {
        let (old, new) = (
            "rule old { condition: false }",
            "rule new { condition: true }",
        );
        for text in [
            format!("```\n{old}\n```\nFixed:\n```yara\n{new}\n...\n```"),
            format!("```yara\n{new}\n...\n```\nIts test:\n```yara\n{old}\n```"),
            format!("```\n{old}\n```\n```yara-x\n{new}\n```"),
            format!("```\n{old}\n```\n```yara title=\"new.yar\"\n{new}\n```"),
            format!("~~~\n{old}\n~~~\n  ~~~~ YARA\n{new}\n~~~~"),
            format!("```yarn\n{old}\n```\n```yara\n{new}\n```"),
            format!("```yarn title=\"a.yar\"\n{old}\n```\n```YAR title=\"new.yar\"\n{new}\n```"),
            format!("```yaml\n{old}\n```\n```yara{{title=\"new.yar\"}}\n{new}\n```"),
        ] {
            let found = YaraProcessor::extract_yara_rule(&text);
            assert_eq!(found.as_deref(), Some(new), "{text}");
        }
    }

    #[test]
    fn slashes_stars_and_backticks_in_a_rule_change_nothing() {
        for rule in [
            "rule a { condition: filesize / 1024 > 500 }",
            "rule a { strings: $a = /x}\\/{2}/ condition: $a and (filesize)/2 > 1 }",
            "rule demo { strings: $a = /* note */ /[}]/ condition: $a }",
            "rule demo { strings: $a = // note\n /[}]/ condition: $a }",
            "rule a { condition: \"a\" matches /* note */ /a}/ }",
            "rule a { condition: for any s in (/a}/, /b{/) : (s matches /c}/) }",
            "rule a {\n strings:\n  $a = \"```powershell\" nocase\n condition:\n  $a\n}",
        ] {
            assert!(YaraProcessor::validate_yara_rule(rule), "{rule}");
            for text in [
                format!("```yara\n{rule}\n```"),
                format!("```yara\n{rule}\nrule b\n```"),
                format!("Here it is:\n{rule}\nGood luck."),
            ] {
                let found = YaraProcessor::extract_yara_rule(&text);
                assert_eq!(found.as_deref(), Some(rule), "{text}");
            }
        }
        let rule = "rule a {\n  /* header */\n  condition: true\n}";
        for text in [
            format!("It scans /tmp/* files:\n{rule}"),
            format!("~~~yara\nIt scans /tmp/* files:\n{rule}\n~~~"),
        ] {
            let found = YaraProcessor::extract_yara_rule(&text);
            assert_eq!(found.as_deref(), Some(rule), "{text}");
        }
    }

    #[test]
    fn test_yara_processor_extract_rule() {
        let content = r#"Here's a YARA rule:

```yara
rule TestRule {
    strings:
        $a = "test"
    condition:
        $a
}
```

Hope this helps!"#;

        let result = YaraProcessor::extract_yara_rule(content);
        assert!(result.is_some());
        let rule = result.unwrap();
        assert!(rule.contains("rule TestRule"));
        assert!(rule.contains("strings:"));
        assert!(rule.contains("condition:"));
    }

    #[test]
    fn test_yara_processor_no_rule() {
        let content = "This is just regular text with no YARA rules.";
        let result = YaraProcessor::extract_yara_rule(content);
        assert!(result.is_none());
    }

    #[test]
    fn test_yara_processor_generic_code_block() {
        let content = r#"Here's a rule:

```
rule GenericRule {
    condition:
        true
}
```"#;

        let result = YaraProcessor::extract_yara_rule(content);
        assert!(result.is_some());
        let rule = result.unwrap();
        assert!(rule.contains("rule GenericRule"));
    }

    #[test]
    fn test_yara_processor_validate_rule() {
        let valid_rule = r#"rule TestRule {
    condition:
        true
}"#;

        let invalid_rule = "not a yara rule";

        assert!(YaraProcessor::validate_yara_rule(valid_rule));
        assert!(!YaraProcessor::validate_yara_rule(invalid_rule));
    }

    #[test]
    fn test_extract_rule_name() {
        let rule = r#"rule MyTestRule {
    condition:
        true
}"#;

        let name = YaraProcessor::extract_rule_name(rule);
        assert_eq!(name, Some("MyTestRule".to_string()));

        let rule_with_space = "rule AnotherRule   {";
        let name = YaraProcessor::extract_rule_name(rule_with_space);
        assert_eq!(name, Some("AnotherRule".to_string()));
    }
}
