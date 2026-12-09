# Source build and checked publication

Build from source, qualify the exact archive against its owning runtimes, and prepare checked publication.

[中文][doc:sdk.package.qualification:zh] · [Package overview][doc:sdk.package]

[Start with a scaffold][doc:sdk.package.scaffolds] · [Operator workflow][doc:packages.qualification-and-publication] · [Replay design][doc:design.isos.pkg]

<a id="source-build"></a>

1. Prepare the source build entrypoint and exact release metadata.
2. Save the candidate graphs and supply the declared configuration and owner probe files.
3. Run `pkg check` and retain its qualification evidence and isolated store.
4. Publish the same candidate with `pkg release --checked`.

## Source build

For `pkg install --source` and `pkg check`, the package checkout supplies a regular executable `build.sh` at its root. IsOS runs it with that checkout as the working directory and passes `--output <absolute-directory>` plus `--version <exact-version>` when a version is selected; check always passes both. There is no package-name-specific build command. The output directory must contain a regular `release.json` and the host-selected archive whose basename matches its manifest asset URL. Library/resource paths inside that archive must match the declarations; fill asset length, archive SHA-256 and contained-file digests from the actual bytes.

The scaffold’s build script uses `ISOS_CLI`. IsOS defaults it to the executable that invoked the build. An explicit environment value selects another compatible executable.

Development source installation accepts a regular source directory without Git and builds its current disk contents. Selecting `source` omits the `--version` build argument; the output manifest still supplies its numeric build version and a valid provenance-shaped `source_commit`, which development installation does not compare with HEAD. Source installation feeds the result through the ordinary archive verifier before publishing a local receipt. Checked publication remains stricter: `pkg check` requires a clean Git checkout, the same clean HEAD before and after building, and matching `source_commit`. Keep qualification build outputs outside tracked source or properly ignored. A failed build preserves the previous development candidate.

## Check and replay

Current checked publication accepts canonical `0.2.x` versions and requires the next contiguous `v0.2.x` tag sequence, starting at `0.2.0`, with the exact catalog version unused. Source/release URLs identify the package GitHub repository and exact immutable version tag. `pkg check` requires an empty absolute output directory, captures `build.log`, verifies and installs the archive in an isolated store, and performs the required ABI/admission/runtime replays. It emits qualification evidence only after all gates pass. Schema `0.2.1` candidates require `--package-config`; replay graphs must cover every declared runtime service. Older schema checks reject that option. Schemas `0.2.2` through `0.2.4` require `--package-config` when the manifest declares `package_config` or runtime services. Other candidates on these schemas must omit the option. Checked publication selects the replay for the declared owner contributions.

Service qualification uses saved graph `0.2.1` with exactly one EOS instance per replay graph. The replay verifies the complete selected service preset, applies canonical saved bytes, and routes readiness, observations, commands, and logs to that instance. Readiness, observations, and command receipts must confirm the selected EOS core session from the manager’s active run receipt. Each replay graph may select multiple services on that EOS instance and must include every device in every selected service preset. Select each dependent with its providers. Repeat `--graph` as needed to cover all declared services. Legacy schema `0.2.0` process replay retains its `0.2.1` owner projection; it does not establish service qualification.

## Software probes

For direct software probes, use the exact datatype IDs declared on the ports. Supply each package-owned descriptor from a verified package selected by the graph, including the candidate, and keep its ID distinct from canonical IDs. Use `json_v1` for input, output, and any declared endpoint feedback. Supply input and expected values that meet the descriptor and byte bounds, and an `invalid_input` that violates the input descriptor. The live owner must return the expected value and reject invalid input. Use the same probe format for canonical and package-owned payloads.

Packages with EI Python external workers can qualify using a saved graph with a Mock EOS instance. Select the exact candidate pin in EI and cover every contributed worker type across the supplied graphs. The package archive carries the author’s `qualification/ei-worker.json`, a regular JSON file of at most 64 KiB. It has `schema_version: 1` and a `cases` array of up to 64 cases. Each case names a `node_type`, `input_port`, `input`, `output_port`, `expected_output` and `invalid_input`. The Python scaffold supplies the probe for its default echo. Update the expected output if the graph customizes the echo prefix.

IsOS verifies Apply and Run, exercises input and output on the selected EI owner session, requires rejection of invalid and stale input, and confirms Stop. The qualification attestation binds the verified probe and EI owner build for each graph. Checked release verifies the binding and repeats the owner replay from the staged archive and the downloaded archive.

Native EOS software packages can qualify with a Mock EOS graph. The package archive includes `qualification/eos-software.json` using the same case fields. Select the exact package pin on the software node and declare the case’s input port in that graph node’s `debug_inputs`. The C++ scaffold supplies a case for its counter. The managed EOS replay requires the expected typed output in the software debug input reply and verifies it through a fresh read. It verifies rejection of invalid and stale inputs and confirms Stop. The EOS attestation binds the probe and is checked again during both release replays.

