//! # Model Enumerations
//!
//! Enumerations for categorizing models and their capabilities.

/// Types of completions a model supports
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum CompletionType {
    /// Text completion (legacy)
    Text,
    /// Chat completion
    Chat,
    /// Code completion
    Code,
    /// Image generation
    Image,
    /// Audio processing (speech-to-text, text-to-speech)
    Audio,
    /// Embeddings
    Embeddings,
    /// Moderation
    Moderation,
    /// Video generation
    Video,
}

/// Model family categorization
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ModelFamily {
    /// GPT-6 series models
    GPT6,
    /// GPT-5 series models
    GPT5,
    /// o-series reasoning models, such as o3
    OSeries,
    /// GPT-4 series models
    GPT4,
    /// GPT-4 Turbo models
    GPT4Turbo,
    /// GPT-4o series models
    GPT4o,
    /// GPT-3.5 series models
    GPT35,
    /// DALL-E image generation models
    #[allow(clippy::upper_case_acronyms)]
    DALLE,
    /// GPT Image models
    GPTImage,
    /// Sora video generation models
    Sora,
    /// Realtime API models
    Realtime,
    /// Live API models
    Live,
    /// Speech-to-text models of the GPT series, such as `gpt-transcribe`
    Transcribe,
    /// Chat models that take and give audio, such as `gpt-audio-1.5`
    Audio,
    /// Whisper audio models
    Whisper,
    /// TTS (Text-to-Speech) models
    #[allow(clippy::upper_case_acronyms)]
    TTS,
    /// Embedding models
    Embeddings,
    /// Moderation models
    Moderation,
    /// Unknown or unclassified
    Unknown,
}

/// Model tier/quality classification
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub enum ModelTier {
    /// Legacy models (deprecated or older)
    Legacy,
    /// Standard quality models
    Standard,
    /// Premium/high-quality models
    Premium,
    /// Cutting-edge/experimental models
    Experimental,
}
