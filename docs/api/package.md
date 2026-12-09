# Package authoring and registry contracts

A package ID such as `vendor/custom` has publisher and package-name components; `{id,version}` identifies its exact release. This namespace is independent of the node's `core.layer.group.type` placement. Declared library and resource paths use their documented package roots; release asset URLs identify download locations. Neither is a graph reference. See [namespace scopes][doc:sdk.node.namespaces] before choosing contribution names.

Use these interfaces to add an external package. IsOS resolves package selectors to verified numeric builds; `kind` is descriptive metadata only. A package contributes registered node types, resources, processes, data types, and optional node sets through `node_contributions`. The owning core validates any payload-specific semantics before readiness.

[中文][doc:sdk.package:zh] · [Package manager guide][doc:packages] · [Registered node contract][doc:sdk.node.type]

## Find the contract you need

Start with the [external package authoring workflow][doc:sdk.package.authoring].

<a id="release"></a><a id="release--package-release-contract"></a><a id="doc-sdk-package-package-release-contract"></a>

**[Package release manifest][doc:sdk.package.manifest].** Start here to declare an exact release, its assets, provenance and dependencies.

<a id="release--package-owned-configuration-form"></a>

**[Package configuration and checkers][doc:sdk.package.configuration].** Declare the configuration form, validation inputs and checker protocol.

<a id="contribution-fields"></a><a id="resources"></a><a id="resources--generic-package-resources"></a><a id="doc-sdk-package-generic-package-resources"></a><a id="process"></a><a id="process--generic-process-contribution"></a><a id="doc-sdk-package-generic-process-contribution"></a><a id="process--generic-skill-selection"></a><a id="release--runtime-service-fields-021"></a>

**[Package contributions][doc:sdk.package.contributions].** Declare node contributions, resource files, processes and runtime services.

<a id="verification"></a><a id="verification--verified-package-admission"></a><a id="doc-sdk-package-verified-package-admission"></a><a id="verification--reader-and-feature-preflight"></a><a id="doc-sdk-package-reader-and-feature-preflight"></a><a id="verification--reader-identity-fields"></a><a id="verification--diagnostic-fields"></a>

**[Verified package admission][doc:sdk.package.verification].** Review how IsOS verifies installed bytes, reader capabilities and receipts.

<a id="source-build"></a>

**[Source build and checked publication][doc:sdk.package.qualification].** Build from source, qualify the exact archive against its owning runtimes, and prepare checked publication.

**[Package scaffolds][doc:sdk.package.scaffolds].** Create and customize a package scaffold, including checkers and release metadata.

<a id="doc-sdk-package-generated-payload-bindings"></a>

**[Package payload bindings][doc:sdk.package.bindings].** Use official SDK bindings or generate bindings for a package-owned datatype.

<a id="minimal-native-release-example"></a><a id="doc-sdk-package-minimal-native-release-example"></a>

**[Minimal native release example][doc:sdk.package.native-example].** Inspect the files and graph entry for a minimal native contribution.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [API reading map][doc:interfaces]

**Read next:**

- [P01 frozen verification cases][doc:crates.isos.tests.fixtures.package-verification]
- [Reader feature cases][doc:crates.isos.tests.fixtures.reader-features]
- [Package release manifest][doc:sdk.package.manifest]
- [Package configuration and checkers][doc:sdk.package.configuration]
- [Package contributions][doc:sdk.package.contributions]
- [Source build and checked publication][doc:sdk.package.qualification]
- [Package scaffolds][doc:sdk.package.scaffolds]
- [Package payload bindings][doc:sdk.package.bindings]
- [Minimal native release example][doc:sdk.package.native-example]
- [Develop an external package][doc:sdk.package.authoring]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: api</summary>

Browse documents and subfolders here.

- [Parent folder](../README.md)
- Documents in this folder:
  - [Node authoring overview](node.md)
  - [Server interfaces](server.md)
  - [Datatype interfaces](type.md)
- Subfolders:
  - [node/](node/)
  - [package/](package/)
  - [server/](server/)
  - [type/](type/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:crates.isos.tests.fixtures.package-verification]: <../../crates/isos/tests/fixtures/package_verification/README.md>
[doc:crates.isos.tests.fixtures.reader-features]: <../../crates/isos/tests/fixtures/reader_features/README.md>
[doc:interfaces]: <../api.md>
[doc:packages]: <../start/cli/packages.md>
[doc:project]: <../../README.md>
[doc:sdk.node.namespaces]: <node/declaration.md#doc-sdk-node-namespaces>
[doc:sdk.node.type]: <node/declaration.md#doc-sdk-node-type>
[doc:sdk.package.authoring]: <package/authoring.md>
[doc:sdk.package.bindings]: <package/bindings.md>
[doc:sdk.package.configuration]: <package/configuration.md>
[doc:sdk.package.contributions]: <package/contributions.md>
[doc:sdk.package.manifest]: <package/manifest.md>
[doc:sdk.package.native-example]: <package/native-example.md>
[doc:sdk.package.qualification]: <package/qualification.md>
[doc:sdk.package.scaffolds]: <package/scaffolds.md>
[doc:sdk.package.verification]: <server/package-admission.md>
[doc:sdk.package:zh]: <../../docs_cn/api/package_cn.md>
<!-- doc-links:end -->
