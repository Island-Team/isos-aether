# Shared CPU bridge infrastructure

[SDK overview][doc:sdk] · [EI server][doc:interfaces.server.ei] · [EOS server][doc:interfaces.server.eos] · [中文][doc:sdk.infra:zh]

`isos-foundation` provides reusable Rust transport mechanisms; `isos_foundation.transport` implements the matching Python CPU transport. The [shared foundation][doc:sdk.foundation] owns the implementation; `isos-infra` is reserved for ML infrastructure and has no transport responsibility. These libraries are not a fourth core, resource manager, or source of physical execution authority. Owner adapters retain route admission, run identity, quotas, supervision and domain behavior. Python cognition does not become an EOS-owned service because it uses native infrastructure.

**Private HTTP exchange:** `isos-foundation::http` supplies the bounded Unix HTTP client used by IsOS owner calls. One monotonic deadline covers connection establishment, request writes, response headers and body. Headers are limited to 8192 bytes independently of the caller's body budget. Replies require one valid `Content-Length`; missing or duplicate lengths, transfer encoding, truncated bodies and oversized replies fail the exchange. A complete body returns immediately without waiting for peer shutdown. Socket saturation fails within the deadline, and a failed or uncertain exchange is never replayed automatically. The caller retains status, identity and domain admission checks.

## Implemented boundary

On Linux, EI and EOS expose a persistent Unix `SOCK_STREAM` data endpoint at `<owner-socket>.bridge`. The existing owner socket remains the lifecycle/control endpoint. The bridge transports existing `/v1/input` JSON requests; its payload schema and admissible graph routes remain owned by the [EI][doc:interfaces.server.ei] and [EOS][doc:interfaces.server.eos] server contracts. It does not grant a new generic binary graph route or bypass EOS Dispatcher admission.

Owners require the peer's Unix credentials to have the same UID and create the socket with mode `0600`. Each listener admits at most four active connections. One request is outstanding per channel. Idle established sessions retain a bounded socket/thread slot, but do not hold the lifecycle lock or reserve a hardware operation. HELLO must arrive within two seconds; after an established connection becomes readable, each complete incoming frame has a two-second deadline. Owner dispatch and replies also have bounded waits; these are resource limits, not real-time guarantees. Stop fences the data lane and closes sessions independently of the lifecycle endpoint.

## Frame format

All header integers use big-endian byte order. The fixed header is 24 bytes, matching Python `!4sBBHIIQ`; metadata follows the header, followed by inline payload bytes only when the SHM flag is clear.

| Field | Width | Meaning and bounds |
| --- | --- | --- |
| `magic` | 4 bytes | Literal ASCII `AIB1` |
| `version` | unsigned 8-bit | Exactly `1` |
| `kind` | unsigned 8-bit | `1` HELLO, `2` DATA, `3` ACK, `4` CLOSE, `5` ERROR |
| `flags` | unsigned 16-bit | Exactly `0` for inline or `1` for CPU SHM; other bits reject |
| `metadata_length` | unsigned 32-bit | UTF-8 metadata bytes, `0..65536` inclusive |
| `payload_length` | unsigned 32-bit | Logical payload bytes, `0..67108864` inclusive at generic codec level |
| `sequence` | unsigned 64-bit | HELLO is `0`; subsequent requests increment by one; replies echo the request sequence |

Generic framing treats metadata as UTF-8 bytes. Production owner sessions require JSON objects. No Python pickle, executable object deserialization, or raw process pointers are exchanged. Invalid versions, kinds, flags, lengths, descriptor counts and late ancillary data close the connection. Bounds are checked before allocating or mapping the payload.

The generic codec limit does not enlarge owner budgets. Current owner DATA input is at most 1 MiB (1,048,576 bytes), EI replies at most 4 MiB (4,194,304 bytes), and EOS replies at most 24 MiB (25,165,824 bytes). The current EI outbound channel accepts at most 4 MiB of reply payload even from EOS; EOS outbound channels likewise accept EI's 4 MiB replies. These are fixed transport budgets, separate from EOS pool broker allocation/lease quotas. Exceeding a channel's receive budget rejects the connection rather than partially consuming a domain reply.

## Session and owner messages

HELLO is inline, has no payload, and uses sequence `0`. Its metadata has exactly these fields:

| Field | Type | Required value |
| --- | --- | --- |
| `schema_version` | JSON integer | `2` |
| `core` | JSON string | Sending owner: `"ei"` or `"eos"` |
| `receiver` | JSON string | The opposite owner |
| `run_id` | JSON string | Exact current applied run identity |
| `revision` | JSON string | Exact current applied graph revision |
| `contract_digest` | JSON string | SHA-256 of pinned `contract/manifest.lock.json` |

The receiver validates the session against the root schemas, requires the same pinned manifest digest, and checks that the run is current and open for data. Session version 2 requires coordinated EI/EOS builds; the frame header remains version 1. An accepted HELLO receives ACK sequence `0`, empty payload, and metadata exactly `{ "schema_version": 2, "core": "<receiving-owner>", "run_id": "<run>", "revision": "<revision>", "memory": ["inline", "cpu_shm"], "contract_digest": "<manifest-sha256>" }`. Memory capabilities are an explicit supported set, not discovery permission to connect arbitrary ports. An invalid session is rejected with ERROR or connection closure; clients must not infer domain acceptance from connection establishment.

