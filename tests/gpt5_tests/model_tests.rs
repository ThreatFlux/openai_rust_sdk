//! GPT-5 model tests

use openai_rust_sdk::models::gpt5::models;

#[cfg(test)]
mod gpt5_models_tests {
    use super::*;

    #[test]
    fn test_gpt5_model_constants() {
        assert_eq!(models::GPT_6_2_SOL, "gpt-6.2-sol");
        assert_eq!(models::GPT_6_1_TERRA, "gpt-6.1-terra");
        assert_eq!(models::GPT_6_LUNA, "gpt-6-luna");
    }

    #[test]
    fn test_model_names_are_valid() {
        let model_names = vec![
            models::GPT_6_2_SOL,
            models::GPT_6_1_TERRA,
            models::GPT_6_LUNA,
        ];

        for model in model_names {
            assert!(!model.is_empty());
            assert!(model.starts_with("gpt-6"));
        }
    }
}
