//! # YARA Rule Validation
//!
//! This module provides comprehensive YARA rule validation using the yara-x engine.
//! It includes compilation testing, feature analysis, and pattern matching validation.
#![allow(clippy::cast_possible_truncation)]
#![allow(clippy::struct_excessive_bools)]
#![allow(clippy::missing_const_for_fn)]
//!
//! ## Features
//!
//! - **Rule Compilation**: Validates YARA rule syntax and compilation
//! - **Feature Detection**: Analyzes rule features like hex patterns, regex, metadata
//! - **Performance Metrics**: Reports compilation time, source size and the number of patterns
//! - **Pattern Testing**: Tests patterns against sample data
//! - **Error Reporting**: Detailed error messages and validation results
//!
//! ## Example
//!
//! ```rust
//! use openai_rust_sdk::testing::YaraValidator;
//!
//! let validator = YaraValidator::new();
//! let rule = r#"
//! rule detect_pe {
//!     strings:
//!         $mz = { 4D 5A }
//!     condition:
//!         $mz at 0
//! }
//! "#;
//!
//! let result = validator.validate_rule(rule)?;
//! assert!(result.is_valid);
//! assert!(result.features.has_hex_patterns);
//! # Ok::<(), anyhow::Error>(())
//! ```

use crate::api::batch::yara::blank_literals;
use anyhow::{Context, Result};
use regex::Regex;
use serde::{Deserialize as De, Serialize as Ser};
use std::collections::HashMap;
use std::sync::LazyLock;
use thiserror::Error;
use yara_x::{Compiler, Rules, Scanner};

/// Errors that can occur during YARA rule validation
#[derive(Error, Debug, Clone, Ser, De)]
pub enum ValidationError {
    /// YARA rule compilation failed
    #[error("Compilation failed: {message}")]
    CompilationError {
        /// Error message from the compiler
        message: String,
    },
}

/// Result of YARA rule validation including metrics and analysis
#[derive(Debug, Clone, Ser, De)]
pub struct ValidationResult {
    /// Whether the rule compiled successfully
    pub is_valid: bool,
    /// Name of the rule extracted from the rule definition
    pub rule_name: Option<String>,
    /// Compilation or validation errors
    pub errors: Vec<ValidationError>,
    /// Always empty for now: the warnings of the compiler aren't collected
    pub warnings: Vec<String>,
    /// Detected features and characteristics of the rule
    pub features: RuleFeatures,
    /// Performance and size metrics
    pub metrics: ValidationMetrics,
    /// Results of testing patterns against sample data
    pub pattern_tests: Vec<PatternTestResult>,
}

/// Analysis of YARA rule features and complexity
#[derive(Debug, Clone, Ser, De, Default)]
pub struct RuleFeatures {
    /// Whether the rule has a strings section
    pub has_strings: bool,
    /// Whether the rule contains hex patterns
    pub has_hex_patterns: bool,
    /// Whether the rule contains regular expressions
    pub has_regex_patterns: bool,
    /// Whether the rule has metadata
    pub has_metadata: bool,
    /// Whether the rule imports external modules
    pub has_imports: bool,
    /// Whether the rule uses `filesize`. External variables of your own aren't detected.
    pub uses_external_vars: bool,
    /// Whether the rule uses iterators (any of, all of)
    pub uses_iterators: bool,
    /// Number of string patterns, estimated from the source text. For a rule that compiles,
    /// [`ValidationMetrics::pattern_count`] is exact.
    pub string_count: usize,
    /// Complexity score from 1-10 based on rule features
    pub complexity_score: u8,
}

/// Performance metrics for rule validation
#[derive(Debug, Clone, Ser, De)]
pub struct ValidationMetrics {
    /// Time taken to compile the rule in milliseconds
    pub compilation_time_ms: u64,
    /// Size of the rule source code in bytes
    pub rule_size_bytes: usize,
    /// Number of patterns in the compiled rules, private ones included. It is 0 when the source
    /// doesn't compile.
    pub pattern_count: usize,
}

/// Result of testing a pattern against sample data
#[derive(Debug, Clone, Ser, De)]
pub struct PatternTestResult {
    /// Identifier for the test pattern
    pub pattern_id: String,
    /// Description of the test data used
    pub test_data: String,
    /// Whether the pattern matched the test data
    pub matched: bool,
    /// Additional details about the match result
    pub match_details: Option<String>,
}

