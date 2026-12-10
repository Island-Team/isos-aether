<a id="ei-model-inference-runtime"></a>

**Runtime scope:** This page describes reusable domain mechanisms. The current graph owner and its explicit node composition are described in [runtime supervision][doc:design.ei.runtime.runtime]; the retired standalone Agent no longer starts these services automatically.

# Model clients and inference lifecycle

The implemented HTTP inference node is a small foundation under Cognition/model. System registers, validates and constructs it for one admitted run; the external llama.cpp service selects and owns model weights. The existing planner provider binding remains separate. The shared model manager factory remains explicitly unavailable.

[中文][doc:design.ei.cognition.model:zh] · [Node contract][doc:nodes.ei.cognition.model]

`node/cognition/model/infer.py` declares the graph node; `infer_types.py` owns its settings and `model.py` owns the group-shared request/control/result values. `node/cognition/model/infer_runtime.py` owns admission, retention and supervised worker lifetime. `node/cognition/model/infer_client.py` owns the synchronous llama.cpp request and response protocol. `core/cognition/model/client.py` retains the reusable asynchronous `VLMClient`, and `lib/http.py` owns bounded HTTP I/O. System's setup adapter publishes executable schemas and settings, and the owner factory binds emitted snapshots to the existing fenced node-input exchange. Both this node and the planner's asynchronous `VLMClient` now share the bounded HTTP foundation; cancellation interrupts and joins their local workers. See the [library SDK][doc:sdk.ei.library.foundation] for the transport interface and the [built-in SDK][doc:sdk.ei.authoring.compiled-definitions] for descriptor discovery and lazy construction.

Admission validates the complete request before starting HTTP, hashes its canonical JSON for retained-ID conflict checks, reserves one result record and starts one worker. A second new request fails busy while the thread is alive. There is no queue. The worker never enters owner graph routing: it only replaces its retained result under a lock. Request, poll and cancel input calls copy and emit a snapshot on the owner's thread. This keeps the single-threaded owner responsive and prevents background publication into a stopped graph. No automatic result-push or planner edge is claimed.

The worker connects to an IP literal with the configured connect timeout, then uses a monotonic whole-request deadline and a watchdog that shuts down the socket. The socket reference remains retained even when HTTP connection-close handling transfers it to the response reader. Stop uses the same interruption path and joins before confirming local quiescence. Cancellation cannot force the independently supervised model service to stop GPU work. The first cancellation/timeout cause wins; late successful replies cannot overwrite it.

Node settings expose request, image, HTTP response and result byte budgets, connection/request/Stop timeouts and retention. The node contract owns their defaults and protocol ceilings. By default, sixteen retained records bound result memory; their signatures preserve duplicate/conflict behavior only while retained. Unknown IDs reject. There is no durable journal, inference replay or model-side operation recovery. Errors carry bounded codes rather than server bodies, endpoint paths, prompts or provider reasoning.

Model replies must report the configured alias and one supported finish reason. Only the provider's final content is returned as answer text. Token-limit termination is incomplete even when some text exists. Thinking is requested through the model template; it does not establish a planner, evaluator or measured general reasoning capability. Shared compute scheduling, role arbitration and model loading remain planned.

Development checks and evidence commands belong to [contributing][doc:contributing.verify-the-changed-boundary]. The replay uses a real private owner socket and its real health worker, connects only to an explicitly selected external HTTP service, and exercises text, image, duplicate lookup, run fencing, cancellation and Stop. Unit/stub checks additionally cover malformed input, service failure, overflow, deadline and local quiescence.

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/core/ei</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [External discovery and observation admission](bridge.md)
  - [Context and prompt assembly](context.md)
  - [Decision: from Mission meaning to primitive execution](decision.md)
  - [EI library interfaces](library.md)
  - [Memory and recall](memory.md)
  - [Mission scheduling and lifecycle](mission-queue.md)
  - [Python node discovery and local routing](node-host.md)
  - [EI node authoring and discovery](node-sdk.md)
  - [EI Agent runtime supervision and recovery](supervision.md)
  - [EI worker and hosting interfaces](worker.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../../contributing.md#doc-contributing-verify-the-changed-boundary>
[doc:design.ei.cognition.model:zh]: <../../../../docs_cn/specs/core/ei/inference_cn.md>
[doc:design.ei.runtime.runtime]: <supervision.md>
[doc:nodes.ei.cognition.model]: <../../node/ei/cognition/model.md>
[doc:sdk.ei.authoring.compiled-definitions]: <node-sdk.md#doc-sdk-ei-authoring-compiled-definitions>
[doc:sdk.ei.library.foundation]: <library.md#doc-sdk-ei-library-foundation>
<!-- doc-links:end -->
