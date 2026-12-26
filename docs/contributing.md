# Contributing

[中文][doc:contributing:zh] | [IsOS][doc:project] > Contributing

[Shared conventions][doc:conventions]

A change starts with the interface or workflow that owns the behavior. This guide shows how to find its implementation, keep both documentation languages aligned, and verify the affected boundary before review.

See [node execution development guides][doc:develop.node-execution] to select a supported SDK and verify source and installed behavior.

## Change workflow

Find the interface in the documentation map and read its implementation in Core before changing behavior. Prepare the component environment through its first-use guide. Create a focused `fix/`, `test/`, `docs/`, or `refactor/` branch from the confirmed target. Preserve unrelated work and use separate worktrees for parallel slices.

Update a public contract, its implementation, callers, examples and both documentation languages together. Edit authored schemas and regenerate their consumers; the [contract map][doc:contracts] identifies those sources. Run the relevant checks before committing. Follow the [publication workflow][doc:conventions.change-and-release-workflow] when publishing.

<a id="documentation-ownership"></a><a id="doc-contributing-documentation-ownership"></a>

## Documentation ownership

**Start at the root README:** The repository root README is the sole top-level reading entry; English and Chinese are language versions of that entry. The documentation map in Architecture groups guides by reader task. Lead readers from concepts into operating, design, interface, SDK and CLI detail. Give every detailed page a primary reading parent, opening context and links to deeper material; explain the subject and choices before presenting overview links. Use the immediate parent in the breadcrumb and link to immediate children from the overview that introduces them. Keep cross-branch links in prose when readers need an exact contract, procedure, or troubleshooting step.

**First use of names:** Introduce each project-specific name or namespace where it first appears on a page. Give its full name, abbreviation, and role where applicable. Link the owning reference for details and explain diagram labels in the prose below the diagram.

**Mermaid layout.** Keep each block label to a brief name and put the diagram introduction and details immediately below it. Use `flowchart LR` for compact diagrams, including short flows with a few branches. Use a top-down layout for larger graphs where horizontal layout makes the relationships hard to read.

**Stable topic references:** `docs/topics.toml` centrally maintains page and topic identities, English/Chinese destinations and primary reading parents. Use references such as `[CLI guide][doc:isos.cli]` in prose; the formatter generates ordinary relative Markdown definitions in marked blocks that work on GitHub. Do not hand-edit generated blocks. Register both language targets and a parent before adding a topic, then link it from its parent overview; every primary reading path ultimately leads to the root README. When a path or section changes, edit its language destination once in the registry and regenerate references, keeping its topic ID stable. Preserve existing anchors and add stable explicit anchors where needed. Source files, assets and external URLs retain ordinary links; generated navigation and node tables retain their own generation mechanisms.

Under each title, put the language switch and a breadcrumb with one link to the immediate parent, followed by the current page name. Link to a detailed guide once in the overview that introduces it. Register a section ID when another page needs to link directly to that section. Use direct fragments for jumps within a page. Link across guides where the reader needs a next step or an owning reference, and reuse the first link when the same destination serves the same task. Fold short procedures into their owning guide when readers use them in the same workflow.

| Owner | Content |
| --- | --- |
| `architecture.md` | System boundaries, cross-core flow, implementation status, and global target |
| `start.md` and `start/` | Operator procedures for installation, configuration, deployment, and recovery |
| `api.md` | Overview of how interface domains fit together |
| `api/node/` | Shared declarations, graph instances, registration, and port connections |
| `api/type/` | Datatype identity, payload meanings and bounds, and contract sources |
| `api/package/` | Release declarations, authoring, build, and package qualification |
| `api/server/` | Wire contracts for clients and owners. IsOS owns shared manager–owner exchanges. Each owner page covers its own routes and limits. |
| `specs/node/` | Built-in node ports, settings, availability, concrete behavior, and Stop |
| `specs/core/` | Owner algorithms, runtime mechanisms, owner-specific SDKs, and direct-call libraries |
| Root roadmaps | Planned changes, sequencing, dependencies, and acceptance criteria |
| `contributing.md` | Repository workflow, verification entry points, and evidence retention |
| Owning benchmark guides | Reproducible workloads, measured results, and limits for one boundary |
| `release.md` | Product artifact qualification and publication |
| `changelog.md` | Dated product changes and version identities |

**One home:** Each feature explanation, definition, procedure and example has one owner. Higher-level pages may summarize its purpose to orient readers, then link to the detailed owner. A server contract does not explain UI rendering; a node reference links shared payload fields; a first-use guide links algorithms and authoring contracts. The root unified roadmap contains remaining work and acceptance, not a second architecture. The standalone plans may link to the owning guides. Keep them outside the topic registry and documentation formatter, and omit links to them from other guides. Link each destination once where practical. Use a second link when readers need a separate entry point to a focused section.

**Planned behavior.** Record the next agreed module change beside its current behavior and name the roadmap milestone. The PR that delivers the behavior updates that bilingual pair. Update architecture if the global implementation status changes and the roadmap if the milestone acceptance criteria are met.

**Change locality:** A feature addition or change should normally update only its owning page and Chinese mirror. Other pages change only when their own contract, operating steps or navigation changes. Keep field lists, defaults, availability and procedures at their owner; use stable links elsewhere so a local feature change does not require edits across unrelated guides. Update generated references through their source. During review, identify the changed fact and its owner, then check inbound references for copied details. If changing one default, port or supported implementation requires editing unrelated overviews, replace those copies with links; retain separate changes only where another contract or procedure actually changes.

**Node layer guides.** Introduce the layer through its node relationships. Follow data and commands from producers to consumers, explain parallel paths and owner boundaries, and link to group references for exact ports, types and limits.

**Node group references.** Keep one reference per group in `docs/specs/node/<core>/<layer>/<group>.md` and mirror it in Chinese. Start with the group name, language and source links, and a short introduction. Use Ports, Types, Limits and safety, then Links and verification. List inputs before outputs throughout. Give each port a signature line and a purpose line, using a Markdown hard break. Use matching minimal protobuf text examples and identify the wire contract. Document enforced limits, rejection and Stop, with settings and version notes after the ports. Keep existing anchors and use generated heading links for new local sections. Verify both versions against the implementation and run `ei/.venv/bin/python scripts/format.py --scope docs --check`.

