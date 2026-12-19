# Package scaffolds

[中文][doc:sdk.package.scaffolds:zh] | [API][doc:interfaces] > Package scaffolds

Run `isos pkg new` to create an external service directory with a source manifest, a launch declaration, and example configuration.

## Create a package

Run `isos pkg new` from the directory where you want the package folder. By default, the last part of the package ID names a new folder inside the terminal's current directory. For example, `vendor/camera` creates `./camera/`. Use `--output PATH` to select another fresh directory. Relative paths resolve from the terminal's current directory. The parent must exist.

```sh
isos pkg new vendor/camera
isos pkg new vendor/camera --output ./camera-dev
```

### Default external service layout

`launch.json` declares a managed external service for the EOS camera device node. It passes the private socket path as the first argument and exports the configured device ID as `CAMERA_DEVICE_ID`. The development values are in `config/package.toml` under `[services.camera]`. Add your executable at `bin/service`.

```text
camera/
├── .gitignore
├── bin/
├── config/
│   ├── descriptor.json
│   └── package.toml
├── isos-package.toml
└── launch.json
```

### Builder, applier, and launcher

| Role | Interface and responsibility |
| --- | --- |
| [Builder][doc:system.overview.builder] | Produce the executable at `bin/service`, then run `isos pkg build --source . --output dist`. The builder reads `isos-package.toml` and packages the executable, configuration, and service declaration into `payload.tar.gz` and `release.json`. |
| [Applier][doc:system.overview.applier] | Install the archive and save the deployment configuration with `isos pkg configure vendor/camera@0.2.0`. Select the exact pin on the EOS camera node and its compatible service adapter. Set `service_instance` to `camera` and match the graph device ID to the configured value. Run `isos graph check <name>` and `isos apply <name>` to validate and record the service selection. |
| [Launcher][doc:system.overview.launcher] | After Apply, `isos run` starts the verified service and checks health before EOS admits the route. The manager owns the executable, arguments, and socket handoff for this run and supervises the child through Stop. |

### Python and Rust service examples

Choose one example as a starting point. Both demonstrate the readiness exchange for the packaged service. Implement the camera operations from the [EOS service interface][doc:interfaces.server.eos.eos-package-node-contributions] before selecting the service for a live camera route.

**Python.** Save this as `bin/service` and run `chmod +x bin/service`. The target host needs Python 3.

```python
#!/usr/bin/env python3
import json
import os
import socket
import struct
import sys

device = os.environ["CAMERA_DEVICE_ID"]
generation = os.environ["ISOS_PACKAGE_GENERATION"]

with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as listener:
    listener.bind(sys.argv[1])
    listener.listen()
    while True:
        connection, _ = listener.accept()
        with connection, connection.makefile("rb") as request_stream:
            connection.settimeout(2)
            try:
                size, payload_size = struct.unpack("<II", request_stream.read(8))
                if not 1 <= size <= 65536 or payload_size:
                    continue
                request = json.loads(request_stream.read(size))
                accepted = (
                    request.get("version") == "2.0.0"
                    and request.get("op") == "health"
                    and request.get("node") == device
                    and request.get("generation_id") == generation
                )
                reply = json.dumps({
                    "version": "2.0.0", "id": request["id"], "ok": accepted,
                    "accepted": accepted, "generation_id": generation,
                    "features": ["strict-socket-v1"],
                }).encode()
                connection.sendall(struct.pack("<II", len(reply), 0) + reply)
            except (OSError, ValueError, TypeError, AttributeError, KeyError, struct.error):
                continue
```

**Rust.** Save this as `src/main.rs` in a Rust binary crate using edition 2024 and the `serde_json` dependency. Build with Cargo and copy the release executable to `bin/service`.

