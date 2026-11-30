# IsOS package manager

Package names use a publisher/package namespace, for example `vendor/custom`; an exact release is selected by `{id, version}`. This is separate from the execution owner and node placement: that package can declare supported types under `ei` or `eos` without changing its package ID. A payload-relative path such as `lib/custom.so` is a file inside the package, not a node path. See [identifier scopes][doc:sdk.node.namespaces] and the [release contract][doc:sdk.package.package-release-contract].

[Write a package][doc:sdk] · [Manifest and contribution contracts][doc:sdk.package] · [First use][doc:isos.first-use] · [中文][doc:packages:zh]

IsOS installs and verifies exact package releases, exposes their node and resource declarations, and admits selected contributions into a graph. Installation does not select nodes, Apply a graph, start a worker, or authorize movement. A saved graph pins one exact `{id,version}` release; the owning EI or EOS runtime separately verifies its implementation and routes. This guide explains manager behavior and the CLI. Package authors start with the SDK; exact manifest fields are defined once in the authoring contract.

## Verification and selection

The manager selects a release and a host-compatible asset, checks metadata and declared sizes and SHA-256 digests, rejects unsafe archive paths and links, validates contributions and resources, and stages the result before publishing the store entry and receipt. A failure rejects publication rather than installing partial bytes. A verified release can still be unusable for a selected graph when its owner, ABI, capability, resource, or route is unavailable.

```mermaid
flowchart LR
  D[Discover or select source] --> V[Verify exact release and payload]
  V --> S[Publish local store and receipt]
  S --> G[Select exact pin in graph]
  G --> A[Validate owners and Apply revision]
  A --> R[Recheck inputs and Run]
  R --> T[Inspect and Stop]
```

Apply checks exact package pins, registered type placement, settings, resource identities, and owner route claims. It fingerprints selected package configuration and external requirements. Run and Restart recheck those inputs before launching verified entrypoints. New versions install side by side; graph pins and existing workers do not change automatically. Uninstall protects profile selections, applied deployment graph files and active uses of the exact pin. Arbitrary un-applied graph-pool drafts are not scanned; register their requirements in a profile to retain the release.

The manager resolves exact package dependencies and rejects cycles and version conflicts. It has no signed registry trust root or universal offline trust cache. Package names, publishers, and executable filenames do not select special runtime parsers. See [package admission design][doc:design.isos.pkg] for current mechanisms and limits.

<a id="launch-profiles"></a><a id="doc-packages-profiles"></a>

## Launch profiles

A launch profile selects at most one version per package ID from a shared store. Use separate profiles for graphs requiring different versions. Profiles isolate configuration, deployment state, logs and sockets; package releases remain side by side in the store. Concurrent profiles need distinct HTTP/UI ports in their owner configuration; profile selection does not allocate public ports. The [graph contract][doc:sdk.node.requirements] owns saved requirements and product bounds.

```sh
isos -v
isos profile create demo --graph /absolute/demo.nodes.json
isos profile create robot --path /absolute/robot-profile \
  --store /absolute/package-store --graph /absolute/robot.nodes.json
isos profile list
isos profile show demo
isos --profile demo pkg install --graph /absolute/demo.nodes.json
isos --profile demo config validate /absolute/demo.nodes.json
```

Named profile homes default to `${XDG_DATA_HOME:-~/.local/share}/island/isos/profiles/<name>`. Custom home and store paths must be absolute. The default shared store retains the installed-user package location. Profile creation records graph requirements and binds a graph without downloading packages, applying or starting it. The graph is copied to `<profile-home>/config/graph-pool/profile.nodes.json` and bound to deployment `default`; use that saved pool file and its SHA-256 revision for Apply. `profile show NAME` reports the home and store paths. `--profile NAME` selects the home before configuration or child launch; do not combine it with explicit `ISOS_HOME`. Without `--profile`, existing home selection continues to apply.

Installation checks the running IsOS version against graph requirements and verifies each package's declared compatibility. `-v`, `-V` and `--version` report the product version; help and version exit without initializing a home. A profile selects packages for the current product binary; use explicit [product upgrades](#updates-upgrades-and-removal) when another compatible IsOS binary is needed.

After installation, configure packages, validate, Apply the saved revision and Run through [first use][doc:isos.first-use]. All applied deployments in a profile must agree on package versions. Change selections only while stopped and Apply again before Run. Only the selected package version is available to profile catalogs and execution. `pkg list` remains a shared-store inventory and can show additional installed versions; visibility there does not select them. Failed installation preserves prior selections, although completed independent downloads may remain cached.

## Discover and inspect

