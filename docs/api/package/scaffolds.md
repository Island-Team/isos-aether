# Package scaffolds

Create a buildable SDK package with `isos pkg new`. The scaffold includes an editable `isos-package.json`, starter source, and an owner-specific qualification probe.

[中文][doc:sdk.package.scaffolds:zh] · [Package overview][doc:sdk.package] · [Qualify and publish a candidate][doc:sdk.package.qualification]

## Create a package

Run `isos pkg new` from the directory where you want the package folder. By default, the last part of the package ID names a new folder inside the terminal's current directory. For example, `vendor/counter` creates `./counter/`. Use `--output PATH` to select another fresh directory. Relative paths resolve from the terminal's current directory. The parent must exist.

```sh
isos pkg new vendor/counter
isos pkg new vendor/counter --output ./counter-dev
```

### Files created by default

The default interface is `isos.ui.external.v1`, which uses the Rust scaffold. With the installed SDK, the scaffold creates these files.

| Path | Purpose |
| --- | --- |
| `isos-package.json` | The package source entry read by the SDK builder. |
| `Cargo.toml`, `Cargo.lock`, `.cargo/config.toml` | Cargo project, pinned dependencies, and offline SDK configuration. With an explicit `--sdk-source`, the scaffold writes `Cargo.toml` with a dependency on that SDK checkout. |
| `src/main.rs` | Starter implementation with the `isos-worker` Cargo binary. |
| `qualification/isos-ui.json` | Probe cases for the IsOS UI worker. |
| `.gitignore` | Ignore rules for local build outputs and Python bytecode. |

Use `--interface ei.owner.stage.v1` or `--interface isos_node_v1` for the other SDK entrypoints. The `--language python` and `--language cpp` presets remain available. Use `--with-check` to add configuration files and a one-shot checker. The build step writes `release.json` and its archive.

## Package source entry

The [source entry schema](../../../contract/schemas/isos/package-source.v1.json) defines `isos-package.json`. This is the default payload created for `vendor/counter`. Each new scaffold gets its own UUID, so keep the value the command writes.

```json
{
  "package": {
    "id": "vendor/counter",
    "version": "0.2.0",
    "uuid": "a5e5e8df-cad6-486a-acfa-7dbf48105c15",
    "kind": "component"
  },
  "nodes": [{"interface": "isos.ui.external.v1", "target": "isos-worker"}]
}
```

### Package identity

- `package.id` is the package ID passed to the command.
- `package.version` is the starting version for builds.
- `package.uuid` is the package's durable identity. Keep it across releases.
- `package.kind` is the catalog category. The scaffold uses `component`.

### Node build targets

`interface` selects the boundary the SDK build target exposes to an owner. `target` identifies the build input. The scaffold’s language and toolchain are build details. A package has no single required language. Runtime hosting uses the verified release’s worker entrypoint and lifecycle adapter or its native library and ABI.

| Source interface | Current SDK build input | Verified release implementation |
| --- | --- | --- |
| `isos.ui.external.v1` | Rust Cargo binary target | An IsOS-owned external UI worker with the `unix-socket-v1` adapter. |
| `ei.owner.stage.v1` | Python worker module | An EI-owned worker with the `ei-python-worker-v1` adapter. |
| `isos_node_v1` | C++ SDK software target | An EOS-loaded software library implementing the v1 C ABI. |

Existing source entries can still specify `language` as the legacy preset. When both fields are present, they must select the same interface. The `--language` scaffold flag remains available. New scaffolds write `interface` and require a builder that recognizes this field.

**Algorithm boundary**. Keep the entrypoint adapter thin. It maps graph payloads, declared settings, and lifecycle events to calls into the algorithm. The algorithm owns its computation, state, threads, or models. Choose a worker interface for a process with its own lifecycle, or an owner-supported ABI for in-process calls. Use `launch` for a separately supervised service selected by EOS hardware nodes. Other build systems can produce the same release format through the [custom build workflow][doc:sdk.package.qualification] and use any runtime interface already supported by the selected owner.

### Optional build inputs

Add the entries below when the package needs more than the default target. Keep declaration files in JSON and operator configuration values in TOML.

