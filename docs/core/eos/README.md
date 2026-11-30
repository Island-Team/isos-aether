# EOS runtime design

The [architecture][doc:system.overview.eos] defines EOS responsibilities; [first use][doc:eos.first-use] owns operation. This directory explains mechanisms. [Nodes][doc:nodes.eos] own concrete ports, settings and availability; [SDK/server references][doc:system.overview] own external contracts.

| Guide | Mechanism |
| --- | --- |
| [Runtime][doc:design.eos.runtime] | Worker supervision, readiness, confinement and shutdown. |
| [Dispatcher][doc:design.eos.dispatcher] | Durable admission, release barriers and route scheduling. |
| [Hardware][doc:design.eos.hardware] | Adapter selection, sampling, write authority and failures. |
| [Pools][doc:design.eos.pools] | Immutable storage, quotas, leases, freshness and recovery. |
| [Gateway][doc:design.eos.gateway] | Transport composition, results and request isolation. |
| [Node runtime][doc:design.eos.sdk] | Compiled discovery, construction and execution. |
| [Providers][doc:design.eos.providers] | Bounded model calls and transport cancellation. |

Development commands belong to [contributing][doc:contributing]. Compatibility, source layout and graph availability are separate: relocating a declaration cannot qualify an unsupported route.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Core runtime mechanisms][doc:design]

**Read next:**

- [EOS Dispatcher][doc:design.eos.dispatcher]
- [EOS gateway][doc:design.eos.gateway]
- [EOS hardware][doc:design.eos.hardware]
- [EOS data pool runtime][doc:design.eos.pools]
- [EOS inference providers][doc:design.eos.providers]
- [EOS runtime][doc:design.eos.runtime]
- [EOS node SDK runtime][doc:design.eos.sdk]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: core/eos</summary>

Browse documents and subfolders here.

- [Parent folder](../README.md)
- Documents in this folder:
  - [EOS Dispatcher](dispatcher.md)
  - [EOS gateway](gateway.md)
  - [EOS hardware](hardware.md)
  - [EOS data pool runtime](pools.md)
  - [EOS inference providers](providers.md)
  - [EOS runtime](runtime.md)
  - [EOS node SDK runtime](sdk.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing]: <../../contributing.md>
[doc:design]: <../README.md>
[doc:design.eos.dispatcher]: <dispatcher.md>
[doc:design.eos.gateway]: <gateway.md>
[doc:design.eos.hardware]: <hardware.md>
[doc:design.eos.pools]: <pools.md>
[doc:design.eos.providers]: <providers.md>
[doc:design.eos.runtime]: <runtime.md>
[doc:design.eos.sdk]: <sdk.md>
[doc:eos.first-use]: <../../start/eos.md>
[doc:nodes.eos]: <../../node/eos/README.md>
[doc:project]: <../../../README.md>
[doc:system.overview]: <../../architecture.md>
[doc:system.overview.eos]: <../../architecture.md#doc-system-overview-eos>
<!-- doc-links:end -->
