# Language inference nodes

[中文][doc:node.eos-inference.language:zh] | [Run vision, audio and language inference in EOS][doc:nodes.eos.inference] > Language inference nodes

<a id="inferencelanguage-group"></a>

The language inference node `eos.inference.language.vlm@v0.2` sends text and explicitly supplied image context to the `vision.vlm` capability. Its `request` input carries `inference_vlm_request@v0.2`, and its `result` output carries `inference_vlm_result@v0.2` through the [shared contract][doc:nodes.eos.inference.envelope]. The caller supplies input data explicitly. Asset resolution, camera capture, skill invocation, and hardware commands fall outside this node’s scope.

Canonical fields and nested schemas: [request](../../../../../contract/foundation/schemas/models/vlm_request.v1.json) and [response](../../../../../contract/foundation/schemas/models/vlm_response.v1.json).

| Field | Type / unit | Purpose, validation and absence |
| --- | --- | --- |
| `request.messages` | array / conversation | Required 1–8 messages, each with role `system`, `user` or `assistant` and nonempty content up to 4096 characters. |
| `request.input` | object / encoded JPEG | Optional canonical `{data_b64,media_type:"image/jpeg"}`. Actual JPEG bytes are validated, and an image request requires a user message. Without input, the request is text-only. |
| `request.temperature` | number / — | Optional [0,2]; provider default when absent. |
| `request.max_tokens` | integer / tokens | Optional 1–128000; provider default when absent. |
| `request.reasoning` | boolean / — | Optional provider-neutral reasoning preference; no inference transport behavior is implied. |
| `request.stream` | boolean / — | Optional false; true rejects. |
| `result.text` | string / — | Required generated text according to the response schema. No provider-specific tool action is executed. |

The provider endpoint must accept this canonical JSON request directly. Gemma-specific conversion, targeted posture classification, and a `ReadVlmImage` helper are not implemented. A producer must supply its own bounded image and provenance. Invalid requests, provider failures and invalid responses produce no result; a model response never bypasses EI governance or EOS Dispatcher admission.

<!-- doc-links:start -->
[doc:node.eos-inference.language:zh]: <../../../../../docs_cn/specs/node/eos/inference/language_cn.md>
[doc:nodes.eos.inference]: <../inference.md>
[doc:nodes.eos.inference.envelope]: <../inference.md#doc-nodes-eos-inference-envelope>
<!-- doc-links:end -->