**Node authoring:** Each EI, EOS and IsOS built-in node has one authoritative interface file. Add or change its declaration there, or remove that declaration to withdraw the node from discovery. Discovery derives the catalog from declarations. Keep a simple algorithm in the same file. Complex implementations can use private modules under `<node_name>/`. When changing or removing an interface, review shared contracts, callers, graphs that select the node, tests and bilingual documentation in their respective locations. Preserve contracts still used by other nodes. Keep reusable mechanisms in the owning SDK, Core, or group. Use SDK declarations, codecs, registration and lifecycle mechanisms. When a simple node needs more than two handwritten implementation files, duplicated plumbing or a Core special case, identify the missing general mechanism and improve it in a focused prerequisite change. Exclude schemas, generated outputs, documentation and required boundary tests from this design signal; do not compress unrelated code to meet a file count. Tasks cooperate through declared inputs, outputs and lifecycle contracts, with small colocated tests or contract fakes for independent development. Real-boundary delivery and Stop checks still apply. Core stays reusable; node-specific policy stays beside the node. Public interfaces and documentation follow the same ownership boundary.

**Configuration source ownership:** Operational defaults belong in typed implementations and named owner presets. Track commented operational references in `config/isos.toml` and `config/ei.toml`, including defaults, units, bounds and examples; comments never supply runtime values. `config/prompt.md` owns active prompt data; `config/eos.toml` is the single shared resource map. Do not keep a second active defaults file or require an example copy. Only intentional uncommented settings override built-ins; optional source-development overrides can use ignored `.env`. Prompt templates and resource declarations remain active authored data. Keep private paths, endpoints and credentials out of source; factory resources never link to private overlays. Build fingerprints exclude setting notes and retain implementation/data inputs. Installer tests must prove commented references work without activation and private overlays are excluded. See [configuration setup][doc:isos.first-use].

**Explicit configuration:** Declare node settings, defaults, units, limits and override sources, or link their authoritative owner dependency contract. Resolve operational configuration before execution; node code must not invent fallback endpoints, hidden environment overrides or undeclared policies. Versioned protocol/safety invariants remain distinct from configurable settings. Document non-SDK Core services consumed by a node and make their supported capability and configuration provenance inspectable, with secrets redacted. Inspection must distinguish authored values, declared defaults and owner-reported effective state. Use the [datatype registry contract][doc:sdk.node.unified-datatype-registration] for payload registration rather than introducing node-local catalogs.

**Grouping:** Group related built-ins on the owning feature page. Lead each reference with what the node does. Follow with its ports and delivery, settings and defaults, required services or resources, availability, and what Stop does to pending work. Link to [type declarations and saved instances][doc:sdk.node] for common fields. Label links by the behavior or task at the destination. Use the owner name wherever it identifies an exact type, path or hosting rule. Small settings, timing, availability and Stop notes use bold lead-ins or a table. Create a heading for a navigable subject, not for every short paragraph. Make overviews explain their subject before presenting reading paths; do not create redirect-only pages or pages that only repeat an index.

**Writing:** Follow the shared writing conventions (v2.0.3), choosing the form that fits the reader’s task. Preserve contracts, limits, availability and Stop behavior; mark unavailable work explicitly. Remove implementation diaries, copied signatures and redundant warnings.

**Translations and moves:** Keep English and Chinese paths, examples and meaning aligned. Before moving a page, find Markdown links, source/configuration literals, fixture expectations and generated markers. Rebase links in moved text, update inbound references and remove the old file after migration. Preserve asset paths. Reader-facing Markdown outside the main trees also has a sibling Chinese mirror, including examples and fixture guides. AGENTS.md is operational agent input. The docs scope checks mirror presence and heading structure across these guides. The formatter owns navigation and marked EI tables. Each EI definition with settings requires a settings block on both owning pages. Change the declaration to update generated fields and link shared limits at their owning contract.

**Packages:** Package-owned nodes stay in package documentation. Its README gives purpose, supported platform, exact release, setup and Run/Stop, declarations, migration and qualification. It links shared SDK/types instead of copying them. A direct-only library belongs in SDK; node references contain only repository-supplied graph types.

<a id="version-changes"></a><a id="doc-contributing-version-and-contract-changes"></a>

## Version and contract changes

The [changelog][doc:versions.current-version-identities] owns current independent version identities. A product version change updates workspace/EI/UI manifests, the standalone `isos-foundation` Python package and platform-wheel metadata, contract/version-support.toml, lockfiles and release metadata together. An incompatible public payload, type or ABI needs a distinct supported identity; never replace an immutable package release or migrate a graph by changing only its version string.

The foundation C ABI identity is independent: an incompatible change updates the canonical header, native exports, Python loader's accepted ABI, conformance fixtures and [foundation contract][doc:sdk.foundation] in both languages. Foundation wheels are built from the matching workspace source and contain the native library; install/runtime failures must not silently select a Python fallback.

Before choosing a new saved-graph format version, inspect the latest applicable public release's version map (`contract/version-support.toml`, or `config/version-support.toml` in older releases) and increment its graph identity. Product tags and unreleased development format numbers do not establish that baseline. Record the selected release and graph version in the changelog.

For a new package release schema, verify existing manifest digests and exact pins, reject required fields on old schemas, and exercise build, package installation and installed graph admission with the selected dependency closure. Keep the package schema version independent of product and graph versions. For checked-release dependencies, run `cargo test --locked -p isos-server --bin isos domain::packages::qualification::tests` to exercise archived transitive staging, repeated digest checks and rejection of mutable links.

Define compatibility and affected readers first, update authored contracts, then implementation, consumers, fixtures and both languages. Inspect generated diffs. Qualification and publication requirements belong to the [package contract][doc:sdk.package] and [product release guide][doc:release].

<a id="development-checks"></a><a id="doc-contributing-verify-the-changed-boundary"></a>

## Verify the changed boundary

