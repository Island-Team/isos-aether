<a id="eos-data-pool-runtime"></a>

# Observation storage, leases and freshness

[中文][doc:design.eos.pools:zh] | [Hardware resources and command admission][doc:design.eos] > Observation storage, leases and freshness

An EOS pool retains immutable samples and grants readers bounded access for one run. The pool module owns resource grants, lifetime, quotas, freshness, and run fencing for status, vision, point-cloud, and custom data. Node code captures and processes data; the [pool contract][doc:sdk.eos.pools] defines the public declarations and node behavior.

<a id="hardware-independent-ingest"></a>

The [Robot Profile node][doc:design.isos.robot-profile] exposes fixed Apply-generated reference data alongside the existing live status pools.

## Hardware-independent ingest

```mermaid
flowchart LR
  H[Observations] --> I[Typed ingest]
  I --> P[Pool]
  P --> R[Snapshot reader]
  P --> E[Typed export]
```

The registered `eos.pool.ingest.writer@v0.2` provides graph-facing typed ingestion, retaining this pool broker as the storage implementation. An ingest instance receives data through graph input connections. It has no adapter family, device ID, hardware path setting, private endpoint, joint list or mock-arm-specific parser. Hardware-layer nodes continue to own sampling and domain payload production. This separates hardware capture, sample ingestion and snapshot access without making reads trigger hardware polling.

One generic writer serves status, vision, point-cloud and custom pools. Pool kind controls domain admission; the exact connected registered output determines payload identity. For status, accept admitted hardware-layer observation/state outputs rather than requiring `arm_monitor_state@v0.2`. Unknown, command and opaque payloads reject. Never erase type identity into an unvalidated arbitrary JSON object.

**System 2 snapshot delivery.** In the main observation chain, capture ends at ingest. Exports start a separate chain by reading the retained data through their resource grants. These bindings schedule reads without a graph edge back to the producer. Each combined status export remembers the last successfully published `snapshot_id` for this Run. The identity includes the member cursors, diagnostics, capabilities and Run identity. Receive age is recalculated on explicit observation without changing that identity. The owner forwards the latest cached generation to EI through one delivery path, even when a caller also requests an explicit read. The worker retains the earliest member freshness deadline with the cached generation. Delivery updates receive ages and rejects expired evidence without mixing newer samples into a rate-limited export.

Verify discovery, repeated reads, advancing cursors, expiry and Stop with `cargo test -p eos-owner --lib snapshot`. Verify cross-owner routes with `cargo test -p eos-profile --test pool`.

<a id="connections-and-producer-identity"></a>

**Connections and producer identity.** Each ingest instance has one `data` input and one same-typed publication output, also named `data`. Apply derives both descriptors from one connected producer in the same EOS instance, preserving exact type, contract, class and supported carrier. No fixed hardware selection appears in node settings. Left arm, head and base observations can use separate instances of the same ingest implementation. Replacing the upstream hardware requires a new graph revision and Apply, not a runtime hardware override. Multiple unrelated devices cannot silently overwrite a single latest sample; an explicit typed aggregator is required when a combined status is desired.

A destination pool declaration references the ingest publication output as its sole writer. Selecting the pool on the ingest card authors this declaration atomically; the UI does not create a second runtime binding authority. New ingest-based graphs route hardware data through ingest before pool publication. Existing automatic publication and the compatibility arm reader require an explicit migration path; their current contracts remain implemented until that migration is qualified. Ingest has no per-node polling thread or storage outside the existing broker; its ordinary canonical output cache remains budgeted and cannot use reader resource grants to obtain write access.

The owner admits the upstream source through the graph route, independently of payload identity fields. Pool cursors identify the configured writer and that pool’s independent producer epoch; an original-hardware epoch is not an additional public envelope field. Ingest preserves domain fields, source timestamp/clock/sequence and known/unknown measurement age; it must not refresh a stale measurement merely by receiving or forwarding it. Receive time is separate. Core assigns publication cursor and run/revision fencing. Snapshot readers use the selected pool's exact type, not a hard-coded arm reader. The existing fixed-type status export cannot silently change meaning; a generic snapshot/export interface needs an explicit registered identity and matching client path.

The broker attaches an origin when it first retains a publication and shares this origin with aliases of the same encoded generation. Destination cursors continue to select independently retained samples. Verify fan-out and the native ingest chain with `cargo test -p eos-owner --lib`. The regression checks cover stable origin, source time and clock retention, and source loss.

