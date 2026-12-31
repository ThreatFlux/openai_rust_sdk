# Test Data

This directory contains sample JSONL files for the optional YARA-X Batch API case study, and
the JSON fixtures of the wire format tests.

## Files

### `yara_x_questions.jsonl`
A comprehensive batch request file containing 10 questions about yara-x:
- Basic differences between YARA and yara-x
- Syntax and performance improvements
- Module and integration capabilities
- Advanced features like regex, string matching, and conditions
- Best practices for rule creation and metadata

### `simple_batch.jsonl`
A minimal batch request file with 3 simple questions, useful for testing and demonstration.

### `wire_shapes.json`
Samples of request and response objects, derived from OpenAI's OpenAPI description 2.3.0 and
read by `tests/wire_shapes_test.rs` and `tests/agents_api_test.rs`. The values are made up.

### `tools_wire.json`
Every tool of the API's `Tool` union, read by `tests/tools_wire_test.rs`.

### `realtime_server_events.json`
Sample Realtime server events, read by the unit tests of `src/models/realtime`.

## Usage

The JSONL files show the input format and name `gpt-6-luna`. To run a batch with another model,
generate a file for it:

```bash
# Write batch-input/basic_batch_jobs.jsonl
cargo run --features yara -- generate-batch \
  --output-dir batch-input --suite basic --model "$OPENAI_MODEL"

# Upload the file
curl -X POST https://api.openai.com/v1/files \
  -H "Authorization: Bearer $OPENAI_API_KEY" \
  -F purpose="batch" \
  -F file="@batch-input/basic_batch_jobs.jsonl"

# Create a batch job
curl -X POST https://api.openai.com/v1/batches \
  -H "Authorization: Bearer $OPENAI_API_KEY" \
  -H "Content-Type: application/json" \
  -d '{
    "input_file_id": "file-abc123",
    "endpoint": "/v1/chat/completions",
    "completion_window": "24h"
  }'
```

## File Format

Each line in the JSONL files represents a single request with:
- `custom_id`: Unique identifier for the request
- `method`: HTTP method (always "POST" for chat completions)
- `url`: API endpoint ("/v1/chat/completions")
- `body`: Request body containing model, messages, and parameters

## Expected Response Format

When the batch completes, responses will be in JSONL format with:
- `custom_id`: Matching the request identifier
- `response`: Contains status_code, request_id, and response body
- `error`: Set if the request didn't run, for example because the batch expired

`error` is null for a request that ran, also when the API refused it. So a line is
a success only if `error` is null, `response.status_code` is 200 and the body has no
`error`. The answer itself can still be cut off or refused: check its `finish_reason`
and `refusal`.
