# Saved node instances

[Node overview][doc:sdk.node] · [中文][doc:sdk.node.saved-instances:zh]

Use this reference to configure a node in a saved graph, check deployment requirements, or migrate a graph or package pin.

<a id="instance"></a><a id="instance--saved-node-instance"></a><a id="doc-sdk-node-saved-node-instance"></a>

## Saved node instance

[中文][doc:sdk.node.saved-node-instance:zh] · [Profile][doc:sdk.node.node-profile-in-the-saved-graph] · [Type][doc:sdk.node.type]

Graph format `0.2.1` has one top-level `nodes` object, plus `robots`, `eos_instances` and [requirements][doc:sdk.node.requirements]. IsOS and EI keys have four nonempty segments; EOS keys have five, including the declared EOS instance. Software-only graphs declare an empty `eos_instances` object. All segments use registered identifier rules. The key is the sole node instance identity; an `id` field or a top-level `cores` object is rejected. `node_type` selects a registered `<core>.<layer>.<group>.<type>@v0.2` at that exact placement. JSON and TOML both use the whole path as one map key; TOML quotes it, for example `[nodes."eos/primary/dispatcher/parts/control"]`. Node type and package versions remain independent of graph format. Released graph `0.2.0` and development `0.3.0`/`0.3.1` files require explicit migration.

| Field | Meaning |
| --- | --- |
| `nodes` map key, `node_type` | Canonical instance path and registered wrapper type. |
| `label`, `description` | Display text. `label` must be nonblank; `description` may be omitted or an empty string. |
| `settings` | Only settings declared by the selected type. |
| `hardware_id` | Optional robot-local reference for a package-service EOS hardware node. The saved node keeps its own graph path. See [hardware bindings][doc:sdk.eos.hardware]. |
| `inputs` | References to declared source ports. |
| `package` | Package ID and release selector for a contributed type, verified before admission. See [requirements][doc:sdk.node.requirements] for the development `source` selector. |
| `resources`, `service_bindings` | Bind a declared dependency to a selected pool or versioned service where the owner supports it. The owner grants access when it admits the binding. |
| `debug_inputs`, `debug_endpoints` | Optional allowlists for named inputs and endpoints. Each defaults to empty. |

The manager looks up a contributed type by its full `node_type` and the selected `package` reference. Two releases may declare the same ID and placement. Their ports and settings remain distinct. Built-ins omit `package`. For package hardware, `package` selects the type and `adapter.package` selects the adapter and service. EOS checks both selections.

Owner-specific instance fields are validated by the selected owner. For example, EOS hardware can declare an adapter and pool access can require a resource binding. A node may opt into [debug inputs or endpoints][doc:sdk.node.debug-input-admission]. The [instance schemas][doc:contract.node] define the shared fields.

**Example from the MuJoCo demo.** The graph key `eos/primary/hardware/base/mobile-base` selects `eos.hardware.base.normalized_axes@v0.2`. Its `hardware_id: "base-0"` selects the robot's [hardware registry entry][doc:sdk.eos.hardware]. The adapter settings retain `service_instance: "robocasa"` and `frequency_hz: 10`. The node's `command` input references the `mobile_base` output of `eos/primary/dispatcher/parts/control`. Apply resolves the package and checks the named endpoints against the declared route. See the [complete demo graph](../../../config/graph-pool/demo-mujoco.nodes.json).

**Stable references.** Keep existing instance keys across ordinary edits and avoid reassigning surviving keys when adding or deleting nodes. A port reference is the node path, direction, and declared port name. A saved edge is the ordered pair of its output and input references. Node-local settings belong to that saved node in the graph revision. Shared package service settings follow the [package configuration contract][doc:packages.configure-and-compose].

<a id="requirements"></a><a id="doc-sdk-node-requirements"></a>

## Graph requirements

Saved graph `0.2.1` requires a top-level `requirements` object. It declares the supported IsOS product range and one package selector per required ID: an exact numeric release or the registered development `source` selector.

```json
{
  "requirements": {
    "isos_min_inclusive": "0.2.3",
    "isos_max_exclusive": "0.2.4",
    "packages": {
      "island/mujoco-sim": "source"
    }
  }
}
```

**Development package selector:** A package reference may use `version:"source"`; its entry in `requirements.packages` must also be `source`. This selects the explicitly registered local source directory for that ID and builds the current disk content, including uncommitted changes. The manager resolves it to a verified numeric build for admission; the saved graph retains the selector. Source and numeric references for the same ID conflict. Missing bindings reject preparation. See [package preparation][doc:packages] for registration and approval.