The examples use an illustrative package ID; substitute a real verified release. `latest` is a discovery convenience, not a saved graph pin.

```sh
isos pkg search camera
isos pkg info vendor/camera --version 1.0.0
isos pkg list --json
isos pkg node-sets
```

Search and info query the catalog; local list reports installed receipts. Online discovery is separate from local compatibility. Read the selected release's platform, provenance, contracts, and owner requirements before installing. Local validation uses the build-bundled support map and selected owner capability replies; it does not need a GitHub query to decide compatibility.

## Install, link, and verify

Catalog installation previews the exact asset and requires the documented asset-bound consent. A scripted approval must use the digest returned by that preview; an unrelated digest cannot approve different bytes.

```sh
isos pkg install vendor/camera --version 1.0.0
isos pkg verify /absolute/release.json /absolute/payload.tar.gz
isos pkg install --manifest /absolute/release.json --asset /absolute/payload.tar.gz --allow-unapproved
```

`pkg verify` verifies the supplied manifest/archive pair. It is not a command to repair an installed store. Apply and Run independently verify selected installed receipts and bytes.

Repeated installation of the same healthy release verifies and reuses its bytes. To repair a damaged unreferenced release, use `isos pkg install vendor/camera --version 1.0.0 --reinstall` with the same verified release metadata and asset digest. Changed metadata under the same ID/version is rejected. Repair retains download approval and reference protection; `--reinstall` cannot be combined with `--graph` or `--source`. Repeat the explicit source-install command to prepare changed development files.

For development, link an explicit manifest and payload directory or install from a source checkout:

```sh
isos pkg link vendor/camera 1.0.0 /absolute/payload --manifest /absolute/release.json
isos pkg install --source /absolute/package-checkout --version source --allow-source-build
```

A link records accepted metadata and a payload fingerprint; changing linked bytes requires explicit relink. Source installation uses the current checkout on disk, including uncommitted edits and directories without Git. Commit identity does not gate development builds. Only explicit source installation builds current disk content and verifies the resulting payload; a failed build preserves the earlier candidate and rejects the operation. Catalog packages never silently switch to a source checkout.

**Source selection:** `pkg list` shows a package origin label (`release`, `source`, or `link`) alongside its actual version. For development, use `"version":"source"` in each package reference and the graph requirements summary after registering its checkout with the explicit source-install command above. The selector uses the verified files already installed on disk; the built package retains its numeric version. Missing bindings reject preparation; they never fall back to a catalog release.

**Package graph registry:** Inspect an installed verified package, then import one of its graphs as a new draft:

```sh
# Replace the example package ID, version and package-provided graph name.
isos pkg graphs vendor/camera 1.0.0
isos pkg install-graph vendor/camera 1.0.0 demo --name camera-demo
```

The manager prepares the graph’s package dependencies after the combined installation preview and approval, then creates a new graph-pool file. Existing names are rejected, preserving local edits. Configure and validate the draft, then Apply its saved revision and Run using the first-use workflow. Import itself does not Apply or Run.

**Installation approval:** Exact release dependencies are resolved recursively before fetching or building. The preview shows package actions, total download bytes, installed/peak extra disk bounds and available disk space. Unknown archive bounds and source build space are reported as unknown. Review and approve the complete plan; noninteractive callers supply its digest with `--approve-plan`. A changed plan needs new approval.

<a id="sync-exact-graph-pins"></a><a id="doc-packages-sync-exact-graph-pins"></a>

## Sync exact graph pins

After changing a graph’s exact package pins, synchronize those releases before validation and Apply:

```sh
isos pkg install --graph /absolute/path/to/graph.nodes.json
# Equivalent existing command:
isos pkg sync --graph /absolute/path/to/graph.nodes.json
```

`pkg install --graph` and `pkg sync --graph` share the same exact-version preparation path; graph installation cannot be combined with individual-package install arguments. For hand-edited files, first refresh the saved summary explicitly with `isos pkg requirements --graph /absolute/path/to/graph.nodes.json`. This command updates only requirements atomically and rejects conflicting package versions.

Sync reads the graph without changing its bytes or pins. It verifies installed releases and installs missing exact versions; it never resolves `latest` or upgrades a pin. Missing catalog packages use the existing exact-asset preview and digest approval, including repeatable `--approve-download '<approval-digest>'` arguments for noninteractive approval of multiple exact assets.