Keep integration tests and their fixtures under root `tests/`. Exercise public APIs, CLI commands and workflows through their normal entry points. Keep small Rust tests that require private state or helpers in the owning source module under `#[cfg(test)]`.

For a capability with guided and advanced entry points, exercise the common workflow on a clean installation, then repeat the same operation through the explicit API or CLI. Compare resolved settings and diagnostics. Change one supported advanced setting and verify that opening and saving through the guided editor preserves it. For a package boundary, verify installation, draft validation and actual owner admission at their respective entry points. If the runtime path is affected, use a compatible prebuilt product and package in an isolated deployment and record Run readiness, failure handling and Stop. Document the affected contract and the exact test command and result.

For UUID package storage or selection changes, run `cargo test --locked -p isos-server --test package_index_cli`. Verify that signed Centers can supply different UUIDs under the same name and version and that separate exact selectors preserve independent receipts and configuration offline. For per-UUID Center handoff, also verify joint proof approval, restore a historical manifest after eviction, and reject a conflicting manifest and new publications from the retired authority. For proof distribution, consume the exact envelope exported by the isolated Island-port fixture and compare the proof digest and original receipt before and after approval. Confirm that a changed slot requires a fresh selection Check even when the TOML bytes match.

For signed index mirrors, run `cargo test --locked -p isos-server --bin isos mirror_refresh_and_offline_import`. The Island-port MySQL interoperability fixture serves the original signed envelope for IsOS to import. Verify that the origin remains on the installation receipt and that a modified envelope or archive is rejected. For index key rotation, use the Island-port key-rotation fixture to advance both schema streams and import the successor envelope into an IsOS home with the previous cache and an installed package. Verify that a new signed revision is required and the installed receipt and per-UUID authority remain unchanged.

For Package Center source settings, run `cargo test --locked -p isos-server --test package_index_cli package_center_sources` and `cargo test --locked -p isos-server --bin isos package_catalog::source_tests`. Exercise offline signed import and installation, source removal, re-addition, rollback rejection and concurrent writes. Check the loopback origin gate and the enabled discovery list. Run `npm --prefix ui test -- PackageDiscovery.test.tsx` for the guided add and remove workflow.

For all-source Package Center refresh, run `cargo test --locked -p isos-server --bin isos catalog_index::refresh::tests::batch_refresh` and `cargo test --locked -p isos-server --test package_index_cli package_index_batch` in a loopback-only network namespace. Verify that each source reports its outcome, failed refreshes preserve the exact verified bytes, and disabled sources stay out of the batch. Run the Package Discovery UI test to check that a failed source with a readable cache stays browsable.

For signed discovery changes, run `cargo test --locked -p isos-server --test package_index_cli signed_discovery` in a loopback-only network namespace. Compare CLI and HTTP results from the same offline signed fixture, including filtered pagination, exact release identities and verified historical names. Verify that incompatible or unreadable metadata remains visible to unfiltered discovery. Run `npm --prefix ui test -- PackageDiscovery.test.tsx` to check the guided filters and release detail.

For signed package updates, run `cargo test --locked -p isos-server --test package_index_cli signed_updates` in a loopback-only network namespace. Verify the contiguous patch candidate, same-source authority, exact profile reference, and missing or expired index behavior. Compare existing graph, profile and installed receipt bytes before and after review. Run `npm --prefix ui test -- IsosHome.package.test.tsx` to exercise preview rejection and explicit download approval.

For a package checker change, run `cargo test --locked -p island-node-sdk package_check`, `cargo test --locked -p isos-server --bin isos domain::packages::package_check`, and `ei/.venv/bin/python -m pytest -q tests/ei/ei/test_package_check_sdk.py`. Build the C++ protocol fixture with `c++ -std=c++17 -Wall -Wextra -Werror -static -I crates/eos-node-interface/include tests/rust/aether-node-sdk/package_check.cpp -o /tmp/isos-cpp-check-test` and run it. On Linux with bubblewrap, a static C++17 toolchain and CPython 3.10–3.14, run `cargo test --locked -p isos-server --test package_check_files_cli -- --ignored` in a loopback-only network namespace. It exercises native linking, Python archive installation, Check, and live selection status. Change only a file's bytes and verify that the saved TOML revision stays the same while the result becomes unchecked. Verify that changed runtime bytes prevent installation of a Python checker and that Run refuses an applied generation with changed inputs.

For checker authoring, run `cargo test --locked -p isos-server --test package_checker_authoring_cli`. In a loopback-only Linux namespace with the same tools and cached Cargo dependencies, set `ISOS_EI_TEST_PYTHON` to the absolute EI SDK interpreter and run the same target with `-- --ignored --test-threads=1`. The test builds and verifies each guided scaffold, installs its archive, removes the checkout, and checks both a passing and a rejected configuration. The guided Python test exercises the default destination and rejects a second preparation into the same directory while preserving its bytes. The explicit-path test also checks an alternate output directory. On Linux glibc, set `ISOS_TEST_CPYTHON` to a trusted local CPython 3.10–3.14 path when checking a specific installation. See the [package author workflow][doc:sdk.package.scaffolds] for the CLI steps.

For kit import, verify checksum and unsafe entry rejection and preservation of an existing destination. Import a kit prepared with the target interpreter on a path with no Python, compare its runtime files, and check accepted and rejected settings from the installed package after removing the kit and checkout. An otherwise valid kit with a foreign interpreter architecture must fail during import.

For reviewed historical adoption, use Island-port’s historical release interoperability fixture. Check a forged proof, changed archive and stale approval, then verify that an approved adoption preserves both the old named receipt and the exact archive. Copy the saved configuration and bind the graph. Remove Center configuration and its cache before verifying the installed UUID and running Sync.

For successor recovery, run the Island-port handoff fixture with two independent isolated databases. Test omitted or altered review commitments and reject modified archive metadata on import. After transferring the UUID and restoring an evicted archive through the successor, verify the original graph and named receipt bytes, then remove the Center configuration and complete Sync.

