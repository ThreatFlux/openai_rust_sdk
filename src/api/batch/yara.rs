//! YARA processing utilities for batch results

use regex::{Captures, Regex};
use std::sync::LazyLock;

/// Start of a rule, with the imports before it. The first group is the name of the rule.
static RULE_START: LazyLock<Regex> = LazyLock::new(|| {
    let imports = r#"(?:import\s+"[^"]+"\s+)*"#;
    let rule = r"\b(?:(?:private|global)\s+)*rule\s+([A-Za-z_]\w*)\s*(?::[\w\s]+)?\{";
    Regex::new(&format!("{imports}{rule}")).expect("the pattern is valid")
});

/// YARA processing utilities
pub struct YaraProcessor;

impl YaraProcessor {
    /// Extracts YARA rule content from AI response text.
    ///
    /// This is the first Markdown code block with a rule, one marked as `yara` before others, or
    /// else the first rule in the text. Without a rule, such as `rule name { condition: true }`,
    /// it is `None`.
    pub fn extract_yara_rule(content: &str) -> Option<String> {
        let (blocks, text) = split_code_blocks(content);
        let (marked, others): (Vec<_>, Vec<_>) = blocks.into_iter().partition(|(language, _)| {
            language.eq_ignore_ascii_case("yara") || language.eq_ignore_ascii_case("yar")
        });
        let blocks: Vec<_> = marked
            .into_iter()
            .chain(others)
            .map(|(_, code)| code.trim())
            .collect();
        let whole = blocks.iter().find(|code| Self::validate_yara_rule(code));
        whole
            .copied()
            .or_else(|| {
                let mut blocks = blocks.iter();
                blocks.find_map(|code| first_rule(code, &blank_literals(code)))
            })
            // Quotes and slashes in prose aren't literals.
            .or_else(|| text.iter().find_map(|text| first_rule(text, text)))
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
    let regex = r"/(?:\\[^\n]|[^/\\\n])*/?";
    Regex::new(&format!("{comment}|{string}|{regex}")).expect("the pattern is valid")
});

/// The condition of a rule, with the start of its expression
static CONDITION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\bcondition\s*:\s*[^\s}]").expect("the pattern is valid"));

/// The code with spaces in place of comments and of the text in strings and regular expressions.
/// The rest stays where it is.
fn blank_literals(code: &str) -> String {
    LITERAL
        .replace_all(code, |literal: &Captures<'_>| {
            let text = &literal[0];
            let mark = &text[..1];
            if text.starts_with("//") || text.starts_with("/*") || text.len() < 2 {
                " ".repeat(text.len())
            } else {
                format!("{mark}{}{mark}", " ".repeat(text.len() - 2))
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

/// The first complete rule in the code. The starts of rules are searched for in `searched`, which
/// is the code or has the same length.
fn first_rule<'a>(code: &'a str, searched: &str) -> Option<&'a str> {
    let mut from = 0;
    while let Some(start) = RULE_START.find_at(searched, from) {
        if is_commented(searched, start.start()) {
            from = start.end();
            continue;
        }
        let rule = &code[start.start()..];
        from = match rule_end(&blank_literals(rule), start.len()) {
            Some((end, true)) => return Some(&rule[..end]),
            // What is inside of a rule is no rule.
            Some((end, false)) => start.start() + end,
            None => start.end(),
        };
    }
    None
}

/// Whether the text at this position is in a comment. `//` in an address doesn't start one, and
/// `/*` only does if the comment is closed.
fn is_commented(text: &str, position: usize) -> bool {
    let (before, after) = text.split_at(position);
    let line = before.rsplit('\n').next().unwrap_or_default();
    let in_line = line
        .match_indices("//")
        .any(|(i, _)| !line[..i].ends_with(':'));
    let in_block = before
        .rfind("/*")
        .is_some_and(|open| !before[open..].contains("*/") && after.contains("*/"));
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

/// The closed Markdown code blocks of a text, each with its language, which can be empty, and the
/// text around them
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
    fn text_without_a_complete_rule_is_none() {
        for text in [
            "",
            "```yara\nI can't write that rule.\n```",
            "The rule body would be:\n```yara\nstrings:\n $a = { 4D 5A }\n```",
            "I can't write a rule for that. Fill in {your indicators} first. No condition.",
            "```yara\nrule a { strings: $a = \"x\"\n```",
            "rule a { condition:",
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