| Entry field | Use |
| --- | --- |
| `contributions` | Optional path to a JSON object such as `node.json`. It adds node types, datatypes, node sets, or implementation declarations to the SDK exports. The builder merges them into [`node_contributions`][doc:sdk.package.contributions]. |
| `launch` | Optional path to a JSON array such as `launch.json` for package-level runtime services. The builder writes the array to `node_contributions.runtime_services`. See [package contributions][doc:sdk.package.contributions] for service entrypoints, dependencies, and resources. |
| `files` | Additional regular files to archive at the same relative paths, such as service entrypoints, libraries, and resources. The builder verifies the resulting archive against its declarations. |
| `package_config` | Optional object for a JSON descriptor, a TOML template, and a checker. When the object is present, omitted `descriptor` and `template` use `config/descriptor.json` and `config/package.toml`. |
| `compatibility`, `dependencies` | Optional owner and product compatibility declarations and exact verified dependency pins. |

This source entry uses `node.json` for additional catalog declarations and `launch.json` for package-level runtime services. The author chooses the filenames, and both paths are relative to the checkout root. Its empty `package_config` object selects the standard descriptor and TOML template.

```json
{
  "package": {
    "id": "vendor/camera-service",
    "version": "0.2.0",
    "uuid": "16ecf74b-ff53-4eb3-a849-1f49b2ead970"
  },
  "contributions": "node.json",
  "launch": "launch.json",
  "files": ["bin/camera-service"],
  "package_config": {}
}
```

A package can link an inventory and launch plan without adopting the scaffold’s source layout. Every linked file path is relative to the checkout root. The launch file uses the existing service schema, with archive-relative entrypoints and `depends_on` for providers that must be ready first. Providers must be selected from the same verified release on the same EOS instance. File order and service declaration order do not grant priority. The manager uses the admitted dependency graph and stops services in reverse startup order. Runtime configuration, selected node bindings, and owner readiness still determine whether a service starts.

The SDK builder emits node sets from contributions. Packages that need top-level adapter declarations or complete graph contributions use the [custom build workflow][doc:sdk.package.qualification].

**Registration.** `pkg add-path` explicitly authorizes a checkout build. The manager verifies the archive and records the development source binding and verified package receipt. The installed package API can then list that receipt. A saved graph selects the exact package, node and type declarations, and services. Check and Apply validate the selected declarations, and Run starts the admitted services. A checkout entry alone never registers a node or launches a service.

**Existing checkouts.** The builder and dependency editor continue to accept a lone `isos-package.toml` in an older scaffold. To migrate, convert its tables and arrays to the equivalent JSON object in `isos-package.json`, keep the same package UUID, and remove the former entry from that checkout. A checkout with both names fails rather than picking one.

## Add a checker to a scaffold

1. Create a scaffold with `--with-check`.
2. Prepare the bundled runtime if using Python, then build and verify the archive.
3. Register the development selection and Check its configuration.

Pass `--with-check` to create an editable configuration form, a TOML template, and a checker in the selected scaffold language. This example builds a C++ checker and its node, verifies the resulting archive, and then checks the development selection.

```sh
isos pkg new vendor/camera --language cpp --with-check
isos pkg build --source camera --output camera/dist
isos pkg verify camera/dist/release.json camera/dist/payload.tar.gz
isos pkg add-path "$PWD/camera" --allow-source-build
isos pkg config check vendor/camera@source
```

Edit `config/descriptor.json` for the shape of the form and `config/package.toml` for the initial values. The builder fills missing values from declared defaults in sections present in the TOML. Explicit values take precedence. The scaffold's example accepts 1280 pixels and rejects an in-range width of 1000 pixels. The Rust and C++ variants compile a self-contained native executable on the build host. The generated Python checker uses the bundled SDK helper. The [EI authoring guide][doc:sdk.ei.authoring] describes how the build exports node declarations with the bundled SDK or an explicit interpreter.

**Prepare a Python checker runtime.** On Linux with glibc, run the command from the scaffold checkout using a trusted local CPython 3.12 installation. Preparation runs the selected interpreter and copies its binary, ELF loader, and required shared libraries into a new directory, with the pure Python standard library in an uncompressed ZIP. It works offline.

```sh
isos pkg new vendor/camera --language python --with-check
cd camera
isos pkg prepare-checker-runtime
isos pkg build --source . --output dist
isos pkg verify dist/release.json dist/payload.tar.gz
isos pkg add-path . --allow-source-build
isos pkg config check vendor/camera@source
```

