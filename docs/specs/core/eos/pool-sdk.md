# EOS pool resources and export nodes

[中文][doc:sdk.eos.pools:zh] · [EOS nodes][doc:nodes.eos] · [Core storage and leases][doc:design.eos.pools] · [Saved graph][doc:sdk.node]

EOS pools are run-scoped typed resources. Internal EOS nodes receive resource bindings from their host; a reader node or subscription edge is unnecessary. The `pool` node layer supplies explicit typed export outputs when another node transport or core needs a sample. Pools never carry actuator command authority. The source node owns capture and processing; core owns admission, immutable storage, lifetime and access.

Private read samples expose the [publication origin][doc:interfaces.server.eos.pool-origin] alongside the destination pool cursor.

## Declaration and ownership

Saved graph `0.2.1` accepts optional `pools` and `pool_budget_bytes` inside an `eos_instances` entry. These fields survive editing and Apply; EOS receives only its own pools, with producer paths projected to owner-local paths. Other cores cannot author EOS `resources` access. The graph revision includes these declarations. No runtime pool creation or schema replacement is admitted.

Each pool key is a canonical identifier up to 48 characters. A pool selects exactly one producer node/output and one registered type. Several pools may reference a source with different admitted retention policies; each logical capacity reservation remains charged even when compatible publications share immutable physical storage. Several sensors do not overwrite one global vision or point-cloud resource.

| Pool field | Type / unit | Validation and absence/default |
| --- | --- | --- |
| `kind` | enum / — | Required `status`, `vision`, `point_cloud` or `custom`. |
| `source_node` | string / node identity | Required existing producer in the same EOS instance; five-part saved path, four-part owner projection. |
| `source_port` | string / port identity | Required declared output; command and opaque data classes reject. |
| `type_id` | string / exact type identity | Required exact registered output type. Vision uses `image_frame@v0.2`, status accepts registered observation/state types, point cloud uses `point_cloud@v0.2`. Custom types retain their exact registered schema. |
| `max_sample_bytes` | integer / bytes | Required positive encoded-payload bound within the configured EOS budget and platform allocation range. Non-image types cannot exceed their registered descriptor bound; `image_frame@v0.2` may explicitly exceed its 20 MiB recommendation. There is no fixed 64 MiB or resolution ceiling. |
| `capacity_bytes` | integer / bytes | Required positive, platform-safe storage reservation within the configured EOS budget; must cover compiled staging, latest, retained history and pinned-data allowances. |
| `max_age_ms` | integer / ms | 1–60000; default 1000. Maximum permitted receive age. A consumer can tighten it. |
| `require_source_age` | boolean / — | Default false. When true, unknown source measurement age rejects rather than being treated as fresh. Receive freshness alone never proves measurement freshness. |
| `history.max_samples` | integer / samples | 0–4096, default 0. Zero disables history. |
| `history.max_bytes` | integer / bytes | Default 0; enabled history must fit at least one maximum-sized sample and its configured count/byte/age caps. Charges reserved physical slots, even for smaller payloads; a history read byte limit counts delivered payload bytes. |
| `history.max_age_ms` | integer / ms | Default 0; enabled history requires a positive bound, at most 60000. |
| `pool_budget_bytes` | integer / bytes | EOS-instance field, positive and within the platform allocation range; default 1 GiB. The complete compiled plan must fit this configured ceiling, including explicit and compatibility storage, canonical caches, copies, bookkeeping and bounded owner reply workspaces. No fixed 1 GiB maximum is imposed; checked arithmetic rejects overflow. |

For images, the canonical source/writer/export bound is the maximum of the default recommendation and admitted pool/source-observation requirements along that pass-through path. A smaller destination pool still enforces its own sample bound independently. Larger frames require sufficient reader borrow/copy grants as well as pool capacity; merely increasing total memory does not increase every grant. The node card exposes sample bytes, pool capacity and total EOS budget and warns above the recommendation. Apply and Run enforce the compiled total rather than treating the warning as permission to allocate without a bound.

Types and codecs are selected from the verified registry. Custom pools currently qualify strict `json_v1` / `application/json` descriptors with bounded payloads, object schemas, required fields and rejection of unknown fields. A descriptor does not itself provide a sensor or processing implementation. Binary custom codecs and GPU memory require separate qualification.

