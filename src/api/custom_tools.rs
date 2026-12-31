use crate::error::{OpenAIError, Result};
use crate::models::functions::{CustomTool, Grammar};
use regex::Regex;
use serde_json::Value;
use std::collections::HashMap;

// Lookup table for grammar type constants to reduce duplication
/// Lark grammar type identifier
const GRAMMAR_TYPE_LARK: &str = "lark";
/// Regex grammar type identifier
const GRAMMAR_TYPE_REGEX: &str = "regex";
/// Context-free grammar type identifier
const GRAMMAR_TYPE_CFG: &str = "cfg";

/// Custom tools API for advanced tool definitions
#[derive(Debug)]
pub struct CustomToolsApi {
    /// Registry of custom tools
    tools: HashMap<String, CustomTool>,
    /// Grammar validators
    validators: HashMap<String, Box<dyn GrammarValidator>>,
}

/// Trait for validating grammar-based inputs
pub trait GrammarValidator: Send + Sync + std::fmt::Debug {
    /// Validate input against the grammar.
    ///
    /// Returns an error if this validator can't check the grammar.
    fn validate(&self, input: &str) -> Result<bool>;

    /// Parse and extract structured data from input
    fn parse(&self, input: &str) -> Result<Value>;

    /// Get the grammar type
    fn grammar_type(&self) -> &str;
}

/// Lark grammar validator.
///
/// The crate has no Lark parser, so it can't check input: `validate` always returns an error.
#[derive(Debug)]
pub struct LarkValidator {
    /// The grammar definition
    definition: String,
}

/// Regex grammar validator, with the syntax of the `regex` crate, which OpenAI uses too
#[derive(Debug)]
pub struct RegexValidator {
    /// The regex pattern
    pattern: String,
    /// Optional flags
    flags: Option<Vec<String>>,
    /// Matches input that fits the pattern as a whole
    compiled: Regex,
}

/// Context-free grammar (CFG) validator.
///
/// The crate has no parser for it, so it can't check input: `validate` always returns an error.
#[derive(Debug)]
pub struct CfgValidator {
    /// The CFG rules
    rules: HashMap<String, Vec<String>>,
    /// Start symbol
    start_symbol: String,
}

impl Clone for CustomToolsApi {
    fn clone(&self) -> Self {
        // Validators can't be cloned. They were built from these grammars once already.
        let validators = self.tools.iter().filter_map(|(name, tool)| {
            let validator = Self::create_validator(tool.grammar.as_ref()?).ok()?;
            Some((name.clone(), validator))
        });
        Self {
            validators: validators.collect(),
            tools: self.tools.clone(),
        }
    }
}

impl CustomToolsApi {
    /// Create a new custom tools API
    #[must_use]
    pub fn new() -> Self {
        Self {
            tools: HashMap::new(),
            validators: HashMap::new(),
        }
    }

    /// Register a custom tool
    pub fn register_tool(&mut self, tool: CustomTool) -> Result<()> {
        let name = tool.name.clone();

        // Create validator if grammar is provided
        if let Some(grammar) = &tool.grammar {
            let validator = Self::create_validator(grammar)?;
            self.validators.insert(name.clone(), validator);
        } else {
            self.validators.remove(&name);
        }

        self.tools.insert(name, tool);
        Ok(())
    }

    /// Get a registered tool by name
    #[must_use]
    pub fn get_tool(&self, name: &str) -> Option<&CustomTool> {
        self.tools.get(name)
    }

    /// List all registered tool names
    #[must_use]
    pub fn list_tools(&self) -> Vec<String> {
        self.tools.keys().cloned().collect()
    }

    /// Validate input for a registered tool. A tool without a grammar accepts any input.
    ///
    /// # Errors
    ///
    /// Returns an error if no tool has this name, or if its grammar can't be checked, which
    /// is so for Lark.
    pub fn validate_input(&self, tool_name: &str, input: &str) -> Result<bool> {
        self.validate_definition(self.registered(tool_name)?, input)
    }

    /// The tool with this name, or an error
    fn registered(&self, name: &str) -> Result<&CustomTool> {
        self.tools.get(name).ok_or_else(|| {
            OpenAIError::validation(format!("No custom tool is registered as {name}"))
        })
    }

