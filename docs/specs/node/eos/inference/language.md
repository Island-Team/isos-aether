# Language inference nodes

<a id="inferencelanguage-group"></a>

`eos.inference.language.vlm@v0.2` calls capability `vision.vlm`. Its `request` input is `inference_vlm_request@v0.2` and `result` output is `inference_vlm_result@v0.2`, wrapped by the [shared contract][doc:nodes.eos.inference.envelope]. The language group supports text and explicitly supplied image context. It does not capture a camera, read an asset URI, invoke a skill, or command hardware.

Canonical fields and nested schemas: [request](../../../../../contract/schemas/models/vlm_request.v1.json) and [response](../../../../../contract/schemas/models/vlm_response.v1.json).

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

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Run vision, audio and language inference in EOS][doc:nodes.eos.inference]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/node/eos/inference</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Audio inference nodes](audio.md)
  - [Vision inference nodes](vision.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:nodes.eos.inference]: <../inference.md>
[doc:nodes.eos.inference.envelope]: <../inference.md#doc-nodes-eos-inference-envelope>
[doc:project]: <../../../../../README.md>
<!-- doc-links:end -->