## Node resource bindings

An EOS node may declare `resources` beside its ordinary `inputs` and `settings`. Each resource name selects an admitted pool and must match an exact resource requirement or compatible typed input. It cannot simultaneously have a graph input of the same name. Source publication runs independently of consumers and reads never trigger capture.

Automatic history scheduling is qualified for pool export nodes with legacy JSON sources. Image exports whose source ancestry includes ABI3 binary media, including pass-through writers and exports, support only latest/newer; Apply rejects their automatic history selection. Scalar inference and native input callbacks support latest/newer scheduling and reject authored automatic history at Apply; private bounded history inspection remains available through the same resource grant.

The four vision inference nodes have an optional `frame` resource requirement. When they have no authored `frame` edge or explicit resource, Apply binds exactly one compatible declared image pool automatically. Multiple candidates reject as ambiguous. No declared pool preserves the existing request/edge-driven behavior. `pool` export nodes require a `data` resource; custom typed export contributions use the same rule.

| Binding field | Type / unit | Validation and absence/default |
| --- | --- | --- |
| `pool` | string / local pool identity | Required pool in this EOS instance. |
| `access` | enum / — | `auto` (default), `borrow` or `copy`. Unsupported explicit borrowing rejects before execution. Auto reports/uses the host-supported mode; current native/JSON inference callbacks use copies. |
| `selection` | enum / — | `latest` (default), `newer` or `history` automatic scheduling policy; history requires retained history. Explicit private reads can use all three methods within the same resource grant and bounds. |
| `max_age_ms` | integer / ms | Positive, no greater than pool policy; default 1000. Automatic bindings tighten to the source policy. |
| `lease_ms` | integer / ms | 1–60000, default 100; maximum borrow lifetime, independent of task duration or sample age. |
| `release_grace_ms` | integer / ms | 0–60000, default 100; cancellation grace before supervised recovery escalation. |
| `timeout_ms` | integer / ms | 0–60000, default 0; finite waiting allowance, not a promise to meet a hard real-time schedule. |
| `max_handles` | integer / handles | 1–64, default 1; admitted borrow-handle allowance. |
| `max_borrowed_bytes` | integer / bytes | Default 24 MiB; resource borrowing reservation, at least the selected sample maximum. Automatic bindings are sized from the source. |
| `max_copy_bytes` | integer / bytes | Default 24 MiB; destination/copy reservation, including admitted host processing requirements. |
| `max_copy_handles` | integer / handles | 1–4096, default 1; limits retained owned copies independently of their byte total. History batches require sufficient handles and bytes. |
| `max_tasks` | integer / tasks | 1–64, default 1; bounded active work allowance. |
| `max_waiters` | integer / waiters | 0–64, default 1; bounded asynchronous wait registrations. |
| `max_rate_hz` | number / Hz | Optional positive finite processing/export cap, at most 1000; absence adds no consumer cap. It does not change source capture frequency. |

For a node with several bindings, byte, handle and waiter reservations combine into its node-level allowance; task count, lease duration and release grace use the strictest binding. Selection, rate and freshness still apply to the selected resource. This gives one bounded execution budget for the node, not independent unlimited worker budgets per binding.

Apply resolves identities, compatible types, grants, resource dependencies and cycles, access support, source age policy and complete resource budgets. A missing producer, ambiguous source, wrong type, unsupported borrow or insufficient reservation rejects Apply rather than becoming a runtime surprise. Run recompiles the same plan from the exact applied bytes.

## General pool writer

`eos.pool.ingest.writer@v0.2` has one graph-connected `data` input and a same-typed `data` output. Apply derives the complete descriptor from exactly one registered in-process image, observation, state or event source in the same EOS instance. Commands, opaque data, ambiguous inputs and cycles reject. Settings are empty; there is no hardware selector or writer-side read resource. A destination pool selects the writer output through its ordinary `source_node`/`source_port` declaration. Pool kind and exact type admission still apply. The existing arm status export keeps its exact type.