For signed dependency changes, rerun the native MuJoCo qualification test in a loopback-only Linux network namespace with the matching production owner artifacts. Set `ISOS_TEST_NATIVE_QUALIFICATION_FIXTURE` to a fixture containing a native-only schema `0.2.4` MuJoCo `0.2.8` release template and its archive under `data/`, plus `graph.nodes.json` and `package.toml` at the fixture root. Name the template `data/release-template.json`. The test requires managed Stop and reaches a local GitHub preflight stub after removing the original store and index. It rejects an edited staged receipt before preflight.

```sh
cargo test --locked -p isos-server --test package_index_cli -- \
  --ignored alias_qualification::qualifies_historical_dependencies_and_replays_checked_release_offline
```

To check the full product-mode process boundary with the built-in mock graph, first prepare matching IsOS, EOS and EI builds. Run `python tests/rust/isos/mock_product_lifecycle.py --evidence data/test/mock-product` from the repository root. It uses a disposable home and private owner sockets, checks and applies the graph, waits for the running state, and requires a confirmed Stop. Pass `--bin-dir`, `--ei-bin-dir`, `--ei-python` and `--ei-defaults-dir` to select prepared product artifacts.

For a release bundle, run the same lifecycle with `--product-prefix PREFIX` after reinstalling the exact archive in a fresh prefix. The installed launcher selects its own owners and configuration. Keep the installed release identity, doctor result, exact Run receipt and matching Stop evidence together.

Add `--external-ei-package` with `--product-prefix PREFIX` to use the installed CLI and bundled EI SDK to prepare a Python checker runtime and build the echo fixture. Use a trusted local CPython 3.10–3.14 and a working Linux Bubblewrap installation. Remove the authoring source and install the exact archive with an approved offline plan. The checker must accept the shipped settings, reject a schema-valid draft and accept the exact saved graph selection. The installed owner must return a typed result, reject invalid and stale requests, and confirm Stop with the package worker gone. Keep the fixture archive, manifest, receipt, Check results and probe results with the Run evidence.

The installed SDK qualification invokes `installed_offline_sdk.py` with the checkout hidden, only loopback available, a fresh Cargo home, and the real toolchain Cargo binary. Keep the installed SDK identity, canonical descriptor and language checks with the approved archive installation evidence. The fixture builds a default Rust scaffold, checks the complete official datatype index and exercises canonical records and object maps through Rust, Python and C++.

Use the [candidate workflow][doc:release] to gather installed-bundle evidence on hosted x86_64 and aarch64 runners. Select the candidate ref and enter its full SHA. Qualification runs with the checkout hidden and only loopback available. The evidence records the installed commit and architecture, network interfaces and Python version.

**Score a fixed workload.** Use `python scripts/task_cost_report.py TRIALS.json --workload WORKLOAD.json` to compare scored trials with a workload fixed before the run. Both files and their source artifacts stay local. Record the candidate archive SHA-256 and preserve the independent scorer implementation and its measurement evidence with the report.

The `isos.task-workload@v1` file declares `scope` (`simulation` or `physical`), `scorer` (`id` and `version`), the `product_version` and `manager_sha256`, and `cases`. Each case pins a unique profile and scene pair with `id`, `profile`, `scene`, the exact `graph_revision`, the owner receipt’s `package_inventory`, planned `trial_ids`, and `minimum_successes`. Package inventory pins the name, version, receipt SHA-256 and UUID when present. Use a separate workload for each environment scope.

The `isos.task-trials@v1` file contains the SHA-256 of the exact workload file in `workload_sha256`, one `currency`, declared `cost_categories` and `trials`. Embed the original `running` status, `owner_run` receipt and `stop` result in each trial, plus its `id`, `score`, `interventions` and `cost`. The independent score includes the frozen `scorer`, matching `run_id` and measured `outcome`. It comes from the workload’s evaluator and its observation evidence. A Stop receipt establishes settlement. The report preserves the evaluator’s result separately and treats unconfirmed Stop as an uncertain trial.

The report returns `pass` or `fail` against the case thresholds after all planned trials are present. Missing trials produce an `incomplete` gate. Use `--require-pass` to reject failing or incomplete gates in automation while retaining the JSON report. A repeated run or a mismatched artifact rejects the input. Absent prices remain unknown and suppress cost per success. For integration testing, the installed mock lifecycle with `--observe-mock` captures the matching status, owner receipt, Stop and one real EOS mock observation. The static sample qualifies evidence collection. Each real task workload needs its own independent scoring procedure.

For a task benchmark, use `python scripts/task_cost_report.py <evidence.json>` to summarize a fixed trial set. The JSON input contains one `currency`, `cost_categories`, and `trials`. Each trial has a unique `id`, independently scored `outcome` (`success`, `failure`, or `uncertain`), `interventions` count and a `cost` map of category to decimal string. Record measured zero explicitly. A missing value is unknown and suppresses the overall cost per success. Costs on failed and uncertain trials count toward the total. Keep the workload versions, input evidence and report together. The report consumes recorded evidence from the operator.

Run focused checks first, then broader checks justified by the changed behavior. Save exact commands, selected source/binary/package identities, environment and complete output under ignored `data/test/<run-id>/`. Record a concise outcome in the owning guide or review description. Record only the boundary outcome, material limits and a reproducible command. Keep full logs, temporary suite counts and source/asset hashes in ignored evidence. Use “debug” for actual logging levels or commands, not as a label for ordinary operation; describe checks by what they establish. Distinguish existing failures, unrun gates and new regressions; a past passing count is not qualification of the current source.

Use `scripts/format.py` from the repository root to format Python, Rust, UI and JavaScript, C/C++, CMake, and documentation with each area's configured tools. The full run needs the prepared EI environment, Rust toolchain, UI development dependencies from `npm ci --prefix ui`, `clang-format` and `cmake-format` (from `cmakelang`). Add `--check` to verify formatting and generated documentation without rewriting files. For a smaller change, select `--scope docs`, `ei`, `rust`, `python`, `ui` or `native`. File lists for separately selected Python, web and native sources come from the Git index. Stage new files in those areas before formatting. Reviewed contract files and the EI copy of the published native ABI header retain their exact bytes.

