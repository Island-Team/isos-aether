<a id="eos-runtime-design"></a>

# Hardware resources and command admission

[中文][doc:design.eos:zh] | [System architecture][doc:system.overview] > Hardware resources and command admission

Hardware adapters, typed pools, and the Dispatcher connect a running graph to devices and simulators. Embodied OS (EOS) owns these mechanisms in the `eos` node namespace. Adapters collect observations, pools retain samples for readers, and the Dispatcher checks commands before delivery to an actuator.

The [architecture][doc:system.overview.eos] defines EOS responsibilities; [first use][doc:eos.first-use] owns operation. Nodes own concrete ports, settings and availability; [node authoring][doc:sdk.eos] and the [hardware server application programming interface (API)][doc:interfaces.server.eos] own external contracts.

**Runtime.** EOS resolves package types and adapter bindings from the manager’s verified inventory. Native callbacks run in the EOS worker process. The v1 C ABI handles synchronous software nodes, v2 handles hardware adapters with actuator Stop proof, and v3 handles admitted binary image processing. The owner supervises supported direct package workers and accepts run-bound private endpoints from IsOS for graph-selected package services. Dispatcher admission and device Stop proof remain part of the EOS hardware route for both process topologies.

- **[Hardware worker readiness and shutdown][doc:design.eos.runtime].** Worker supervision, readiness, confinement and shutdown.
- **[Command admission and dispatch][doc:design.eos.dispatcher].** Durable admission, release barriers and route scheduling.
- **[Hardware adapter selection and sampling][doc:design.eos.hardware].** Adapter selection, sampling, write authority and failures.
- **[Observation storage, leases and freshness][doc:design.eos.pools].** Immutable storage, quotas, leases, freshness and recovery.
- **[Gateway transport and request isolation][doc:design.eos.gateway].** Transport composition, results and request isolation.
- **[Hardware node discovery and construction][doc:design.eos.sdk].** Compiled discovery, construction and execution.
- **[Inference requests and cancellation][doc:design.eos.providers].** Bounded model calls and transport cancellation.

**Authoring and direct calls.** The SDK exposes the interfaces used by adapters, native workers and in-process callers.

- **EOS node and skill software development kit (SDK).** Software declarations, native callbacks, and brokered skills.
- **[EOS hardware adapters][doc:sdk.eos.hardware].** Adapter declarations, bindings, and device capabilities.
- **[EOS direct-call node library][doc:sdk.eos.library].** Isolated node calls and their validation.
- **[EOS pool SDK][doc:sdk.eos.pools].** Node access to pool resources and typed exports.

Development commands belong to [contributing][doc:contributing]. Compatibility, source layout and graph availability are separate: relocating a declaration cannot qualify an unsupported route.

## Target demo fragment

**Planned.** For the first benchmark milestone (M1), a verified adapter describes its actual capabilities; the snapshot combines that profile with current typed evidence and owner readiness. Embodied Intelligence (EI) consumes those observations and sends requests through the existing Dispatcher path. The diagram uses C1 for the hardware capability and availability contract and C4 for the command, receipt and Stop contract.

```mermaid
flowchart TB
  Package[Verified adapter metadata and explicit bindings] --> Profile[C1 profile validation in EOS SDK]
  Hardware[Selected hardware observation nodes] --> Pools[Existing status and image pools]
  Profile --> Snapshot[status_snapshot: profile and live availability]
  Pools --> Snapshot
  Pools --> Image[image_snapshot: selected image]
  Snapshot --> EI[EI context and command bridge]
  Image --> EI
  EI -->|C4 robot_command| Ingress[interface.ingress.command]
  Ingress --> Dispatcher[Dispatcher admission]
  Dispatcher -->|Exact typed command| Adapter[Selected hardware command input]
  Adapter --> Hardware
  Dispatcher -->|C4 receipt to context and bridge| EI
```

Profile validation is a reusable SDK/owner mechanism, not a new graph node or an actuator authority. Availability reflects required feedback and qualified Stop capability. A second robot changes explicit adapter/profile bindings, while the shared EI harness keeps the same interfaces.

<!-- doc-links:start -->
[doc:contributing]: <../../contributing.md>
[doc:design.eos.dispatcher]: <eos/dispatcher.md>
[doc:design.eos.gateway]: <eos/gateway.md>
[doc:design.eos.hardware]: <eos/hardware.md>
[doc:design.eos.pools]: <eos/pools.md>
[doc:design.eos.providers]: <eos/providers.md>
[doc:design.eos.runtime]: <eos/hardware-runtime.md>
[doc:design.eos.sdk]: <eos/node-host.md>
[doc:design.eos:zh]: <../../../docs_cn/specs/core/eos_cn.md>
[doc:eos.first-use]: <../../start/eos.md>
[doc:interfaces.server.eos]: <../../api/server/eos.md>
[doc:sdk.eos]: <eos/node-sdk.md>
[doc:sdk.eos.hardware]: <eos/adapters.md>
[doc:sdk.eos.library]: <eos/library.md>
[doc:sdk.eos.pools]: <eos/pool-sdk.md>
[doc:system.overview]: <../../architecture.md>
[doc:system.overview.eos]: <../../architecture.md#doc-system-overview-eos>
<!-- doc-links:end -->