```rust
use serde_json::{Value, json};
use std::{
    env,
    io::{Read, Write},
    os::unix::net::{UnixListener, UnixStream},
    time::Duration,
};

fn reply(mut stream: UnixStream, device: &str, generation: &str) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    let mut header = [0u8; 8];
    stream.read_exact(&mut header)?;
    let size = u32::from_le_bytes(header[..4].try_into().unwrap());
    if !(1..=65536).contains(&size) || header[4..] != [0; 4] {
        return Ok(());
    }
    let mut metadata = vec![0; size as usize];
    stream.read_exact(&mut metadata)?;
    let request: Value = serde_json::from_slice(&metadata)?;
    let accepted = request["version"] == "2.0.0"
        && request["op"] == "health"
        && request["node"] == device
        && request["generation_id"] == generation;
    let body = serde_json::to_vec(&json!({
        "version": "2.0.0", "id": request["id"], "ok": accepted,
        "accepted": accepted, "generation_id": generation,
        "features": ["strict-socket-v1"],
    }))?;
    stream.write_all(&(body.len() as u32).to_le_bytes())?;
    stream.write_all(&[0; 4])?;
    stream.write_all(&body)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let device = env::var("CAMERA_DEVICE_ID")?;
    let generation = env::var("ISOS_PACKAGE_GENERATION")?;
    let socket = env::args_os().nth(1).ok_or("expected a socket path")?;
    let listener = UnixListener::bind(socket)?;
    for stream in listener.incoming() {
        if let Err(error) = stream.and_then(|stream| reply(stream, &device, &generation)) {
            eprintln!("{error}");
        }
    }
    Ok(())
}
```

### Optional owner SDK samples

Use `--interface ei.owner.stage.v1` for the Python EI echo worker or `--interface isos_node_v1` for the C++ EOS counter. These explicit samples include implementation source and qualification probes. With either interface, use `--with-check` to add a checker or `--with-proto` to generate the sample Protobuf declaration.

## Package source entry

The [TOML v2 source entry schema](../../../contract/foundation/schemas/package/package-source-toml.v2.json) defines the values parsed from `isos-package.toml`. The top-level `format_version` identifies the source contract independently of the package version. Version 1 source entries remain readable. Declaring Python versions or system profiles in a source entry requires version 2. The explicit EI worker example below uses an example UUID. Keep the unique value generated for your package.

```toml
package = { id = "vendor/counter", version = "0.2.0", uuid = "a5e5e8df-cad6-486a-acfa-7dbf48105c15", kind = "component" }
nodes = [{ interface = "ei.owner.stage.v1", target = "worker" }]
format_version = 2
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
| `ei.owner.stage.v1` | Python worker module | An EI-owned worker with the `ei-python-worker-v1` adapter. |
| `isos_node_v1` | C++ SDK software target | An EOS-loaded software library implementing the v1 C ABI. |

Every source target requires `interface`. Before building a language-based checkout, replace its `language` field with the corresponding interface from the table.

**Algorithm boundary**. Keep the entrypoint adapter thin. It maps graph payloads, declared settings, and lifecycle events to calls into the algorithm. The algorithm owns its computation, state, threads, or models. Choose a worker interface for a process with its own lifecycle, or an owner-supported ABI for in-process calls. Use `launch` for a separately supervised service selected by EOS hardware nodes. Other build systems can produce the same release format through the [custom build workflow][doc:sdk.package.qualification] and use any runtime interface already supported by the selected owner.

### Optional build inputs

Add the entries below when the package needs more than the default target. Keep declaration files in JSON and operator configuration values in TOML.

| Entry field | Use |
| --- | --- |
| `contributions` | Optional path to a JSON object such as `node.json`. It adds node types, datatypes, node sets, or implementation declarations to the SDK exports. The builder merges them into [`node_contributions`][doc:sdk.package.contributions]. |
| `launch` | Optional path to a JSON array such as `launch.json` for package-level runtime services. The builder writes the array to `node_contributions.runtime_services`. See package contributions for service entrypoints, dependencies, and resources. |
| `files` | Additional regular files to archive at the same relative paths, such as service entrypoints, libraries, and resources. The builder verifies the resulting archive against its declarations. |
| `package_config` | Optional object for a JSON descriptor, a TOML template, and a checker. When the object is present, omitted `descriptor` and `template` use `config/descriptor.json` and `config/package.toml`. |
| `compatibility`, `dependencies` | Optional owner and product compatibility declarations and exact verified dependency pins. |

This source entry uses `node.json` for additional catalog declarations and `launch.json` for package-level runtime services. The author chooses the filenames, and both paths are relative to the checkout root. Its empty `[package_config]` table selects the standard descriptor and TOML template.

```toml
format_version = 2
contributions = "node.json"
launch = "launch.json"
files = ["bin/camera-service"]

[package]
id = "vendor/camera-service"
version = "0.2.0"
uuid = "16ecf74b-ff53-4eb3-a849-1f49b2ead970"