Rust IsOS external UI nodes using `isos.ui.external.v1` and `unix-socket-v1` can qualify through the Workbench input and read operations. The scaffold supplies `qualification/isos-ui.json` with the same case fields. In the Mock graph, select the exact package pin and set `settings.scale` to `2` for the scaffold's probe, or update the case to match the graph settings. The expected result must differ from any startup value on the first read of the output port. IsOS verifies the exact running child and typed output, rejects invalid and stale input, and requires confirmed Stop with removal of the child and its socket. Checked release verifies the archived probe and repeats the replay.

For IsOS UI service and action endpoints, commit `qualification/isos-ui-endpoints.json` and include every declared endpoint in `debug_endpoints` on the corresponding graph node. The file uses `schema_version: 1`, has between 1 and 64 `cases`, and is limited to 64 KiB. Each case supplies `node_type`, `endpoint`, a typed `input`, an `expected_output`, and an `invalid_input` rejected by the declared input type. An action case also supplies a typed `cancel_input` whose operation stays active until cancellation. An action that declares a feedback port supplies a non-null typed `expected_feedback`. Example for an action without feedback:

```json
{
  "schema_version": 1,
  "cases": [{"node_type": "isos.ui.pkg-vendor-scale.scale@v0.2", "endpoint": "scale_later", "input": {"value": 3}, "expected_output": {"value": 6.0}, "invalid_input": {"value": "three"}, "cancel_input": {"value": 4}}]
}
```

The replay exercises services through `call`, and actions through `action_send`, `action_status`, and `action_cancel` on the same applied run. Service calls use a 5-second deadline, and each action status wait allows up to 8 seconds. The replay requires the specified typed result, confirms cancellation on a separate action ID, and verifies invalid input and stale and stopped fences. Provide the input/read probe as well if the node exposes both ordinary input and output operations. The checked attestation binds the exact bytes of each applicable probe.

A package can combine any of these software contributions. Declare the SDK targets under the same package UUID in `isos-package.toml` and supply a probe file for each owner. When combining scaffolds, assign distinct payload IDs to types with different descriptors. Use one Mock graph with all nodes, or repeat `--graph` with separate graphs. Together the graphs must select the exact pin and exercise every contributed node type. Keep the candidate probe nodes isolated from graph connections so each expected output is attributable to the selected owner. When a graph selects multiple owners, IsOS runs the graph separately for each owner and confirms Stop on each run. Checked release requires an attestation for every declared owner.

A release that combines supported software with native ABI v2 EOS hardware and runtime services can use one shared graph or separate graphs. In a shared graph, the services and software workers must become ready in the same run. IsOS exercises each owner’s probes, records the shared run and verified receipt, and confirms Stop once for the deployment. Keep ordinary software probe nodes isolated from graph connections. Separate software graphs use the shipped Mock hardware.

## Routed EOS data

A routed case follows samples through one EOS instance. The replay correlates the pool cursor and original publication identity with the typed output from the same run.

```mermaid
flowchart LR
    subgraph EOS["One EOS instance and run"]
        Producer["Observation producer"] -->|Typed sample| Pool["Status or vision pool"]
        Pool -->|Newer sample| Export["Typed pool export"]
        Export -->|In-process event| Software["Native software node"]
    end
    Pool -->|Cursor and publication identity| Replay["Qualification replay"]
    Software -->|Typed output| Replay
```

For routed data-delivery qualification, wire one input on the ABI v1 EOS native software node and leave its resource bindings, debug inputs and debug endpoint grants empty. The qualification graph must have one EOS instance, which hosts the producer, pool, export and software node. Bind the export's `data` resource with `selection: newer` and `access: copy`.

**Camera route in a shared graph.** An ABI v1 EOS software node can receive an `image_frame@v0.2` event from a same-instance `eos.pool.vision.export@v0.2` output named `data`. Use a vision pool that reads the `frame` output of an ABI v2 camera backed by a declared service from the same exact package release. Set `max_sample_bytes` to at most 512 KiB.

**Arm status route in a Mock graph.** Use the `observation` output of the shipped `eos.hardware.mock.arm_observer@v0.2` as a source for a `status` pool of type `arm_monitor_state@v0.2`. Set `max_sample_bytes` to at most 4 KiB. The export's `max_copy_bytes` also covers temporary JSON decoding allocations. The Mock status fixture sets it to 256 KiB. Connect the `data` output of the bound `eos.pool.status.export@v0.2` to the native software input of the same type, declared as an in-process observation event. The [C++ facade][doc:sdk.native] provides this port declaration.

