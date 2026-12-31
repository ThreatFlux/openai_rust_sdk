//! Tests of finding YARA rules in replies

use super::*;

#[test]
fn only_a_real_rule_is_extracted() {
    let rule = "rule a : tag\n{\n  condition: true\n}";
    for text in [
        format!("```yara\n{rule}\n```"),
        format!("```YARA\n{rule}\n```\nDone."),
        format!("```\n{rule}\n```"),
        format!("Here it is: {rule} Good luck."),
        format!("This rule needs the module:\n```yara\nimport \"pe\"\n```\n```yara\n{rule}\n```"),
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
fn a_rule_in_a_string_of_a_cut_off_rule_is_none() {
    let inner = "$a = \"rule inner { condition: true }\"";
    for code in [
        format!("rule outer {{ strings: {inner}"),
        format!("rule outer {{ strings: {inner} condition: $a"),
        format!("rule outer {{\n  strings:\n    {inner}\n    $b = \"```\"\n"),
        format!("rule outer {{ strings: $b = /rule c {{ condition: true }}/ {inner}"),
        "rule outer { condition: x/* rule c { condition: true } */".to_string(),
        // The whole body is a comment.
        "/* rule c { condition: true } */".to_string(),
        "/*\nrule c { condition: true }\n*/".to_string(),
        "x/* rule c { condition: true } */".to_string(),
        "// src/* rule c { condition: true }".to_string(),
        // The comment isn't closed.
        "x/* rule c { condition: true }".to_string(),
        "x/*\nrule c { condition: true }".to_string(),
        "Old/* version:\nrule c { condition: true }\n*/".to_string(),
        "rule outer : /* rule c { condition: true }".to_string(),
        format!("rule outer {{ strings: $b = \"```\" {inner}"),
        // The start of the rule is missing.
        format!("strings: {inner}"),
    ] {
        for text in [
            format!("```yara\n{code}\n```"),
            format!("Here it is:\n~~~\n{code}\n~~~\nIt isn't done."),
            format!("```yara {code} ```"),
            format!("Here it is: ```{code}```"),
            format!("```yara\n{code}"),
        ] {
            assert_eq!(YaraProcessor::extract_yara_rule(&text), None, "{text}");
        }
    }
    let prose = format!("Here it is: rule outer {{ strings: {inner}");
    assert_eq!(YaraProcessor::extract_yara_rule(&prose), None);
    // The text after the block has the brace that is missing in it.
    for fence in ["~~~", "```", "~~~~"] {
        let cut_off = "rule demo { condition: true";
        for text in [
            format!("{fence}yara\n{cut_off}\n{fence}\nExplanation }}"),
            format!("{cut_off}\n{fence}\nExplanation }}\n{fence}\n}}"),
            format!("{fence}yara {cut_off} {fence} and }}"),
            format!("{fence}yara\n{cut_off} {fence} and }}\n{fence}"),
            format!("{fence}yara\n{cut_off}\n{fence}yara\n}}\n{fence}"),
            format!("{fence}yara\n// a\n{cut_off} {fence}\nand }}"),
        ] {
            assert_eq!(YaraProcessor::extract_yara_rule(&text), None, "{text}");
        }
    }
    // A complete rule after it still counts.
    let rule = "rule new { condition: true }";
    for text in [
        format!("rule outer {{ strings: {inner}\n...\nShorter:\n{rule}"),
        format!("```yara\nrule outer {{ strings: {inner}\n```\nShorter:\n```yara\n{rule}\n```"),
    ] {
        let found = YaraProcessor::extract_yara_rule(&text);
        assert_eq!(found.as_deref(), Some(rule), "{text}");
    }
}

#[test]
fn a_comment_before_a_regular_expression_changes_nothing() {
    for rule in [
        "rule demo { strings: $a = /* note */ /[}]/ condition: $a }",
        "rule demo { strings: $a = // } note\n  /* { */ /[}]/ condition: $a }",
        "rule demo { condition: \"x\" matches /* } */ /[}]/ }",
    ] {
        assert_eq!(blank_literals(rule).len(), rule.len());
        assert!(YaraProcessor::validate_yara_rule(rule), "{rule}");
        for text in [
            format!("```yara\n{rule}\n```"),
            format!("Here it is: {rule} Good luck."),
        ] {
            let found = YaraProcessor::extract_yara_rule(&text);
            assert_eq!(found.as_deref(), Some(rule), "{text}");
        }
    }
}

#[test]
fn imports_belong_to_the_rule() {
    let rule = "rule a : tag\n{\n  condition: true\n}";
    let file =
        format!("import \"pe\"\ninclude \"b.yar\"\n/* {rule} */\n{rule}\nprivate {rule} // done");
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
    let rules =
        "import \"pe\"\nprivate rule b { condition: pe.is_pe }\n\n// c\nrule c { condition: b }";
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
        "rule a { /* ``` */ condition: true // ```\n }",
        "rule a { condition: for any s in (/a}/, /b{/) : (s matches /c}/) }",
        "rule a {\n strings:\n  $a = \"```powershell\" nocase\n condition:\n  $a\n}",
        "rule a { strings: $a = \"```\" $b = \"rule b { condition: true }\" condition: $a or $b }",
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
        format!("```yara\nIt scans src/* and /tmp/* files:\n{rule}\n```"),
        format!("```yara\nIt scans src/*:\n{rule}\n// and /tmp/*\n```"),
        format!("```yara\n/* rule b {{ condition: true }} */\n...\n{rule}\n```"),
        format!("~~~yara\nIt scans /tmp/* files:\n{rule}\n~~~"),
        format!("It scans /tmp/* files:\n~~~yara\n{rule}\n~~~\nand src/*"),
        format!("It scans /tmp/* files: ```yara {rule} ```"),
        format!("```yara {rule}\n```"),
        format!("```yara\n{rule}```\nand }}"),
        format!("```yara {rule} ``` and }}"),
        format!("~~~yara {rule} ~~~ and\nmore"),
        format!("~~~yara\nrule b {{ condition: true\n~~~yara\n{rule}\n~~~"),
        format!("````yara\n```\n{rule}\n````"),
        format!("```yara title=\"rule b\"\n{rule}\n```"),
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