[package_config]
```

A package can link an inventory and launch plan without adopting the scaffold’s source layout. Every linked file path is relative to the checkout root. The launch file uses the existing service schema, with archive-relative entrypoints and `depends_on` for providers that must be ready first. Providers must be selected from the same verified release on the same EOS instance. File order and service declaration order do not grant priority. The manager uses the admitted dependency graph and stops services in reverse startup order. Runtime configuration, selected node bindings, and owner readiness still determine whether a service starts.

The SDK builder emits node sets from contributions. Packages that need top-level adapter declarations or complete graph contributions use the custom build workflow.

**Package-owned Protobuf.** Add `[protobuf]` to the TOML entry and list each package-owned input in `sources`. Paths are relative to `root`, which defaults to `proto`. The builder uses the prepared EI launcher and a local Protobuf compiler. IsOS stages the listed sources, the product contract sources, and the compiler’s standard imports in a single read-only Protobuf snapshot. `proto generate` and Package Build reuse exact source bytes and snapshots by digest. Set `[contracts].root` in the active manager `isos.toml` to choose an absolute pool path. The default is `<data-root>/cache/contracts/`. The source tree remains the editing location, and verified archives carry the package’s exact Protobuf bytes. Imports can reference other files listed in `protobuf.sources` or the product and compiler includes in the snapshot. Declaring a package dependency does not add its Protobuf sources to that snapshot.

```toml
[protobuf]
root = "proto"
sources = ["example/types.proto"]
```

The builder retains the exact source bytes and writes the generated node and datatype catalogs and their index into the archive. The manager verifies their digests and checks the catalog entries against the release manifest. A TOML package can publish datatypes without a node build target. See the [release manifest][doc:sdk.package.package-release-contract].

**Registration.** `pkg add-path` explicitly authorizes a checkout build. The manager verifies the archive and records the development source binding and verified package receipt. The installed package API can then list that receipt. A saved graph selects the exact package, node and type declarations, and services. Check and Apply validate the selected declarations, and Run starts the admitted services. A checkout entry alone never registers a node or launches a service.

## Generate schemas from plain Protobuf

Pass `--with-proto` to scaffold an EI worker or EOS C++ node with one plain `proto/types.proto`, one implementation, and a qualification probe. The scaffold binds the sample type at each port. Edit the payload in Protobuf and review the generated contract before building.

```sh
isos pkg new example/counter --interface ei.owner.stage.v1 --with-proto
cd counter
```

Use `--interface isos_node_v1` on the scaffold command for EOS C++.

The EI scaffold creates `isos-package.toml`, `worker.py`, `proto/types.proto`, and a qualification probe. The EOS C++ scaffold supplies `node.cpp`, CMake files, and SDK headers. Build puts the generated catalogs in the package archive.

Define each graph payload as a top-level message in `proto/types.proto`. The sample above declares `vendor_example.package_counter.Sample`. In an EI worker, pass `package_payload("vendor_example.package_counter.Sample")` from `ei.lib.node` to the port’s `setup.input` or `setup.output`. Generate reads the worker’s port declarations to select those messages. Package Build includes the verified descriptors and declares the EI package-payload capability required at runtime. For an alternate source list, use the existing `protobuf.sources` entry. The plain projection supports closed proto3 records with `int32`, `bool`, nested records, and optional fields. Ordinary fields require a JSON key, including when the value is zero or false. Use the existing annotated projection for its supported constraints and capabilities.

```sh
isos proto generate --source .
isos proto generate --source . --write-lock
isos proto generate --source . --check
isos pkg build --source . --output dist
isos pkg verify dist/release.json dist/payload.tar.gz
```

Commit the checkout’s `contracts.lock.json` after review. It pins the package UUID, selected exports, normalized wire definitions, descriptors, public port profiles, and source and import digests. Select a new exact node ID when its public port profile changes. The preview writes schema, type head, and descriptor files under `build/contracts/`. Add this path to the package’s ignore file. The preview’s `catalog.json` identifies the generated schemas, heads, descriptors, and available Rust, Python, and C++ bindings by exact type ID. Keep the reviewed package lock and sources in version control. Pass `--output` to select another preview directory. Package Build recompiles the reviewed inputs and seals the lock and generated artifacts in the archive. The preview directory can be cleared between builds. On a clean checkout, `--check` verifies the reviewed lock without creating a preview. Check compares generated files when the default preview contains a catalog or when you specify `--output`.

Use `--export counter.Reading` for a standalone message. For a package with neither SDK node targets nor linked node declarations, select the exports explicitly on the first run. Later runs without `--export` reuse the lock’s selection. If a retained type’s schema or wire definition changes, select a higher version explicitly, such as `--export counter.Reading@v1.1`, and review the new lock.

**EOS C++ ports.** Include the generated header using the full Protobuf name, such as `#include <isos/payloads/counter.Reading.hpp>`, and bind `isos::payloads::p_counter::m_Reading` through the existing C++ `Input` or `Output` template. Generate builds and runs the node inventory exporter with candidate bindings and selects the types used on its ports. Build provides the reviewed headers again, so the checkout and archive only need the Protobuf source and reviewed lock. The scaffold’s CMake helper adds the staged include directory. Custom CMake targets can add `${ISOS_GENERATED_CONTRACTS_DIR}` to both the node and inventory target includes.

