# EOS direct-call node library

[中文][doc:sdk.eos.library:zh] | [Hardware resources and command admission][doc:design.eos] > EOS direct-call node library

Application callers use the EOS direct-call library to run isolated node handlers. The caller supplies the run context, and the handler validates inputs against its direct-call contract.

<a id="doc-sdk-eos-library-resource-map"></a>

## Shared resource map

EI and SDK clients read the following active map from `eos.toml`. Each path is relative to the EI prefix. The reader rejects missing roots and duplicate logical resource paths. Source EI includes prepared EOS schemas for the canonical root. The saved graph and verified packages supply hardware, provider and Dispatcher settings.

```toml
share = ["../contract"]
```

<a id="isolated_library"></a><a id="isolated_library--isolated-eos-node-library"></a><a id="doc-sdk-eos-library-isolated-eos-node-library"></a>

## Isolated EOS node library

The EOS catalog includes six built-in types available through direct library calls. They appear in `catalog.direct_only_types`; the same IDs are absent from `identity.supported_node_types`, and normal graph setup rejects them with `isolated_node_graph_runtime_unavailable`. Each input is optional in the registered type and has declaration-only transport with no catalog route. Direct calls use the Rust library API exercised by fixture tests. The runtime owner does not expose a call route. These types do not appear in the current 9-node starter graph.

The direct caller supplies a trusted `run_id` to each handler. The three `IsolatedNode` handlers and the injected Stop handler also receive current monotonic time in nanoseconds; neither value is a graph setting. The Rust handlers validate values against their exact registered JSON v1 data types. An invalid call returns a bounded error and emits no output. A stopped instance rejects input. `read` returns the last typed output without invoking hardware where that method exists.

The three `IsolatedNode` handlers expose `health_at`, which reports `degraded` with `sample_stale` when their last source time is more than one second old; the Stop, recorder, and manifest handlers expose `health` without this freshness check. `stop` confirms quiescence for local, non-actuating handlers; the emergency latch stays with the injected EOS Stop service.

All settings reject unknown keys. `frame_id` is 1–128 ASCII letters, digits, underscore, hyphen, or dot.

The three `IsolatedNode` handlers reject a different frame, future source time, or age above one second; the Stop handler checks source-time freshness but no frame. Recorder and manifest inputs check run and payload semantics without caller-time freshness. Sensor nodes also reject non-increasing source time; joint inputs require `sample.clock:monotonic`. The joint handler rejects different joint-name, position and velocity vector lengths. These handlers interpret caller-supplied samples; they do not attest that a sample came from measured hardware.

### Data payloads

The direct-only physical feature, safety, recorder, and exporter descriptors use `version:0.2`, `media_type:application/json`, `codec:json_v1`, and a 16,384-byte payload bound. Unknown fields reject.

See the individual node contracts for settings and payload details: [mock camera][doc:node.eos-hardware.mock], [physical features][doc:node.eos-perception.physical], [device safety][doc:node.eos-safety.device], [episode recorder][doc:node.eos-evidence.episode], and [manifest exporter][doc:node.eos-dataset.export].

<a id="isolated_library--verification"></a>

### Verification

Direct-call qualification covers payload validation, unavailable dependencies, source freshness, storage failure and Stop. Reproduce the relevant checks using the [EOS development checks][doc:contributing.verify-the-changed-boundary]; complete command output stays in ignored `data/test/`.

<a id="direct-only-physical-features"></a>

[Physical features][doc:node.eos-perception.physical]

<a id="direct-only-device-safety"></a>

[Device guard and emergency Stop][doc:node.eos-safety.device]

<a id="direct-only-episode-recorder"></a>

[Episode recorder][doc:node.eos-evidence.episode]

<a id="direct-only-manifest-export"></a>

[Dataset manifest exporter][doc:node.eos-dataset.export]

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../../contributing.md#doc-contributing-verify-the-changed-boundary>
[doc:design.eos]: <../eos.md>
[doc:node.eos-dataset.export]: <../../node/eos/dataset/export.md>
[doc:node.eos-evidence.episode]: <../../node/eos/evidence/episode.md>
[doc:node.eos-hardware.mock]: <../../node/eos/hardware/mock.md>
[doc:node.eos-perception.physical]: <../../node/eos/perception/physical.md>
[doc:node.eos-safety.device]: <../../node/eos/safety/device.md>
[doc:sdk.eos.library:zh]: <../../../../docs_cn/specs/core/eos/library_cn.md>
<!-- doc-links:end -->