An explicit successful `pkg install --source /absolute/package-checkout --version '<exact-version>' --allow-source-build` records a package-level source binding in local `config/package-sources.json`. This remembers authorization to build that checkout for the package ID, including missing versions selected by later graphs. Sync uses that binding only for missing pins and reuses verified installed source files without rebuilding; it never infers a checkout from another version’s receipt or discovers nearby directories. Existing source installations need one explicit source reinstall to register their binding. The selected checkout builds its current disk content and must produce the requested exact version; a failed bound source build preserves the previous candidate and rejects synchronization without falling back to the catalog. Already installed approved catalog pins retain their verified bytes and do not switch to source. Sync needs no additional source-build flag after registration.

The local binding file contains only a `sources` object mapping package IDs to absolute checkout directories. An absent file means no bindings; bounds are 256 entries and 1 MiB. Checkout existence and build identity are checked only for selected sources; an unselected missing directory does not block sync. An explicit source install can replace the binding for the same package ID. A multi-package sync publishes verified releases one at a time; a later failure retains completed independent installations without editing the graph or active run.

Synchronization is an explicit preparation step; preview and manager Apply do not fetch packages from the network. It does not configure packages, Apply the graph, or start workers. Import or edit configuration for each newly installed exact pin, then validate and Apply the saved graph’s exact revision before Run.

<a id="doc-packages-configure-and-compose"></a>

## Configure and compose

Deployment-local package TOML is outside the verified payload and scoped to the exact package pin. The verified descriptor defines allowed values and services. Use the editor helper or a revision-checked import:

```sh
isos pkg configure vendor/camera@1.0.0
isos pkg config show vendor/camera@1.0.0
isos pkg config validate vendor/camera@1.0.0 /absolute/local.toml
# Replace this value with the current revision returned by config show.
PACKAGE_CONFIG_REVISION="REPLACE_WITH_CURRENT_REVISION"
isos pkg config import vendor/camera@1.0.0 /absolute/local.toml \
  --revision "$PACKAGE_CONFIG_REVISION"
```

A rejected edit leaves the saved configuration intact. An unchanged save does not create a revision. `configure --service '<service-instance>'` can offer that service's verified setup helper; the helper's declaration and admission are specified by the SDK. Changed configuration requires a new Apply before Run.

**Composition preview:** Preview a package node set against a target graph:

```sh
# Replace package, set, graph and values file; omit --values when no overrides are needed.
isos pkg preview-set vendor/camera 1.0.0 camera-set /absolute/graph.nodes.json \
  --values /absolute/values.json
```

Existing node identities are preserved; colliding added identities get suffixes and references within the added set are rewritten. Preview does not publish a graph or prove readiness. Validate, save, and Apply through the [IsOS first-use workflow][doc:isos.first-use], then inspect owner status and logs before exercising the selected node. Finish with governed Stop.

## Updates, upgrades, and removal

```sh
isos pkg update
isos pkg upgrade vendor/camera
isos pkg uninstall vendor/camera 1.0.0
# Existing equivalent:
isos pkg remove vendor/camera 1.0.0
```

Uninstall removes an unreferenced exact release from the store. It rejects a release selected by a registered profile, used by an applied deployment or active run, or whose reference state cannot be checked. Removing a release does not edit graphs or silently choose another version.

To release a profile's dependency before uninstall, Stop the deployment and manager, save a graph without that package's nodes and adapter references, then run `isos --profile NAME pkg install --graph FILE` to synchronize selections. Re-Apply the saved graph revision before launching again, then uninstall the unused exact release. Every other profile sharing that release must also release its reference. Selection changes invalidate prior Apply state; they do not silently alter a running deployment.

Update discovery checks contiguous approved patch releases from the highest installed stable version of each verified package ID, stopping at the first absent patch or after 32 requests. Upgrade rechecks inventory and refetches the selected exact release before asset-bound approval and installation. It does not rewrite graph pins. Select a new pin explicitly, validate and Apply it, and exercise Run and Stop before removing an unreferenced old release.

Product updates are separate: `isos update` checks the unified product's published releases and `isos upgrade [version]` installs one. Neither establishes compatibility for an arbitrary graph or package. For product installation and upgrades, see [first use][doc:isos.first-use]; recorded version changes belong to [changelog][doc:versions].

<a id="doc-packages-qualification-and-publication"></a>

## Qualification and publication

The current checked-release implementation accepts only canonical `0.2.x` package versions. Choose the next contiguous `v0.2.x` patch in the package repository (starting at `0.2.0`), with the exact catalog version unused. The example uses the first candidate `0.2.0`; replace it with the next permitted patch for an existing package. This restriction belongs to the checked publication workflow, independently of the product version or general manifest examples. Authors qualify a candidate in an isolated output directory using the intended graphs and deployment-local configuration:

