<a id="eos-node-sdk-runtime"></a>

# Hardware node discovery and construction

[中文][doc:design.eos.sdk:zh] | [Hardware resources and command admission][doc:design.eos] > Hardware node discovery and construction

[Node authoring][doc:sdk.eos] · [Pools][doc:design.eos.pools]

EOS builds runtime nodes from authored declarations and hands them the resources and lifecycle the owner admits. A built-in file at `eos/node/<layer>/<group>/<node>.rs` owns the declaration and concrete algorithm. Layer and group helpers use namesake files, while complex node helpers use the node name as a prefix.

The shared `crates/node-sdk/` compiles typed settings and payloads, creates runtime factories, validates values, and provides an explicit local router. The EOS facade in `eos/lib/node/` owns the native adapter. IsOS uses the shared foundation through `isos-node-sdk`. EOS Core owns profile admission, owner and worker composition, broker resources, provider transport, Dispatcher, and shutdown. Installed Cargo package, binary, and shared-library names remain compatible.

## Discovery and construction

The node build script walks trusted source layers and groups in deterministic order. It emits module wiring, the declaration/factory inventory, node-owned host bindings and specialized direct/inference collections into Cargo's output directory. A leaf's `compiled()` provides an executable SDK factory; a specialized `declaration()` preserves its existing catalog and host binding. Collection checks the declared identity and placement against the source path and refuses duplicates and datatype conflicts. No runtime directory scanning or unverified package loading is introduced. Helpers without an entrypoint are compiled modules, not registered graph nodes.

Core profile registration consumes this compiled inventory rather than maintaining another built-in catalog. Local SDK datatypes are registered before their node types; canonical descriptors retain their exact identity and schema. Existing direct-only entries retain their graph rejection. Owner composition reads the node-owned host binding to select specialized workers. Hardware admission remains a Core responsibility and is not inferred from a publisher's payload type.

The generic SDK factory compiles without constructing application resources. Settings defaults, schema validation and Rust decoding precede node construction. Runtime identity and output handles are created by the composing host. SDK discovery and inspection never call `start`. Application resources belong to lifecycle hooks; declarations must not perform device, model or network I/O.

## Execution boundaries

The explicit local router owns one bounded FIFO per destination, merged across producers. Publication validates the payload, then admits sequentially to connected destinations within one deadline. Consumers receive owned values. Stop fences publication, wakes blocked admission and clears queued values. A partial broadcast is observable and is not atomic or automatically replayed. The caller-driven host serializes callbacks through its mutable API; the framework starts no hidden timer or task threads.

The EOS worker SDK adapter integrates synchronous software callbacks into the existing `NativeGraph` delivery and validation path. It fences failed callbacks, checks health and reports unconfirmed cleanup. It rejects startup publication and unsupported pool dependencies rather than claiming a missing transport. It does not advertise `publication_router_v1`; the local router's FIFO capabilities do not imply that every native, media or cross-owner carrier implements those semantics. Native package software uses the same compiled declaration through the v1 ABI adapter and verified library selection.

Existing specialized source, inference, adapter and Dispatcher hosts retain their scheduling, deadlines and service handoff. Concrete direct-call camera/features/guard, Stop, recording and manifest behavior lives beside the corresponding declaration. Profile direct-library modules remain compatibility facades. Inference leaves own capability descriptors and concrete request/result rules, while the layer helper owns reusable processing. Mock device sampling/writes remain node behavior; generic append/replay durability lives in foundation and owner admission/journals retain their authority.

## Pool composition

The pool broker owns immutable generations, reservations, history, lease/copy grants and cancellation. Node files own writer/export declarations and transformations. Shared profile/runtime code consumes those declarations for admission and accounting. Generic node queues neither retain hardware observation history nor replace pool storage.

A local SDK node may declare a named pool requirement and receive an owner-injected typed capability. The owner must enforce resource identity, scope, byte quotas, supported selection and revocation through the capability itself; an already-cloned handle must still obey broker generation and lease checks. Generic SDK/native graph hosts reject unsupported requirements. Existing pool resource consumers, writer aliases, exports and ABI3 media keep their current broker path, budgets, freshness rules and Stop proof. See the [pool design][doc:design.eos.pools] for storage algorithms and [pool contract][doc:sdk.eos.pools] for exact fields.

<!-- doc-links:start -->
[doc:design.eos]: <../eos.md>
[doc:design.eos.pools]: <pools.md>
[doc:design.eos.sdk:zh]: <../../../../docs_cn/specs/core/eos/node-host_cn.md>
[doc:sdk.eos]: <node-sdk.md>
[doc:sdk.eos.pools]: <pool-sdk.md>
<!-- doc-links:end -->