```sh
ei/.venv/bin/python scripts/format.py
ei/.venv/bin/python scripts/format.py --check
ei/.venv/bin/python scripts/format.py --scope docs --check
```

Run verification with `scripts/check.py` from the repository root. Repeat the scope flag to combine checks; omit it to run all scopes. Preview commands with --list. Add --format to format selected docs, EI or Rust files before checking.

```sh
python3 scripts/check.py --scope docs
python3 scripts/check.py --scope ei --scope ui
python3 scripts/check.py --scope rust
python3 scripts/check.py --suite camera-control
python3 scripts/check.py --scope docs --format
python3 scripts/check.py --scope all --list
```

**System 2 verification.** Run `python3 scripts/check.py --suite robot-motion` to check the demo DAG, model fan-out, Mission history, one-shot command execution and Stop with simulated responses. The test does not launch MuJoCo.

After building the local Web UI, IsOS and EOS binaries, run the first-deployment replay from the repository root. It opens the default workbench twice with a test browser launcher, checks the served page and verifies that both owners stay offline. A separate temporary home exercises stale revisions, detached mock deployment startup, duplicate start and Stop receipts. The manager-only launch, browser URL, explicit owner launches and mock deployment checks passed on this branch. See `data/test/isos-server-launch/` for local evidence.

```sh
ei/.venv/bin/python tests/rust/isos/first_deployment.py
```

| Scope | Coverage |
| --- | --- |
| docs | Markdown formatting, heading/fence/table structure, generated references, bilingual mirrors, JSON examples, links and documentation fixtures |
| contracts | Catalog, transport contracts, EOS schemas, EI bindings, northbound schemas, OpenAPI and UI bindings |
| ei | Formatting, Ruff, Pyright, import rules and the EI suite |
| rust | Formatting, strict Clippy, workspace build and serial owner-aware suites |
| ui | UI suite, type checking, both browser bundles and TUI build |
| installer | Product installer checks |

Use --suite model-monitor, --suite camera-control or --suite robot-motion for focused boundaries. These source checks do not start a live deployment or qualify real-browser interaction, hardware or a package release. Specialized fault probes, benchmarks and package qualification retain their owning commands.

The camera-control suite runs the graph-composition tests, the UI suite, and the camera route and Stop test in the EOS owner library. Verify this selection with `python3 scripts/check.py --suite camera-control --list`.

The runner selects the prepared EI interpreter; EI_PYTHON overrides it. Install dependencies before running. Commands, working directories, exit statuses and complete output go into a new ignored data/test directory; --output selects another new directory and existing evidence is never overwritten. The runner stops at the first failure. The Rust scope delegates to the existing workspace runner, which builds owner executables, honors CARGO_TARGET_DIR and selects development owners; its detailed logs remain in the directory printed in that scope's output. Checks may build outputs and tool caches; formatting changes source only with --format.

The Rust scope builds owner executables before catalog checks. Prepare EI's environment as described in [EI first use][doc:ei.first-use] before running its catalog probe. A missing `aether-profile` or EI launcher is a setup failure; preserve that output and rerun after correcting the binary selection.

Run generators without `--check` only when updating their authored inputs. The EOS binding generator stages a complete package and swaps it only after protoc succeeds. Inspect the resulting diff and distribution contents; private programs and test fixtures must not enter a public wheel or product archive accidentally.

Runtime work needs success, malformed/rejected input, dependency failure, duplicate/stale identity, cancellation and Stop at the actual owner boundary as applicable. Mock tests cannot establish real controller latency or physical Stop proof. EOS work should exercise durable reservation, uncertain results, reserved Stop capacity and worker reap; EI work should exercise complete discovery, evidence bounds and operation reconciliation; clients should reconcile run changes and retain command uncertainty. A local counter or log message cannot replace owner health or terminal evidence.

<a id="doc-contributing-evidence-retention"></a>

**Evidence retention.** Save complete verification output under ignored `data/test/<run-id>/` during investigation and review. Before retiring raw results, record the source identity, reproducible commands, workload, outcome, and limits in the owning guide. Keep evidence needed for unresolved failures or active reviews. Cleanup may remove obsolete runs and rebuildable caches. Preserve saved graphs, private configuration, package state, owner memory, deliberate backups, and files in use by a running owner.

**Configuration acceptance:** Run `ei/.venv/bin/python -m pytest -q tests/ei/ei/test_standard_config.py tests/ei/ei/test_backends_config.py tests/test_product_release.py tests/rust/isos/test_product_installer.py tests/test_rust_build_cache.py tests/test_public_snapshot_policy.py`, then `cargo test -p isos-server app::config::tests`, `cargo test -p isos-server app::isosui::tests` and `cargo test -p isos-server app::cli::product::tests`. Verify combined defaults preserve effective values, partial overrides inherit defaults, malformed sources reject, explicit overrides retain precedence, and configuration initializes directly under the selected data root, and poisoned private files never enter bundles.

**Datatype registry acceptance:** Run `cargo test --locked -p island-node-sdk -p eos-node-interface -p eos-profile -p isos-builtin-nodes -p eos-builtin-nodes`, `cargo test --locked -p isos-server --test edge_admission`, and `ei/.venv/bin/python -m pytest -q tests/ei/ei/test_datatype_registry.py tests/ei/ei/test_sdk_definition.py tests/ei/ei/test_sdk_export.py tests/ei/ei/test_node_registry.py tests/ei/ei/test_node_payload_contracts.py`. Both SDKs consume the same conformance fixture; the suites cover canonical compatibility, contribution conflicts, descriptor completeness, payload rejection and owner semantics. The node-debug acceptance below also checks the selected datatype descriptor and provenance at the real server boundary. Save logs under ignored `data/test/<run-id>/`.

Run the [package binding check][doc:sdk.package.generated-payload-bindings] when changing the generator or any consuming SDK. It builds the generated Rust and C++ code, loads the Python binding, and compares descriptor identity, scalar compatibility, nested validation and artifact hashes. Cover missing, null and concrete values for nullable fields, including nested fields and array items. Compare known and unknown string choices and verify older generated string bindings against their original lock format. Verify that unsupported unions are rejected.

