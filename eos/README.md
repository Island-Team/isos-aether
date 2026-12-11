# EOS source

[中文][doc:eos:zh] | [EOS first use][doc:eos.first-use] > EOS source

EOS connects a deployment to devices and simulators. It retains typed observations for readers and admits actuator requests before they reach hardware. EOS Rust crates live under the repository root’s `crates/` directory. Use this source map to find node declarations, SDK interfaces, graph admission, or the owner runtime.

The [node SDK][doc:sdk.eos] covers authoring, the [runtime design][doc:design.eos.sdk] covers node hosting, and the [pool contract][doc:sdk.eos.pools] covers retained observations and resource grants.

| Source | Responsibility |
| --- | --- |
| `crates/eos-builtin-nodes/<layer>/<group>/<node>.rs` | declarations and concrete built-in behavior; namesake layer/group files hold reuse. |
| `crates/eos-node-interface/` | generic typed authoring, compilation, local runtime, FIFO router and native software adapter. |
| `crates/eos-foundation/` | clocks, diagnostics, bounded I/O and journal primitives. |
| `crates/eos-skill/` | confined skill executable SDK. |
| `crates/eos-profile/` | graph/package admission and compatible direct-call facades. |
| `crates/eos-owner/` | owner/worker orchestration, provider transport and pool broker. |
| `crates/eos-server/` | gateway and server transport. |
| `crates/eos-runtime/` | installed executable/library compatibility entrypoints. |

Cargo package names, binary names, public graph IDs and ABI identities retain their existing compatibility rules. Pools remain owned and admitted by EOS Core; node SDK queues do not replace them. Generated source collections are Cargo build outputs.

Existing test media assets retain their original paths; source modules resolve them explicitly.

<!-- doc-links:start -->
[doc:design.eos.sdk]: <../docs/specs/core/eos/node-host.md>
[doc:eos.first-use]: <../docs/start/eos.md>
[doc:eos:zh]: <README_cn.md>
[doc:sdk.eos]: <../docs/specs/core/eos/node-sdk.md>
[doc:sdk.eos.pools]: <../docs/specs/core/eos/pool-sdk.md>
<!-- doc-links:end -->
