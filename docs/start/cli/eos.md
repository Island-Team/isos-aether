# EOS first use

Build EOS, select adapters, inspect observations and confirm Stop. Follow [IsOS][doc:isos.first-use] for managed deployment and [Contributing][doc:contributing] for hardware checks; [server][doc:interfaces.servers] and [SDK][doc:sdk] define the interfaces. EOS consumes a read-only Apply projection. Standalone diagnostics do not grant run or actuator authority.

<a id="arm64-build"></a>

For pooled observations, use the [publication origin][doc:interfaces.server.eos.pool-origin] to follow the same data across deliveries and the returned cursor to continue reading a destination pool.

**Standing-capable bases:** Select a package declaration that explicitly exposes standing, and include its real posture observation in the robot snapshot. A command-delivery receipt does not prove standing; wait for newer device evidence. The [hardware adapter SDK][doc:sdk.eos.hardware] defines the combined base-motion interface. Follow the selected package's transition and Stop instructions before a supervised physical test.

## EOS build and ARM64 setup

Build and check from the repository root:

```sh
cargo build -p aether-runtime --bins --lib -p aether-server
cargo test -p aether-runtime --bin aether-profile --bin aether-runtime --test arm_activation
isos tui # Inspect the applied deployment.
```

IsOS uses the `aether-profile` owner socket for setup and its sibling `aether-runtime` binary for the worker. On ARM64, build the Rust workspace with a supported Rust toolchain and the platform C/C++ compiler required by the CXX hardware adapter boundary. The runtime executables are `aether-runtime`, `aether-profile`, `aether-server`; IsOS launches them as private owner programs. Physical adapters need hardware integration tests for typed samples, health, command bounds, cancellation, and Stop before deployment.

## EOS command reference

These are owner and worker entrypoints, normally launched by IsOS with verified projections and launch inputs. They do not replace managed Apply, Run or Stop. Unlike the IsOS CLI, these binaries use fixed argument forms rather than a general `--help` interface.

| Invocation | Purpose |
| --- | --- |
| `aether-profile --capabilities`; `aether-server --capabilities` | Print supported versions and features. |
| `aether-profile catalog` | Print the merged node, datatype, adapter and route catalog. |
| `aether-profile validate --file <graph>` | Validate an EOS-only graph without starting workers. |
| `aether-profile setup --json` | Read a one-shot setup request from stdin and return its JSON reply. |
| `aether-profile owner --socket <absolute-path>` | Serve the persistent private owner socket. |
| `aether-runtime dispatcher-worker` | Internal Dispatcher child; receives owner-provided configuration on stdin. |
| `aether-runtime --probe-adapter <absolute-library>` | Probe the native adapter ABI in an isolated process. |
| `aether-runtime --native-graph <socket> <run-id> <revision>` | Internal native graph worker; reads its configuration from stdin. |
| `aether-runtime --serve <socket> --run-id <id> --revision <sha256> --joint-limit <rad> --source-node <path> --observer-node <path> --observation-source-node <path> --joint-names <csv> --sample-interval-ms <ms> --freshness-timeout-ms <ms> [--admission-token <token>]` | Internal mock arm worker; arguments must appear in this order. |
| `aether-server --profile <file> --catalog-listen <address>` | Serve a setup-only catalog on loopback. |
| `aether-server --socket <path> --listen <address> [--run-id <id>] [--profile <file> --catalog-listen <address>]` | Serve the runtime bridge, optionally with the setup catalog. |

`aether-profile` accepts repeatable `--node-types <sidecar>` contributions. `owner` additionally accepts repeatable `--adapter-library <family=path@sha256>` and one `--package-process <file>`; the latter two are rejected for other operations. `aether-server` also accepts repeatable `--node-types <sidecar>`; `--profile` and `--catalog-listen` must be supplied together. Bridge and catalog listeners must use loopback addresses; omitting `--run-id` generates a local run identity. The [EOS server contract][doc:interfaces.server.eos] owns request schemas, admission and lifecycle; keep private sockets and admission tokens within the owning deployment.

<a id="configure-eos"></a>

## EOS adapters and skills

For a new Rust software node, follow [single-file node authoring][doc:sdk.eos]. For a C++ software node, use the [package scaffold][doc:sdk.package.scaffolds] and [native v1 facade][doc:sdk.native]. Then follow the verified package and Apply workflow. Pool and actuator requirements retain their existing owner admission.