The product bounds are SemVer values with an inclusive minimum and exclusive maximum. New graphs and explicit migrations default to the running IsOS version through the next patch, exclusive; saves preserve an authored range. Package-free graphs use an empty `packages` map. Product, graph and package versions remain independent.

The package map summarizes all concrete package references, including node and adapter pins; it does not replace them. Saving and composition regenerate the summary without requiring installed packages. Two versions of the same package ID anywhere in one graph are rejected, including across EOS instances. A hand-edited graph must have a matching summary before admission; use `isos pkg requirements --graph FILE` to refresh it explicitly. Ordinary reads, install, validation, Apply and Run do not rewrite graph files. See [profile selection and installation][doc:packages.profiles] for the local installation workflow.

Saved graphs may also declare `requirements.package_lineage` with `schema_version: "0.1.0"` and a `packages` map keyed by qualified name. Each entry binds the exact `version`, verified UUIDv4 `uuid`, and canonical `release_sha256`. Local link and source selections bind the verified tree through `local_payload_sha256` as well. A binding from a signed Center uses lineage schema `0.1.1` and records the configured `source` and `key_id` under `center`. Entries cover the complete dependency closure and the manager compares that closure before owner admission. Sync rejects a different release digest or a missing bound local package before acquisition. Older readers reject the unsupported requirements field. Use the [package operations guide][doc:packages] to preview and record bindings.

Lineage schema `0.1.2` selects the UUID store for the entire closure. Each entry retains its qualified manifest name, exact release, UUID, manifest digest and signed Center provenance, and adds `asset_sha256` for the selected archive and `payload_sha256` for its verified installed tree. Check, Apply and Run read those exact installed UUID slots without contacting the Center. A named slot with the same name and version cannot substitute for a missing or invalid UUID slot. Sync can restore missing releases only from the matching signed source with the approved artifact digests. A closure uses one store.

<a id="robot-bound-graph"></a><a id="doc-sdk-node-robot-bound-graph-031"></a>

## Robot-bound graph `0.2.1`

[中文][doc:sdk.node.robot-bound-graph-031:zh] · [Parts dispatcher][doc:nodes.eos.dispatcher.dispatcherparts-group]

Graph `0.2.1` retains a nonempty `robots` map and a nonempty `eos_instances` map beside the flat `nodes` map. A robot key is a canonical 1–48 character ASCII identifier; its value requires a nonblank `name` and may carry an `id` only when it equals the key. An EOS instance key follows the same identifier rule, and its value requires `robot_id`, naming a declared robot, and optionally declares `pools` and `pool_budget_bytes` following the [EOS pool contract][doc:sdk.eos.pools]. Each EOS node belongs to one instance, and each instance names one robot. Check, Apply and Run currently admit one EOS instance per deployment. See [IsOS runtime design][doc:design.isos.runtime] for the topology boundary.

IsOS and EI node paths keep four segments. EOS node paths add the instance segment: `eos/<instance>/<layer>/<group>/<id>`. The registered type still uses `eos.<layer>.<group>.<type>@v0.2`; the instance segment does not change type identity. A saved edge names the full path. EOS local edges may connect only nodes in the same instance; cross-instance cooperation is outside Dispatcher. The graph validator rejects a missing instance, wrong placement, cross-instance local edge, and a dispatcher part bound outside its instance. It checks named part ports against the exact registered hardware command input and requires that hardware input to reference the selected dispatcher output. One hardware node has one dispatcher owner per run. The multi-part control Dispatcher additionally declares a `request` input and `receipt` output; these names are reserved and cannot be selected part names. Its request consumes a typed command envelope from a local EOS interface or skill, while the receipt uses its separately qualified cross-core route. Static ports retain their catalog contracts alongside the hardware-derived part ports. Single-part Dispatcher nodes retain their existing `command` interface.

This excerpt shows the robot and EOS instance maps in a single-EOS graph. The deployable starter also contains node definitions and edges:

```json
{
  "version": "0.2.1",
  "requirements": {
    "isos_min_inclusive": "0.2.3",
    "isos_max_exclusive": "0.2.4",
    "packages": {}
  },
  "robots": {
    "robot-a": {
      "name": "Robot A"
    }
  },
  "eos_instances": {
    "primary": {
      "robot_id": "robot-a"
    }
  }
}
```

The selected EOS instance runs in an EOS owner process. A Dispatcher serves only parts within that instance and therefore one robot. Different Dispatchers may divide one robot's parts, while fleet-wide scheduling and cooperation remain outside Dispatcher.

