<a id="eos-inference-providers"></a>

# Inference requests and cancellation

[中文][doc:design.eos.providers:zh] | [Hardware resources and command admission][doc:design.eos] > Inference requests and cancellation

[Inference nodes][doc:nodes.eos.inference]

When a graph selects an EOS inference node, provider infrastructure connects it to the configured model server. The infrastructure owns connection settings and bounded transport. The [inference node contracts][doc:nodes.eos.inference] own request construction, capability-specific validation, interpretation, and result provenance. Reachability alone adds no nodes to the catalog.

<a id="providers"></a>

Private provider connection settings and canonical HTTP calls are defined by the [SDK configuration][doc:sdk.eos.local-configuration].

## Bounds, health and Stop

Requests and responses are bounded to 1 MiB. Each node selects a deadline from 1 to 1000 ms, and one graph input shares an overall 1000 ms inference budget across its inference calls. An unavailable endpoint, unsuccessful HTTP status, timeout, oversized response or malformed JSON fails the call with a bounded diagnostic. Domain schemas and semantic checks belong to the node. No raw media, text, provider response or token is written to diagnostics.

Health describes the node/worker lifecycle. A failed call returns a bounded error and remains eligible for a later sample; this implementation does not claim an independent provider readiness probe. Setup acceptance does not prove server health. The owner retains lifecycle and Stop control; provider work is bounded and no completed result from an ended run may be published. EOS supervises its direct worker; the remote provider process is outside EOS supervision.

## Supported transport and extension boundary

HTTP(S) buffered JSON inference is implemented. WebSocket/gRPC transport, incremental streaming, automatic ArcFace scheduling, vendor adapters, file-reading VLM helpers and targeted posture/grasp algorithms remain unimplemented. The retained private protobuf in `contract/proto/external/models/model_provider.proto` is a future adapter contract and does not advertise an executable service. Capability schemas remain under `contract/schemas/models/`; owning node pages link to the schemas they actually use.

Add another transport behind the same bounded provider interface and qualify cancellation, response bounds and failure behavior before advertising it. Add a new algorithm through a node definition and factory, with typed graph ports and schema tests; do not add algorithm dispatch or data transformation to this transport module.

<!-- doc-links:start -->
[doc:design.eos]: <../eos.md>
[doc:design.eos.providers:zh]: <../../../../docs_cn/specs/core/eos/providers_cn.md>
[doc:nodes.eos.inference]: <../../node/eos/inference.md>
[doc:sdk.eos.local-configuration]: <node-sdk.md#doc-sdk-eos-local-configuration>
<!-- doc-links:end -->