For an EOS package adapter, select its exact pin, declared resource IDs, and owner-provided options in the IsOS graph. EOS validates the selected family, device identity, command ports, and Stop capability through the same [hardware interface][doc:nodes.eos.hardware.hardwaremock-group] used by built-in adapters. IsOS renders the EOS-only projection at Apply; EOS reads the applied graph without modifying it. For a packaged Rust skill, select its verified `.skill` executable through the EOS process node's `settings.skill_executables`; [SDK][doc:sdk] owns authoring. IsOS checks exact bytes; EOS runs a confined worker and brokers primitive calls through Dispatcher. See [Rust skill authoring][doc:sdk.eos.rust-skill-executable-contract].

<a id="debug-eos"></a>

## Configure an individual part

Add `eos.dispatcher.parts.part@v0.2` from the node library for each independently controlled hardware part. On its node card, select hardware in the same EOS instance and its declared command input. The card creates the hardware binding in the draft. Choose direct mode for the hardware's existing command representation; choose delta mode for supported joint-position feedback hardware. The initial delta implementation supports the built-in mock arm. Configure joint directions when the controller's positive direction differs from the mock joint convention. Exact settings, defaults, and limits belong to the [part-node reference][doc:nodes.eos.dispatcher].

For the built-in demo, connect the joint-position skill output to the part's command input in direct mode. Other producer routes require explicit runtime support; matching port types alone does not enable a package command producer. Changing the hardware or input mode can remove an incompatible incoming connection; inspect the resulting edges, save, Validate, and Apply before Run. A position-producing demo skill cannot feed a delta input without changing its declared output contract. An API-only part may leave its graph input disconnected; owner commands must still name its exact Dispatcher identity and command port. Existing multi-part nodes can remain in the same graph when their hardware ownership does not overlap. Stop the selected part through scoped Dispatcher Stop, or stop the whole deployment through the ordinary lifecycle.

## EOS inspection, failure, and Stop

Inspect the active graph revision and owner status:

```sh
isos status --json
```

EOS has one persistent `aether-profile` owner and one `aether-runtime` arm worker for the starter graph. Managed EOS writes `eos-<instance>.log` and its JSONL companion in the concrete directory selected by the [IsOS launch policy][doc:isos.first-use]. Standalone EOS appends safely to `data/log/eos.log` and `eos.jsonl`. Paths resolve under the selected root data tree, including when launched from a component directory; absolute `ISOS_LOG_DIR` selects another directory, and the resolved `EOS_LOG_STEM` distinguishes owner instances. IsOS obtains bounded records through the private owner log interface and stores a durable EOS log pool for its log panel. Owner replies carry Run, Status, activation, and Stop results. Each JSONL record has a UTC `timestamp`, lowercase `level`, `source`, `event_code`, and `message`; sources include `eos.aether_profile.owner@aether-v0.2.3`, `eos.aether_runtime.worker@aether-v0.2.3`, and `eos.hardware.mock.arm@aether-v0.2.3`. Compare status and logs for the same run; one log record does not prove readiness.

> **Tip:** When **Activate** fails, first compare its event ID and run revision with owner status. Stale identities are rejected before movement.

| Error | Check or recovery |
| --- | --- |
| `invalid_eos_graph` | Correct the required chain or edge in the graph, then Apply again. |
| `joint_limit` | Check the next absolute target against the mock arm's configured limit or ±3.14 rad. |
| `outcome_unknown` | The worker may have acted; look up the same event instead of automatically retrying with a new ID. |

A successful result returns six mock joint positions in radians. Distinct accepted activations compute successive absolute targets from the current snapshot; repeating one event ID does not move the arm again. EOS samples the mock arm independently of UI readers and publishes its latest observation through the run-scoped status pool. The [arm control][doc:interfaces.server.eos.eos-demo-arm-activation] and [arm monitor][doc:interfaces.server.eos.eos-mock-arm-observation] contracts own exact values.

> **Tip:** If a private owner connection times out, first inspect owner health and the matching run identity. A partial client cannot hold the lifecycle actor, and full connection queues fail within the [owner transport limits][doc:interfaces.server.eos.eos-owner-lifecycle]. A lost command reply still requires result lookup; do not replay a possibly admitted movement.

Use `isos deployment stop` for the ordinary managed Stop, then inspect `isos status --json`. EOS closes admission, waits for worker exit, and reports terminal evidence for the matching run ID and revision; a failed child is still reaped. Timeout, disconnect, cancellation, or an unconfirmed Stop leaves the physical outcome unknown until EOS reports a terminal result. Run again only after the prior owner run stops. `isos stop` is the separate workspace emergency-stop command. The mock arm has no physical hardware connection.

