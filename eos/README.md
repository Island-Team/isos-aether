# EOS source

[中文][doc:eos:zh]

EOS follows the same declaration/compiler/registry/host separation as EI. Start with the [node SDK][doc:sdk.eos], [runtime design][doc:design.eos.sdk] and [pool contract][doc:sdk.eos.pools].

| Source | Responsibility |
| --- | --- |
| `node/<layer>/<group>/<node>.rs` | declarations and concrete built-in behavior; namesake layer/group files hold reuse. |
| `lib/node/` | generic typed authoring, compilation, local runtime, FIFO router and native software adapter. |
| `lib/foundation/` | clocks, diagnostics, bounded I/O and journal primitives. |
| `lib/skill/` | confined skill executable SDK. |
| `core/profile/` | graph/package admission and compatible direct-call facades. |
| `core/system/` | owner/worker orchestration, provider transport and pool broker. |
| `core/server/` | gateway and server transport. |
| `core/runtime/` and `core/hal/` | installed executable/library compatibility entrypoints. |

Cargo package names, binary names, public graph IDs and ABI identities retain their existing compatibility rules. Pools remain owned and admitted by EOS Core; node SDK queues do not replace them. Generated source collections are Cargo build outputs.

Existing test media assets retain their original paths; source modules resolve them explicitly.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [EOS first use][doc:eos.first-use]
<!-- doc-reading:end -->

<!-- doc-links:start -->
[doc:design.eos.sdk]: <../docs/specs/core/eos/node-host.md>
[doc:eos.first-use]: <../docs/start/cli/eos.md>
[doc:eos:zh]: <README_cn.md>
[doc:project]: <../README.md>
[doc:sdk.eos]: <../docs/specs/core/eos/node-sdk.md>
[doc:sdk.eos.pools]: <../docs/specs/core/eos/pool-sdk.md>
<!-- doc-links:end -->