<a id="throughput-and-memory"></a>

**Throughput and memory.** For a new JSON output in the native graph, the Rust host retains the bytes used to check the payload size. After schema, type and applicable frame checks pass, the host submits those same bytes for pool admission. A failed check discards the pending bytes without publishing them. Compatible destination pools, canonical output caches, pass-through writers and trusted scalar exports publish aliases of that generation rather than cloning encoded bytes and allocating another sealed mapping at every hop. Type, source receipt age and source sequence remain attached to the trusted sample. A node does not receive a bypass for arbitrary new output: transformed payloads and unqualified boundaries still require validation.

Each alias consumes its destination's independent logical capacity, cursor, validity and lifetime policy. Shared storage remains alive until every reference releases it; one failing or narrow destination cannot invalidate a healthy pool. Per-consumer borrow/copy grants, pinned/history reservations and Stop fences remain enforced. Physical sharing reduces actual storage but does not silently lower the conservative admitted plan. Native JSON/FFI calls, external snapshots and socket serialization still allocate and copy; this is not end-to-end zero-copy.

Default retention is latest-only with no history. Slow readers can pin their admitted generations; when all eligible capacity is occupied, publication drops incoming data rather than growing an input queue or allocating outside the plan. Copy budgets, fixed metadata, queued work, allocator overhead and whole-process RSS are different quantities and must be measured separately. Synchronous-only grants and binary transports beyond the qualified image-media path remain qualification work.

The private owner metrics exchange reports physical storage, logical reservations, cumulative storage allocations, alias publications, copied bytes/operations, drops, gaps and active/pinned/quarantined work. Physical bytes count shared blocks once; logical bytes count every pool's charge. These counters describe broker enforcement and sharing, not all JSON/native heap allocation or a process RSS cap.

<a id="acceptance-and-executable-baseline"></a>

**Acceptance and executable baseline.** Before declaring the graph path available, exercise two different registered hardware observation types through the same ingest implementation; reject wrong type/class, cross-owner edges, ambiguous inputs, duplicate writers, insufficient budgets and cycles. Verify fresh/newer reads, original provenance, stale/invalid/source-loss rejection, restart epoch fencing, slow consumers, cancellation and Stop through actual owner/worker processes. Exercise both native-only and mock/native hardware paths. Invalid or late data must never be presented as a fresh snapshot.

The runnable [broker smoke test](../../../../tests/rust/aether-system/pool_smoke.rs) establishes a storage primitive baseline, separate from the complete writer path. Normal tests exercise eight-reader same-generation sharing, 10,000 publications with held readers, bounded concurrent reads/publications, unauthorized producer and lease-limit rejection, and Stop with a held sample. An explicit ignored release-mode measurement compares host borrow, host copy and sealed-memory borrow for 1 KiB and 1 MiB synthetic buffers with one/eight readers. It reports publications/s, logical delivered MiB/s, complete publication-plus-fan-out median/p99, held payload/copy bytes, admitted budget and RSS before/with held samples/after. Readers are sequential within each measured round; the separate concurrent smoke verifies coherence, not concurrent throughput. Synthetic bytes exclude hardware, codec validation, graph routing and IPC. Measured consumers touch one byte to retain the read guard; they do not run a full-payload algorithm. Logical read throughput counts shared bytes repeatedly and is not memory-bus bandwidth.

Run `cargo test -p eos-owner --test pool_smoke -- --test-threads=1` for correctness and `CARGO_BUILD_JOBS=2 cargo test --release -p eos-owner --test pool_smoke measure_pool_publish_and_snapshot_fanout -- --ignored --nocapture --test-threads=1` for measurements. Timing thresholds do not belong in ordinary CI. A candidate local status target is at least 10,000 publications/s with eight 1 KiB snapshot consumers and p99 below 1 ms on a recorded reference machine; this is a qualification goal, not a hard real-time guarantee. Compare the complete ingest path against this baseline on the same host/workload and report any cost introduced by validation and transport.

## Logical ownership and storage

Each EOS owner has one admitted logical resource plan. Physical stores live beside their producing workers and use the same `crates/eos-owner/src/pool/` broker. Native outputs and mock status use this mechanism rather than independent latest-payload caches. Each native output has a canonical latest cache independent of authored resource pools, so a narrow resource policy cannot invalidate ordinary output readers. Its finite bound follows the admitted output plan; image source/writer/export bounds can explicitly exceed the descriptor recommendation. Worker boundaries that retain their existing JSON ABI use bounded copies; the design does not claim zero-copy across those boundaries. Compatibility stores and mirrored observations consume declared plan reservations as well as explicit pools.