**Graph requirements and profiles:** With an isolated `XDG_DATA_HOME`, create two profiles from graphs pinning different versions of the same test package, install each graph, and inspect each selected catalog. Verify conflicting versions in one graph are rejected, incompatible IsOS ranges fail before downloads, hand-edited summaries refresh only through `pkg requirements`, and save/migration preserves topology and authored version ranges. Exercise uninstall rejection for profile selections, applied snapshots and active runs, then successful removal of an unreferenced release. Record the exact commands, versions and complete outputs under `data/test/<run-id>/`; these local checks do not qualify a package publication.

**Reviewed uninstall:** Use an isolated store to install a named release and a UUID release with the same name and version. Preview both and verify that approval cannot cross slots. Change the verified receipt or add a reference before confirmation and check that the release stays installed. Remove an unreferenced release and verify that the other slot and UUID authority are preserved.

**Package Check history** uses the same deployment and installed slot in the CLI and Web. Exercise an offline Check before starting the manager, then run successful and rejected checks through the loopback API. Compare the CLI and API history and verify the other slot remains separate. Check redacted output with a fixture token and local file path.

For checker failure coverage, run the checker integration tests in a loopback-only network namespace. Exercise an invalid or oversized reply, an unsuccessful exit and the wall deadline. Compare the stable Check, history and Apply diagnostics. Verify that failure leaves the prior applied generation active and that subprocess stderr is absent from the response.

For EI worker publication, qualify a clean scaffold in a loopback-only namespace with prepared EI and Mock EOS owners. Exercise valid, invalid and stale input through the selected EI session and confirm Stop. Change a sealed probe or replay file and check that release rejects it before preflight. Use a local release stub to verify the recheck without making a GitHub release.

For EOS software publication, use the Mock graph and the native package’s admitted software debug input. Verify that the EOS owner emits the expected typed result, rejects invalid and stale input, and confirms Stop. Compare checked release replay against the exact archived probe and sealed owner evidence.

For IsOS endpoint publication, run `cargo test --locked -p isos-server --test package_authoring_cli -- --ignored isos_endpoint_qualification` with the same isolated owner and toolchain setup. Verify typed service result, successful action, confirmed cancellation, stale request rejection and confirmed Stop. Check that uncovered or unadmitted endpoints block qualification and that altered endpoint attestation blocks release before local preflight.

For mixed software publication, run `cargo test --locked -p isos-server --test package_mixed_qualification_cli -- --ignored --nocapture` in a loopback-only namespace with the matching EI and EOS owners, the EI Python interpreter and a C++17 toolchain. Use a cached Rust toolchain for the three-owner fixture. Exercise shared and separate graphs and verify that every declared owner’s evidence is required. Use the local release stub to verify the recheck.

For mixed hardware and software publication, use the two-service variant of the offline native fixture in a loopback-only Linux namespace with prepared EI runtime and SDK interpreter. Run `cargo test --locked -p isos-server --test package_index_cli -- --ignored mixed_native_services_and_python_worker_qualify_offline`. The test creates a separate Mock software graph and builds its EI worker into the same archive. Use the filter `shared_native_services_and_python_worker_qualify_offline` to exercise both owners on one graph and compare one Run receipt, simultaneous readiness, and one confirmed Stop. Verify exact service preset devices and owner results, service dependencies, separate graph configuration scopes, and confirmed Stop. Remove either graph role or change the recorded composition evidence and confirm publication qualification fails before GitHub preflight. With the same native fixture, run `cargo test --locked -p isos-server --test package_index_cli -- --ignored routed_native_camera_pool_qualifies_offline` using a C++17 toolchain with libcrypto. Verify two exact camera frame matches at the native callback, stale and stopped request fencing, and rejection of modified route evidence during checked release.

For the EOS Mock arm status route, use prepared EOS and EI owners and a C++17 toolchain. In a loopback-only Linux namespace, run `cargo test --locked -p isos-server --test package_cpp_authoring_cli -- --ignored routed_mock_arm_status_pool_qualifies_offline`. Verify two exact observations from the shipped Mock arm at the native callback, with advancing origin and pool cursors, stale and stopped request rejection, and confirmed Stop. The fixture uses the built-in Mock graph and also checks rejection of a wrong producer, a `latest` binding and changed replay evidence.

For the service-backed joint status route, use the same two-service simulator fixture and run `cargo test --locked -p isos-server --test package_index_cli -- --ignored routed_native_joint_pool_qualifies_offline`. Compare the typed joint observation at the callback with the owner-retained sample, including its embedded clock and source time. Confirm fresh Check and checked-release Run identities and their confirmed Stop evidence. Keep the producer on the exact selected service preset and verify rejection of a substituted source or nonadvancing selection.

To exercise the downloaded archive before draft promotion, use the matching route fixture and product owners in a loopback-only namespace with `lo` up. The helper uses Python 3, OpenSSL and `ip`. Build the test manager with native TLS roots so its release command can use the temporary fixture CA. The TLS endpoint serves exact catalog lookup, publication preflight and submission. Verify that preflight sends the exact manifest and retries once after refreshing expired synthetic credentials. The GitHub fixture reuses a draft with exact assets, then changes only the final downloaded archive in the rejection case. The valid release must record a distinct downloaded Run and confirmed Stop before the fixture promotes the draft. The CLI then submits the same manifest and reports catalog approval for the developer submission.

```sh
# Set FIXTURE_RELEASE_PATH to the catalog lookup path for the exact release in the offline fixture manifest.
# Path form: /api/packages/v2/packages/<id>/releases/<version>
bash tests/rust/isos/support/with_checked_release_catalog.sh \
  data/test/downloaded-release \
  "$FIXTURE_RELEASE_PATH" \
  cargo test --offline --locked -p isos-server --features reqwest/rustls-tls-native-roots \
  --test package_index_cli -- --ignored downloaded_routed_native_camera_pool_release_replays_offline
```

For the service-backed joint status fixture, use the same catalog path and replace the test filter with `downloaded_routed_native_joint_pool_release_replays_offline`.

