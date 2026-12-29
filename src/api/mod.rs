/// Common utilities for API clients
pub mod common;
/// Shared utilities to reduce code duplication across API clients
pub mod shared_utilities;

/// Endpoint helpers of the newer API clients
mod rest;

/// Agents API client (public beta)
pub mod agents;
/// Assistants API client (closed by OpenAI on 2026-08-26)
pub mod assistants;
/// Audio API for text-to-speech, transcription, and translation
pub mod audio;
/// Base HTTP client abstraction for all API clients
pub mod base;
/// Batch API implementation for asynchronous processing
pub mod batch;
/// Stored chat completions: list, read, update and delete
pub mod chat_completions;
/// ChatKit API client (beta)
pub mod chatkit;
/// Common API client trait and implementations
pub mod client;
/// Completions API client (legacy)
pub mod completions;
/// Container management API for Code Interpreter
pub mod containers;
/// Custom tools support
pub mod custom_tools;
/// Decisions API for classification and scoring questions
pub mod decisions;
/// Embeddings API for vector representations
pub mod embeddings;
/// Typed server-sent event streams
pub mod event_stream;
/// Files API for file upload, management, and retrieval
pub mod files;
/// Fine-tuning API client (self-serve jobs closed by OpenAI on 2026-12-15)
pub mod fine_tuning;
/// Function calling API implementation
pub mod functions;
/// Convenience client for GPT-5 and GPT-6 models
pub mod gpt5;
/// Images API for image generation and editing
pub mod images;
/// Checks shared by clients that send legacy requests to the Responses API
pub(crate) mod legacy_responses;
/// Live API for GPT-Live voice sessions and phone calls
pub mod live;
/// Models API for listing and retrieving model information
pub mod models;
/// Moderations API for content policy classification
pub mod moderations;
/// File parts and form fields for multipart uploads
pub mod multipart;
/// Waiting for background jobs
mod polling;
/// Realtime API: client secrets, calls and WebSocket sessions
pub mod realtime;
/// Realtime over WebRTC, and local audio helpers
pub mod realtime_audio;
/// Text to speech through a Realtime model
pub mod realtime_speech;
/// Response API implementation
pub mod responses;
/// Helper functions for responses API
mod responses_helpers;
/// Modern Responses API implementation for /v1/responses
pub mod responses_v2;
/// Responses API over a WebSocket, with steering and several lanes
pub mod responses_websocket;
/// Runs API client (closed by OpenAI on 2026-08-26)
pub mod runs;
/// Server-sent event framing
pub mod sse;
/// Streaming API implementation
pub mod streaming;
/// Helper functions for streaming API
mod streaming_helpers;
/// Threads API client (closed by OpenAI on 2026-08-26)
pub mod threads;
/// Vaults API client (public beta)
pub mod vaults;
/// Vector stores API for RAG and knowledge management
pub mod vector_stores;
/// JSON over WebSockets, on the crate's own HTTP client
pub mod websocket;

/// Administration API for managing users, invites, projects, and more
pub mod admin;
/// Content provenance API for images and audio
pub mod content_provenance;
/// Conversations API for conversation and item management
pub mod conversations;
/// Evals API client (closed by OpenAI on 2026-11-30)
pub mod evals;
/// Skills API for reusable skill management and versioning
pub mod skills;
/// Uploads API for multipart large file uploads
pub mod uploads;
/// Videos (Sora) API client (closed by OpenAI on 2026-09-24)
pub mod videos;

// Re-export specific items to avoid naming conflicts
#[allow(deprecated)]
pub use assistants::*;
// Audio exports - explicitly list to avoid conflict with threads::types
pub use audio::types as audio_types;
pub use audio::{client::AudioApi, speech, transcription, translation, utilities, voices};
pub use batch::{BatchApi, BatchReport, BatchStatus, YaraProcessor};
pub use containers::*;
pub use custom_tools::*;
pub use embeddings::*;
pub use files::*;
#[allow(deprecated)]
pub use fine_tuning::*;
// Functions exports - be explicit to avoid conflicts
pub use functions::{
    ConversationState, FunctionCallEvent, FunctionConfig, FunctionResponseResult, FunctionsApi,
};
pub use gpt5::*;
pub use images::*;
// Models exports - be explicit to avoid conflicts
pub use models::ModelsApi;
pub use moderations::ModerationsApi;
pub use realtime::RealtimeApi;
pub use realtime_audio::*;
pub use realtime_speech::RealtimeSpeech;
pub use responses::*;
pub use responses_v2::{
    BetaResponsesApi, DeleteResponseAck, ListResponsesParams as ResponsesListParams,
    ResponseInputItemList, ResponseList as ResponsesList, ResponsesApiV2,
};
pub use responses_websocket::ResponsesWebSocketApi;
#[allow(deprecated)]
pub use runs::*;
pub use streaming::{FunctionStream, ResponseStream, ResponseStreamExt, StreamingApi};
// Threads exports - explicitly list to avoid conflict with audio::types
pub use threads::types as thread_types;
#[allow(deprecated)]
pub use threads::{client::ThreadsApi, files as thread_files, messages, operations};
pub use vector_stores::*;

// New API clients
pub use admin::AdminApi;
pub use agents::AgentsApi;
pub use chat_completions::StoredChatCompletionsApi;
pub use chatkit::ChatKitApi;
pub use completions::CompletionsApi;
pub use content_provenance::ContentProvenanceApi;
pub use conversations::ConversationsApi;
pub use decisions::DecisionsApi;
#[allow(deprecated)]
pub use evals::EvalsApi;
pub use live::LiveApi;
pub use skills::SkillsApi;
pub use uploads::UploadsApi;
pub use vaults::VaultsApi;
#[allow(deprecated)]
pub use videos::VideosApi;
