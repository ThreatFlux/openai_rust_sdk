use crate::error::{OpenAIError, Result};
use crate::models::functions::{FunctionCall, FunctionCallOutput};
use crate::models::responses::ResponseRequest;

use super::client::{FunctionCallEvent, FunctionConfig, FunctionsApi};
use super::helpers::FunctionResponseResult;
use super::turns::{Turn, check_results};

impl FunctionsApi {
    /// Ask the model, letting it call functions.
    ///
    /// The GPT-6 family, GPT-5.4 and later, and models without Chat Completions, such as `o3-pro`
    /// and `gpt-5.3-codex`, call functions through `/v1/responses`. Chat Completions refuses
    /// functions for them or takes them only without reasoning. Other models use Chat Completions. The result is the same, apart from its raw `response`.
    ///
    /// Options are sent as given. Models refuse `temperature` and `top_p` while they reason,
    /// so leave these out, or turn reasoning off where the model allows it.
    ///
    /// # Errors
    ///
    /// `stream: true` is refused: use `StreamingApi` or `ResponsesApiV2::stream_response`. A
    /// response that failed or was cancelled is an error with the API's message.
    pub async fn create_function_response(
        &mut self,
        request: &ResponseRequest,
        config: &FunctionConfig,
    ) -> Result<FunctionResponseResult> {
        let (result, turn) = self.ask(request, config, None).await?;
        self.record(&result, turn);
        Ok(result)
    }

    /// Send the results of function calls and let the model go on.
    ///
    /// The conversation continues from the reply that made the calls: pass one result for each call
    /// of that reply, together. Anything else is an error, and nothing is sent. Model, tools and other options come from
    /// `original_request` and `config`; the input of `original_request` was sent before.
    ///
    /// This client and its clones remember the last 256 replies whose calls are unanswered. If two
    /// have calls with the same IDs, the results go to the newer one. Use
    /// [`submit_function_results_to`](Self::submit_function_results_to) for any other reply, such
    /// as one that ended early.
    /// Results for `/v1/responses` refer to the stored response, which needs an organization
    /// that lets OpenAI store responses.
    pub async fn submit_function_results(
        &mut self,
        results: Vec<FunctionCallOutput>,
        original_request: &ResponseRequest,
        config: &FunctionConfig,
    ) -> Result<FunctionResponseResult> {
        require_results(&results)?;
        let (key, turn) = self.turns.find(&results)?;
        self.answer((Some(key), turn), results, original_request, config)
            .await
    }

    /// Send the results of the calls in `reply`, which another client may have received.
    ///
    /// With a reply of Chat Completions, `original_request` must hold the whole conversation
    /// before that reply. As above, `results` has to answer every call of the reply. If this client
    /// or a clone remembers that very reply, its calls are no longer pending afterwards.
    pub async fn submit_function_results_to(
        &mut self,
        reply: &FunctionResponseResult,
        results: Vec<FunctionCallOutput>,
        original_request: &ResponseRequest,
        config: &FunctionConfig,
    ) -> Result<FunctionResponseResult> {
        require_results(&results)?;
        check_results(&results, &reply.function_calls)?;
        let turn = if reply.response.get("choices").is_some() {
            Turn::from_chat(self.chat_messages(original_request)?, &reply.response)
        } else {
            Turn::from_response(&reply.response)?
        };
        let key = self.turns.key_of(reply, &turn);
        self.answer((key, turn), results, original_request, config)
            .await
    }

    /// Continue a turn with the results of its calls. A remembered one has a key, by which it is
    /// forgotten then.
    async fn answer(
        &mut self,
        (key, turn): (Option<u64>, Turn),
        results: Vec<FunctionCallOutput>,
        request: &ResponseRequest,
        config: &FunctionConfig,
    ) -> Result<FunctionResponseResult> {
        let (result, next) = self.ask(request, config, Some((&turn, &results))).await?;

        if let Some(key) = key {
            self.turns.forget(key);
        }
        let timestamp = self.current_timestamp();
        let state = &mut self.conversation_state;
        for output in results {
            state.call_history.push(FunctionCallEvent::CallCompleted {
                timestamp,
                call_id: output.call_id.clone(),
                output: output.clone(),
            });
            state.completed_calls.insert(output.call_id.clone(), output);
        }
        self.record(&result, next);
        Ok(result)
    }

    /// Keep the calls of a reply until their results come. Those of an answer that ended early
    /// or isn't finished may be partial, so nobody should run them.
    fn record(&mut self, result: &FunctionResponseResult, turn: Turn) {
        if result.is_incomplete() {
            return;
        }
        if !result.function_calls.is_empty() {
            self.turns.remember(result, turn);
        }
        self.update_conversation_state(result);
    }

    /// The calls that wait for results, oldest first: those that this client or a clone received,
    /// and that [`submit_function_results`](Self::submit_function_results) can answer
    #[must_use]
    pub fn get_pending_calls(&self) -> Vec<FunctionCall> {
        self.turns.calls()
    }

    /// Check if any calls wait for results, for this client or a clone
    #[must_use]
    pub fn has_pending_calls(&self) -> bool {
        !self.turns.is_empty()
    }

    /// The calls and results that went through this client. A clone keeps its own list from then
    /// on.
    #[must_use]
    pub fn get_call_history(&self) -> &[FunctionCallEvent] {
        &self.conversation_state.call_history
    }

    /// Forget the history of this client, and the calls that wait for results. Its clones can't
    /// answer these any more either.
    pub fn clear_state(&mut self) {
        self.conversation_state = super::client::ConversationState::default();
        self.turns.clear();
    }
}

/// Refuse an empty list of results, which answers no call
fn require_results(results: &[FunctionCallOutput]) -> Result<()> {
    if results.is_empty() {
        return Err(OpenAIError::invalid_request("no function results to send"));
    }
    Ok(())
}