```sh
isos pkg check --source /absolute/package-checkout --version 0.2.0 \
  --output /absolute/empty-check-directory --graph /absolute/candidate.nodes.json \
  --package-config /absolute/local.toml
isos pkg release --checked /absolute/empty-check-directory
```

Schema `0.2.1` checks require `--package-config` and graph coverage of every declared runtime service. Checks of older schemas reject that option. Schema `0.2.2` requires `--package-config` only when the manifest declares `package_config`; otherwise that option is rejected. Its checked publication still uses the existing service-oriented managed replay and rejects candidates that cannot satisfy that replay.

Qualification requirements are defined by the [package contract][doc:sdk.package.verified-package-admission].

Pure EI/native-v1 extension packages can be installed, linked, and run through their supported owner interfaces, but do not currently have a supported checked-publication replay. Repeat `--graph` for each required replay; the SDK defines the source build output contract. Qualification requires the exact build, interface and owner admission, successful managed replay, logs, and confirmed Stop. A partial replay or local installation does not qualify a release. `release --checked` uses the recorded checked assets rather than rebuilding different bytes. Published source tags and assets are immutable.

The lower-level `pkg upload '<manifest>' '<asset>'` and `pkg publish --manifest '<file>'` remain compatibility commands for old `0.1.0` manifests. They reject `0.2.0`, `0.2.1`, and `0.2.2` manifests, which must use qualified `pkg release --checked`. They do not replace candidate qualification or publication review. Follow the [SDK package contract][doc:sdk.package] and [repository contribution workflow][doc:contributing] when preparing an authoring change.

<a id="authentication"></a>

## Publication authentication

`isos auth login` uses GitHub OAuth Device Flow, requests `user:email`, and exchanges a temporary GitHub token for Island-port access and refresh credentials. The GitHub token is not persisted. Island-port credentials are stored in the IsOS configuration directory's owner-only `auth.json`. `isos auth whoami` reads the account; `isos auth logout` revokes the refresh session and removes local credentials. Publication eligibility is decided by Island-port. This login does not grant repository write access or replace local server Host/Origin admission.

## Failure and recovery

A failed download, digest check, archive extraction, or source build must not select a new graph or replace a healthy candidate. Fix the exact reported pin, platform, resource, owner capability, or digest mismatch rather than editing a receipt to suppress the error.

> **Tip:** Explicitly relink a changed linked tree. Apply again after changing package configuration or the selected executable.

> **Tip:** For an uncertain run or physical Stop, inspect the current run and its first ready/failure event using the first-use guide. Resolve the owner lifecycle before replacement.

Keep credentials, real hardware identities, calibration, private endpoints, captures, and field evidence out of public packages and documentation. Use generic synthetic examples and private deployment configuration. Record full qualification commands and output under ignored `data/test/<run-id>/`; published metadata contains bounded provenance and digests, not private field evidence.

Qualification arms governed Stop as soon as Run succeeds, including failures while writing replay evidence. Commands carry the exact declared Dispatcher and part identity. Each replay scope reaps only owner services it started, including pending launches; existing attached owners remain supervised by their original manager.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Documentation map][doc:docs]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: docs</summary>

Browse documents and subfolders here.

- [Repository](../README.md)
- Documents in this folder:
  - [Documentation map](README.md)
  - [System architecture](architecture.md)
  - [Repository changelog](changelog.md)
  - [Shared contracts and source resources](contract.md)
  - [Contributing](contributing.md)
  - [Coding and Documentation Conventions](conventions.v2.0.1.md)
  - [Test and benchmark results](testing.md)
- Subfolders:
  - [api/](api/README.md)
  - [core/](core/README.md)
  - [node/](node/README.md)
  - [start/](start/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing]: <contributing.md>
[doc:design.isos.pkg]: <core/isos/pkg.md>
[doc:docs]: <README.md>
[doc:isos.first-use]: <start/isos.md>
[doc:packages:zh]: <../docs_cn/package_cn.md>
[doc:project]: <../README.md>
[doc:sdk]: <api/sdk.md>
[doc:sdk.node.namespaces]: <api/sdk/node.md#doc-sdk-node-namespaces>
[doc:sdk.node.requirements]: <api/sdk/node.md#doc-sdk-node-requirements>
[doc:sdk.package]: <api/sdk/package.md>
[doc:sdk.package.package-release-contract]: <api/sdk/package.md#doc-sdk-package-package-release-contract>
[doc:sdk.package.verified-package-admission]: <api/sdk/package.md#doc-sdk-package-verified-package-admission>
[doc:versions]: <changelog.md>
<!-- doc-links:end -->
