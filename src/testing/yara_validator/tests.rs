//! Tests of the YARA validator

use super::*;
use pretty_assertions::assert_eq;

#[test]
fn test_validator_creation() {
    let validator = YaraValidator::new();
    assert!(!validator.test_samples.is_empty());
    assert!(validator.test_samples.contains_key("pe_sample"));
    assert!(validator.test_samples.contains_key("text_sample"));
}

#[test]
fn name_and_pattern_count_come_from_the_compiled_rules() {
    let source = "/*\nrule old { condition: true }\n*/\nprivate rule new: tag {
        strings: $a = \"a\" $b = \"b\" private condition: any of them }";
    let result = YaraValidator::new().validate_rule(source).unwrap();
    assert!(result.is_valid, "{:?}", result.errors);
    assert_eq!(result.rule_name.as_deref(), Some("new"));
    assert_eq!(result.metrics.pattern_count, 2);
}

#[test]
fn features_are_found_on_any_line_but_not_in_literals() {
    let features = |source: &str| {
        let result = YaraValidator::new().validate_rule(source).unwrap();
        assert!(result.is_valid, "{source}: {:?}", result.errors);
        result.features
    };
    let all = features(
        "import \"pe\" rule Example { meta: author = \"Ada\" strings: $a = { 4D 5A } \
         $b = /x{2}/ $ = \"c\" condition: any of them and filesize > 1 and pe.is_pe }",
    );
    assert!(all.has_metadata && all.has_strings && all.has_imports);
    assert!(all.has_hex_patterns && all.has_regex_patterns);
    assert!(all.uses_iterators && all.uses_external_vars);
    assert_eq!(all.string_count, 3);
    let metadata = "rule Example { meta: author = \"Ada\" condition: true }";
    assert!(features(metadata).has_metadata);
    assert!(!features(metadata).has_strings);

    let words = "import \\\"pe\\\" meta: strings: $a = { 4D } $b = /x/ any of them filesize";
    for source in [
        format!("rule a {{\n// {words}\ncondition: true }}"),
        format!("rule a {{ /*\n{words}\n*/ condition: true }}"),
        format!("rule a {{ condition: \"{words}\" contains \"x\" }}"),
        "rule a { condition: \"x\" matches /* a */ /meta: any of filesize/ }".to_string(),
    ] {
        assert_eq!(
            serde_json::to_value(features(&source)).unwrap(),
            serde_json::to_value(features("rule a { condition: true }")).unwrap(),
            "{source}"
        );
    }
    // Each rule has a section of its own.
    let two = "rule a { strings: $a = \"a\" condition: $a }
        rule b { strings: $a = \"a\" $b = \"$c = { 4D }\" condition: all of them }";
    assert_eq!(features(two).string_count, 3);
    assert!(!features(two).has_hex_patterns);
}

#[test]
fn the_name_of_a_rule_that_does_not_compile_is_not_from_a_comment() {
    let source = "// rule old {\nprivate rule new { condition: missing }";
    let result = YaraValidator::new().validate_rule(source).unwrap();
    assert!(!result.is_valid);
    assert_eq!(result.rule_name.as_deref(), Some("new"));
}

#[test]
fn test_valid_simple_rule() {
    let validator = YaraValidator::new();
    let rule = r#"
            rule test_rule {
                strings:
                    $hello = "hello"
                condition:
                    $hello
            }
        "#;

    let result = validator.validate_rule(rule).unwrap();

    assert!(result.is_valid);
    assert_eq!(result.rule_name, Some("test_rule".to_string()));
    assert!(result.errors.is_empty());
    assert!(result.features.has_strings);
    assert!(!result.features.has_hex_patterns);
    assert!(!result.features.has_regex_patterns);
    assert_eq!(result.features.string_count, 1);
    // Compilation time is always non-negative by type
    assert!(result.metrics.rule_size_bytes > 0);
}

#[test]
fn test_valid_hex_pattern_rule() {
    let validator = YaraValidator::new();
    let rule = r"
            rule hex_rule {
                strings:
                    $hex = { 4D 5A }
                condition:
                    $hex
            }
        ";

    let result = validator.validate_rule(rule).unwrap();

    assert!(result.is_valid);
    assert_eq!(result.rule_name, Some("hex_rule".to_string()));
    assert!(result.features.has_strings);
    assert!(result.features.has_hex_patterns);
    assert!(!result.features.has_regex_patterns);
    assert_eq!(result.features.string_count, 1);
}

#[test]
fn test_invalid_rule() {
    let validator = YaraValidator::new();
    let rule = r#"
            rule invalid_rule {
                strings:
                    $str = "test"
                condition:
                    invalid_function()
            }
        "#;

    let result = validator.validate_rule(rule).unwrap();

    assert!(!result.is_valid);
    assert!(!result.errors.is_empty());
    assert_eq!(result.rule_name, Some("invalid_rule".to_string()));
}

#[test]
fn test_rule_with_metadata() {
    let validator = YaraValidator::new();
    let rule = r#"
            rule metadata_rule {
                meta:
                    author = "test"
                    description = "test rule"
                strings:
                    $str = "test"
                condition:
                    $str
            }
        "#;

    let result = validator.validate_rule(rule).unwrap();

    assert!(result.is_valid);
    assert!(result.features.has_metadata);
    assert!(result.features.has_strings);
}

#[test]
fn test_rule_with_regex() {
    let validator = YaraValidator::new();
    let rule = r"
            rule regex_rule {
                strings:
                    $regex = /test[0-9]+/
                condition:
                    $regex
            }
        ";

    let result = validator.validate_rule(rule).unwrap();

    assert!(result.is_valid);
    assert!(result.features.has_regex_patterns);
    assert!(result.features.has_strings);
}

#[test]
fn test_rule_with_iterators() {
    let validator = YaraValidator::new();
    let rule = r#"
            rule iterator_rule {
                strings:
                    $str1 = "test1"
                    $str2 = "test2"
                condition:
                    any of them
            }
        "#;

    let result = validator.validate_rule(rule).unwrap();

    assert!(result.is_valid);
    assert!(result.features.uses_iterators);
    assert_eq!(result.features.string_count, 2);
}

#[test]
fn test_extract_rule_name() {
    let validator = YaraValidator::new();

    let rule1 = "rule simple_rule { condition: true }";
    assert_eq!(
        validator.extract_rule_name(rule1),
        Some("simple_rule".to_string())
    );

    let rule2 = "rule complex_rule_name { condition: true }";
    assert_eq!(
        validator.extract_rule_name(rule2),
        Some("complex_rule_name".to_string())
    );

    let rule3 = "invalid rule";
    assert_eq!(validator.extract_rule_name(rule3), None);
}

#[test]
fn test_feature_analysis() {
    let validator = YaraValidator::new();

    let rule = r#"
            import "pe"
            rule complex_rule {
                meta:
                    author = "test"
                strings:
                    $str = "hello"
                    $hex = { 4D 5A }
                    $regex = /test[0-9]+/
                condition:
                    filesize > 1000 and any of them
            }
        "#;

    let features = validator.analyze_features(rule);

    assert!(features.has_strings);
    assert!(features.has_hex_patterns);
    assert!(features.has_regex_patterns);
    assert!(features.has_metadata);
    assert!(features.has_imports);
    assert!(features.uses_external_vars);
    assert!(features.uses_iterators);
    assert_eq!(features.string_count, 3);
    assert!(features.complexity_score > 1);
}

#[test]
fn test_complexity_scoring() {
    let validator = YaraValidator::new();

    let simple_rule = "rule simple { condition: true }";
    let simple_features = validator.analyze_features(simple_rule);
    assert_eq!(simple_features.complexity_score, 1);

    let complex_rule = r#"
            rule complex {
                strings:
                    $s1 = "test1"
                    $s2 = "test2"
                    $s3 = "test3"
                    $s4 = "test4"
                    $s5 = "test5"
                condition:
                    any of them
            }
        "#;
    let complex_features = validator.analyze_features(complex_rule);
    assert!(complex_features.complexity_score > simple_features.complexity_score);
}

#[test]
fn test_pattern_testing() {
    let validator = YaraValidator::new();
    let rule = r"
            rule pe_detector {
                strings:
                    $mz = { 4D 5A }
                condition:
                    $mz at 0
            }
        ";

    let result = validator.validate_rule(rule).unwrap();

    assert!(result.is_valid);
    assert!(!result.pattern_tests.is_empty());

    // Should have tested against both samples
    assert_eq!(result.pattern_tests.len(), 2);

    // PE sample should match
    let pe_test = result
        .pattern_tests
        .iter()
        .find(|test| test.pattern_id == "pe_sample")
        .expect("PE sample test should exist");
    assert!(pe_test.matched);
}

#[test]
fn test_validation_metrics() {
    let validator = YaraValidator::new();
    let rule = r"
            rule metric_test {
                condition: true
            }
        ";

    let result = validator.validate_rule(rule).unwrap();

    // Compilation time and pattern count are always non-negative by type
    assert_eq!(result.metrics.rule_size_bytes, rule.len());
}

#[test]
fn test_error_handling() {
    let validator = YaraValidator::new();
    let invalid_rule = "this is not a valid YARA rule";

    let result = validator.validate_rule(invalid_rule).unwrap();

    assert!(!result.is_valid);
    assert!(!result.errors.is_empty());

    // Check that error is properly categorized
    let ValidationError::CompilationError { message } = &result.errors[0];
    assert_ne!(message, "");
}

#[test]
fn test_serialization() {
    let validator = YaraValidator::new();
    let rule = "
        rule serialization_test {
            strings:
                $test = \"hello\"
            condition:
                $test
        }
    ";

    let result = validator.validate_rule(rule).unwrap();

    // Test that result can be serialized to JSON
    let json = serde_json::to_string(&result).unwrap();
    assert_ne!(json, "");

    // Test that it can be deserialized back
    let deserialized: ValidationResult = serde_json::from_str(&json).unwrap();
    assert_eq!(result.is_valid, deserialized.is_valid);
    assert_eq!(result.rule_name, deserialized.rule_name);
}

#[test]
fn pattern_types_come_from_the_definition() {
    let features = |pattern: &str| {
        let rule = format!("rule a {{\n strings:\n  $a = {pattern}\n condition:\n  $a\n}}");
        let features = YaraValidator::new().analyze_features(&rule);
        (features.has_hex_patterns, features.has_regex_patterns)
    };
    assert_eq!(features(r#""http://example.com/{id}/""#), (false, false));
    assert_eq!(features("/a{2}/"), (false, true));
    assert_eq!(features("{ 4D [2-4] 5A } // a / b /"), (true, false));

    let text = "rule a {\n strings:\n  $a = \"import os; meta: x\"\n condition:\n  $a\n}";
    let features = YaraValidator::new().analyze_features(text);
    assert!(!features.has_imports && !features.has_metadata);
}

#[test]
fn comment_separated_regexes_do_not_expose_feature_words() {
    for gap in ["/* meta: filesize */", "// meta: filesize\n"] {
        let source =
            format!("rule demo {{ strings: $a = {gap} /meta: filesize [}}]/ condition: $a }}");
        let features = YaraValidator::new().analyze_features(&source);
        assert!(
            features.has_strings && features.has_regex_patterns,
            "{source}"
        );
        assert!(
            !features.has_metadata && !features.uses_external_vars,
            "{source}"
        );
        assert_eq!(features.string_count, 1, "{source}");
    }
}
