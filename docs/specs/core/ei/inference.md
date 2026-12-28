<a id="ei-model-inference-runtime"></a>

# Model clients and inference lifecycle

[中文][doc:design.ei.cognition.model:zh] | [Context, inference and mission execution][doc:design.ei] > Model clients and inference lifecycle

Cognition’s HTTP inference node calls an external OpenAI-compatible service. System registers and validates the node, then constructs it for one admitted run. The external service selects and owns the model weights. The planner retains its separate provider binding, and the shared model manager factory remains unavailable.

**Runtime scope.** This page describes reusable domain mechanisms. The current graph owner and its explicit node composition are described in [runtime supervision][doc:design.ei.runtime.runtime]; the retired standalone Agent no longer starts these services automatically.

`node/cognition/model/openai.py` declares the graph node and its provider settings. The provider declarations share graph ports in `graph.py` and graph adapter behavior in `graph_runtime.py` and `graph_input.py`. `model.py` owns the group-shared request/control/result values. `node/cognition/model/infer/runtime.py` owns admission, retention and supervised worker lifetime. `node/cognition/model/infer/client.py` owns the synchronous OpenAI-compatible request and response protocol. `core/cognition/model/client.py` retains the reusable asynchronous `VLMClient`, and `lib/http.py` owns bounded HTTP I/O. System's setup adapter publishes executable schemas and settings, and the owner factory binds emitted snapshots to the existing fenced node-input exchange. Both this node and the planner's asynchronous `VLMClient` now share the bounded HTTP foundation; cancellation interrupts and joins their local workers. See the [library SDK][doc:sdk.ei.library.foundation] for the transport interface and the [built-in SDK][doc:sdk.ei.authoring.compiled-definitions] for descriptor discovery and lazy construction.

The graph adapter checks text and image bindings before HTTP. One worker runs a request at a time. While occupied, the adapter keeps only the newest waiting observation. The completion task reads the retained state and publishes the matching terminal result and metadata.

When enabled, the whole-call deadline uses a monotonic clock. The watchdog interrupts local HTTP by shutting down the socket. Stop interrupts and joins local workers but cannot force the provider to stop remote computation. Late replies cannot replace a cancellation or timeout.

The provider admits context length. The [model node][doc:nodes.ei.cognition.model] owns response limits, request admission, timeouts and cancellation. Errors carry bounded codes and omit server bodies, endpoint paths, prompts and provider reasoning.

The node publishes only final answer content as text. A token-limit finish produces an incomplete result even if partial text is available.

Development checks and evidence commands belong to [contributing][doc:contributing.verify-the-changed-boundary].

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../../contributing.md#doc-contributing-verify-the-changed-boundary>
[doc:design.ei]: <../ei.md>
[doc:design.ei.cognition.model:zh]: <../../../../docs_cn/specs/core/ei/inference_cn.md>
[doc:design.ei.runtime.runtime]: <supervision.md>
[doc:nodes.ei.cognition.model]: <../../node/ei/cognition/model.md>
[doc:sdk.ei.authoring.compiled-definitions]: <node-sdk.md#doc-sdk-ei-authoring-compiled-definitions>
[doc:sdk.ei.library.foundation]: <library.md#doc-sdk-ei-library-foundation>
<!-- doc-links:end -->