For the Mock arm status fixture, pass `/api/packages/v2/packages/test/counter/releases/0.2.1` as the lookup path. Use `--test package_cpp_authoring_cli -- --ignored downloaded_routed_mock_arm_status_pool_release_replays_offline` with the same TLS feature. Verify the refused and unavailable preflight cases stop before any GitHub write.

The temporary CA is scoped to the release subprocess. Production builds use the standard trust configuration. In the same namespace, run `cargo test --locked -p isos-server --bin isos app::auth::tests` to verify that credential requests stop at HTTP 307 and 308 replies.

For an offline client test against the real Package Center, run `python3 tests/rust/isos/support/catalog_publication_interop.py prepare FIXTURE ISOS_BINARY` in a loopback-only namespace. Use the generated `bundle/release.json` as `ISLAND_PORT_TEST_PUBLICATION_MANIFEST` for the Island-port submission acceptance test. Set `ISLAND_PORT_TEST_PUBLICATION_EXPORT` to a disposable directory. Run the same helper with `consume FIXTURE ISOS_BINARY --port-export EXPORT` to verify signed discovery, rejection of changed archive bytes and exact UUID installation.

For runtime service dependencies, use an isolated owner projection and verified package with two private socket services. Confirm provider health before dependent spawn and reverse Stop. Exercise a failed dependent and a missing or differently scoped provider. Verify failure preserves the prior generated selection and cleans up started children.

For Check reuse, compare a checker-generated nonce from overlapping CLI and HTTP requests in the same verified scope. Confirm that a later retry after rejection gets a new nonce. Reformat a passing TOML configuration, save and Apply again with the same result. Change a declared input file’s bytes and confirm that the previous check becomes unchecked.

**Source packages and dependency plans:** Run `cargo test -p isos-server domain::packages`, `cargo test -p isos-server --test package_profiles_cli`, and `ei/.venv/bin/python -m pytest -q tests/ei/ei/test_node_registry.py`. These checks cover current-disk source builds without Git, consent before dependency acquisition, complete profile selections, archive bounds, failed-build preservation and graph import without overwriting edits. Use a freshly built EOS profile binary for the wider manager suite: `cargo build -p eos-runtime --bin aether-profile`, then `ISOS_AETHER_BIN_DIR="$PWD/target/debug" cargo test -p isos-server`. These checks do not qualify a published release or physical hardware.

The package profile CLI suite exercises a copied UUID under the original and a different ID, an explicit checkout move, stale move consent, and a registered checkout returning a different UUID during Sync. The manager package suite also injects a source-binding write failure after promotion and checks that the existing verified receipt and checkout survive.

**Graph package verification:** `cargo test -p isos-server --test graph_requirements_cli --test package_profiles_cli` passed for portable requirements, isolated selections, exact-version removal, and legacy-home protection. A fresh profile also passed exact-revision Apply, automatic `run --no-ui`, and confirmed deployment Stop through real EI and EOS mock owners. Incompatible product ranges and stale Apply revisions were rejected. These checks establish the mock runtime boundary; retain full commands and owner receipts in ignored `data/test/graph-package-profiles/`.

**Demo migration acceptance:** Run `ISOS_AETHER_BIN_DIR="$PWD/target/debug" ISOS_EI_BIN_DIR="$PWD/ei/bin" cargo test --locked -p isos-server --bin isos -- --test-threads=1` and `ei/.venv/bin/python tests/test_robot_graph.py` after building the current owners. These checks compare CLI and API drafts to the canonical demo node map, preserve existing saved files and verify layout coverage, camera paths and graph composition. For package admission, use an isolated home with the current verified simulator candidate, then validate and Apply the exact initialized graph revision through the [first-use workflow][doc:isos.first-deployment]. This admission check does not start the simulator or model service and does not qualify physical execution. EOS profile tests cover fractional camera rates and declared numeric bounds. Retain complete output in ignored `data/test/<run-id>/`.

**Demo disk-loading acceptance:** Run `cargo test --locked -p isos-server domain::graph::starter::tests`, `cargo test --locked -p isos-server app::server::routes::graph_pool::tests`, and `cd ui && npm test -- ../tests/ui/components/isos/graph/NodeGraphManager.selected-catalog.test.tsx`. These unit and mocked-client checks passed for disk graph/settings and position/mirror reloads, exact-revision saves to `demo`, stale-write rejection, missing files and Git conflict markers without replacing the source files. They do not start hardware. Retain full logs under ignored `data/test/<run-id>/`.

**Node-debug acceptance:** Build the current owner executables with `cargo build --locked -p island-foundation -p isos-server -p eos-runtime`, then run `ei/.venv/bin/python tests/rust/isos/node_debug_cli.py`. This isolated real-server/mock-runtime check verifies EI typed publication and passive echo, EOS observation echo, invalid payload/port/allowlist rejection, stale run and saved revision rejection, Ctrl-C detachment and Stop. The owner unit suites additionally cover EOS normal worker delivery, worker failure and overwritten EI samples. Run `cargo test --locked -p eos-owner --lib` and `ei/.venv/bin/python -m pytest -q tests/ei/ei/test_node_debug.py`. These checks passed for this delivery; they qualify this mock/runtime boundary, not hardware or a published package. Set `ISOS_DEBUG_EVIDENCE` to an ignored absolute directory to retain the integration home and logs.

**Server connection acceptance:** The same real-server smoke also exercises wrapped graph inputs through button → EI → EOS mock arm, terminal results, duplicate-event deduplication, manager restart with retained owner identity, and status/Stop while incomplete clients occupy each control socket. Run `cargo test --locked -p island-foundation`, `cargo test --locked -p eos-owner --lib`, and `cargo test --locked -p eos-server` for framing, bounded backlogs, slow peers, complete-request queues and shutdown regressions. After building current owner binaries, run `ISOS_AETHER_PROFILE_BIN="$PWD/target/debug/aether-profile" ei/.venv/bin/python -m pytest -q tests/ei/ei/test_cpu_bridge_owner.py tests/ei/ei/test_owner_transport.py tests/ei/ei/test_owner_bridge.py tests/ei/ei/test_owner_service.py tests/ei/ei/test_eos_link.py`. The explicit binary selection makes a missing real-owner executable fail rather than skip. These checks cover inline/shared-memory exchange, concurrent channel reuse, rejection without replay, Stop cancellation and reopening discovery; they do not qualify physical hardware latency. Keep complete logs in `data/test/<run-id>/`.