The host executes the writer without a library or per-node process, retains source timestamps and original receive age, and invalidates downstream pools on source failure. Direct API injection into the writer rejects. The cursor identifies the configured writer and its pool epoch, not a separately exposed original-hardware epoch. See [built-in behavior][doc:nodes.eos.pool] and [runtime limits][doc:design.eos.pools].

## Export nodes

| Type ID | Required resource | Output | Execution |
| --- | --- | --- | --- |
| `eos.pool.vision.export@v0.2` | `data`: `image_frame@v0.2` | `data`: same image type, image class | Built-in host export. |
| `eos.pool.status.export@v0.2` | `data`: `arm_monitor_state@v0.2` | `data`: same arm type, observation class | Built-in host export. |
| `eos.pool.point_cloud.export@v0.2` | `data`: `point_cloud@v0.2` | `data`: same cloud type, observation class | Built-in host export. |

Saved placement is `eos/<instance>/pool/<kind>/<id>`. Built-in export nodes have no settings and no graph inputs. Their output is an in-process event with the exact EOS type contract/version `0.2`; a compatible declared egress/bridge is still needed for another core. A typed export is not a generic unauthenticated HTTP pool endpoint. Only declared outputs and admitted transport routes are available. Existing `camera_flow` and `hardware.status.pool` identities remain compatible. The starter-specific IsOS arm monitor continues to use `hardware.status.pool`; its endpoint is not a generic status-export monitor. New status exports serve compatible admitted typed graph routes.

A verified package may contribute `eos.pool.custom.<name>@v0.2` with `implementation` equal to `{"kind":"host_pool","interface":"pool_export","version":"1"}`. It must be an internal software node with no settings, inputs, bridge, library or ABI and exactly one `data` output of an admitted non-command type. EOS executes the generic host export; the package supplies the exact schema/descriptor, not arbitrary code in the broker. Unsupported marker combinations reject. The selected package pin and contribution remain verified by the normal package contract.

Borrowing and copying do not change output semantics. Sample fields remain the producer's domain payload; run/source/epoch metadata belongs to the host envelope. Relaying data does not perform conversion, filtering, coordinate transforms or inference.

## Point-cloud payload

See the [shared point-cloud type][doc:types.hardware] for exact fields and bounds.

## Lifetime and failure

Selection supports latest, cursor-based newer data and bounded history. The [read API returns an opaque cursor][doc:interfaces.server.eos.pool-origin] bound to the pool, broker generation, producer epoch, and publication sequence. Gaps are explicit; source restart never silently continues an old cursor. Pool contents are volatile and do not provide a lossless event journal.

Qualified short host operations can borrow immutable samples. Long operations and current native ABI callbacks receive owned copies. Automatic history reads use copies by default; an explicit qualified `borrow` retains the entire bounded batch, requiring enough handles and bytes for every sample. Private history inspection always copies. A held borrow cannot be overwritten or reclaimed on expiry alone. Expiry disables new acquisition, cancels/fences work and triggers bounded supervised recovery where supported; retained mappings remain charged until actual release/teardown proof. Core ownership and enforcement are detailed in [pool design][doc:design.eos.pools].

Stale, invalid, unavailable, cancelled, timed-out, source-changed and exhausted acquisitions emit no fabricated data. Stop cancels waits, seals publication and rejects late task results. Pool health and read access cannot admit commands or clear emergency inhibition.

## Export to EI

Apply admits pool-export routes to EI only when the bound source pool declares `max_sample_bytes` at most 32768 bytes. This leaves room for identities, paths and request fields within EI's existing 64 KiB input transport. The limit applies to every data kind; small image samples remain eligible, while larger images use the Vision transfer route.

Cross-EI exports support `latest` and `newer` selection. The owner forwards the latest available export value through one bounded shared IO slot; intermediate values may be dropped, and delivery is not exactly once. Automatic `history` export routes to EI reject at Apply until bounded history drainage across that transport is qualified. EOS-local history exports and bounded private history reads remain supported.

<a id="doc-sdk-eos-pools-binary-image-resources"></a>

## Binary image resources