Run creates new run/producer generations and no old live samples. Every publication has exact producer/type identity, an owner-assigned publication cursor, original sample metadata and monotonic receive time. Private producer handles cannot write another resource. Invalid publications mark source validity, rather than making a previous good record look current. Source loss and restart are explicit states.

Publication reserves capacity before committing immutable data. Linux shared storage uses sealed memory files and read-only mappings. Compatible publications and trusted pass-through nodes share one physical mapping through host-owned aliases. Producers cannot retain a writable alias to a committed block. Host storage and current device transports may involve an ingestion copy. Core performs no image conversion, point-cloud fusion, filtering or learned inference.

## Selection and node execution

Latest reads do not capture hardware. The broker also supports cancellable waiting for a newer cursor and bounded retained history. Waiters consume finite admission slots and do not hold a sample while waiting. Internal resource consumers are selected by their compiled bindings; an explicit export node is necessary only to enter another admitted graph transport/core.

The host holds the copy reservation or short trusted borrow through its callback, then checks task/run/source fences before publishing results. Native plugins and current JSON inference callbacks use copies. Export callbacks may borrow when their bounded host implementation supports it. Queued long work retains its own budgeted copy and does not pin source storage. Processing caps do not increase device capture frequency.

Built-in inference runs in one bounded lane per node, with one active job and no frame backlog. Busy real-time input is dropped before acquiring another resource; the next eligible fresh frame is selected after completion. Copies and task guards stay charged through completion, and the host rechecks queued input freshness and result fences. A provider failure degrades consumer health while independent source readers continue.

The owner shares one bounded I/O slot between direct inference forwarding and automatic pool-to-EI output delivery. Native RPC work runs outside the control loop; EI connection, writes, acknowledgement and client reply drainage advance in bounded nonblocking steps. Stop closes sockets and fences results before subsequent writes. The compiled plan reserves worker media/HTTP/stack space and owner I/O space as well as pool storage.

The legacy IsOS JSON owner-setup helper retains a separate 24 MiB response bound for `vision_frame`/`latest_output`; it is not the current browser binary subscription path. That path uses the selected source limit in the fenced owner ticket. A configured image limit does not silently change unrelated legacy helper or package transport contracts.

Owner/worker control requests must remain responsive to Stop. Private resource inspection polls for newer data rather than blocking the serialized control lane; independent broker tasks use its cancellation/deadline wait interface. A pool export does not expose raw pool mappings to EI, IsOS or browser clients.

Owner reply and decode workspaces are compiled from finite canonical output bounds, including the bounded aggregate reply envelope, rather than a fixed image-size assumption. Apply charges this conservative scratch reservation and rejects overflow or a configured EOS total that cannot cover it. Sharing a frame does not remove native ABI or owner JSON reply workspaces. The writer card exposes authored sample, pool capacity and EOS budget; the compiled plan remains the admission authority.

A callback may emit a bounded output batch, but repeated emissions can exhaust that batch workspace even when each individual frame fits. Admission does not authorize an unbounded cascade or reply. The owner and native worker apply matching batch/reply bounds and reject excess work rather than silently truncating a successful result.

