//! Vector stores, files, batches, uploads, models, moderations and embeddings
//! against a mock server, with the requests and replies of OpenAI's API description

#![allow(clippy::pedantic, clippy::nursery)]

use serde_json::{Value, json};
use std::sync::LazyLock;

mod batch;
mod files;
mod helpers;
mod incomplete;
mod models;
mod moderations;
mod vector_stores;
#[path = "../support/wire.rs"]
mod wire;
use wire::{check, serve, verify};

/// Sample replies, one for each operation
static REPLIES: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../fixtures/openai_data_replies.json")).unwrap()
});

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_string()).collect()
}