<a id="scheduling-inspect-eos-evidence-routes"></a><a id="doc-eos-first-use-inspect-observation-delivery"></a>

## Inspect observation delivery

1. Install the camera package and connect its frame output to the Vision input.
2. Validate and Apply the graph, then start the deployment to check camera health and frame delivery.
3. Inspect `route_status` for this run before stopping, then check Stop status through IsOS.

IsOS owns graph admission and Apply. EOS admits the declared camera frame → `eos.interface.egress.camera_flow@v0.2` route. The owner socket exposes `route_status` for the current runtime generation.

Install and verify the camera package, select its frame output and the Vision egress input in the IsOS graph, then Validate and Apply as described in [first use][doc:isos.first-use]. The camera output may declare an official `frequency_hz`; the Vision input may declare `desired_rate_hz.max` as its delivery cap. Native Vision capture uses the declared `settings.capture_frequency_hz` value or registered default when the node exposes it; node types without that setting use legacy `node.adapter.settings.frequency_hz` within `(0, 1000]` Hz. The registered output frequency alone does not schedule capture. See the [capture setting precedence][doc:nodes.eos.interface]. Authored edge `frequency_hz` is rejected. A successful Apply admits the declaration; camera health and frame delivery are checked at Run.

To inspect an overload, compare `delivered_count`, `cap_wait_count`, `replaced_count`, `overflow_count`, `consumer_error_count`, `cancelled_count`, and `gap_count` within one runtime generation. A rate cap can increase waiting without loss. A new image replacing a retained image increases replacement and gap counts. Stop closes evidence admission, invokes Dispatcher emergency stop before waiting on evidence workers, and cancels pending evidence with a gap. The owner socket no longer serves `route_status` during or after shutdown; inspect counters before stopping and use IsOS status and run events afterward. Command results, health, and stop come from their existing owners and remain outside these queues. Use IsOS run-bound logs to find the first ready or failure event, then correlate with owner status; do not infer health from a route row. A restarted runtime resets counters; use IsOS run and process identity to distinguish generations even if the projection digest is unchanged.

> **Tip:** If the route is `not_routed`, check the exact source and target type IDs, ports, data type and transport against the [contract][doc:nodes.eos.hardware.eos-mock-arm-hardware-boundary]. Similar or contributed identities do not gain delivery. If startup rejects a missing compiled endpoint or too many live routes, use IsOS's owner-reported failure and keep the saved graph unchanged while correcting it. [Scheduler design][doc:design.eos.dispatcher] explains the bounded queue and fairness rules.

The mock-arm worker may remain available for observation when a declared activation edge is absent. The owner records whether the command and observation bindings are complete at Run. It rejects activation or monitor reads before contacting the worker when the corresponding chain is disconnected. The applied graph stays read-only; reconnecting requires another Apply and Run.

## Write observations into a pool

Add `eos.pool.ingest.writer@v0.2` in the selected EOS instance and connect the hardware or processing output to its `data` input. The node card derives the exact type and lets you create/select its destination pool. Save, Validate and Apply, then Run. Keep capture frequency on the hardware adapter; the writer processes arriving data and reads never trigger capture. Bind a matching consumer/export to the pool for readout. The legacy arm monitor remains arm-specific.

For larger images, open **Sample and memory limits** on the writer card. Configure a finite maximum sample size, pool capacity and EOS total budget; increase matching reader borrow/copy grants when needed. A 1920×1080 RGB8 frame is about 5.93 MiB raw and 7.91 MiB base64 before JSON metadata; 4K needs about 32 MiB encoded and 8K about 127 MiB. Leave room for metadata, staging, latest, pinned/history generations and the complete owner/worker plan. The 20 MiB image recommendation produces a warning when exceeded, not a fixed resolution rejection; Apply still rejects insufficient grants or total budget. Capture/codec/transport support remains separately checked. See [writer reference][doc:nodes.eos.pool] and [pool budgets][doc:sdk.eos.pools].

For a verified binary camera/processing package, select its declared `isos_node_v3` implementation and connect the source to the same writer. Bind processing nodes through copied image-pool resources using latest/newer selection. Configure sample limits for raw image bytes plus packet metadata; JSON snapshot/export clients still need base64 conversion workspace. v3 camera/software nodes have no movement authority. See the [media ABI][doc:sdk.native.binary-media-abi-v3] and [resource budgets][doc:sdk.eos.pools.binary-image-resources].

