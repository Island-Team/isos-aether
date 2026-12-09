# IsOS first use

[中文][doc:isos.first-use:zh]

Prepare and run your first deployment here, then follow the guide for your client: [GUI][doc:start.gui], [CLI][doc:isos.commands] or [TUI][doc:start.tui]. All three use the same deployment manager.

The bundled `demo` graph needs only the installed IsOS programs. Install the MuJoCo runtime and its IsOS package to open `demo-mujoco`, the simulated-hardware example.

<a id="first-use"></a><a id="doc-isos-first-deployment"></a>

## Run the software demo

Install IsOS, then open `demo` in the workbench. Check and Apply the graph, start the deployment, inspect its status, and stop it. In a source checkout, replace `isos` with `./isos`.

```sh
isos graph check demo && isos graph apply demo
isos deployment start
isos status
isos deployment stop
```

Use the [deployment ID][doc:design.isos.runtime.deployment-id] in `run_id` to identify the run and the graph revision to identify the exact saved graph. When a bound file goes missing, startup looks for a unique file with the recorded revision. For older bindings it can use a single known applied revision. If there is no unique match, select a graph in the workbench.

## Run the MuJoCo demo

Follow [simulator setup][doc:isos.first-use.vision-model-robot-graph] to prepare the package and model endpoint. Open `demo-mujoco` after installing the package from a release or source. Save any configuration changes, then Check, Apply and Run. Submit a goal in the workbench, use the model monitor and Dispatcher receipts to inspect the result, and Stop the deployment. The [robot context and session guide][doc:nodes.ei.cognition.context] covers waiting and completion.

<a id="installation"></a><a id="doc-isos-installation"></a>

## Install and upgrade IsOS

<a id="doc-isos-production"></a>

### Production mode: released product

Download the host-architecture bundle and adjacent `.sha256` from the configured release repository. Verify the archive in the download directory, then extract its installer and supporting scripts. Bundle installation needs system `python3.12` and `sha256sum`.

```sh
# Replace this filename with the archive you downloaded.
ARCHIVE="$PWD/REPLACE_WITH_DOWNLOADED_ARCHIVE.tar.gz"
INSTALLER_DIR=$(mktemp -d)
sha256sum -c "${ARCHIVE##*/}.sha256" &&
  tar -xzf "$ARCHIVE" -C "$INSTALLER_DIR" share/isos/install.sh share/isos/scripts &&
  bash "$INSTALLER_DIR/share/isos/install.sh" --bundle "$ARCHIVE" --prefix "$HOME/.local/isos"
export PATH="$HOME/.local/isos/bin:$PATH"
isos --version
```

The installer checks the internal manifest and host architecture before switching `current`; corrupt bundles leave the installation unchanged. Configure the first deployment before connecting hardware.

The release also includes the [package authoring SDK][doc:sdk.package]. With a local Rust toolchain, an author can scaffold and build a package offline from the shipped Cargo dependencies.

**`isos update`:** List available releases; change no files.

**`isos upgrade [version]`:** Download the platform bundle and checksum from the configured GitHub repository, verify and stage through the same installer.

Restart existing servers and deployments explicitly to use new executables.

<a id="doc-isos-development"></a>

### Development mode: run from source

Use a complete checkout with Rust Cargo, system `python3.12`, uv, Node 22 and npm 10:

```sh
./install_dev.sh
./isos --version
```

`install_dev.sh` builds Rust, synchronizes EI dependencies, builds UI and selects local dev mode. It writes ignored launch/build outputs. Installed packages retain their verified files on disk; this script does not rebuild external source packages. No system installation is created.

<a id="doc-isos-cli"></a><a id="clients"></a><a id="model-controlled-robot-example"></a><a id="doc-isos-first-use-vision-model-robot-graph"></a><a id="doc-isos-first-use-debug-graph-nodes"></a><a id="mutable-data-layout"></a><a id="configuration"></a>

## Optional settings

IsOS starts with its bundled defaults. The comments in [IsOS settings](../config/isos.toml), [EI settings](../config/ei.toml), [EOS resources](../config/eos.toml) and [UI settings](../config/ui.toml) document the available overrides and their path bases. Copy the relevant TOML to a local file and use the selector named in its comments. For source development, the optional ignored `.env` can set selectors and override supported settings. Exported variables take precedence over `.env`. Selected TOML values override bundled defaults. The API and bundled workbench share `127.0.0.1:17000`. See [default ports and overrides][doc:isos.cli.default-ports] and [the environment example](../.env.example) for supported variable names.

## More ways to use IsOS

See the [CLI guide][doc:isos.commands] for command groups, settings, clients and recovery, the [vision model robot graph][doc:isos.first-use.vision-model-robot-graph] for simulator setup, or [node debugging][doc:isos.first-use.debug-graph-nodes] for observing ports.

Use Home’s **Discover packages** to install another signed release and select its exact configuration. Follow the [package operations guide][doc:packages] to bind a UUID release to a graph.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project]

**Read next:**

- [IsOS CLI guide][doc:isos.commands]
- [GUI guide][doc:start.gui]
- [TUI guide][doc:start.tui]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: docs</summary>

Browse documents and subfolders here.

- [Repository](../README.md)
- Documents in this folder:
  - [Documentation map](README.md)
  - [API reading map](api.md)
  - [System architecture](architecture.md)
  - [Repository changelog](changelog.md)
  - [Shared contracts and source resources](contract.md)
  - [Contributing](contributing.md)
  - [Coding and Documentation Conventions](conventions.v2.0.2.md)
  - [Unified IsOS release](release.md)
  - [Runtime specifications](specs.md)
  - [Test and benchmark results](testing.md)
- Subfolders:
  - [api/](api/)
  - [specs/](specs/)
  - [start/](start/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.isos.runtime.deployment-id]: <specs/core/isos/deployment.md#doc-design-isos-runtime-deployment-id>
[doc:isos.cli.default-ports]: <start/cli/configuration.md#doc-isos-cli-default-ports>
[doc:isos.commands]: <start/cli.md>
[doc:isos.first-use.debug-graph-nodes]: <start/cli/debug.md#doc-isos-first-use-debug-graph-nodes>
[doc:isos.first-use.vision-model-robot-graph]: <start/cli/mujoco.md#doc-isos-first-use-vision-model-robot-graph>
[doc:isos.first-use:zh]: <../docs_cn/start_cn.md>
[doc:nodes.ei.cognition.context]: <specs/node/ei/cognition/context.md>
[doc:packages]: <start/cli/packages.md>
[doc:project]: <../README.md>
[doc:sdk.package]: <api/package.md>
[doc:start.gui]: <start/gui.md>
[doc:start.tui]: <start/tui.md>
<!-- doc-links:end -->