## Add a checker to a scaffold

1. Create a scaffold with `--with-check`.
2. Prepare the bundled runtime if using Python, then build and verify the archive.
3. Register the development selection and Check its configuration.

Pass `--with-check` to create an editable configuration form, a TOML template, and a checker in the selected scaffold language. This example builds a C++ checker and its node, verifies the resulting archive, and then checks the development selection.

```sh
isos pkg new vendor/camera --interface isos_node_v1 --with-check
isos pkg build --source camera --output camera/dist
isos pkg verify camera/dist/release.json camera/dist/payload.tar.gz
isos pkg add-path "$PWD/camera"
isos pkg config check vendor/camera@source
```

For package `vendor/camera`, `--with-check` writes this `config/package.toml`. The Python scaffold adds `check.py`. The C++ scaffold adds `check.cpp`.

```toml
[package]
id = "vendor/camera"

[host]
width = 1280
```

The command also writes this `config/descriptor.json`, which declares bilingual form labels, required fields, and the integer width bounds and default.

```json
{
  "contract": "isos.package-config@v1",
  "schema_version": "0.1.0",
  "sections": [{"description": {"cn": "软件包", "en": "Package"}, "fields": [{"description": {"cn": "软件包", "en": "Package"}, "label": {"cn": "软件包", "en": "Package"}, "name": "id", "required": true, "type": "string"}], "id": "package", "label": {"cn": "软件包", "en": "Package"}}, {"description": {"cn": "本地设置", "en": "Host settings"}, "fields": [{"default": 1280, "description": {"cn": "宽度须为 32 的倍数。", "en": "Width must be divisible by 32."}, "label": {"cn": "宽度（像素）", "en": "Width (px)"}, "max": 2048, "min": 64, "name": "width", "required": true, "type": "integer"}], "id": "host", "label": {"cn": "本地设置", "en": "Host settings"}}]
}
```

The generated `isos-package.toml` binds those paths with this top-level entry. For C++, its inline `checker` table is `{ language = "cpp", target = "check.cpp" }`. The runtime preparation command creates Python's `checker-runtime/` later.

```toml
package_config = { descriptor = "config/descriptor.json", template = "config/package.toml", checker = { language = "python", target = "check.py", runtime = "checker-runtime" } }
```

The builder fills missing fields in TOML sections that are present with the declared defaults. Explicit values take precedence. The sample checker accepts 1280 pixels and rejects the in-range value 1000 because it is indivisible by 32.

**Prepare a Python checker runtime.** On Linux with glibc, run the command from the scaffold checkout using a trusted local CPython 3.10–3.14 installation. Preparation runs the selected interpreter and copies its binary, ELF loader, and required shared libraries into a new directory, with the pure Python standard library in an uncompressed ZIP. It works offline.

```sh
isos pkg new vendor/camera --interface ei.owner.stage.v1 --with-check
cd camera
isos pkg prepare-checker-runtime
isos pkg build --source . --output dist
isos pkg verify dist/release.json dist/payload.tar.gz
isos pkg add-path .
isos pkg config check vendor/camera@source
```

By default, preparation uses the system platform profile's selected Python, falling back to `python3` on `PATH` and writes `checker-runtime/` in the current directory. Set `--python PATH` to select another trusted installation or `--output PATH` to select a different destination that does not exist yet. Keep `package_config.checker.runtime` pointed at that directory relative to the checkout. `pkg build` seals the checker and runtime file digests in the archive metadata. Check runs the packaged interpreter in the manager's sandbox. Prepare on the target architecture and verify the installed archive on the target Linux environment before distribution.

**Reuse a Python checker runtime kit.** Import a local archive for your Linux x86_64 or aarch64 build host. Use the SHA-256 supplied by the publisher you trust to provide executable code. This command needs neither a host Python interpreter nor network access.

