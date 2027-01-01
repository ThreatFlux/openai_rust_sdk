//! Decodes a sample of every documented object of the newer APIs and checks that nothing
//! is lost: each field lands in a typed field, and each union in a named variant.
//!
//! `test_data/wire_shapes.json` was derived from OpenAI's OpenAPI description 2.3.0. Each
//! list holds one object with all fields per union variant, and one with only the required
//! fields.

#![allow(clippy::pedantic, clippy::nursery)]

use openai_rust_sdk::models::agents::*;
use openai_rust_sdk::models::chat_completions::StoredChatCompletion;
use openai_rust_sdk::models::chatkit::{
    ChatKitSession, ChatKitThread, ChatKitThreadItem, CreateChatKitSessionRequest,
};
use openai_rust_sdk::models::completions::{Completion, CompletionRequest};
use openai_rust_sdk::models::containers::{Container, ContainerConfig, ContainerFileMetadata};
use openai_rust_sdk::models::conversations::{Conversation, ConversationItem};
use openai_rust_sdk::models::decisions::{DecisionRequest, DecisionResponse};
use openai_rust_sdk::models::skills::{Skill, SkillDeleteResponse, SkillVersion};
use openai_rust_sdk::models::vaults::*;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::fmt::Debug;

/// Drop `null` and empty list fields, which decode to the same as absent ones
fn compact(value: &Value) -> Value {
    match value {
        Value::Object(map) => map
            .iter()
            .filter(|(_, value)| !value.is_null() && value.as_array().is_none_or(|v| !v.is_empty()))
            .map(|(key, value)| (key.clone(), compact(value)))
            .collect::<serde_json::Map<_, _>>()
            .into(),
        Value::Array(items) => items.iter().map(compact).collect(),
        other => other.clone(),
    }
}

/// Path and values of the first difference
fn difference(path: &str, left: &Value, right: &Value) -> Option<String> {
    match (left, right) {
        (Value::Object(a), Value::Object(b)) => a
            .keys()
            .chain(b.keys())
            .find_map(|key| difference(&format!("{path}.{key}"), &left[key], &right[key])),
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => a
            .iter()
            .zip(b)
            .enumerate()
            .find_map(|(at, (a, b))| difference(&format!("{path}[{at}]"), a, b)),
        _ => (left != right).then(|| format!("{path}: {left} became {right}")),
    }
}

fn samples(name: &str) -> Vec<Value> {
    let all: Value =
        serde_json::from_str(include_str!("../test_data/wire_shapes.json")).expect("fixture");
    all[name].as_array().expect(name).clone()
}

/// Check that decoding and encoding returns the sample. `open` types keep part of the object
/// as JSON on purpose, so only the round trip counts for them.
fn check<T: DeserializeOwned + Serialize + Debug>(name: &str, open: bool) {
    for sample in samples(name) {
        let typed: T = serde_json::from_value(sample.clone())
            .unwrap_or_else(|error| panic!("{name}: {error}\n{sample}"));
        let encoded = compact(&serde_json::to_value(&typed).unwrap());
        assert_eq!(difference(name, &compact(&sample), &encoded), None);
        let debug = format!("{typed:?}");
        for sign in ["Other(", "extra: {\""] {
            let at = debug.find(sign).filter(|_| !open);
            assert!(at.is_none(), "{name}: {}", &debug[at.unwrap_or(0)..]);
        }
    }
}

macro_rules! typed {
    ($test:ident: $($name:ident)+) => {
        #[test]
        fn $test() {
            $( check::<$name>(stringify!($name), false); )+
        }
    };
}

typed! { agents: Agent CreateAgentRequest }
typed! { agent_sessions: AgentSession CreateAgentSessionRequest SessionInputEvent SessionItem
Turn Subagent SessionArtifact OutcomeEvaluation SessionTrace }
typed! { agent_session_events: AgentSessionEvent }
typed! { agent_environments: AgentEnvironment CreateAgentEnvironmentRequest FileInput
EnvironmentFile EnvironmentTemplate CreateEnvironmentTemplateRequest }
typed! { agent_automations: Automation CreateAutomationRequest UpdateAutomationRequest
AutomationInvocation }
typed! { agent_stores: AgentStore AgentStoreRequest MemoryNote MemoryNoteMetadata
CreateMemoryNoteRequest UpdateMemoryNoteRequest }
typed! { vaults: Vault CreateVaultRequest VaultCredential CreateVaultCredentialRequest
RotateVaultCredentialRequest }
typed! { chatkit: ChatKitSession CreateChatKitSessionRequest ChatKitThread ChatKitThreadItem }
typed! { decisions: DecisionRequest DecisionResponse }
typed! { containers: Container ContainerConfig ContainerFileMetadata }
typed! { skills: Skill SkillVersion SkillDeleteResponse }
typed! { completions: Completion }

#[test]
fn open_objects_keep_their_untyped_fields() {
    check::<ConversationItem>("ConversationItem", true);
    check::<Conversation>("Conversation", true);
    check::<StoredChatCompletion>("StoredChatCompletion", true);
    check::<CompletionRequest>("CompletionRequest", true);
}
