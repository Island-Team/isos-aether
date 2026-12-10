# IsOS package manager

Use `isos pkg` to find, install, configure, and update packages. Start with a package ID such as `vendor/camera` and use the exact release version shown by the catalog. The same commands apply to any package ID. Commands that use a graph, node set, or configuration require that contribution in the selected release.

<details>
<summary>Modules and identifiers</summary>

## How the parts fit together

Authors use the **SDK** to declare package contributions such as nodes, datatypes, services, adapters, node sets, and complete graphs. A release manifest describes those contributions and binds the archive. GitHub hosts release assets. The **Package Center** approves releases, serves the live catalog, and publishes a signed index. The **IsOS manager** verifies releases, installs them in a local store, and records receipts. A saved graph selects installed contributions. At Check, Apply, and Run, the manager and the selected owners admit the graph and its routes. The IsOS owner handles UI workers, EI handles cognition and execution workflows, and EOS handles devices and command admission.

| Identifier | What it selects |
| --- | --- |
| Package ID, such as `vendor/camera` | A package under a publishing namespace. An exact pin pairs the ID with a release version. A registered development checkout uses the `source` selector. |
| Package UUID | A stable lineage across reviewed name changes. A named store slot uses the exact ID and version. A UUID slot uses the UUID and version and retains its verified Center authority. |
| Center source ID, such as `lab` | A locally configured Center with a trusted signing key and an allowed set of package namespaces. A mirror carries the origin’s signed snapshot. |
| Node type, datatype, and node path | The type declares an owner (`isos`, `ei`, or `eos`) and its interface. A datatype identifies the payload. A node path selects an instance in the graph, such as `eos/primary/hardware/base/mobile-base`. |
| Service, resource, and node-set IDs | Package-local names for managed entrypoints, declared resources, and reusable groups of nodes. A package-relative path selects a file inside the archive. |
| Home, profile, and deployment | The home holds local state. A profile selects a home and package pins from a shared store. A deployment binds a saved graph and its local package configuration. |

[Identifier scopes][doc:sdk.node.namespaces] · [Package contract][doc:sdk.package] · [Current versions and compatibility][doc:versions.current-version-identities] · [中文][doc:packages:zh]

</details>

## Package workflows

The default `demo` uses built-in nodes. Use the package workflow below for deployments that select an external release.