When an IsOS release includes checker kits, select the runtime archive `isos-checker-kit-VERSION-linux-ARCH.tar.gz` for your build host. Use its adjacent checksum and retain the matching provenance and source companion with your build inputs.

```sh
isos pkg prepare-checker-runtime --kit /absolute/checker-kit.tar.gz \
  --sha256 "$KIT_SHA256"
```

The kit is a gzip-compressed TAR with one `runtime/` directory containing the same layout as local preparation. For the selected minor version N, its regular files include `bin/python3.N`, `lib/loader.so` and `lib/python3N.zip`. The importer checks the archive checksum, layout, file limits and interpreter and loader architecture before writing the fresh output directory. Import leaves the kit executables idle. Package build and sandboxed Check use the resulting directory through the same interfaces as local preparation.

To prepare a private kit on the selected target architecture, package the locally prepared runtime with ordinary TAR file and directory entries. Share the digest and verify the installed checker on that platform.

```sh
kit_stage=$(mktemp -d)
isos pkg prepare-checker-runtime --output "$kit_stage/runtime"
tar --format=ustar -C "$kit_stage" -czf checker-kit.tar.gz runtime
sha256sum checker-kit.tar.gz
```

**Customize an existing checkout.** Add a `[package_config]` table in `isos-package.toml` with package-relative `descriptor` and `template` paths. The source descriptor uses schema `0.1.0` and describes the form. This is sufficient for configuration without a checker and can also be used in a package without node targets. To compile and package a checker, add `package_config.checker` with `language` and `target`. Use a Cargo binary target for Rust, a relative source file for C++, or a relative script for Python. Python also requires a package-relative `runtime` directory. If the checker needs compiled CPython extension modules, supply a curated runtime using the Python checker layout in the configuration contract above. Configure optional file inputs in `package_config.checker.inputs` with the same `id`, `section`, and `field` records as the checker contract. The builder stages these assets, verifies the configuration, and fills in their digests and the appropriate release descriptor version. A project that produces its own release manifest and archive can use the custom build workflow described in qualification.

## Add public metadata to a scaffold

For a Rust, Python or C++ package intended for the Package Center, set `package.source_url` to the HTTPS GitHub repository and provide a description and license. A public source build reads its commit from the Git checkout root. This excerpt adds the metadata to the existing `[package]` table and sets the optional product range.

```toml
[package]
id = "vendor/camera"
version = "0.2.0"
uuid = "16ecf74b-ff53-4eb3-a849-1f49b2ead970"
kind = "component"
description = "Camera sample processing"
license = "Apache-2.0"
source_url = "https://github.com/vendor/camera"

[compatibility]
isos_min_inclusive = "0.2.2"
isos_max_exclusive = "0.3.0"
```

Keep the UUID and node targets from your own scaffold. `kind` defaults to `component`. The Package Center accepts a nonblank description up to 1,000 UTF-8 bytes and a nonblank license up to 128 bytes. IsOS derives the release URL and `payload.tar.gz` download URL from the repository and the exact `v<version>` tag. A build with `--version` uses the selected version for both URLs. The default public compatibility range starts at the builder's current IsOS version and ends before the next minor. Python packages include the required EI worker capability alongside any declared capabilities.

**Python and system compatibility.** For Python workers, Build reads `[project].requires-python` in a source `pyproject.toml`, if present, and projects it onto complete supported Python minor series. You can set `python_versions` explicitly in `[compatibility]` in `isos-package.toml`; Build checks that the selected SDK interpreter is included, against the project requirement and available source grammar checks. Without an explicit list or project requirement, only the actual SDK interpreter's minor version is advertised. Build generates `python_tested_versions` from the successful SDK export. A declared version does not imply that its dependencies or runtime have completed qualification. Set `system_profiles` in the same compatibility table to advertise supported Ubuntu releases. When an installation system profile is available, Build defaults to that profile and checks explicit selections. The manifest carries this compatibility metadata into the Package Center publication. Package Check also records the selected Python minor and system profile in its report and qualification attestation, with the manifest digest binding the declared support.

Omit `source_url` for a local-only scaffold build. Its placeholder download URL remains suitable for local archive verification and installation with explicit assets. Public metadata prepares the manifest for checked publication. The clean-source, immutable tag, replay and qualification gates above still apply.

## Pin a dependency in a scaffold

In `isos-package.toml`, add an exact dependency to the Rust, Python or C++ package. For a UUID-bearing pin, use the UUID from the dependency’s verified installed release or a trusted [Package Center][doc:packages] attestation.