/// The strings section of a rule, up to its condition, in code without literals
static STRINGS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\bstrings\s*:((?s:.*?))(?:\bcondition\s*:|\z)").expect("the pattern is valid")
});

/// The start of a pattern in a strings section. The group is `{` for a hex pattern, `/` for a
/// regular expression and `"` for text.
static PATTERN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\$\w*\s*=\s*([{/"])"#).expect("the pattern is valid"));

/// YARA rule validator with built-in test samples
///
/// The validator provides comprehensive rule validation including:
/// - Syntax and compilation checking
/// - Feature analysis and classification
/// - Pattern testing against sample data
/// - Performance metrics collection
pub struct YaraValidator {
    /// Sample data for testing patterns
    test_samples: HashMap<String, Vec<u8>>,
}

impl Default for YaraValidator {
    fn default() -> Self {
        Self::new()
    }
}

impl YaraValidator {
    /// Creates a new YARA validator with default test samples
    ///
    /// The validator comes pre-loaded with test samples including:
    /// - PE header sample for testing executable detection
    /// - Text sample for testing string patterns
    ///
    /// # Example
    ///
    /// ```
    /// use openai_rust_sdk::testing::YaraValidator;
    ///
    /// let validator = YaraValidator::new();
    /// ```
    #[must_use]
    pub fn new() -> Self {
        let mut test_samples = HashMap::new();
        test_samples.insert("pe_sample".to_string(), b"MZ\x90\x00PE\x00\x00".to_vec());
        test_samples.insert("text_sample".to_string(), b"email@example.com".to_vec());
        Self { test_samples }
    }

    /// Get the test samples (for testing)
    #[allow(dead_code)]
    #[must_use]
    pub fn test_samples(&self) -> &HashMap<String, Vec<u8>> {
        &self.test_samples
    }

    /// Validates a YARA rule and returns comprehensive analysis
    ///
    /// This method performs complete validation including:
    /// - Syntax checking and compilation
    /// - Feature analysis
    /// - Pattern testing against sample data
    /// - Performance metrics collection
    ///
    /// # Arguments
    ///
    /// * `rule_source` - The YARA rule source code as a string
    ///
    /// # Returns
    ///
    /// Returns a `ValidationResult` containing validation status, metrics,
    /// detected features, and pattern test results.
    ///
    /// # Example
    ///
    /// ```
    /// use openai_rust_sdk::testing::YaraValidator;
    ///
    /// let validator = YaraValidator::new();
    /// let rule = r#"
    /// rule test {
    ///     condition: true
    /// }
    /// "#;
    ///
    /// let result = validator.validate_rule(rule)?;
    /// assert!(result.is_valid);
    /// # Ok::<(), anyhow::Error>(())
    /// ```
    pub fn validate_rule(&self, rule_source: &str) -> Result<ValidationResult> {
        let start_time = std::time::Instant::now();

        let mut result = ValidationResult {
            is_valid: false,
            rule_name: self.extract_rule_name(rule_source),
            errors: Vec::new(),
            warnings: Vec::new(),
            features: self.analyze_features(rule_source),
            metrics: ValidationMetrics {
                compilation_time_ms: 0,
                rule_size_bytes: rule_source.len(),
                pattern_count: 0,
            },
            pattern_tests: Vec::new(),
        };

        match self.compile_rule(rule_source) {
            Ok(rules) => {
                result.is_valid = true;
                result.rule_name = rules
                    .iter()
                    .next()
                    .map(|rule| rule.identifier().to_string());
                result.metrics.pattern_count = rules
                    .iter()
                    .map(|rule| rule.patterns().include_private(true).len())
                    .sum();
                result.metrics.compilation_time_ms = start_time.elapsed().as_millis() as u64;
                result.pattern_tests = self.test_patterns(&rules)?;
            }
            Err(e) => {
                result.errors.push(ValidationError::CompilationError {
                    message: e.to_string(),
                });
                result.metrics.compilation_time_ms = start_time.elapsed().as_millis() as u64;
            }
        }

        Ok(result)
    }

    /// Compiles a YARA rule using the yara-x compiler
    ///
    /// # Arguments
    ///
    /// * `rule_source` - The YARA rule source code
    ///
    /// # Returns
    ///
    /// Returns compiled `Rules` on success or an error if compilation fails
    #[allow(clippy::unused_self)]
    fn compile_rule(&self, rule_source: &str) -> Result<Rules> {
        let mut compiler = Compiler::new();
        compiler
            .add_source(rule_source)
            .context("Failed to add rule source")?;
        let rules = compiler.build();
        // An empty text or one with only comments compiles too.
        anyhow::ensure!(rules.iter().len() > 0, "The source has no rule");
        Ok(rules)
    }

    /// Extracts the rule name from YARA rule source code that may not compile
    ///
    /// Parses the rule source to find and extract the rule name from
    /// the rule definition line.
    ///
    /// # Arguments
    ///
    /// * `rule_source` - The YARA rule source code
    ///
    /// # Returns
    ///
    /// Returns the rule name if found, None otherwise
    #[allow(clippy::unused_self)]
    fn extract_rule_name(&self, rule_source: &str) -> Option<String> {
        let code = blank_literals(rule_source);
        let name = Regex::new(r"\brule\s+(\w+)").ok()?.captures(&code)?;
        Some(name[1].to_string())
    }

    /// Analyzes YARA rule features and characteristics
    ///
    /// Performs static analysis of the rule source to detect:
    /// - String patterns and types
    /// - Metadata presence
    /// - Use of `filesize`
    /// - Iterator usage
    /// - Complexity scoring
    ///
    /// # Arguments
    ///
    /// * `rule_source` - The YARA rule source code
    ///
    /// # Returns
    ///
    /// Returns a `RuleFeatures` struct with detailed feature analysis
    #[allow(clippy::unused_self)]
    fn analyze_features(&self, rule_source: &str) -> RuleFeatures {
        // What comments and strings say doesn't count.
        let code = blank_literals(rule_source);
        let has = |pattern: &str| Regex::new(pattern).is_ok_and(|pattern| pattern.is_match(&code));
        let starts: Vec<_> = STRINGS
            .captures_iter(&code)
            .filter_map(|section| section.get(1))
            .flat_map(|section| PATTERN.captures_iter(section.as_str()))
            .map(|pattern| pattern[1].to_string())
            .collect();

        RuleFeatures {
            has_strings: STRINGS.is_match(&code),
            has_hex_patterns: starts.iter().any(|start| start == "{"),
            has_regex_patterns: starts.iter().any(|start| start == "/"),
            has_metadata: has(r"\bmeta\s*:"),
            has_imports: has(r#"\bimport\s*""#),
            uses_external_vars: has(r"\bfilesize\b"),
            uses_iterators: has(r"\b(?:any|all)\s+of\b"),
            string_count: starts.len(),
            complexity_score: (starts.len() + 1).min(10) as u8,
        }
    }

    /// Tests compiled patterns against sample data
    ///
    /// Runs the compiled rule against all available test samples
    /// to verify pattern matching behavior.
    ///
    /// # Arguments
    ///
    /// * `rules` - Compiled YARA rules to test
    ///
    /// # Returns
    ///
    /// Returns a vector of `PatternTestResult` with match results
    /// for each test sample
    #[allow(clippy::unnecessary_wraps)]
    fn test_patterns(&self, rules: &Rules) -> Result<Vec<PatternTestResult>> {
        let mut results = Vec::new();
        let mut scanner = Scanner::new(rules);

        for (sample_name, sample_data) in &self.test_samples {
            match scanner.scan(sample_data) {
                Ok(scan_results) => {
                    let matched = scan_results.matching_rules().len() > 0;

                    results.push(PatternTestResult {
                        pattern_id: sample_name.clone(),
                        test_data: format!("{} ({} bytes)", sample_name, sample_data.len()),
                        matched,
                        match_details: if matched {
                            Some(format!(
                                "{} rules matched",
                                scan_results.matching_rules().len()
                            ))
                        } else {
                            None
                        },
                    });
                }
                Err(e) => {
                    results.push(PatternTestResult {
                        pattern_id: sample_name.clone(),
                        test_data: format!("{} ({} bytes)", sample_name, sample_data.len()),
                        matched: false,
                        match_details: Some(format!("Scan error: {e}")),
                    });
                }
            }
        }

        Ok(results)
    }
}

#[cfg(test)]
mod tests {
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
}