**Joint status route in a shared graph.** Use the `observation` output of an ABI v2 `eos.hardware.manipulator.device@v0.2` backed by a selected service in the same exact package release. Bind that output to a `status` pool of type `joint_state@v0.2` and set `max_sample_bytes` to at most 16 KiB. Connect `data` from the same-instance `eos.pool.status.joint_export@v0.2` to the native software node’s `joint_state@v0.2` observation event input. The hardware replay checks the service preset and Dispatcher admission for the device. Set the manipulator's `observation.max_rate_hz` to the supported sampling rate for that route. Qualification requires distinct source observations to reach the consumer during the same run.

Add `qualification/eos-pool-route.json` to the archive. List one case for each qualified routed software type and input. This example qualifies the `frame` input of a digest node.

```json
{
  "schema_version": 1,
  "cases": [{"node_type": "eos.software.pkg-vendor-camera.digest@v0.2", "input_port": "frame", "output_port": "witness"}]
}
```

Use a package-owned JSON descriptor for the witness output. Set the byte bound to at most 4 KiB for the camera and Mock routes or 16,400 bytes for the service joint route, including its record wrapper. Choose a datatype ID without `image`, `audio` or `video` so EOS debug read returns the full JSON payload.

- For the camera route, copy `sample`, `width_px`, `height_px` and `encoding` from the frame, and set `data_sha256` to the lowercase SHA-256 digest of the exact encoded `data` string.
- For either status route, return a closed record with one field, `observation`, containing the exact received value of the input type. For joint status, declare `observation` with the resolved canonical `joint_state@v0.2` schema. The proof preserves the embedded `sample` clock, frame ID, sequence, and source time.

IsOS matches two distinct, advancing owner-retained samples to the software's typed output in the same run. It checks both the selected pool's cursor and the producer's original publication identity, verifies stale and stopped request fencing, and seals the probe for checked-release replay. An EOS software contribution exercised entirely through routed cases needs only the routed probe.

## Hardware and services

Each contributed hardware type must belong to a declared service. Select the exact package on both the device node and its adapter, include every declared type and device ID from the selected preset, and select each dependent together with its providers on one EOS instance. Each selected device must return an admitted observation or complete a supported Dispatcher command. Devices whose types declare a safety adapter must complete a supported command. Repeat `--graph` as needed to cover all contributed services and software types. Supply one `--package-config` file. IsOS uses the same saved bytes for every replay and validates required settings against each graph’s selected services. The attestation records each graph’s role, revision, and selected owners, services and devices. Checked release recomputes the plan from the verified archive and repeats the owner replays.

Schema `0.2.2` native qualification probes use explicit implementation ABIs. A library declaring both v1 and v2 is not qualified by a probe that proves only one ABI.

## Dependency evidence

For schema `0.2.4` with dependencies, qualification requires every exact dependency to be present as a verified archive installation. Check copies the transitive closure to the isolated store and verifies the copies. It checks UUID-bearing edges and records the verified closures in the `dependencies` array of `isos.package-qualification@v2`. The entries are ordered by package ID and carry `id`, `version`, optional verified `uuid`, `manifest_sha256`, `asset_sha256`, and `payload_sha256`. Dependency staging is limited to 65,536 filesystem entries and 16 GB or available disk space, whichever is smaller. Keep the checked `isolated-store` with the other evidence. Checked release uses these recorded copies for its local and downloaded archive replays. Legacy qualification attestation `@v1` remains in use for checks without schema `0.2.4` dependencies.

With `pkg check --center SOURCE`, install the exact dependency closure in UUID storage from the selected signed source before Check. Check verifies the current signed name and release bindings against the installed archives and preserves each original manifest, receipt and Center authority record in the isolated store. The `isos.package-qualification@v3` dependency proof binds the source, index revision and exact staged archive and authority digests. Checked release uses the sealed copies for both replays, so dependency resolution works after the original store or index cache is removed. The candidate keeps its authored dependency IDs.

`pkg release --checked` consumes and rechecks the recorded candidate rather than rebuilding different bytes. Direct `upload` and `publish` accept legacy schemas only. Official checked publication requires manifest schema `0.2.4`. Local Check continues to accept older manifests on supported qualification paths. Commands, authentication and recovery are in [package operations][doc:packages.qualification-and-publication]. The main SDK's native example verifies local registration, not publication or a runnable graph route.

<!-- doc-navigation:start -->
<details>
<summary>Folder: api/package</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Package payload bindings](bindings.md)
  - [Package configuration and checkers](configuration.md)
  - [Package contributions](contributions.md)
  - [Package release manifest](manifest.md)
  - [Minimal native release example](native-example.md)
  - [Package scaffolds](scaffolds.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.isos.pkg]: <../../specs/core/isos/packages.md>
[doc:packages.qualification-and-publication]: <../../start/cli/packages.md#doc-packages-qualification-and-publication>
[doc:sdk.native]: <../node/native.md>
[doc:sdk.package]: <../../api.md#doc-api-packages>
[doc:sdk.package.qualification:zh]: <../../../docs_cn/api/package/qualification_cn.md>
[doc:sdk.package.scaffolds]: <scaffolds.md>
<!-- doc-links:end -->