```toml
[[dependencies]]
id = "vendor/imaging"
version = "1.1.0"
uuid = "18c78aec-ab04-4f05-a6b7-b5f193613f1a"
```

`pkg build` emits the current manifest format. Each declared dependency contains its verified `uuid`.

To populate a UUID pin from a configured Center, run the following command in the package checkout.

```sh
isos pkg dep add vendor/imaging --version 1.1.0 --center lab
```

Use `--source` to edit a different checkout. The command looks up the exact release in the selected Center’s fresh verified index and records its name, version and UUID in the checkout’s entry. You can also supply the full UUID as the selector. An identical declaration needs no edit. To change a conflicting pin, edit the existing declarations and verify their UUIDs against the same Center. This command edits the manifest only. See package operations for index refresh and installation.

An alias from signed package name history can locate an attested exact release during authoring. The command records the release’s original ID. To normalize an existing alias for the same UUID and version, run the command again with either the alias or the original ID. The selected signed index must prove the alias, and only the existing dependency’s ID string is edited.

## Scaffold an EI worker

Use `isos pkg new vendor/echo --interface ei.owner.stage.v1` to scaffold a Python worker. Build uses the product's EI SDK or an explicitly selected compatible interpreter from a development environment. See the [EI authoring guide][doc:sdk.ei.authoring] for export and port declarations.

## Scaffold a C++ EOS software node

The C++ scaffold includes the [native v1 headers and facade][doc:sdk.native], a CMake target and an example synchronous counter. Build on Linux with CMake 3.18 or newer and a C++17 compiler. The native plugin must match its EOS host's architecture and C++ runtime libraries.

```sh
isos pkg new vendor/counter --interface isos_node_v1
isos pkg build --source counter --output counter/dist
isos pkg verify counter/dist/release.json counter/dist/payload.tar.gz
isos pkg add-path ./counter
```

The C++ scaffold creates this tree. Its source entry uses `nodes = [{ interface = "isos_node_v1", target = "eos-node" }]`, matching the target in `CMakeLists.txt`.

```text
counter/
├── .gitignore
├── CMakeLists.txt
├── isos-package.toml
├── node.cpp
├── qualification/
│   └── eos-software.json
└── sdk/
    ├── IsosNode.cmake
    ├── isos_node_json.hpp
    ├── isos_node_v1.h
    ├── isos_node_v1.hpp
    └── isos_package_check.hpp
```

```cmake
cmake_minimum_required(VERSION 3.18)
project(isos_cpp_node LANGUAGES CXX)
include(sdk/IsosNode.cmake)
isos_add_eos_node(eos-node node.cpp)
```

`qualification/eos-software.json` declares the node, ports, input, expected output, and input that must be rejected.

```json
{
  "schema_version": 1,
  "cases": [{"expected_output": {"value": 1}, "input": {"value": 0}, "input_port": "sample", "invalid_input": {"value": -1}, "node_type": "eos.software.pkg-vendor-counter.count@v0.2", "output_port": "count"}]
}
```

The named CMake SDK target compiles the declaration into an inventory executable and a native plugin. The builder places the plugin in `lib/<target>.so` and synthesizes its declaration, exact ABI and library digest from the inventory and built bytes. The build-time inventory executable stays outside the install archive. Add another C++ target with `isos_add_eos_node(target source)` and a matching `nodes` entry. Target names must remain unique across the package.

<!-- doc-links:start -->
[doc:interfaces]: <../../api.md>
[doc:interfaces.server.eos.eos-package-node-contributions]: <../server/eos.md#doc-interfaces-server-eos-eos-package-node-contributions>
[doc:packages]: <../../start/packages.md>
[doc:sdk.ei.authoring]: <../../specs/core/ei/node-sdk.md>
[doc:sdk.native]: <../node/native.md>
[doc:sdk.package.contributions]: <contributions.md>
[doc:sdk.package.package-release-contract]: <manifest.md#doc-sdk-package-package-release-contract>
[doc:sdk.package.qualification]: <qualification.md>
[doc:sdk.package.scaffolds:zh]: <../../../docs_cn/api/package/scaffolds_cn.md>
[doc:system.overview.applier]: <../../architecture.md#doc-system-overview-applier>
[doc:system.overview.builder]: <../../architecture.md#doc-system-overview-builder>
[doc:system.overview.launcher]: <../../architecture.md#doc-system-overview-launcher>
<!-- doc-links:end -->