HELLO metadata above describes version 2 for sessionless peers. Managed peers use HELLO schema version `3` and add `source_session_id` and `target_session_id`. IsOS supplies both IDs with the Run handoff, and the receiver compares them against the selected peer and its own live session. The ACK echoes the same pair in reverse order because the receiving owner becomes the sender. A connection admitted with version 3 remains bound to those sessions until it closes. Version 2 remains available for a sessionless peer pair. A missing bridge for a selected version 3 peer fails the operation; the HTTP input fallback applies only to a sessionless peer.

DATA starts at sequence `1`. Its metadata is exactly `{ "run_id": "<run>", "revision": "<revision>" }`. Its payload is the complete UTF-8 JSON request accepted by the receiver's existing `/v1/input` boundary, including matching request run/revision and receiver core. The owner performs the same graph-edge, port, payload and run checks as that boundary. Existing node settings and semantic contracts are unchanged.

A completed domain exchange returns ACK at the same sequence, metadata `{ "status": <integer-status> }`, and the existing JSON reply as payload. Non-success domain status may therefore arrive in an ACK: ACK confirms processing of that exchange, not successful node behavior, actuator release, physical completion or task success. An owner releases its received SHM mapping before sending ACK. Current owner replies use inline frames.

CLOSE uses the next sequence; a graceful close receives ACK with empty payload and `{}` metadata, then closes the connection. Immediate shutdown remains valid for Stop or failure. Sequence mismatch, stale session/run, malformed framing or uncertain exchange closes the channel; no transport-level retry or actuator replay occurs. A new channel requires a new HELLO. Sessionless clients can fall back to the owner `/v1/input` endpoint when the `.bridge` path is absent before opening a session. A failed handshake or uncertain DATA result never triggers automatic downgrade/replay.

## Immutable CPU SHM

Current owner senders select SHM for serialized DATA payloads of at least 64 KiB (65,536 bytes); smaller requests are inline. This threshold is a transport implementation default, not a node rate or pool configuration. The generic API permits the caller to select inline or SHM explicitly.

For SHM, exactly one `SCM_RIGHTS` descriptor is attached to the first header byte. No payload bytes follow metadata on the socket. The descriptor must name a nonempty regular memfd with exact `payload_length`, sealed with `F_SEAL_WRITE | F_SEAL_GROW | F_SEAL_SHRINK | F_SEAL_SEAL`. The receiver verifies immutable seals before checking size, maps read-only, and closes the received descriptor. Descriptors arriving later, extra/missing descriptors, truncated ancillary data, unsealed buffers and size mismatches reject. Every received descriptor is closed on failure.

The sender copies bytes into a new allocation, seals it, and publishes it. The receiver owns its mapping; closing the sender's descriptor or losing the producer process does not invalidate that mapping. Python borrowers must release every exported memoryview before `Frame.close()`; `BufferError` remains visible if a view is still alive. Rust borrowed slices cannot outlive their payload owner. There is no mutable-slot reuse, timed reclamation of borrowed storage, or implicit acknowledgement of an outstanding loan.

This is immutable shared transport, not end-to-end zero-copy owner execution. Current owner adapters copy/read the mapped bytes, decode JSON and invoke existing owner code. A large JSON envelope benefits from avoiding socket payload transfer but does not become a raw tensor/image interface. The benchmark must include allocation, sealing, conversion and parsing when assessing that production flow.

## CPU scope and future work

Only inline CPU bytes and immutable CPU SHM are implemented. GPU/CUDA allocations, device handles, asynchronous ready/done events, reusable native rings and general binary tensor/image graph delivery are future qualification work. They are not advertised in HELLO capabilities. New memory backends need explicit contracts for synchronization, allocation lifetime, device identity and failure recovery; a CPU ACK cannot stand in for GPU completion.

Use the generic infrastructure to compare carriers and data layouts, while retaining owner admission and physical authority. Runtime algorithms and benchmark evidence belong in the owning core guides; this page owns the bridge framing and session contract.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Author nodes and package extensions][doc:sdk]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: api/node</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Author nodes and package extensions](authoring.md)
  - [Node port connections](data-and-connections.md)
  - [Node declarations](declaration.md)
  - [Shared IsOS foundation](foundation.md)
  - [Native plugin C ABI](native.md)
  - [Protobuf package datatypes](protobuf.md)
  - [Node registry and inspection](registry-and-inspection.md)
  - [Saved node instances](saved-instances.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:interfaces.server.ei]: <../server/ei.md>
[doc:interfaces.server.eos]: <../server/eos.md>
[doc:project]: <../../../README.md>
[doc:sdk]: <authoring.md>
[doc:sdk.foundation]: <foundation.md>
[doc:sdk.infra:zh]: <../../../docs_cn/api/node/infra_cn.md>
<!-- doc-links:end -->
