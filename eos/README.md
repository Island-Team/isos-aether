# EOS source

EOS connects IsOS deployments to devices and simulators, retains observations, and admits actuator commands. Its source separates node declarations and authoring from graph admission, owner runtime, and transport.

[中文][doc:eos:zh]

The [node SDK][doc:sdk.eos] covers authoring, the [runtime design][doc:design.eos.sdk] covers node hosting, and the [pool contract][doc:sdk.eos.pools] covers retained observations and resource grants.

| Source | Responsibility |
| --- | --- |
| `node/<layer>/<group>/<node>.rs` | declarations and concrete built-in behavior; namesake layer/group files hold reuse. |
| `lib/node/` | generic typed authoring, compilation, local runtime, FIFO router and native software adapter. |
| `lib/foundation/` | clocks, diagnostics, bounded I/O and journal primitives. |
| `lib/skill/` | confined skill executable SDK. |
| `core/profile/` | graph/package admission and compatible direct-call facades. |
| `core/system/` | owner/worker orchestration, provider transport and pool broker. |
| `core/server/` | gateway and server transport. |
| `core/runtime/` | installed executable/library compatibility entrypoints. |

Cargo package names, binary names, public graph IDs and ABI identities retain their existing compatibility rules. Pools remain owned and admitted by EOS Core; node SDK queues do not replace them. Generated source collections are Cargo build outputs.

Existing test media assets retain their original paths; source modules resolve them explicitly.

<!-- doc-links:start -->
[doc:design.eos.sdk]: <../docs/specs/core/eos/node-host.md>
[doc:eos:zh]: <README_cn.md>
[doc:sdk.eos]: <../docs/specs/core/eos/node-sdk.md>
[doc:sdk.eos.pools]: <../docs/specs/core/eos/pool-sdk.md>
<!-- doc-links:end -->