The workspace uses `jsonschema` 0.34, whose [upstream changelog](https://github.com/Stranger6667/jsonschema/blob/rust-v0.34.0/CHANGELOG.md) documents deduplicated validator compilation for repeated `$ref` nodes. This removes a major registry compilation memory cost without relaxing payload schemas or disabling validation. Registry-only probes and process RSS must remain distinct from pool storage metrics.

## Enforced budgets

Apply and Run validate finite payload, storage, metadata, handle, copy, task, waiter and timing reservations. Shared physical blocks are counted once; every borrower also pays its own logical pin allowance. Active staging, latest, history, pinned retired and quarantined blocks remain charged. Owned copies have independent byte and handle ceilings. Fixed bookkeeping reserves prevent a large number of tiny copies or leases from escaping a byte quota. This budget covers broker storage and compiled host reservations; arbitrary native-package heap allocation requires separate process qualification and is not a whole-process RSS limit.

Native ABI emission also checks a decoded-JSON estimate before allocating the payload DOM, with a cumulative per-callback workspace admitted from the node’s aggregate output bounds. Encoded size alone is insufficient for dense JSON arrays/objects. Retained graph results, deferred inference replies and history inspection share a finite batch-response bound derived from the owner plan; repeated emissions can exhaust that batch budget even when each sample fits. Reply sizes are checked before serialization allocation, and synchronous worker reply writes have an absolute two-second deadline so a non-reading client cannot block the worker indefinitely. These host workspaces do not constrain arbitrary native-plugin heap allocation.

An acquisition reserves all required counters atomically or fails without granting a handle. Publication evicts only eligible unpinned history, then drops incoming data if capacity is still unavailable. It cannot overwrite leased bytes, grow without admission or consume another source's reserve. Runtime metrics count rejection, drops, gaps, active/pinned/quarantined bytes and expired work; logs describe enforcement results rather than substituting for enforcement.

The broker's deadline watchdog is independent of node execution. Admission, release and result checks also compare monotonic time, so a late watchdog wake does not extend a lease. Task execution time, wait time, borrow lifetime and source freshness are separate checks. Release is idempotent and generation-bound.

## Expiry and worker recovery

At lease expiry the broker closes new acquisitions for the offending node, cancels its task and fences its results. After the admitted release grace, supervised recovery stops the qualified worker. Memory remains quarantined and charged until the qualified host releases it or every mapping holder is proven to have exited. Timeout alone never makes a buffer safe to reuse.

The Linux isolated borrower profile permits only a contained single-process borrower, read-only sealed storage and bounded supervised termination; process creation and mapping-descriptor transfer are restricted by its host. Ordinary FFI packages are copy-only unless separately qualified. Their callbacks retain the current cooperative execution contract; the broker cannot promise to preempt arbitrary native code. Trusted in-process helpers are cooperative: a stuck callback cannot be safely killed independently or have its live pointer revoked. Quarantine bounds its memory impact, while its access stays disabled. Worker failure groups are explicit rather than silently killing unrelated nodes.

Recovery restarts only under a new admitted node epoch after old holders are fenced. An uncertain task is not replayed. If termination cannot be proven, retain the disabled state and quarantine; do not allocate a replacement arena outside the original ceiling or report successful recovery.

## Stop and safety boundary

Stop closes publication and acquisition, wakes/cancels waits, fences results and tears down workers. Memory reclamation waits for real reference/mapping release, without delaying the independent Dispatcher physical Stop path. A sample's ready flag is data, not command authority. Pool failures cannot clear emergency inhibition.

The volatile pool is not a command journal or durable evidence store. Recorder/export algorithms remain explicit nodes. GPU loans, arbitrary binary custom codecs, hard real-time guarantees and arbitrary third-party shared-memory ABIs require independent contracts and qualification.

<a id="binary-media-runtime"></a>

## Binary image path and independent callback lanes

The Linux native image path implements the observation/software [ABI3 contract][doc:sdk.native]. Metadata remains small JSON while RGB8 or JPEG bytes travel separately. The host validates metadata, dimensions, encoding and admitted byte bounds during emission, copies foreign spans into an owned immutable packet, and records host receive time at callback entry. Source output, generic writer and compatible latest/newer export caches publish aliases of that packet. A callback does not receive retained access to producer storage. Command and actuator admission remain on their existing contracts.

Each ABI3 instance exclusively owns its library and callbacks on one execution thread; no library handle is made concurrently callable. A lane has at most one active job and one bounded completion. Automatic source clocks preserve their configured phase and skip missed opportunities rather than producing a catch-up burst. An idle consumer acquires the newest permitted generation; a busy consumer does not acquire or queue another frame. Its next acquisition can skip generations under load. Resource rate caps and source/target counts therefore remain separate from broker publication drops. Legacy v1/v2 callbacks keep their synchronous execution contract.

Resource grants still bound copied bytes, tasks, leases and freshness. Unqualified plugins receive a private copy whose immutable spans last only through the callback. The broker can recycle one sufficiently sized consumer copy buffer after its previous guard releases; the cached allocation shares the same node copy budget with active allocations and is evicted when another reservation needs that capacity. Stop disables recycling and clears available cached buffers. Counters distinguish copy operations, newly allocated buffers, reused buffers and idle cached bytes. Sharing removes redundant pool storage; recycling removes repeated allocation, not the memory copy itself. Callback stacks and bounded metadata workspaces remain in Apply's conservative plan. These reservations do not constrain arbitrary plugin heap allocation or establish an RSS ceiling.

JSON compatibility materializes base64 only when a legacy resource consumer or snapshot requests it. Its workspace reservation combines the base64 byte bound with a conservative decoded allocation bound for the packet's actual metadata; small images fit their automatic host copy grant without paying the protocol's maximum metadata size on every read. A legacy image producer can likewise feed an ABI3 resource consumer through an explicitly charged decode-and-packet conversion. These conversions retain original source receive time and freshness. The graph requires ABI3 image consumers to use pool resources; ordinary authored inputs and movement execution reject. ABI3 source graph edges target a generic writer. Latest/newer image resources are the qualified automatic binary path. Apply rejects automatic history exports with binary-source ancestry, including paths through writers and exports; qualified legacy JSON history remains supported. The SDK owns the exact ABI and supported shapes.

Stop first closes pool publication/acquisition and every media lane's admission. Pending and completed tasks cannot publish after their task, freshness or run fence fails. Each lane waits up to its bounded 100 ms cooperative drain before reporting proof; an active callback that exceeds the drain reports uncertain Stop and leaves termination to owner supervision. The lane retains its library and input allocation until that callback actually returns; it does not unload live code or reuse held bytes. Source loss and stale acquisition invalidate writer/export caches, and late results cannot revive them. This supports independent slow-consumer scheduling without claiming preemption of arbitrary native code or a physical-hardware Stop bound.

<a id="binary-pool-streaming-results"></a>

## Measured limits

Synthetic native ABI3 source → writer → image pool → independent copied consumers on Intel i5-12490F, x86_64 Linux and Rust 1.98.1 sustained 30.01 FPS per reader for eight 1080p readers over three 60-second runs. Worst-reader p99 was 15.92–16.56 ms, so strict sub-16 ms delivery is unqualified. One 4K reader sustained 29.99 FPS with 11.73 ms p99 and 105.4 MiB worker peak; a requested 8K/30 Hz source reached only 15.26 FPS. These measure transport with synthetic RGB8, not camera, decoding, model or remote performance.

Independent slow consumers no longer stall the fast-reader lane: a 150 ms reader delivered 6.60 FPS while three fast readers retained 29.99 FPS. Source loss fenced subsequent delivery; all measured cases stopped successfully. Arbitrary native callbacks exceeding the cooperative drain still produce uncertain Stop. Logical reservations are quotas, not whole-process memory bounds. Broader binary history, retained external loans, GPU access and physical-camera rates remain unqualified. The original local raw traces were retired after this summary was retained.

## Shared memory mechanism

The Linux sealed-memfd allocation and read-only mapping mechanism now lives in `island_foundation::memory::SharedMapping`. The EOS pool wrapper preserves its existing error and ownership interface. EOS continues to own pool admission, resource grants, logical quotas, leases, freshness and Stop fencing; infrastructure performs no domain admission.

The [owner CPU bridge][doc:sdk.infra] also uses this primitive, but creates an immutable transport snapshot per SHM frame. These snapshots are not pool broker loans. Current owner adapters still copy and decode their JSON input. Sharing the allocation mechanism does not make pool export or owner execution end-to-end zero-copy.

## Combined status reads

The status snapshot interface delegates aggregation to `OutputPools`, alongside immutable storage and freshness admission. It reads only its declared status resources, copies bounded exact JSON values under their existing grants, and releases every short acquisition before inference. Missing resources produce diagnostics; Stop and disabled readers reject. Resource keys sort deterministically. The snapshot evidence ID hashes run/revision, member cursors, diagnostics and admitted capabilities, excluding changing receive age. Re-reading unchanged evidence therefore preserves its ID. The complete aggregate is bounded to 32 KiB; an additional charged 192 KiB workspace covers JSON assembly. Warm-up uses a run-local monotonic start and finite membership deadline; it suppresses output instead of blocking the owner lane. No read advances simulation or triggers a sensor.

The vector can contain different source measurement steps. Consumers must inspect the preserved source metadata before claiming synchronization; pool receive freshness alone cannot establish it. Per-part observations and control prerequisites remain independent. Existing owner/worker global health inhibition remains in force: a combined pool read does not override actuation admission.

<!-- doc-links:start -->
[doc:design.eos]: <../eos.md>
[doc:design.eos.pools:zh]: <../../../../docs_cn/specs/core/eos/pools_cn.md>
[doc:design.isos.robot-profile]: <../isos/robot-profile.md>
[doc:sdk.eos.pools]: <pool-sdk.md>
[doc:sdk.infra]: <../../../api/node/infra.md>
[doc:sdk.native]: <../../../api/node/native.md>
<!-- doc-links:end -->