    /// Validate input for a tool by its own grammar, whether it is registered or not
    pub(crate) fn validate_definition(&self, tool: &CustomTool, input: &str) -> Result<bool> {
        let Some(grammar) = &tool.grammar else {
            return Ok(true);
        };
        let registered = self.tools.get(&tool.name);
        if registered.and_then(|tool| tool.grammar.as_ref()) == Some(grammar)
            && let Some(validator) = self.validators.get(&tool.name)
        {
            return validator.validate(input);
        }
        Self::create_validator(grammar)?.validate(input)
    }

    /// Parse input for a tool with grammar.
    ///
    /// Lark and context-free grammars aren't checked: their result has `"parsed": false`.
    ///
    /// # Errors
    ///
    /// Returns an error if no tool has this name, or if the input doesn't match its regex grammar.
    pub fn parse_input(&self, tool_name: &str, input: &str) -> Result<Value> {
        self.registered(tool_name)?;
        self.validators.get(tool_name).map_or_else(
            || Ok(Value::String(input.to_string())),
            |validator| validator.parse(input),
        )
    }

    /// Create a validator from grammar specification
    fn create_validator(grammar: &Grammar) -> Result<Box<dyn GrammarValidator>> {
        match grammar {
            Grammar::Lark { definition } => Ok(Box::new(LarkValidator::new(definition.clone())?)),
            Grammar::Regex { pattern, flags } => Ok(Box::new(RegexValidator::new(
                pattern.clone(),
                flags.clone(),
            )?)),
        }
    }

    /// Remove a tool from the registry
    pub fn remove_tool(&mut self, name: &str) -> Option<CustomTool> {
        self.validators.remove(name);
        self.tools.remove(name)
    }

    /// Clear all registered tools
    pub fn clear(&mut self) {
        self.tools.clear();
        self.validators.clear();
    }

    /// Get the number of registered tools
    #[must_use]
    pub fn tool_count(&self) -> usize {
        self.tools.len()
    }

    /// Check if a tool is registered
    #[must_use]
    pub fn has_tool(&self, name: &str) -> bool {
        self.tools.contains_key(name)
    }
}

impl LarkValidator {
    /// Create a new Lark validator
    pub fn new(definition: String) -> Result<Self> {
        if definition.trim().is_empty() {
            return Err(OpenAIError::validation(
                "Lark grammar definition cannot be empty",
            ));
        }

        Ok(Self { definition })
    }

    /// Get the grammar definition
    #[must_use]
    pub fn definition(&self) -> &str {
        &self.definition
    }
}

impl GrammarValidator for LarkValidator {
    fn validate(&self, _input: &str) -> Result<bool> {
        Err(unsupported(GRAMMAR_TYPE_LARK))
    }

    fn parse(&self, input: &str) -> Result<Value> {
        Ok(serde_json::json!({
            "input": input,
            "grammar_type": GRAMMAR_TYPE_LARK,
            "parsed": false
        }))
    }

    fn grammar_type(&self) -> &'static str {
        GRAMMAR_TYPE_LARK
    }
}

/// Compile a pattern so that it matches only input that fits as a whole, because the model
/// is held to the grammar from the first character to the last
fn compile(pattern: &str, flags: &[String]) -> Result<Regex> {
    if let Some(flag) = flags
        .iter()
        .find(|flag| !["i", "m", "s", "U", "u", "x"].contains(&flag.as_str()))
    {
        return Err(OpenAIError::validation(format!(
            "Unsupported regex flag: {flag}"
        )));
    }
    let flags = flags.concat();
    let flags = if flags.is_empty() {
        flags
    } else {
        format!("(?{flags})")
    };
    let regex = |pattern: &str| {
        Regex::new(pattern).map_err(crate::validation_err!("Invalid regex pattern: {}"))
    };
    // On its own first, since `a)(b` would be well-formed inside the group below.
    let own = format!("{flags}{pattern}");
    regex(&own)?;
    // In verbose mode a comment at the end of the pattern runs until the line feed.
    regex(&format!(r"\A(?:{own})\z")).or_else(|_| regex(&format!("\\A(?:{own}\n)\\z")))
}

/// The error for a grammar that this crate can't check
fn unsupported(grammar_type: &str) -> OpenAIError {
    OpenAIError::validation(format!(
        "Input can't be checked against a {grammar_type} grammar"
    ))
}

