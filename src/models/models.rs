//! # Models API
//!
//! Data structures for the OpenAI Models API that provides information about
//! available models, their capabilities, and permissions.
//!
//! This module has been restructured for better organization:
//! - `types` - Core model data structures
//! - `enums` - Model categorization enumerations  
//! - `implementations` - Method implementations for model types
//! - `classification` - Family, tier and capabilities by model ID
//! - `capability_builders` - What the models of each family can do
//! - `shutdowns` - Shutdown dates that OpenAI announced

#[path = "models_modular/mod.rs"]
mod models_module;

pub use models_module::*;