By default, preparation resolves `python3.12` on `PATH` and writes `checker-runtime/` in the current directory. Set `--python PATH` to select another trusted installation or `--output PATH` to select a different destination that does not exist yet. Keep `package_config.checker.runtime` pointed at that directory relative to the checkout. `pkg build` seals the checker and runtime file digests in the archive metadata. Check runs the packaged interpreter in the manager's sandbox. Prepare on the target architecture and verify the installed archive on the target Linux environment before distribution.

**Reuse a Python checker runtime kit.** Import a local archive for your Linux x86_64 or aarch64 build host. Use the SHA-256 supplied by the publisher you trust to provide executable code. This command needs neither a host Python interpreter nor network access.

When an IsOS release includes checker kits, select the runtime archive `isos-checker-kit-VERSION-linux-ARCH.tar.gz` for your build host. Use its adjacent checksum and retain the matching provenance and source companion with your build inputs.

```sh
isos pkg prepare-checker-runtime --kit /absolute/checker-kit.tar.gz \
  --sha256 "$KIT_SHA256"
```

The kit is a gzip-compressed TAR with one `runtime/` directory containing the same layout as local preparation. Its regular files include `bin/python3.12`, `lib/loader.so` and `lib/python312.zip`. The importer checks the archive checksum, layout, file limits and interpreter and loader architecture before writing the fresh output directory. Import leaves the kit executables idle. Package build and sandboxed Check use the resulting directory through the same interfaces as local preparation.

To prepare a private kit on the selected target architecture, package the locally prepared runtime with ordinary TAR file and directory entries. Share the digest and verify the installed checker on that platform.

```sh
kit_stage=$(mktemp -d)
isos pkg prepare-checker-runtime --output "$kit_stage/runtime"
tar --format=ustar -C "$kit_stage" -czf checker-kit.tar.gz runtime
sha256sum checker-kit.tar.gz
```

**Customize an existing checkout.** Add a `package_config` object in `isos-package.json` with package-relative `descriptor` and `template` paths. The source descriptor uses schema `0.1.0` and describes the form. This is sufficient for configuration without a checker and can also be used in a package without node targets. To compile and package a checker, add `package_config.checker` with `language` and `target`. Use a Cargo binary target for Rust, a relative source file for C++, or a relative script for Python. Python also requires a package-relative `runtime` directory. If the checker needs compiled CPython extension modules, supply a curated runtime using the Python checker layout in the configuration contract above. Configure optional file inputs in `package_config.checker.inputs` with the same `id`, `section`, and `field` records as the checker contract. The builder stages these assets, verifies the configuration, and fills in their digests and the appropriate release descriptor version. A project that produces its own release manifest and archive can use the custom build workflow described in [qualification][doc:sdk.package.qualification].

## Add public metadata to a scaffold

For a Rust, Python or C++ package intended for the Package Center, set `package.source_url` to the HTTPS GitHub repository and provide a description and license. A public source build reads its commit from the Git checkout root. This excerpt adds the metadata to the existing `package` object and sets the optional product range.

```json
{
  "package": {
    "id": "vendor/camera",
    "version": "0.2.0",
    "uuid": "16ecf74b-ff53-4eb3-a849-1f49b2ead970",
    "kind": "component",
    "description": "Camera sample processing",
    "license": "Apache-2.0",
    "source_url": "https://github.com/vendor/camera"
  },
  "compatibility": {
    "isos_min_inclusive": "0.2.3",
    "isos_max_exclusive": "0.3.0"
  }
}
```

Keep the UUID and node targets from your own scaffold. `kind` defaults to `component`. The Package Center accepts a nonblank description up to 1,000 UTF-8 bytes and a nonblank license up to 128 bytes. IsOS derives the release URL and `payload.tar.gz` download URL from the repository and the exact `v<version>` tag. A build with `--version` uses the selected version for both URLs. The default public compatibility range starts at the builder's current IsOS version and ends before the next minor. Python packages include the required EI worker capability alongside any declared capabilities.

Omit `source_url` for a local-only scaffold build. Its placeholder download URL remains suitable for local archive verification and installation with explicit assets. Public metadata prepares the manifest for checked publication. The clean-source, immutable tag, replay and qualification gates above still apply.

## Pin a dependency in a scaffold