impl RegexValidator {
    /// Create a new regex validator.
    ///
    /// # Errors
    ///
    /// Returns an error if the pattern is empty or malformed, or a flag isn't one of `i`,
    /// `m`, `s`, `U`, `u` and `x`.
    pub fn new(pattern: String, flags: Option<Vec<String>>) -> Result<Self> {
        if pattern.trim().is_empty() {
            return Err(OpenAIError::validation("Regex pattern cannot be empty"));
        }

        let compiled = compile(&pattern, flags.as_deref().unwrap_or_default())?;
        Ok(Self {
            pattern,
            flags,
            compiled,
        })
    }

    /// Get the regex pattern
    #[must_use]
    pub fn pattern(&self) -> &str {
        &self.pattern
    }

    /// Get the regex flags
    #[must_use]
    pub const fn flags(&self) -> Option<&Vec<String>> {
        self.flags.as_ref()
    }
}

impl GrammarValidator for RegexValidator {
    fn validate(&self, input: &str) -> Result<bool> {
        Ok(self.compiled.is_match(input))
    }

    fn parse(&self, input: &str) -> Result<Value> {
        if !self.compiled.is_match(input) {
            return Err(OpenAIError::validation(
                "Input doesn't match the regex grammar",
            ));
        }
        Ok(serde_json::json!({
            "input": input,
            "pattern": self.pattern,
            "grammar_type": GRAMMAR_TYPE_REGEX,
            "flags": self.flags
        }))
    }

    fn grammar_type(&self) -> &'static str {
        GRAMMAR_TYPE_REGEX
    }
}

impl CfgValidator {
    /// Create a new CFG validator
    pub fn new(rules: HashMap<String, Vec<String>>, start_symbol: String) -> Result<Self> {
        if rules.is_empty() {
            return Err(OpenAIError::validation("CFG rules cannot be empty"));
        }

        if !rules.contains_key(&start_symbol) {
            return Err(OpenAIError::validation("Start symbol must exist in rules"));
        }

        Ok(Self {
            rules,
            start_symbol,
        })
    }

    /// Get the CFG rules
    #[must_use]
    pub const fn rules(&self) -> &HashMap<String, Vec<String>> {
        &self.rules
    }

    /// Get the start symbol
    #[must_use]
    pub fn start_symbol(&self) -> &str {
        &self.start_symbol
    }
}

impl GrammarValidator for CfgValidator {
    fn validate(&self, _input: &str) -> Result<bool> {
        Err(unsupported(GRAMMAR_TYPE_CFG))
    }

    fn parse(&self, input: &str) -> Result<Value> {
        Ok(serde_json::json!({
            "input": input,
            "start_symbol": self.start_symbol,
            "grammar_type": GRAMMAR_TYPE_CFG,
            "rules_count": self.rules.len(),
            "parsed": false
        }))
    }

    fn grammar_type(&self) -> &'static str {
        GRAMMAR_TYPE_CFG
    }
}

impl Default for CustomToolsApi {
    fn default() -> Self {
        Self::new()
    }
}

/// Builder for creating custom tools with fluent API
#[derive(Debug, Default)]
pub struct CustomToolBuilder {
    /// Tool name
    name: Option<String>,
    /// Tool description
    description: Option<String>,
    /// Grammar specification
    grammar: Option<Grammar>,
}

impl CustomToolBuilder {
    /// Create a new custom tool builder
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the tool name
    #[must_use]
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Set the tool description
    #[must_use]
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Add a Lark grammar
    #[must_use]
    pub fn lark_grammar(mut self, definition: impl Into<String>) -> Self {
        self.grammar = Some(Grammar::lark(definition));
        self
    }

    /// Add a regex grammar
    #[must_use]
    pub fn regex_grammar(mut self, pattern: impl Into<String>, flags: Option<Vec<String>>) -> Self {
        self.grammar = Some(Grammar::regex(pattern, flags));
        self
    }

