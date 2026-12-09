# Develop an external package

1. **Implement and inspect the node.** Keep typed payloads and bounds, ports, settings and defaults, validation, lifecycle, and Stop behavior together. Inspect and export the declaration without starting a device or a model service. Exercise the behavior locally.
2. <a id="build-one-package"></a>**Build a release.** Use the exported inventory to prepare a [minimal native release][doc:sdk.package.minimal-native-release-example]. Declare implementation entrypoints, host assets and digests, resources, dependencies, required capabilities and supported route claims in the [package manifest][doc:sdk.package.package-release-contract]. Supply real release provenance before publishing.
3. <a id="add-communication-and-configuration"></a>**Select the package in a graph.** [Install or link the package][doc:packages]. Choose its exact pin in a [saved node instance][doc:sdk.node.saved-node-instance], then configure its [settings][doc:sdk.node.settings-and-selectors] and [typed connections][doc:sdk.node.graph-edges]. Refresh requirements, validate and Apply the saved revision, then [run the deployment][doc:isos.first-use].
4. <a id="verify-run-evolve"></a>**Verify at the owner boundary.** Exercise a successful typed call, invalid settings or payload rejection, dependency or callback failure, stale run or revision rejection, and Stop. Use the readiness and failure evidence to [qualify the package for admission][doc:sdk.package.verified-package-admission]. For changes in the IsOS repository, follow the [source verification workflow][doc:contributing.verify-the-changed-boundary].

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Package authoring and registry contracts][doc:sdk.package]
<!-- doc-reading:end -->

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
  - [Source build and checked publication](qualification.md)
  - [Package scaffolds](scaffolds.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing.verify-the-changed-boundary]: <../../contributing.md#doc-contributing-verify-the-changed-boundary>
[doc:isos.first-use]: <../../start.md>
[doc:packages]: <../../start/cli/packages.md>
[doc:project]: <../../../README.md>
[doc:sdk.node.graph-edges]: <../node/data-and-connections.md#doc-sdk-node-graph-edges>
[doc:sdk.node.saved-node-instance]: <../node/saved-instances.md#doc-sdk-node-saved-node-instance>
[doc:sdk.node.settings-and-selectors]: <../node/declaration.md#doc-sdk-node-settings-and-selectors>
[doc:sdk.package]: <../package.md>
[doc:sdk.package.minimal-native-release-example]: <native-example.md#doc-sdk-package-minimal-native-release-example>
[doc:sdk.package.package-release-contract]: <manifest.md#doc-sdk-package-package-release-contract>
[doc:sdk.package.verified-package-admission]: <../server/package-admission.md#doc-sdk-package-verified-package-admission>
<!-- doc-links:end -->