1. **Find an exact release.** [Search the official Center or inspect a signed source](#discover-and-inspect).
2. **Prepare the package.** [Review and approve installation, verify a local archive, or build a registered checkout](#install-link-verify).
3. **Prepare the graph.** [Sync exact pins][doc:packages.sync-exact-graph-pins], then [configure services and compose the graph][doc:packages.configure-and-compose].
4. **Deploy and maintain.** [Check, Apply, Run, and Stop][doc:isos.first-deployment]. Use [updates and removal](#updates-upgrades-and-removal) when changing or retiring a selection.

To publish, [author and build](#package-authoring), [sign in](#authentication), then [qualify and publish][doc:packages.qualification-and-publication]. See the [command map](#package-command-map) for the full CLI surface and planned work.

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

The manager resolves exact package dependencies and rejects cycles and version conflicts. A configured signed Center uses the operator’s pinned key and namespace policy. Package names, publishers, and executable filenames do not select special runtime parsers. See [package admission design][doc:design.isos.pkg] for current mechanisms and limits.

<a id="launch-profiles"></a><a id="doc-packages-profiles"></a>

## Launch profiles

A launch profile selects at most one version per package ID from a shared store. Use separate profiles for graphs requiring different versions. Profiles isolate configuration, deployment state, logs and sockets; package releases remain side by side in the store. Concurrent profiles need distinct HTTP/UI ports in their owner configuration; profile selection does not allocate public ports. The [graph contract][doc:sdk.node.requirements] owns saved requirements and product bounds.

For a graph bound to UUID storage, run `isos --profile NAME pkg sync --graph FILE` to record its exact UUIDs, versions and receipt digests in the profile. This step also applies when a named slot previously used the same ID and version. Changing the selected archive requires a stopped profile and a new Apply. Use separate profiles when different Centers supply the same ID and version under different UUIDs.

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

<a id="discover-and-inspect"></a>

## Discover and inspect

Replace `vendor/camera` with your package ID and `RELEASE` with an exact version returned by search.

```sh
isos pkg search camera --limit 10
isos pkg info vendor/camera --version RELEASE
isos pkg list --json
isos pkg node-sets
```

`pkg search` and `pkg info` query the official Package Center live. If the server rejects a release, use its diagnostic to resolve the issue. Local `pkg list` reports installed receipts. Search returns `items` and `next_offset`. Pass a non-null `next_offset` as `--offset` to continue the same query. Page size defaults to 20 and can be set up to 50. Online discovery is separate from local compatibility. Read the selected release's platform, provenance, contracts, and owner requirements before installing. Local validation uses the build-bundled support map and selected owner capability replies; it does not need a GitHub query to decide compatibility.

In the workbench, open Home and use **Discover packages**. Open release details to inspect platforms and dependencies. **Use this release** fills the exact pin in the same install form used for manual entry. **Install from catalog** then opens the download approval.

<details>
<summary>Signed sources, lineage, and recovery</summary>

Choose an enabled signed Package Center in **Discover packages** to browse its verified local cache. An expired index remains browsable. Use **Refresh signed index** before selecting a release for installation. The selected Center stays visible in the install form and download approval. Choose **Use official live catalog** to return to the default source for manual pins.

Select **Install by UUID** in the signed Center’s install form when packages with the same name and version need separate slots. Review the Center, UUID and dependency plan in the approval dialog. In **Package configuration**, select the installed release by its Center and UUID, then edit it in **Form** or **TOML**. Use the [saved graph binding workflow][doc:packages.sync-exact-graph-pins] to select the installed release for execution.

**Manage signed Centers.** Open **Manage Package Centers** in **Discover packages**, or use the CLI. Obtain the Center's source ID, HTTPS origin, trusted 32-byte Ed25519 public key in hexadecimal and authorized namespace slugs from your administrator. The source ID and signed index version must match the snapshot.

```sh
isos pkg sources add lab https://packages.example.org --public-key "$LAB_PUBLIC_KEY" --namespace lab
isos pkg sources list
isos pkg index update lab
isos pkg index list lab
```

Repeat `--namespace` for each authorized namespace. Source registration stores the local trust policy. A refresh verifies and caches the catalog. Failed, older or conflicting revisions preserve the last verified snapshot. The official live catalog remains available for search and install without a signed-source selection.

Run `isos pkg index update` or choose **Refresh all signed indices** to refresh every enabled source. The batch reports an outcome and any readable verified cache for each source, sorted by source ID. The CLI exits nonzero when any refresh fails. A home with no enabled sources reports an empty successful batch. Each failed source retains its existing verified snapshot for browsing. Add a source ID to update only that source.

Use `isos pkg sources remove lab` or **Remove source** in **Manage Package Centers**. Removal takes the source out of discovery and future acquisition, while keeping the verified cache, rotation witness and installed receipts for offline use and recovery. Adding the source back under the same trust configuration preserves its signed revision history. Remove an origin's mirror reference before removing the mirror entry.

**Advanced source configuration.** Edit the `[[sources]]` entries in `config/package-centers.toml` for provisioning or changing existing settings. The required fields are `id`, `url`, `public_key` and `namespaces`. Use the optional `enabled`, `index_schema`, `mirror`, `rotation_proof_file` and `refresh_interval_seconds` fields as needed. The CLI exposes the same choices when adding a source. Set `enabled = false` to keep an entry visible in source management while excluding it from discovery and refresh.

**Mirrors and offline snapshots.** Define a second source entry for the HTTPS carrier. Keep the origin entry’s trusted key and namespaces. Run `isos pkg index update ORIGIN --via MIRROR` for one refresh, or set `mirror = "MIRROR"` in the origin entry to use that carrier for CLI and Web refreshes. A failed mirrored refresh preserves the previous verified index under the origin. The refresh uses the origin’s source ID, index schema, signing key, namespaces and revision checks. To update offline, save the Center’s complete signed index JSON response and run `isos pkg index import ORIGIN FILE`. Browse or install using the origin ID. Installation verifies the original manifest and archive digests for a download or a local `--asset FILE`.

Use `isos pkg index search <source> [query]` for a paginated offline list of matching exact releases. Search matches package IDs, publication namespaces, descriptions, contributed node and type IDs, and verified historical package names. Filter by owner (`isos`, `ei` or `eos`), contribution (`node`, `type`, `service`, `adapter` or `graph`), or whether the current product host has a selectable asset. Filters apply before pagination. The signed Center in **Discover packages** offers the same filters.

```sh
isos pkg index search lab camera --owner eos --contribution node --compatible-only
isos pkg index info lab vendor/camera RELEASE
```

Exact details include the approved manifest and the most recent exact releases from the same signed Center and verified name history. Current host availability checks the manifest, product version and asset selection. Package Preview and Apply still check dependencies and owner requirements. An expired verified index and legacy manifests remain browsable. Search and details include the source, signed revision, generation time and expiry.

**Signed package names.** Sources that publish signed name history and release attestations can resolve reviewed aliases. Match the source’s index schema using `--index-schema` or `index_schema`. The manager verifies the configured key, namespaces, and retained revision floor. Search matches current and previous names for attested releases and displays the original release ID. Exact inspection first matches the requested ID and version directly, then checks signed name history for that exact version. Browsing and inspection can use an expired verified snapshot. Installation and dependency authoring require a fresh snapshot.

Use `isos pkg index lineage SOURCE ID VERSION` to verify an exact release’s signed publisher binding. The command uses the key configured for that Center and compares the attested UUID, repository and manifest digest with the cached exact release. If the release is installed, its verified UUID and release digest must match. This inspection fetches a fresh statement from the Center.

Use `isos pkg index transfer SOURCE UUID REVISION` to inspect one reviewed publisher transfer from the configured Center. Supply `--statement FILE` to verify a previously fetched envelope offline while it is still valid. The evidence records the stable UUID, previous and successor names and repositories, approval time and accepted terms digest. Inspecting a transfer does not change installed releases or trust source settings.

**Center authority handoff.** For a UUID already established in the local archive store, use `isos pkg identity transfer UUID PROOF` to preview a handoff signed by both the current and successor Center keys. Configure the successor as an enabled source with its exact public key. Pass the preview's digest as `--approve-plan SHA256` to record the handoff in the shared store. Repeat with the same approval to confirm a completed handoff. Run `isos pkg identity authority UUID` to inspect the verified current authority and the accepted proof digest for a subsequent handoff. To retrieve a published proof and preview in one command, use `isos pkg identity transfer UUID --from-center SOURCE --sequence SEQUENCE`. The configured carrier provides the exact proof over HTTPS and IsOS validates the same signatures and local authority chain. Use `isos pkg index origin-proof SOURCE UUID SEQUENCE > proof.json` to retain the proof for offline review or approval. `pkg index info SOURCE ID VERSION` provides `receipt_manifest_sha256` when the cached manifest can be verified as an installable manifest. See the [package contract][doc:sdk.package] for its signing format.

Installed receipts and saved graph bindings retain their original Center and key. A successor can serve a historical release with the same committed manifest and assets. An original issuing authority that remains configured and trusted can also restore that exact release. New releases require the current authority. To switch a bound graph to a successor release, preview an explicit graph upgrade with `pkg bind-lineage --from-draft`. Normal Sync preserves each exact saved binding. Keep the recorded authority history with the archive store when backing up or restoring it.

**Index key rotation.** Keep the source ID and namespace policy. Set the successor’s `public_key` and `rotation_proof_file` in the source entry. The path may be absolute or relative to `config/package-centers.toml`. Use the Center’s dual-signed proof chain beginning at the key this installation first trusted. Keep the previously accepted links unchanged. A fresh home can be provisioned with the current key and full chain together. Refresh through the origin or configured mirror, or import the successor’s signed response offline. IsOS retains the previous revision as the floor until a newer snapshot verifies. The previous signature cannot authorize new installs after the key changes. Back up the cache, rotation proof and its local witness together. A package UUID’s authority still follows its own approved handoff.

The index refresh command and local refresh API share a per-source lock. Sources may set `refresh_interval_seconds` (default 86400, zero disables automatic refresh). Explicit refresh still includes enabled sources with a zero interval. CLI search and exact reads use disk. The local search API can opt in to refresh with `revalidate=true`. It returns stale cached results immediately and refreshes in the background. A first request without a cache waits for its refresh. Automatic attempts wait five minutes after a failure before retrying. Offline status includes the last known successful refresh and cache age when available.

### Adopt a reviewed historical release

A release issued before UUID publication can keep its original manifest and archive. The registered publisher requests a historical review of the exact release at its Center. An independent reviewer confirms the original published release and attaches the UUID in a detached signed proof. The current signed index and proof must agree on the original manifest.

Refresh the selected Center. Preview the exact adoption and repeat the command with the returned approval digest.

```sh
isos pkg index update lab
isos pkg identity adopt vendor/camera 1.2.3 --center lab
isos pkg identity adopt vendor/camera 1.2.3 --center lab --approve-plan APPROVAL
```

For an offline adoption, import the Center's signed index response and save the proof with `isos pkg index historical-proof SOURCE ID VERSION` on a connected machine with the same trusted source. On the offline machine, pass the proof as `--statement FILE` and the original archive as `--asset FILE` in both preview and approval. The index and the proof must be fresh when approving adoption. Verification of an installed receipt works offline after the proof expires.

Adoption copies the verified archive into the UUID store and keeps any named installation. An existing signed named copy must match the Center and signing key. For a verified matching release, preview and approve the saved configuration copy, then bind the saved graph to the UUID slot. Use the published proof and the same exact archive to restore a removed historical slot. The [package contract][doc:sdk.package] defines the separate receipt format.

### Recover a historical release through a successor Center

Before handing off a reviewed historical release, export its evidence from the verified UUID slot. If the archive is absent, use `pkg index historical-proof SOURCE ID VERSION --handoff` with the origin's fresh signed index and proof. An optional `--statement FILE` uses its saved proof. Preserve the exported `binding` for the successor's enrolled reviewer.

```sh
isos pkg identity historical-evidence UUID VERSION > historical-review.json
```

The Centers jointly sign an origin handoff that carries historical reviews. Put the exported `receipt_manifest_sha256` in the `releases` map and `review_sha256` in the `historical_reviews` map under the exact version. Both Centers publish the handoff before the successor reviewer imports the binding. Keep every previously committed review for later handoffs.

Record the handoff in an existing IsOS UUID store with `pkg identity transfer`. To restore an evicted archive, refresh or import the successor's signed index and preview and approve `pkg identity adopt ID VERSION --center SUCCESSOR`. Provide its proof and original archive files for offline recovery. An installed copy remains tied to its receipt. A replacement from the authorized successor can satisfy the original saved graph after IsOS checks the exact UUID, manifest, asset, payload and review. Sync retains the saved graph bytes. Run Check and Apply before starting a deployment whose installed inputs changed.

</details>

<a id="install-link-verify"></a>

## Install, link, and verify

Install the exact release by package ID and approve the download plan when prompted. The other commands below verify or install an archive you already have.

```sh
isos pkg install vendor/camera --version RELEASE
isos pkg verify /absolute/release.json /absolute/payload.tar.gz
isos pkg install --manifest /absolute/release.json --asset /absolute/payload.tar.gz --allow-unapproved
```

<details>
<summary>Install from a signed Center or UUID slot</summary>

Catalog installation previews the exact asset and asks for consent before download. An explicit `--center` resolves the selected release and every dependency from that Center's fresh verified cache. All pins must be exact and present in that one snapshot. Approve the whole source-bound plan with `--approve-plan` for a noninteractive installation. A changed source, key, signed snapshot or dependency plan requires new approval.

```sh
isos pkg index update lab
isos pkg install vendor/camera@RELEASE --center lab
isos pkg install vendor/camera@RELEASE --center lab --approve-plan <plan-digest>
```

When you already know the UUID, use `isos pkg install <uuid>@<version> --center <source>`. IsOS resolves the full UUID and exact version in the selected snapshot and prints the resulting package name in the plan. The command rejects ambiguous UUIDs and requires the full UUID. A UUID-bearing dependency must match the selected release’s UUID. When installing from a local manifest and archive, install any missing UUID-bound dependencies separately before approving the parent. See [release dependencies][doc:sdk.package.package-release-contract].

An exact ID and version in the signed index takes precedence over a name redirect. If a package has a signed name history, UUID and alias lookup select only releases attested in that history. A release published before registration can still be selected by its original exact ID and version. For example, after a rename from `vendor/camera` to `vendor/vision`, `isos pkg install vendor/vision@RELEASE --center lab` can select the original `vendor/camera@RELEASE` when the history attests to that release. The plan and installed receipt use the original release ID. Saved graphs and dependency pins retain their exact release IDs, and selecting an alias never selects a different version.

For an offline install, supply the exact root archive with `--asset` and make the same choice at preview and approval. IsOS verifies it against the signed manifest. Dependencies already installed from matching verified archives can be reused. The named store has one slot per exact ID and version, so a different manifest for the same pin fails with a conflict. New signed installations record their Center provenance in the receipt. Use `pkg update --signed` to review patch candidates in their signed Centers.

**UUID storage.** Add `--uuid-store` to both preview and approval for a signed Center installation. Every release in the closure needs a canonical UUID claim. IsOS records the first successful installation’s Center ID and signing key as the authority for that UUID across versions. A later install from a different Center or key is rejected, even at a different version. Each verified archive occupies `<store>/.identity-v1/<uuid>/<version>`. Releases with the same package ID and version can coexist when their UUIDs differ. The receipt retains the original ID and version, with Center provenance. The package ID in the manifest and payload stays the same.

```sh
isos pkg install vendor/camera@RELEASE --center lab --uuid-store
isos pkg install vendor/camera@RELEASE --center lab --uuid-store --approve-plan <plan-digest>
isos pkg identity list
isos pkg identity verify <uuid> RELEASE
```

`pkg identity list` and `pkg identity verify` read verified UUID receipts offline. Ordinary `pkg list` reports named slots. Saved graphs with only an ID and version select named slots.

UUID storage can install a release whose UUID-bearing dependency uses a historical name. The selected signed Center must attest both that name and the exact release for the declared UUID. An exact matching ID and version in the index is checked first and a conflicting UUID rejects the plan. Review the `dependency_aliases` map in the parent’s install plan. The installed parent receipt records the same map so a bound graph can verify its canonical dependencies offline. Saved node pins use canonical release names.

When an existing verified signed named receipt records the same UUID, its Center and key constrain the first UUID install. The signed Center’s UUID claim is the trust basis for an exact release. A Center’s signed name history also requires release attestation for lineages covered by that history.

</details>

`pkg verify` verifies the supplied manifest/archive pair. It is not a command to repair an installed store. Apply and Run independently verify selected installed receipts and bytes.

Repeated installation of the same healthy release verifies and reuses its bytes. To repair a damaged unreferenced release, use `isos pkg install vendor/camera --version RELEASE --reinstall` with the same verified release metadata and asset digest. Changed metadata under the same ID/version is rejected. Repair retains download approval and reference protection; `--reinstall` cannot be combined with `--graph` or `--source`. Repeat the explicit source-install command to prepare changed development files.

For development, link an explicit manifest and payload directory or install from a source checkout:

```sh
isos pkg link vendor/camera RELEASE /absolute/payload --manifest /absolute/release.json
isos pkg add-path ./package-checkout --allow-source-build
```

A link records accepted metadata and a payload fingerprint; changing linked bytes requires explicit relink. Source installation uses the current checkout on disk, including uncommitted edits and directories without Git. Commit identity does not gate development builds. Only explicit source installation builds current disk content and verifies the resulting payload; a failed build preserves the earlier candidate and rejects the operation. Catalog packages never silently switch to a source checkout.

`pkg add-path` resolves the checkout path, runs the explicitly approved source build, and registers the verified package in its development `source` slot. Supply `--id namespace/name` to reject mismatched build output. Repeat the command to prepare changed source. For an exact numeric slot use `pkg install --source /absolute/package-checkout --version '<exact-version>' --allow-source-build`.

**Source selection.** `pkg list` shows a package origin label (`release`, `source`, or `link`) alongside its actual version. For development, use `"version":"source"` in each package reference and the graph requirements summary after registering its checkout with the explicit source-install command above. Install with `--version source` to populate the `source` slot. The build manifest retains its numeric version, while graph references and `pkg configure` select the installed slot by `@source`. Missing bindings reject preparation; they never fall back to a catalog release.

**Package graph registry.** Inspect an installed verified package, then import one of its graphs as a new draft:

```sh
# Replace the example package ID, version and package-provided graph name.
isos pkg graphs PACKAGE_ID RELEASE
isos pkg install-graph PACKAGE_ID RELEASE GRAPH_ID --name local-demo
```

The manager prepares the graph’s package dependencies after the combined installation preview and approval, then creates a new graph-pool file. Existing names are rejected, preserving local edits. Configure and validate the draft, then Apply its saved revision and Run using the first-use workflow. Import itself does not Apply or Run.

**Installation approval.** Exact release dependencies are resolved recursively before fetching or building. The preview shows package actions, total download bytes, installed/peak extra disk bounds and available disk space. Unknown archive bounds and source build space are reported as unknown. Review and approve the complete plan; noninteractive callers supply its digest with `--approve-plan`. A changed plan needs new approval.

<a id="sync-exact-graph-pins"></a><a id="doc-packages-sync-exact-graph-pins"></a>

## Sync exact graph pins

After changing a graph’s exact package pins, synchronize those releases before validation and Apply:

```sh
isos pkg install --graph /absolute/path/to/graph.nodes.json
# Equivalent existing command:
isos pkg sync --graph /absolute/path/to/graph.nodes.json
```

`pkg install --graph` and `pkg sync --graph` share the same exact-version preparation path; graph installation cannot be combined with individual-package install arguments. For hand-edited files, first refresh the saved summary explicitly with `isos pkg requirements --graph /absolute/path/to/graph.nodes.json`. This command updates only requirements atomically and rejects conflicting package versions.

<details>
<summary>Bind releases to a specific lineage</summary>

After selecting and verifying a graph’s packages, run `isos pkg bind-lineage --graph FILE` to preview its complete package lineage and the current file revision. Pass the returned revision as `--revision SHA256` to write the bindings. Inspect the preview again when deliberately replacing a bound release or refreshing a local source. The command binds verified identities without installing packages or changing the package references on nodes. If the complete closure binds one signed Center, Sync restores missing packages from that Center’s verified index using its pinned key and a source-bound approval. Restore missing packages for a mixed-source closure explicitly before Sync. See [graph requirements][doc:sdk.node.requirements].

For an installed UUID closure, preview with `isos pkg bind-lineage --graph FILE --uuid-store --center SOURCE` and pass `--revision SHA256` to save it. Install each exact release through the selected signed Center first. Only canonical release manifest names can appear in the saved pins. Migration from previously bound named slots requires the original verified closure and matches its existing UUIDs, digests and any pinned Center source/key.

To upgrade an already bound UUID graph, install the intended release and edit the package references in a separate draft. Preview with `isos pkg bind-lineage --graph FILE --from-draft DRAFT --uuid-store --center SOURCE`. Pass both returned digests as `--revision SHA256 --draft-revision SHA256` to replace the saved file. Retained names keep their UUID. Retained UUIDs keep their Center and key, including when upgrading through a reviewed rename. Sync the updated graph and apply it before Run.

</details>

Sync reads the graph without changing its bytes or pins. It verifies installed releases and installs missing exact versions; it never resolves `latest` or upgrades a pin. Missing catalog packages use the existing exact-asset preview and digest approval, including repeatable `--approve-download '<approval-digest>'` arguments for noninteractive approval of multiple exact assets.

An explicit successful `pkg install --source /absolute/package-checkout --version '<exact-version>' --allow-source-build` records a package-level source binding in local `config/package-sources.json`. This remembers authorization to build that checkout for the package ID, including missing versions selected by later graphs. Sync uses that binding only for missing pins and reuses verified installed source files without rebuilding; it never infers a checkout from another version’s receipt or discovers nearby directories. Existing source installations need one explicit source reinstall to register their binding. The selected checkout builds its current disk content and must produce the requested exact version; a failed bound source build preserves the previous candidate and rejects synchronization without falling back to the catalog. Already installed approved catalog pins retain their verified bytes and do not switch to source. Sync needs no additional source-build flag after registration.

The local binding file maps package IDs to absolute checkout directories in `sources`. Its optional `lineages` object maps the same IDs to their verified UUIDs. An absent file means no bindings. The file is limited to 256 source entries and 1 MiB. IsOS checks checkout existence and build identity for selected sources. A missing checkout for an unrelated package does not block Sync. A multi-package Sync publishes verified releases one at a time and retains completed independent installations if a later package fails.

For a package with a verified UUID, the initial registration binds its ID, UUID and checkout. Subsequent builds of that ID must retain the UUID. A different ID cannot register the same UUID in the same source registry. An existing verified `source` receipt preserves this protection for a binding recorded before the registry included UUIDs. To move the checkout for the same logical package, add the new path with `--rebind-from` and the previous absolute path as recorded by IsOS. The old checkout can already be gone. Use a distinct ID and UUID for an independent fork.

```sh
isos pkg add-path /absolute/new-checkout --allow-source-build \
  --rebind-from /absolute/previous-checkout
```

`pkg install --source` accepts the same move option. A failed build, UUID check or binding write preserves the previous source candidate and registration. Regenerate any plan that would build from the previous checkout. An explicit install of a legacy package without a UUID can still replace its path-only binding.

Synchronization is an explicit preparation step; preview and manager Apply do not fetch packages from the network. It does not configure packages, Apply the graph, or start workers. Import or edit configuration for each newly installed exact pin, then validate and Apply the saved graph’s exact revision before Run.

<a id="doc-packages-configure-and-compose"></a>

## Configure and compose

Run `isos pkg configure ID@RELEASE` to open the package’s deployment-local TOML in your editor. For a service that declares a verified setup helper, pass `--service SERVICE` to get an interactive setup prompt when required paths are missing. For a field-by-field form, open **Package configuration** in the Workbench. The manager validates both against the package’s verified configuration descriptor.

Use the following commands to inspect, validate, or import a saved draft:

```sh
isos pkg configure vendor/camera@RELEASE
isos pkg config show vendor/camera@RELEASE
isos pkg config validate vendor/camera@RELEASE /absolute/local.toml
# Replace this value with the current revision returned by config show.
PACKAGE_CONFIG_REVISION="REPLACE_WITH_CURRENT_REVISION"
isos pkg config import vendor/camera@RELEASE /absolute/local.toml \
  --revision "$PACKAGE_CONFIG_REVISION"
```

A rejected edit leaves the saved configuration intact. An unchanged save does not create a revision. `configure --service '<service-instance>'` can offer that service's verified setup helper; the helper's declaration and admission are specified by the SDK. Changed configuration requires a new Apply before Run.

Run `isos pkg config check <pin>` for the saved configuration or supply a TOML file as the last argument to check a draft. This explicit action returns the same JSON outcome as **Check** in the Web editor. A rejected or failed check exits nonzero. Pass `--graph-revision <sha256>` to check the bound saved graph selection, or add `--graph <name>` to select a different saved graph. Apply can reuse a passing selection result when the saved inputs match.

Use **Check history** in the configuration editor or run `isos pkg config history <pin>`. Pass `namespace/name@version` for a named installation or `uuid@version` for UUID storage. IsOS keeps recent explicit Check outcomes within the deployment, including CLI checks run before manager startup. Each history row records its draft or selection scope, the outcome, and the installed receipt digest. A completed checker can also supply a sanitized message. The history keeps up to 20 matching entries from the deployment’s journal. The journal rotates at 128 KiB and retains three backups. The current Checked indicator follows the saved configuration and graph selection.

When Check has passed for a graph selection, IsOS can reuse the result for the same parsed configuration and verified inputs. Editing TOML comments or key order can preserve **Checked**. Apply the new saved revision before Run. A declined or failed Check can be retried.

If the package declares checker file inputs, enter their absolute paths in the declared fields. Check opens those local files and supplies read-only snapshots to the package checker. Editing a file in place can make **Checked** change to **Unchecked** with the same saved TOML revision. Apply verifies the new inputs before Run. See the [package configuration contract][doc:sdk.package.configuration].

<details>
<summary>Configuration migration and deployment cutover</summary>

For a UUID-store release, use `<uuid>@<version>` with `pkg configure` or `pkg config`. Keep `[package].id` in the TOML equal to the original manifest ID. Configuration and approved setup outputs are scoped to the verified UUID and exact version. For an existing saved override, use `isos pkg config migrate NAME@VERSION UUID@VERSION` before binding the graph to UUID storage. Run it in the deployment's selected profile. Both slots must contain the same verified archive. The signing authority must match, or the UUID slot must contain a historical release restored through the recorded successor handoff. The operation works offline and applies to one exact pin and one deployment.

Run the command to preview, then rerun it with `--approve-plan SHA256` using the returned `approval`. The preview contains deployment-scope and input digests and the destination state. Approval checks the same receipt and configuration bytes before saving a private, byte-for-byte copy of the source override. A changed source needs a fresh preview. Retrying the same approval succeeds if the destination now contains the identical override and the approved inputs still match. A different saved destination is preserved and reported as a conflict. The named override remains available. For a deliberate configuration edit, use revision-checked import.

After preparing each required override, bind and Sync the graph, then Check its new selection if a checker is declared and Apply the graph. Migration copies the override only. Setup continues to use the declared host paths, and passing Check receipts stay scoped to the original selection.

For an already applied deployment in the default home, save an identical graph under a new pool name and bind the copy to the UUID store. Keep its original package names and versions. Stop the deployment, then preview with `isos graph cutover NAME`. Use `--revision SHA256` if you already have the copy's exact saved revision. Review the source, target, exact receipt digests and configuration revisions. Rerun with `--approve-plan SHA256` using the returned approval.

Cutover needs both verified archive closures and works offline once the target graph is bound. In one manager operation it checks the current deployment and archive identities, prepares exact copies of saved overrides, runs target admission and any required package Check, and publishes the target generation before switching the graph binding. A preparation failure leaves the existing deployment selected. After a reported uncertain switch, reread the selected result by retrying the same revision and approval. The command reports the selected revision or finishes preparing the same replacement. Start the deployment separately after cutover succeeds. For a named profile, the operation switches the profile's shared package selection and every affected deployment together. Stop all deployments in that profile. Prepare a UUID-bound copy for each currently applied graph that uses profile packages, and install matching UUID archives for all selected packages. Use `--also DEPLOYMENT=GRAPH` for each affected deployment other than the one selected by `--deployment`. The preview lists their old and new revisions. Already applied package-free graphs keep their bindings.

If activation is interrupted, the profile enters recovery. It rejects Run, Restart and graph or package changes until the original operation completes. Stop and status remain available. Retry `graph cutover` for a target in the pending plan using its original `--approve-plan`. During recovery the journal supplies the full target set, so you may omit `--also`. IsOS verifies the prepared generations and checks that each activation file still matches either the original or intended bytes before finishing. If a file changed outside IsOS, restore the recorded inputs before retrying.

</details>

**Composition preview.** Preview a package node set against a target graph:

```sh
# Replace package, set, graph and values file; omit --values when no overrides are needed.
isos pkg preview-set PACKAGE_ID RELEASE NODE_SET_ID /absolute/graph.nodes.json \
  --values /absolute/values.json
```

Existing node identities are preserved; colliding added identities get suffixes and references within the added set are rewritten. Preview does not publish a graph or prove readiness. Validate, save, and Apply through the [IsOS first-use workflow][doc:isos.first-use], then inspect owner status and logs before exercising the selected node. Finish with governed Stop.

<a id="updates-upgrades-and-removal"></a>

## Updates, upgrades, and removal

```sh
isos pkg update
isos pkg upgrade vendor/camera
isos pkg uninstall vendor/camera RELEASE
# Existing equivalent:
isos pkg remove vendor/camera RELEASE
```

Uninstall removes an unreferenced exact release from the store. It rejects a release selected by a registered profile, used by an applied deployment or active run, or whose reference state cannot be checked. Removing a release does not edit graphs or silently choose another version.

For a verified archive in UUID storage, run `isos pkg identity remove UUID VERSION`. IsOS checks registered profile selections, applied deployments, active or interrupted runs, and installed UUID archive dependencies. An older dependency without a UUID protects matching names and versions. Removal preserves the UUID’s recorded authority and historical manifest commitments for future installations. Stop runs and release each reference before removing the archive.

In the workbench, open **Installed**, select the exact release, and choose **Uninstall**. Review the name, version and UUID when present, then confirm. IsOS checks removal guards during review and again at confirmation. If the receipt changes, reopen the review. Uninstall leaves saved configuration and registered source checkouts in place.

To release a profile's dependency before uninstall, Stop the deployment and manager, save a graph without that package's nodes and adapter references, then run `isos --profile NAME pkg install --graph FILE` to synchronize selections. Re-Apply the saved graph revision before launching again, then uninstall the unused exact release. Every other profile sharing that release must also release its reference. Selection changes invalidate prior Apply state; they do not silently alter a running deployment.

Update discovery checks contiguous approved patch releases from the highest installed stable version of each verified package ID, stopping at the first absent patch or after 32 requests. Upgrade rechecks inventory and refetches the selected exact release before asset-bound approval and installation. It does not rewrite graph pins. Select a new pin explicitly, validate and Apply it, and exercise Run and Stop before removing an unreferenced old release.

For signed receipts, use `isos pkg update --signed` or open **Updates** in the workbench. Review the highest installed version, the exact available patch, and any registered profiles selecting the installed slot. Review uses a fresh, already verified local index. Update the index first if it has expired. A named package follows its original source and key. A UUID package follows its recorded current authority. The scan stops at an absent or ineligible patch, with a limit of 32.

Choose **Review update** to open the exact download and dependency preview. CLI operators can pass the candidate's exact pin and Center to `pkg install`, selecting the full UUID and `--uuid-store` for a UUID slot. The approved release installs alongside the old version. Switch graph or profile selections separately as needed, then Apply before Run.

Product updates are separate: `isos update` checks the unified product's published releases and `isos upgrade [version]` installs one. Neither establishes compatibility for an arbitrary graph or package. Product bundle qualification and immutable release tags belong to [release][doc:release]; recorded version changes belong to [changelog][doc:versions].

<a id="package-authoring"></a>

## Author and build

Develop the package locally, then give the Package Center one generated release manifest. The manifest identifies the exact release, describes its contributions, and binds the downloadable archive. Keep implementation files, configuration templates, and qualification inputs in the package source and archive. The [release manifest contract][doc:sdk.package.package-release-contract] defines what the Center receives.

Use `isos pkg new ID --language LANGUAGE --output DIRECTORY` to create a scaffold. Add `--with-check` for a configuration checker. Use `isos pkg sdk [TYPE_ID]` to inspect official datatypes and `isos pkg bindings DESCRIPTOR --output DIRECTORY` to generate package-owned bindings. Add `--check` to confirm existing generated files match.

Use `isos pkg prepare-checker-runtime --output DIRECTORY` to stage a Python checker runtime from local CPython, or supply `--kit FILE --sha256 DIGEST` to import a verified kit. Use `isos pkg dep add ID --version RELEASE --center SOURCE` with a fresh signed index to record the exact verified dependency in the scaffold.

Run `isos pkg build --source CHECKOUT --output DIRECTORY` to assemble an archive from a scaffold. If the package has its own build entry point, follow its authoring instructions. Archive construction and qualification are separate operations. See the [package authoring contract][doc:sdk.package].

<a id="doc-packages-qualification-and-publication"></a>

## Qualification and publication

1. **Describe and build.** Use `pkg new` for a scaffold, or supply your own package build. The current scaffold reads `isos-package.toml`. A custom build can organize its source tree independently and emits the same archive and `release.json` contract. Record the package ID, exact release version, GitHub repository, license, contributions, and compatibility. The builder derives release URLs where supported and calculates digests from the staged files and archive.
2. **Check locally.** Use `pkg check` with a clean checkout, the intended graphs, and any required deployment TOML. IsOS builds and verifies the archive, validates the referenced files, and exercises the selected owners and services. Use the next unused release version under the [current publication rules][doc:versions.current-version-identities].
3. **Publish the checked release.** Sign in and pass the check directory to `pkg release --checked`. IsOS uses the official Center’s preflight, prepares the GitHub release, verifies the downloaded bytes, repeats qualification, and submits the exact checked manifest. The Center checks publication authority, manifest metadata, repository and release URL consistency, and exact dependencies. A successful developer submission can be approved directly. The member submission workflow requires independent review.
4. **Discover the approved release.** The Center adds approved, eligible releases to the live catalog and its signed index. Use `pkg search` and `pkg info` for live discovery, or `pkg index update SOURCE` to refresh a configured signed source. Installation selects an exact pin, fetches the host asset, and verifies it against the manifest. This is the same pattern as refreshing a package repository list. The publisher submits a release and the Center owns the list.

```sh
isos pkg check --source /absolute/package-checkout --version CANDIDATE_VERSION \
  --output /absolute/empty-check-directory --graph /absolute/candidate.nodes.json \
  --package-config /absolute/local.toml
isos auth login
isos pkg release --checked /absolute/empty-check-directory
```

Pass `--package-config` when the candidate declares package configuration or runtime services. Omit it for a current manifest with neither.

```mermaid
flowchart TD
    A["Offline pkg check with the candidate graph"] --> B["Retain the checked archive and evidence"]
    B --> C["pkg release --checked replays the staged archive"]
    C --> D{"Exact Center record already exists?"}
    D -->|No| E["Official Center preflight"]
    E -->|Ready| F["Prepare or verify GitHub release assets"]
    E -->|Refused or unavailable| X["Stop before GitHub writes"]
    D -->|Yes| F
    F --> G["Verify downloaded bytes and replay the archive"]
    G --> H["Publish the GitHub draft if needed"]
    H --> I["Submit to the Center if the exact record is absent"]
```

For a candidate with dependencies, install the exact dependency archives in the selected package store before running Check. If the candidate uses a signed Center, preinstall the exact closure in UUID storage and add `--center SOURCE` to Check to resolve names against that Center, including verified historical names. Retain the check directory, including its `isolated-store`, for checked release. See the [package contract][doc:sdk.package.verified-package-admission] for what the dependency attestation binds.

When the exact catalog record is absent, `pkg release --checked` asks the official Package Center whether the signed-in publisher can submit the manifest before creating or updating the GitHub release. For a new UUID, have the Center registrar verify the archive and register the publisher and repository first. If the Center reports an unavailable dependency, publish or restore the exact dependency there before retrying. The Center repeats its checks at submission. A preflight rejection or unavailable endpoint stops the command before any GitHub write. Local `pkg check` can still qualify a candidate offline.

For a Python EI worker package, use a saved Mock EOS graph that selects the candidate’s exact EI pin. Commit the scaffolded probe and customize it when the worker’s behavior changes. Use `--package-config` only when the manifest requires configuration. Repeat `--graph` to exercise all contributed worker types. The [SDK package contract][doc:sdk.package.qualification] specifies the probe and owner evidence. Checked publication continues to require the exact archive, successful Apply and managed replay, and confirmed Stop.

For an EOS native software package, use the Mock EOS graph and select the exact native node and package pin. Admit the probe port on that software node through `debug_inputs`. Commit its probe with the package source. The C++ scaffold includes a counter probe that expects the first input to produce a count of one.

For a Rust IsOS external UI package, select its exact pin in the Mock graph. Commit the scaffold’s probe and set the graph’s scale to match it. For service or action nodes, supply endpoint cases and enable the declared endpoints in the graph’s `debug_endpoints`. See the [SDK package contract][doc:sdk.package.qualification] for case fields.

For a package that combines software contributions, pass one graph containing all contributed node groups or repeat `--graph` with separate graphs. Include each owner’s probe file and cover all contributed types. The [SDK package contract][doc:sdk.package.qualification] defines probe isolation and the evidence required for release.

For a package that also contributes managed EOS hardware, pass a shared graph or separate service and Mock software graphs in the same Check. Pass the deployment TOML once. To qualify data delivery from a service camera to an EOS software node in a shared graph, provide the archived vision pool route probe. The [SDK package contract][doc:sdk.package.qualification] specifies required preset coverage and evidence.

Follow the [SDK package contract][doc:sdk.package.qualification] and [repository contribution workflow][doc:contributing] when preparing an authoring change.

<a id="package-release-design"></a>

### Proposed single-JSON authoring workflow

**Target design — not implemented.** Aim for one author-facing package JSON and one generated `release.json` sent to the Center. The author writes each piece of metadata once. The source JSON describes the package ID and version, GitHub repository, capabilities, and the files and entrypoints the package provides. Node definitions, datatype descriptors, and configuration descriptors may live in separate files inside the package. The build reads those files and generates the manifest expected by the existing Center. Authors do not have to hand-edit a second copy of the catalog metadata.

This sketch illustrates the proposal. The service declares its launch target, and configuration overrides the TOML template path while using the default descriptor path. Field names and defaults in this sketch are design examples.

```json
{
  "id": "vendor/camera",
  "version": "1.2.3",
  "source_url": "https://github.com/vendor/camera",
  "launch": [{"id": "camera", "owner": "eos", "target": "camera-service"}],
  "configuration": {
    "template": "config/camera.toml"
  }
}
```

| Author declares | CLI resolves and checks |
| --- | --- |
| Package ID, version, GitHub repository, and release metadata | Resolve the release URL and asset URLs from the declared repository and exact release tag when the builder can derive them. Generate asset lengths and digests from the actual output. |
| Node, datatype, graph, or resource contributions | Read only declared contribution files. If an enabled contribution omits its path, use its documented default. An explicit package-relative path takes precedence. |
| Launch roles and service dependencies | Use the declared owner, executable target, and any service dependencies. A declared target can use its default staged location. The CLI checks that the resolved entrypoint exists in the archive. |
| Package configuration | A configurable package can use the default descriptor and TOML template paths, or override them with paths relative to the package root. Deployment-specific values are supplied separately by the operator. |

The template created by `pkg new` demonstrates the default paths and provides starter configuration. Any source layout can work when the package declares how to build and stage its files. Defaults apply only to features the package declares. If an explicit path is invalid, or a declared file is missing at its default location, report that declaration and path. The CLI should neither search for an alternative file nor infer which executable to launch.

Before publication, the CLI should display the resolved package ID, version, GitHub links, contributed types, launch entries, configuration files, and archive digests from the exact built candidate. The Center should continue checking the submitted metadata and publisher authority. The current Center validates the form and consistency of GitHub URLs without fetching the repository or assets. Archive verification and managed launch replay stay with IsOS. The Center adds only approved releases to discovery.

<a id="authentication"></a>

## Publication authentication

`isos auth login` uses GitHub OAuth Device Flow, requests `user:email`, and exchanges a temporary GitHub token for Island-port access and refresh credentials. The GitHub token is not persisted. Island-port credentials are stored in the IsOS configuration directory's owner-only `auth.json`. `isos auth whoami` reads the account; `isos auth logout` revokes the refresh session and removes local credentials. Island-port decides publication eligibility. A complete developer submission approved by the catalog is reported as published. Authenticated preflight and submission use the official HTTPS origin. The client rejects HTTP redirects during sign-in, session refresh, logout, and publication. This login does not grant repository write access or replace local server Host/Origin admission.

## Failure and recovery

A failed download, digest check, archive extraction, or source build must not select a new graph or replace a healthy candidate. Fix the exact reported pin, platform, resource, owner capability, or digest mismatch rather than editing a receipt to suppress the error.

> **Tip:** Explicitly relink a changed linked tree. Apply again after changing package configuration or the selected executable.

> **Tip:** For an uncertain run or physical Stop, inspect the current run and its first ready/failure event using the first-use guide. Resolve the owner lifecycle before replacement.

Keep credentials, real hardware identities, calibration, private endpoints, captures, and field evidence out of public packages and documentation. Use generic synthetic examples and private deployment configuration. Record full qualification commands and output under ignored `data/test/<run-id>/`; published metadata contains bounded provenance and digests, not private field evidence.

Qualification arms governed Stop as soon as Run succeeds, including failures while writing replay evidence. Commands carry the exact declared Dispatcher and part identity. Each replay scope reaps only owner services it started, including pending launches; existing attached owners remain supervised by their original manager.

<a id="package-command-map"></a>

## Package command map

| Task | `isos pkg` commands |
| --- | --- |
| Find a release and inspect installations | `search`, `info`, `list` |
| Install packages and prepare a graph | `install`, `sync`, `graphs`, `install-graph` |
| Configure and check installed packages | `configure`, `config show`, `config check` |
| Maintain installations | `update`, `upgrade`, `uninstall` |
| Build, qualify, and publish a package | `new`, `build`, `check`, `release` |

Use `isos pkg --help` for commands and `isos pkg COMMAND --help` for arguments.

<details>
<summary>Full command reference and planned work</summary>

| Workflow | `isos pkg` commands | Purpose |
| --- | --- | --- |
| [Discover](#discover-and-inspect) | `search`, `info`, `list` | Query the official catalog or inspect installed named receipts. |
| [Trust sources](#discover-and-inspect) | `sources add`, `sources list`, `sources remove`, `index update`, `index import` | Manage local trust and refresh or import verified snapshots. |
| [Browse signed releases](#discover-and-inspect) | `index list`, `index search`, `index info` | Browse a verified cache offline. |
| [Inspect signed evidence](#discover-and-inspect) | `index lineage`, `index transfer`, `index origin-proof`, `index historical-proof` | Verify exact release, publisher transfer, Center handoff, or historical review evidence. |
| [Install and verify](#install-link-verify) | `install`, `verify`, `link`, `add-path` | Approve a release, verify a manifest and archive, link verified files, or register a development checkout. |
| [Manage lineage](#install-link-verify) | `identity list`, `identity verify`, `identity authority`, `identity transfer`, `identity adopt`, `identity historical-evidence`, `identity remove` | Inspect, adopt, transfer authority for, export evidence from, or remove exact UUID slots. |
| [Select packages](#doc-packages-sync-exact-graph-pins) | `sync`, `requirements`, `bind-lineage` | Prepare exact graph pins, refresh graph requirements, or save verified lineage bindings. |
| [Configure](#doc-packages-configure-and-compose) | `configure`, `config show`, `config validate`, `config check`, `config history`, `config import`, `config migrate` | Edit, inspect, validate, check, import, or migrate package configuration and inspect Check history. |
| [Compose](#doc-packages-configure-and-compose) | `node-sets`, `preview-set`, `graphs`, `install-graph` | Discover reusable nodes and full graphs, preview a node set, or import a graph. |
| [Maintain](#updates-upgrades-and-removal) | `update`, `upgrade`, `uninstall`, `remove` | Review updates, install eligible upgrades, or remove an exact named slot. `remove` is an alias. |
| [Author](#package-authoring) | `new`, `build`, `sdk`, `bindings`, `prepare-checker-runtime`, `dep add` | Scaffold and build packages, inspect or generate bindings, prepare a checker runtime, or pin a dependency. |
| [Qualify and publish](#doc-packages-qualification-and-publication) | `check`, `release` | Run isolated qualification and submit the checked archive to the official Center. |

Use `isos pkg --help` and `isos pkg COMMAND --help` for exact arguments. Related commands are `isos auth login`, `auth whoami`, and `auth logout` for [publication](#authentication), `isos profile create`, `profile list`, and `profile show` for [profile selection](#launch-profiles), and `isos graph cutover` for [changing a verified package binding][doc:packages.configure-and-compose]. After package preparation, use the [deployment commands][doc:isos.first-deployment] to validate, Apply, start, inspect, and Stop.

**Planned.** Built-in and verified package contributions are planned to share one registration and inspection path. Graph route admission will use declared capabilities. These changes affect the results available to package and graph inspection and Check. The roadmap specifies no new package subcommands for this work. Signed-index operation and the first checked publication against the official Center also remain production qualification gates.

</details>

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
  - [EOS first use](eos.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing]: <../../contributing.md>
[doc:design.isos.pkg]: <../../specs/core/isos/packages.md>
[doc:isos.first-deployment]: <../../start.md#doc-isos-first-deployment>
[doc:isos.first-use]: <../../start.md>
[doc:packages.configure-and-compose]: <packages.md#doc-packages-configure-and-compose>
[doc:packages.qualification-and-publication]: <packages.md#doc-packages-qualification-and-publication>
[doc:packages.sync-exact-graph-pins]: <packages.md#doc-packages-sync-exact-graph-pins>
[doc:packages:zh]: <../../../docs_cn/start/cli/packages_cn.md>
[doc:release]: <../../release.md>
[doc:sdk.node.namespaces]: <../../api/node/declaration.md#doc-sdk-node-namespaces>
[doc:sdk.node.requirements]: <../../api/node/saved-instances.md#doc-sdk-node-requirements>
[doc:sdk.package]: <../../api.md#doc-api-packages>
[doc:sdk.package.configuration]: <../../api/package/configuration.md>
[doc:sdk.package.package-release-contract]: <../../api/package/manifest.md#doc-sdk-package-package-release-contract>
[doc:sdk.package.qualification]: <../../api/package/qualification.md>
[doc:sdk.package.verified-package-admission]: <../../api/server/package-admission.md#doc-sdk-package-verified-package-admission>
[doc:versions]: <../../changelog.md>
[doc:versions.current-version-identities]: <../../../README.md#doc-versions-current-version-identities>
<!-- doc-links:end -->