**Adding or updating a package action:** Follow the [Proto payload lifecycle][doc:sdk.node.protobuf] and [command registration][doc:sdk.eos.hardware.protobuf-commands].

1. Build and verify the adapter package with its generated descriptors. Use the package's qualification and release workflow before treating it as a published release.
2. Install and select the exact release, configure its Dispatcher and snapshot bindings, save the graph, then Check it. Follow [package configuration][doc:packages.configure-and-compose] for any separate package configuration check.
3. Apply the checked selection and Run it. Inspect owner readiness and the selected capability's availability before submitting a task.
4. Inspect command results and the required effect evidence on the same run, then confirm Stop through the ordinary deployment lifecycle.

Changing a declaration requires the corresponding new artifact and deployment selection. A restart loads the applied descriptors; it does not regenerate them from local Proto edits.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [IsOS CLI guide][doc:isos.commands]

**Read next:**

- [EOS source][doc:eos]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: start/cli</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [IsOS command reference](commands.md)
  - [CLI configuration and local files](configuration.md)
  - [Debug nodes from the CLI](debug.md)
  - [EI first use](ei.md)
  - [MuJoCo vision model demo](mujoco.md)
  - [IsOS package manager](packages.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing]: <../../contributing.md>
[doc:design.eos.dispatcher]: <../../specs/core/eos/dispatcher.md>
[doc:eos]: <../../../eos/README.md>
[doc:interfaces.server.eos]: <../../api/server/eos.md>
[doc:interfaces.server.eos.eos-demo-arm-activation]: <../../api/server/eos.md#doc-interfaces-server-eos-eos-demo-arm-activation>
[doc:interfaces.server.eos.eos-mock-arm-observation]: <../../api/server/eos.md#doc-interfaces-server-eos-eos-mock-arm-observation>
[doc:interfaces.server.eos.eos-owner-lifecycle]: <../../api/server/eos.md#doc-interfaces-server-eos-eos-owner-lifecycle>
[doc:interfaces.server.eos.pool-origin]: <../../api/server/eos.md#doc-interfaces-server-eos-pool-origin>
[doc:interfaces.servers]: <../../api/server.md>
[doc:isos.commands]: <../cli.md>
[doc:isos.first-use]: <../../start.md>
[doc:nodes.eos.dispatcher]: <../../specs/node/eos/dispatcher.md>
[doc:nodes.eos.hardware.eos-mock-arm-hardware-boundary]: <../../specs/node/eos/hardware/mock.md#doc-nodes-eos-hardware-eos-mock-arm-hardware-boundary>
[doc:nodes.eos.hardware.hardwaremock-group]: <../../specs/node/eos/hardware/mock.md#doc-nodes-eos-hardware-hardwaremock-group>
[doc:nodes.eos.interface]: <../../specs/node/eos/interface.md>
[doc:nodes.eos.pool]: <../../specs/node/eos/pool.md>
[doc:packages.configure-and-compose]: <packages.md#doc-packages-configure-and-compose>
[doc:project]: <../../../README.md>
[doc:sdk]: <../../api/node/authoring.md>
[doc:sdk.eos]: <../../specs/core/eos/node-sdk.md>
[doc:sdk.eos.hardware]: <../../specs/core/eos/adapters.md>
[doc:sdk.eos.hardware.protobuf-commands]: <../../specs/core/eos/adapters.md#doc-sdk-eos-hardware-protobuf-commands>
[doc:sdk.eos.pools]: <../../specs/core/eos/pool-sdk.md>
[doc:sdk.eos.pools.binary-image-resources]: <../../specs/core/eos/pool-sdk.md#doc-sdk-eos-pools-binary-image-resources>
[doc:sdk.eos.rust-skill-executable-contract]: <../../specs/core/eos/node-sdk.md#doc-sdk-eos-rust-skill-executable-contract>
[doc:sdk.native]: <../../api/node/native.md>
[doc:sdk.native.binary-media-abi-v3]: <../../api/node/native.md#doc-sdk-native-binary-media-abi-v3>
[doc:sdk.node.protobuf]: <../../api/node/protobuf.md>
[doc:sdk.package.scaffolds]: <../../api/package/scaffolds.md>
<!-- doc-links:end -->
