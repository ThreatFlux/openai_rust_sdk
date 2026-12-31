//! YARA processing utilities for batch results

use regex::Regex;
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
        let blocks = code_blocks(content);
        let (marked, others): (Vec<_>, Vec<_>) = blocks.into_iter().partition(|(language, _)| {
            language.eq_ignore_ascii_case("yara") || language.eq_ignore_ascii_case("yar")
        });
        marked
            .into_iter()
            .chain(others)
            .map(|(_, code)| code.trim())
            .find(|code| Self::validate_yara_rule(code))
            .map(ToString::to_string)
            .or_else(|| Self::extract_from_plain_text(content))
    }

    /// Extract rule from plain text using brace matching
    fn extract_from_plain_text(content: &str) -> Option<String> {
        RULE_START
            .find_iter(content)
            .filter_map(|start| Self::extract_balanced_braces(&content[start.start()..]))
            .find(|rule| Self::validate_yara_rule(rule))
    }

    /// Extract content with balanced braces
    fn extract_balanced_braces(content: &str) -> Option<String> {
        let mut brace_count = 0;
        for (i, ch) in content.char_indices() {
            match ch {
                '{' => brace_count += 1,
                '}' => {
                    brace_count -= 1;
                    if brace_count == 0 {
                        return Some(content[..=i].trim().to_string());
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// Validate YARA rule syntax (basic validation): a rule with a name and a condition
    pub fn validate_yara_rule(rule_content: &str) -> bool {
        RULE_START
            .find(rule_content)
            .is_some_and(|start| rule_content[start.end()..].contains("condition"))
            && rule_content.contains('}')
    }

    /// Extract rule name from YARA rule content
    pub fn extract_rule_name(rule_content: &str) -> Option<String> {
        let name = RULE_START.captures(rule_content)?.get(1)?;
        Some(name.as_str().to_string())
    }
}

/// The closed Markdown code blocks of a text, each with its language, which can be empty
fn code_blocks(content: &str) -> Vec<(&str, &str)> {
    let parts: Vec<_> = content.split("```").collect();
    // Every second part is inside of a block. The last one is never closed.
    let inside = (1..parts.len().saturating_sub(1)).step_by(2);
    inside
        .map(|i| match parts[i].split_once('\n') {
            Some((language, code)) if !language.contains('{') => (language.trim(), code),
            _ => ("", parts[i]),
        })
        .collect()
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
            format!("```yara\n{rule}"),
        ] {
            let found = YaraProcessor::extract_yara_rule(&text);
            assert_eq!(found.as_deref(), Some(rule), "{text}");
        }
        for text in [
            "",
            "```yara\nI can't write that rule.\n```",
            "The rule body would be:\n```yara\nstrings:\n $a = { 4D 5A }\n```",
            "I can't write a rule for that. Fill in {your indicators} first. No condition.",
            "```yara\nrule a { strings: $a = \"x\"\n```",
            "rule a { condition:",
        ] {
            assert_eq!(YaraProcessor::extract_yara_rule(text), None, "{text}");
        }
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