In `isos-package.json`, add an exact dependency to the Rust, Python or C++ package. For a UUID-bearing pin, use the UUID from the dependency’s verified installed release or a trusted [Package Center][doc:packages] attestation.

```json
{
  "dependencies": [{"id": "vendor/imaging", "version": "1.1.0", "uuid": "18c78aec-ab04-4f05-a6b7-b5f193613f1a"}]
}
```

`pkg build` emits the current manifest format. Each declared dependency contains its verified `uuid`.

To populate a UUID pin from a configured Center, run the following command in the package checkout.

```sh
isos pkg dep add vendor/imaging --version 1.1.0 --center lab
```

Use `--source` to edit a different checkout. The command looks up the exact release in the selected Center’s fresh verified index and records its name, version and UUID in `isos-package.json`. You can also supply the full UUID as the selector. An identical declaration needs no edit. To change a conflicting pin or migrate an older dependency list, edit the existing declarations and verify their UUIDs against the same Center. This command edits the manifest only. See [package operations][doc:packages] for index refresh and installation.

An alias from [signed package name history][doc:packages] can locate an attested exact release during authoring. The command records the release’s original ID. To normalize an existing alias for the same UUID and version, run the command again with either the alias or the original ID. The selected signed index must prove the alias, and only the existing dependency’s ID string is edited.

## Scaffold a local Rust worker

The scaffold creates one Rust IsOS UI worker. With a prebuilt installation and a compatible Cargo and Rust toolchain, it selects the installed SDK and builds from the shipped dependency sources and lockfile offline. Pass `--sdk-source /absolute/isos/crates/isos-node-sdk` to use a compatible development checkout. The packaged executable uses the owner’s worker interface. See the [IsOS SDK][doc:sdk.isos] for typed ports and lifecycle.

```sh
isos pkg new vendor/scale --language rust
isos pkg build --source scale --output scale/dist
isos pkg verify scale/dist/release.json scale/dist/payload.tar.gz
isos pkg add-path ./scale --allow-source-build
```

The source UUID scopes the Rust scaffold’s example payload ID.

`pkg build` compiles the named binary and runs its SDK `export` mode. It turns the exported node and type inventory into verified-manifest inputs and writes a host archive and `release.json`. List additional Rust Cargo binaries in separate `nodes` entries. Each target exports exactly one unique node type. Identical datatype descriptors are shared, and conflicting descriptors for an exact ID fail the build. A single target uses `bin/node`. Multiple targets use `bin/<target>` in the archive with one verified process binding per node. Existing output artifacts are rejected. The scaffold produces a local artifact with a placeholder asset URL. See [EI node authoring][doc:sdk.ei.authoring.node-authoring] for Python package scaffolding. Follow the release and qualification rules below for public publication.

## Scaffold a C++ EOS software node

The C++ scaffold includes the [native v1 headers and facade][doc:sdk.native], a CMake target and an example synchronous counter. Build on Linux with CMake 3.18 or newer and a C++17 compiler. The native plugin must match its EOS host's architecture and C++ runtime libraries.

```sh
isos pkg new vendor/counter --language cpp
isos pkg build --source counter --output counter/dist
isos pkg verify counter/dist/release.json counter/dist/payload.tar.gz
isos pkg add-path ./counter --allow-source-build
```

The named CMake SDK target compiles the declaration into an inventory executable and a native plugin. The builder places the plugin in `lib/<target>.so` and synthesizes its declaration, exact ABI and library digest from the inventory and built bytes. The build-time inventory executable stays outside the install archive. Add another C++ target with `isos_add_eos_node(target source)` and a matching `nodes` entry. Target names must remain unique across the package.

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

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:packages]: <../../start/cli/packages.md>
[doc:sdk.ei.authoring]: <../../specs/core/ei/node-sdk.md>
[doc:sdk.ei.authoring.node-authoring]: <../../specs/core/ei/node-sdk.md#doc-sdk-ei-authoring-node-authoring>
[doc:sdk.isos]: <../../specs/core/isos/node-sdk.md>
[doc:sdk.native]: <../node/native.md>
[doc:sdk.package]: <../../api.md#doc-api-packages>
[doc:sdk.package.contributions]: <contributions.md>
[doc:sdk.package.qualification]: <qualification.md>
[doc:sdk.package.scaffolds:zh]: <../../../docs_cn/api/package/scaffolds_cn.md>
<!-- doc-links:end -->
