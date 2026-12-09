# Minimal native release example

[中文][doc:sdk.package.native-example:zh] · [Package overview][doc:sdk.package]

Inspect the files and graph entry for a minimal native contribution.

<a id="minimal-native-release-example"></a><a id="doc-sdk-package-minimal-native-release-example"></a>

The smallest native contribution needs a library, a type declaration, and a release manifest. The following example follows the native EI release validation fixture in [`release.rs`](../../../crates/isos/src/domain/registry/release.rs). It deliberately declares no ports, so it demonstrates registration and lifecycle without claiming a graph delivery route. The repository's [`demo_stage.c`](../../../ei/native/demo_stage.c) supplies a minimal v1 lifecycle implementation you can adapt.

```text
payload/
└── lib/
    └── custom.so
release.json
```

Compile the example for the same Linux architecture as the selected owner:

```sh
mkdir -p payload/lib
cc -shared -fPIC -I contract/node ei/native/demo_stage.c -o payload/lib/custom.so
sha256sum payload/lib/custom.so
```

This command assumes a repository checkout as a source reference; an independent package can vendor the public header and supply its own source. The library exports `isos_node_v1`; `create` receives admitted configuration, `start` makes it ready, `health` reports state, and `stop` must quiesce it before destruction. The example's echo callback is unused because this type declares no inputs or outputs.

```json
{
  "contract": "isos.package@v1",
  "schema_version": "0.2.2",
  "id": "vendor/custom",
  "kind": "component",
  "version": "1.0.0",
  "source_commit": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "node_contributions": {
    "libraries": [{"path": "lib/custom.so", "sha256": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"}],
    "node_types": [{"id": "ei.cognition.custom.filter@v0.2", "core": "ei", "layer": "cognition", "group": "custom", "kind": "software", "description": "Community filter lifecycle example", "lifecycle": "internal", "capabilities": [], "settings": [], "inputs": [], "outputs": [], "implementation": {"kind": "native_plugin", "abi": "isos_node_v1", "library": "lib/custom.so"}}]
  },
  "assets": [{"os": "linux", "arch": "x86_64", "url": "https://github.com/vendor/custom/releases/download/v1.0.0/custom.tar.gz", "size_bytes": 1, "sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"}]
}
```

Replace the illustrative commit and digest with the package's actual source commit and compiled bytes. The release requires at least one host-matched asset even for local linking. Replace the example URL, size and archive digest with actual release metadata; use your target architecture rather than assuming `x86_64`. Follow [package operations][doc:packages] to link or install the verified release using the CLI's actual manifest/payload options. A changed local library requires relinking; editing a file beneath a linked payload does not authorize its new bytes.

After verification, add this entry to the existing graph's `nodes` map, alongside its required robot and EOS-instance envelope:

```json
{
  "ei/cognition/custom/filter": {
    "node_type": "ei.cognition.custom.filter@v0.2",
    "label": "Custom filter",
    "package": {
      "id": "vendor/custom",
      "version": "1.0.0"
    }
  }
}
```

This is a `nodes` fragment, not a complete graph. The map key is the instance identity: do not repeat it in an `id` field. The package pin selects exactly the declared release. IsOS checks the selected EI reader, library bytes, implementation support, placement, and settings before admitting it. Full graph structure and migration rules are in [node profiles][doc:sdk.node.node-profile-in-the-saved-graph].

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Package authoring and registry contracts][doc:sdk.package]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: api/package</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Develop an external package](authoring.md)
  - [Package payload bindings](bindings.md)
  - [Package configuration and checkers](configuration.md)
  - [Package contributions](contributions.md)
  - [Package release manifest](manifest.md)
  - [Source build and checked publication](qualification.md)
  - [Package scaffolds](scaffolds.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:packages]: <../../start/cli/packages.md>
[doc:project]: <../../../README.md>
[doc:sdk.node.node-profile-in-the-saved-graph]: <../node.md#doc-sdk-node-node-profile-in-the-saved-graph>
[doc:sdk.package]: <../package.md>
[doc:sdk.package.native-example:zh]: <../../../docs_cn/api/package/native-example_cn.md>
<!-- doc-links:end -->