EOS native `isos_node_v3` image producers and consumers use the [binary media ABI][doc:sdk.native.binary-media-abi-v3]. The registered image type remains `image_frame@v0.2`; the private in-process carrier separates bounded JSON metadata from raw image bytes. Pool sample/output limits cover the entire encoded host packet, including its header and metadata. Keep headroom above width × height × 3 for RGB8; a raw-byte count alone is insufficient. This adds no generic binary custom codec, GPU handle or remote transport.

Unqualified native consumers use `copy` access. Each v3 node executes one callback at a time, retains at most one active input and one bounded completion, and acquires a newer generation only when idle. Latest/newer delivery can skip intermediate generations; a slow consumer does not impose its callback duration on another v3 consumer. Source frequency and consumer `max_rate_hz` remain separate. Existing v1/v2 callbacks retain their execution behavior.

Private copy storage may retain one released allocation per node for reuse. Active copies plus cached capacity stay within the existing node copy grant; cached capacity is evicted before another reservation would exceed that grant. The broker reports `copy_buffer_allocations`, `reused_copy_buffers` and `cached_copy_bytes` alongside active `copy_bytes`. An unchanged cursor rejects before copying. Native plugins still receive a private copy and may not retain callback pointers.

JSON consumers and private snapshots materialize the registered base64 payload at the compatibility boundary, and need additional copy/workspace allowance. A JSON producer can feed a v3 consumer through a copied pool resource; conversion remains charged until callback completion. Automatic host compatibility grants reserve six times the admitted sample bound plus 64 KiB; explicit grants must cover their actual conversion and metadata work. Apply separately reserves 6 MiB per v3 lane for stack and bounded host metadata work; it does not account for arbitrary allocations made inside plugin code.

Stop closes pool publication and acquisition before closing lanes. A callback already running cannot be forcibly interrupted in-process. The host waits up to 100 ms for each lane to drain; an outstanding callback leaves Stop uncertain and its library loaded until callback return. Late output is discarded. Owner process supervision remains responsible for terminal worker cleanup.

## Combined status interface

Use [`eos.interface.egress.status_snapshot@v0.2`][doc:nodes.eos.interface.statussnapshot-combined-robot-status] to expose several status resources as one bounded `robot_snapshot@v0.1` output. Core combines exact heterogeneous payloads, keeps each source cursor and clock, and records unavailable members rather than manufacturing values. Warm-up membership/deadline and per-resource freshness are explicit. The interface reserves an additional 192 KiB workspace and one copy handle in the compiled pool budget; reads release all short source handles before returning. This is a latest-value vector, not a synchronized batch guarantee. `joint_channels@v0.1` carries measured prismatic (`m`) and revolute (`rad`) channels without assigning a gripper role to torso or head joints.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Hardware resources and command admission][doc:design.eos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/core/eos</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [EOS hardware adapters](adapters.md)
  - [Command admission and dispatch](dispatcher.md)
  - [Gateway transport and request isolation](gateway.md)
  - [Hardware worker readiness and shutdown](hardware-runtime.md)
  - [Hardware adapter selection and sampling](hardware.md)
  - [EOS direct-call node library](library.md)
  - [Hardware node discovery and construction](node-host.md)
  - [EOS node and skill SDK](node-sdk.md)
  - [Observation storage, leases and freshness](pools.md)
  - [Inference requests and cancellation](providers.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.eos]: <../eos.md>
[doc:design.eos.pools]: <pools.md>
[doc:interfaces.server.eos.pool-origin]: <../../../api/server/eos.md#doc-interfaces-server-eos-pool-origin>
[doc:nodes.eos]: <../../node/eos.md>
[doc:nodes.eos.interface.statussnapshot-combined-robot-status]: <../../node/eos/interface/egress.md#doc-nodes-eos-interface-statussnapshot-combined-robot-status>
[doc:nodes.eos.pool]: <../../node/eos/pool.md>
[doc:project]: <../../../../README.md>
[doc:sdk.eos.pools:zh]: <../../../../docs_cn/specs/core/eos/pool-sdk_cn.md>
[doc:sdk.native.binary-media-abi-v3]: <../../../api/node/native.md#doc-sdk-native-binary-media-abi-v3>
[doc:sdk.node]: <../../../api/node.md>
[doc:types.hardware]: <../../../api/type/hardware.md>
<!-- doc-links:end -->