Existing saved `0.3.0` graphs remain readable during migration. A deliberate migration keeps the existing robot ID and name, assigns all EOS nodes to the `primary` instance, and rewrites EOS node and edge references to five-part paths; simply changing `version` is invalid. Apply and owner projections retain the robot and EOS instance identities, while the owner receives only its selected instance.

<a id="migration"></a><a id="doc-sdk-node-migrate-a-saved-profile-or-package-implementation"></a>

## Migrate a saved profile or package implementation

Saved flat graph `0.2.1` and nested owner runtime profile `0.2.1` are separate contracts distinguished by their owning interface and structure. IsOS converts the saved `nodes` map into selected-owner `cores`/layers projections; matching version strings do not make the representations interchangeable. Current saved instances use graph `0.2.1`, including robot/EOS instance maps and canonical path keys. The [graph conversion API][doc:interfaces.server.isos.graph-api-v1] returns a draft; conversion itself does not save or Apply it.

Conversion from `0.3.1` to `0.2.1` adds [requirements][doc:sdk.node.requirements], preserves graph structure and exact references, and rejects conflicting package versions. Preserve the original bytes and revision, preview conversion, inspect node paths and input references, review Dispatcher part bindings, then save against the original revision. Validate and Apply before Run. For `0.3.0`, conversion preserves robot identity, introduces EOS instance `primary`, and rewrites EOS references to five-part paths. Older nested representations need structural conversion through the supported reader; changing only the version string is invalid. Exercise successful delivery, rejection, failure and Stop after migration.

Package migration is independent: publish a new exact release when implementation bytes or contracts change, select its exact pin, review settings and ports, and repeat admission. Installing beside an older release does not upgrade graph pins. A linked development payload must be explicitly relinked after changes. A different data meaning requires a distinct payload ID; an ABI change requires an implementation of that ABI and owner support. The v2 native interface cannot substitute for v1 generic software input. See [native ABI choices][doc:sdk.native.choose-the-abi] and [package compatibility][doc:sdk.package.verified-package-admission].

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Node authoring overview][doc:sdk.node]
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
  - [Shared CPU bridge infrastructure](infra.md)
  - [Native plugin C ABI](native.md)
  - [Protobuf package datatypes](protobuf.md)
  - [Node registry and inspection](registry-and-inspection.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contract.node]: <../../../contract/node/README.md>
[doc:design.isos.runtime]: <../../specs/core/isos/deployment.md>
[doc:interfaces.server.isos.graph-api-v1]: <../server/isos.md#doc-interfaces-server-isos-graph-api-v1>
[doc:nodes.eos.dispatcher.dispatcherparts-group]: <../../specs/node/eos/dispatcher/parts.md#doc-nodes-eos-dispatcher-dispatcherparts-group>
[doc:packages]: <../../start/cli/packages.md>
[doc:packages.configure-and-compose]: <../../start/cli/packages.md#doc-packages-configure-and-compose>
[doc:packages.profiles]: <../../start/cli/packages.md#doc-packages-profiles>
[doc:project]: <../../../README.md>
[doc:sdk.eos.hardware]: <../../specs/core/eos/adapters.md>
[doc:sdk.eos.pools]: <../../specs/core/eos/pool-sdk.md>
[doc:sdk.native.choose-the-abi]: <native.md#doc-sdk-native-choose-the-abi>
[doc:sdk.node]: <../node.md>
[doc:sdk.node.debug-input-admission]: <registry-and-inspection.md#doc-sdk-node-debug-input-admission>
[doc:sdk.node.node-profile-in-the-saved-graph]: <../node.md#doc-sdk-node-node-profile-in-the-saved-graph>
[doc:sdk.node.requirements]: <saved-instances.md#doc-sdk-node-requirements>
[doc:sdk.node.robot-bound-graph-031:zh]: <../../../docs_cn/api/node/saved-instances_cn.md#doc-sdk-node-robot-bound-graph-031>
[doc:sdk.node.saved-instances:zh]: <../../../docs_cn/api/node/saved-instances_cn.md>
[doc:sdk.node.saved-node-instance:zh]: <../../../docs_cn/api/node/saved-instances_cn.md#doc-sdk-node-saved-node-instance>
[doc:sdk.node.type]: <declaration.md#doc-sdk-node-type>
[doc:sdk.package.verified-package-admission]: <../server/package-admission.md#doc-sdk-package-verified-package-admission>
<!-- doc-links:end -->