    /// Build the custom tool
    pub fn build(self) -> Result<CustomTool> {
        let name = self
            .name
            .ok_or_else(|| OpenAIError::validation("Custom tool name is required"))?;

        let description = self
            .description
            .ok_or_else(|| OpenAIError::validation("Custom tool description is required"))?;

        let mut tool = CustomTool::new(name, description);
        if let Some(grammar) = self.grammar {
            tool.grammar = Some(grammar);
        }

        Ok(tool)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_custom_tools_api() {
        let mut api = CustomToolsApi::new();
        assert_eq!(api.tool_count(), 0);

        let tool = CustomTool::new("test_tool", "A test tool");
        api.register_tool(tool).unwrap();

        assert_eq!(api.tool_count(), 1);
        assert!(api.has_tool("test_tool"));
        assert!(!api.has_tool("nonexistent"));

        let retrieved = api.get_tool("test_tool").unwrap();
        assert_eq!(retrieved.name, "test_tool");
    }

    #[test]
    fn validators_follow_their_tools() {
        let mut api = CustomToolsApi::new();
        api.register_tool(CustomTool::new("n", "Number").with_regex_grammar(r"\d+", None))
            .unwrap();
        assert!(!api.clone().validate_input("n", "abc").unwrap());
        api.register_tool(CustomTool::new("n", "Anything")).unwrap();
        assert!(api.validate_input("n", "abc").unwrap());
        assert!(api.validate_input("other", "abc").is_err());
        assert_eq!(api.parse_input("n", "abc").unwrap(), "abc");
        assert!(api.parse_input("other", "abc").is_err());
    }

    #[test]
    fn test_lark_validator() {
        let validator = LarkValidator::new("start: word+".to_string()).unwrap();
        assert_eq!(validator.grammar_type(), "lark");
        let error = validator.validate("test input").unwrap_err();
        assert!(error.to_string().contains("lark"), "{error}");

        let parsed = validator.parse("test").unwrap();
        assert_eq!(parsed["grammar_type"], "lark");
    }

    #[test]
    fn a_regex_grammar_covers_the_whole_input() {
        for (pattern, flags, accepted, refused) in [
            (r"\d+", "", "123", "12x"),
            (r"^\d+$", "", "123", "12x"),
            (r"^\d+$", "m", "123", "12\nx"),
            ("a|ab", "", "ab", "abc"),
            ("(?i)yes", "", "YES", "no"),
            ("yes", "i", "YES", "no"),
            (r"\d+ # digits", "x", "12", "12 "),
            (r"(?x) \d+ # digits", "", "12", "x"),
            ("a*", "", "", "b"),
        ] {
            let flags = Some(flags.chars().map(String::from).collect());
            let validator = RegexValidator::new(pattern.to_string(), flags).unwrap();
            assert!(validator.validate(accepted).unwrap(), "{pattern}");
            assert!(!validator.validate(refused).unwrap(), "{pattern}");
        }
        let validator = RegexValidator::new(r"\d+".to_string(), None).unwrap();
        assert_eq!(validator.parse("123").unwrap()["grammar_type"], "regex");
        assert!(validator.parse("12x").is_err());
    }

    #[test]
    fn a_malformed_pattern_or_flag_is_an_error() {
        for (pattern, flag) in [("a)(b", "i"), ("(?=a)", "i"), ("a", "g")] {
            let validator = RegexValidator::new(pattern.to_string(), Some(vec![flag.to_string()]));
            assert!(validator.is_err(), "{pattern} {flag}");
        }
    }

    #[test]
    fn test_cfg_validator() {
        let mut rules = HashMap::new();
        rules.insert("S".to_string(), vec!["A B".to_string()]);
        rules.insert("A".to_string(), vec!["a".to_string()]);
        rules.insert("B".to_string(), vec!["b".to_string()]);

        let validator = CfgValidator::new(rules, "S".to_string()).unwrap();
        assert_eq!(validator.grammar_type(), "cfg");
        assert!(validator.validate("a b").is_err());
        assert_eq!(validator.parse("a b").unwrap()["parsed"], false);
    }

    #[test]
    fn test_custom_tool_builder() {
        let tool = CustomToolBuilder::new()
            .name("parser")
            .description("Parse structured text")
            .lark_grammar("start: word+\nword: /\\w+/")
            .build()
            .unwrap();

        assert_eq!(tool.name, "parser");
        assert_eq!(tool.description, "Parse structured text");
        assert!(tool.grammar.is_some());
    }

    #[test]
    fn test_builder_validation() {
        let result = CustomToolBuilder::new().description("Missing name").build();

        assert!(result.is_err());
    }

    #[test]
    fn test_empty_grammar_validation() {
        let result = LarkValidator::new("".to_string());
        assert!(result.is_err());

        let result = RegexValidator::new("".to_string(), None);
        assert!(result.is_err());
    }
}
