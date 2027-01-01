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
mod tests;
