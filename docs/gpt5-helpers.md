# GPT-5 and GPT-6 helpers

`GPT5Api`, `GPT5RequestBuilder`, and `GPT5ModelSelector` are convenience helpers for OpenAI's
reasoning models. Despite the name, they default to the GPT-6 family. The original `gpt-5`,
`gpt-5-mini`, and `gpt-5-nano` models shut down on December 11, 2026.

`GPT5Api` sends `POST /v1/responses`, so reasoning effort, verbosity, tools, tool choice, and
`previous_response_id` all reach the API. For options beyond these, use `CreateResponseRequest`
with `ResponsesApiV2`.

## Model constants

| Constant in `models::gpt5::models` | Model | Use it for |
| --- | --- | --- |
| `GPT_6_3_ASTRA` | `gpt-6.3-astra` | The most demanding work |
| `GPT_6_2_SOL` | `gpt-6.2-sol` | Complex work at a lower cost; the default |
| `GPT_6_1_TERRA` | `gpt-6.1-terra` | Balanced work, visual reasoning, and writing |
| `GPT_6_LUNA` | `gpt-6-luna` | Focused, high-volume tasks |

Constants for retired models remain, marked `#[deprecated]` with the shutdown date and the
replacement that OpenAI recommends. `GPT5ModelSelector::migration_from("gpt-4.1")` returns the same
replacement at run time.

## Limits of the GPT-6 family

- `minimal` reasoning effort is not accepted. `GPT5Api` sends `low` in its place.
- `none` is accepted only by some models, such as GPT-6 Luna and GPT-6.1 Terra.
- `temperature` and `top_p` are accepted only when the effort is `none`.
- Several GPT-6 models refuse function tools in Chat Completions. Use the Responses API for tools.

Check the [model pages](https://developers.openai.com/api/docs/models) before you rely on a limit,
because they change between models.

## Example

```rust,no_run
use openai_rust_sdk::api::gpt5::{GPT5Api, GPT5RequestBuilder};

# async fn example() -> openai_rust_sdk::Result<()> {
let api = GPT5Api::new("your-api-key".to_owned())?;

let request = GPT5RequestBuilder::new()
    .gpt6_luna()
    .input("Summarize the ownership rules in Rust.")
    .low_reasoning()
    .low_verbosity()
    .build()?;
let response = api.create_response(&request).await?;
println!("{}", response.output_text());
# Ok(())
# }
```

The answer can be cut off or refused. `response.is_incomplete()` tells the former, and
the `refusal` of the choice's message the latter.

See [`examples/gpt5_features.rs`](../examples/gpt5_features.rs) for the convenience methods.