**Demo startup recovery acceptance:** Run the following mock/boundary checks for saved graph and revision retention with missing packages, on-demand owner startup, EOS source slots with tampered-library rejection, and UI recovery without lifecycle replay. Development checks must explicitly select current debug owners. An isolated HTTP smoke verified availability with a missing package and catalog recovery after restoring verified package bytes without a restart. The live source demo passed Apply, RoboCasa/EOS/EI readiness, passive observations, live camera delivery and confirmed Stop; this does not qualify physical hardware or model task success. Complete commands and receipts are retained under ignored `data/test/demo-open-launch-20261127/`.

```sh
ISOS_AETHER_BIN_DIR="$PWD/target/debug" ISOS_EI_BIN_DIR="$PWD/ei/bin" \
  cargo test --locked -p isos-server --bin isos -- --test-threads=1
cargo test --locked -p eos-profile
(cd ui && npm test && npm run typecheck && npm run build:local && npm run build:tui)
```

**Proto capability verification:** Build and check the [typed posture example][doc:sdk.node.protobuf] in an ignored output directory. The following mock/contract checks exercise typed generation, immutable identity, Apply binding rejection, Context/Bridge completion evidence and the existing owner/Dispatcher path; they do not qualify a physical driver.

```sh
ei/.venv/bin/python -m pytest -q \
  tests/ei/ei/test_proto_capabilities.py tests/ei/ei/test_system2.py \
  tests/ei/ei/test_bridge_execute.py tests/ei/ei/test_mission_history.py
cargo test -p island-node-sdk -p eos-profile
cargo test -p eos-owner --lib profile::owner
cargo test -p eos-runtime --test dispatcher_worker
cargo test -p eos-runtime --test proto_capability
cargo test -p isos-server protobuf_capabilities_require_the_selected_owner_feature
```

**Flat configuration Apply acceptance.** After building the current owners and preparing EI, run `ei/.venv/bin/python tests/rust/isos/flat_config_preflight_cli.py`. The isolated Mock graph check uses real owner adapters. It confirms the exact-revision Apply only captures EI-owned defaults and keeps the same generation after an unrelated UI configuration edit. For failure and recovery cases, run `cargo test --locked -p isos-server --bin isos domain::graph::generated::tests`.

## Verification fixtures

- [R03 IsOS control-grant handoff cases][doc:crates.isos.tests.fixtures.control-grants]
- [R06 IsOS dependent stop cases][doc:crates.isos.tests.fixtures.dependent-stop]
- [R04 selected EOS skill events — design fixtures][doc:crates.isos.tests.fixtures.r04-skill-events]
- [IsOS skill selection cases][doc:crates.isos.tests.fixtures.skill-selection]
- [EI node benchmarks][doc:ei.tests.benchmarks]
- [Edge contract fixtures][doc:tests.fixtures.edge-contract]
- [EI HTTP inference replay][doc:tests.fixtures.ei-model-inference]
- [EOS Vision provenance Q01 cases][doc:tests.fixtures.q01-vision-provenance]
- [R02 gRPC gateway cases][doc:tests.fixtures.r02-grpc-gateway]
- [R03 admission fixture][doc:tests.fixtures.r03-admission-revision]

<!-- doc-links:start -->
[doc:contracts]: <api/type/descriptors.md#doc-contract-sources>
[doc:contributing:zh]: <../docs_cn/contributing_cn.md>
[doc:conventions]: <conventions.v2.0.3.md>
[doc:conventions.change-and-release-workflow]: <conventions.v2.0.3.md#doc-conventions-change-and-release-workflow>
[doc:crates.isos.tests.fixtures.control-grants]: <../tests/rust/isos/fixtures/control_grants/README.md>
[doc:crates.isos.tests.fixtures.dependent-stop]: <../tests/rust/isos/fixtures/dependent_stop/README.md>
[doc:crates.isos.tests.fixtures.r04-skill-events]: <../tests/rust/isos/fixtures/r04_skill_events/README.md>
[doc:crates.isos.tests.fixtures.skill-selection]: <../tests/rust/isos/fixtures/skill_selection/README.md>
[doc:develop.node-execution]: <develop/node-execution.md>
[doc:ei.first-use]: <start/ei.md>
[doc:ei.tests.benchmarks]: <../tests/ei/benchmarks/README.md>
[doc:isos.first-deployment]: <start.md#doc-isos-first-deployment>
[doc:isos.first-use]: <start.md>
[doc:project]: <../README.md>
[doc:release]: <release.md>
[doc:sdk.foundation]: <api/node/foundation.md>
[doc:sdk.node]: <api.md#doc-api-nodes>
[doc:sdk.node.protobuf]: <api/node/protobuf.md>
[doc:sdk.node.unified-datatype-registration]: <api/type/descriptors.md#doc-sdk-node-unified-datatype-registration>
[doc:sdk.package]: <api.md#doc-api-packages>
[doc:sdk.package.generated-payload-bindings]: <api/package/bindings.md#doc-sdk-package-generated-payload-bindings>
[doc:sdk.package.scaffolds]: <api/package/scaffolds.md>
[doc:tests.fixtures.edge-contract]: <../tests/fixtures/edge_contract/README.md>
[doc:tests.fixtures.ei-model-inference]: <../tests/fixtures/ei_model_inference/README.md>
[doc:tests.fixtures.q01-vision-provenance]: <../tests/fixtures/q01_vision_provenance/README.md>
[doc:tests.fixtures.r02-grpc-gateway]: <../tests/fixtures/r02_grpc_gateway/README.md>
[doc:tests.fixtures.r03-admission-revision]: <../tests/fixtures/r03_admission_revision/README.md>
[doc:versions.current-version-identities]: <../README.md#doc-versions-current-version-identities>
<!-- doc-links:end -->
