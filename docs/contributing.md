# Contributing

[Documentation][doc:docs] · [Shared conventions][doc:conventions] · [中文][doc:contributing:zh]

## Change workflow

Find the public owner in the documentation map and the implementation in Core before changing behavior. Use a focused fix/, test/, docs/ or refactor/ branch from the confirmed target. Keep unrelated work intact and use separate worktrees for parallel slices. Prepare the component environment through its first-use guide.

Update a public contract, its implementation, callers, examples and both documentation languages together. Edit authored schemas and regenerate their consumers; the [contract map][doc:contracts] identifies those sources. Run the relevant checks before committing. Follow the [publication workflow][doc:conventions.change-and-release-workflow] when publishing.

<a id="documentation-ownership"></a><a id="doc-contributing-documentation-ownership"></a>

## Documentation ownership

**Start at the root README:** The repository root README is the sole top-level reading entry; English and Chinese are language versions of that entry. The documentation README is a subordinate detailed map, not another starting point. Lead readers from concepts into operating, design, interface, SDK and CLI detail. Give every detailed page a primary reading parent, opening context and links to deeper material; explain the subject and choices before presenting overview links. Put generated folder navigation after reading guidance. Related reading, troubleshooting shortcuts and direct reference access may cross the hierarchy.

**Stable topic references:** `docs/topics.toml` centrally maintains page and topic identities, English/Chinese destinations and primary reading parents. Use references such as `[CLI guide][doc:isos.cli]` in prose; the formatter generates ordinary relative Markdown definitions in marked blocks that work on GitHub. Do not hand-edit generated blocks. Register both language targets and a parent before adding a topic, then link it from its parent overview; every primary reading path ultimately leads to the root README. When a path or section changes, edit its language destination once in the registry and regenerate references, keeping its topic ID stable. Preserve existing anchors and add stable explicit anchors where needed. Source files, assets and external URLs retain ordinary links; generated navigation and node tables retain their own generation mechanisms.

| Owner | Content |
| --- | --- |
| architecture.md | Whole-system responsibilities and cross-core dataflow |
| start/{isos,ei,eos}.md | Installation, configuration, operation and recovery |
| package.md | Package-manager operations |
| api/sdk/ | Authoring, registration, worker/ABI protocols and compatibility |
| api/server/ | Requests, responses, admission, errors and connection lifecycle |
| api/type/ | Reusable payload fields, validation, units and examples |
| node/ | Concrete built-in availability, ports, settings and specific behavior |
| core/ | Algorithms, state, concurrency, storage and implementation limits |
| contributing.md | Repository workflow and verification entry points |
| changelog.md | Repository history and current version identities |

**One home:** Each feature explanation, definition, procedure and example has one owner. Higher-level pages may summarize its purpose to orient readers, then link to the detailed owner. A server contract does not explain UI rendering; a node reference links shared payload fields; a first-use guide links algorithms and authoring contracts.

**Change locality:** A feature addition or change should normally update only its owning page and Chinese mirror. Other pages change only when their own contract, operating steps or navigation changes. Keep field lists, defaults, availability and procedures at their owner; use stable links elsewhere so a local feature change does not require edits across unrelated guides. Update generated references through their source. During review, identify the changed fact and its owner, then check inbound references for copied details. If changing one default, port or supported implementation requires editing unrelated overviews, replace those copies with links; retain separate changes only where another contract or procedure actually changes.

**Node authoring:** Ordinary node work should stay in its declaration/implementation file and, when needed, one adjacent helper. Use SDK declarations, codecs, registration and lifecycle mechanisms. When a simple node needs more than two handwritten implementation files, duplicated plumbing or a Core special case, identify the missing general mechanism and improve it in a focused prerequisite change. Exclude schemas, generated outputs, documentation and required boundary tests from this design signal; do not compress unrelated code to meet a file count. Tasks cooperate through declared inputs, outputs and lifecycle contracts, with small colocated tests or contract fakes for independent development. Real-boundary delivery and Stop checks still apply. Core stays reusable; node-specific policy stays beside the node. Public interfaces and documentation follow the same ownership boundary.

**Configuration source ownership:** Operational defaults belong in typed implementations and named owner presets. Track commented operational references in `config/isos.toml` and `config/ei.toml`, including defaults, units, bounds and examples; comments never supply runtime values. `config/prompt.toml` owns active prompt data; `config/eos.toml` is the single shared resource map. Do not keep a second active defaults file or require an example copy. Only intentional uncommented settings override built-ins; source-development differences belong in ignored `.env`. Prompt templates and resource declarations remain active authored data. Keep private paths, endpoints and credentials out of source; factory resources never link to private overlays. Build fingerprints exclude setting notes and retain implementation/data inputs. Installer tests must prove commented references work without activation and private overlays are excluded. See [configuration setup][doc:isos.first-use].

**Explicit configuration:** Declare node settings, defaults, units, limits and override sources, or link their authoritative owner dependency contract. Resolve operational configuration before execution; node code must not invent fallback endpoints, hidden environment overrides or undeclared policies. Versioned protocol/safety invariants remain distinct from configurable settings. Document non-SDK Core services consumed by a node and make their supported capability and configuration provenance inspectable, with secrets redacted. Inspection must distinguish authored values, declared defaults and owner-reported effective state. Use the [datatype registry contract][doc:sdk.node.unified-datatype-registration] for payload registration rather than introducing node-local catalogs.

**Grouping:** Related built-ins may share a layer or feature page, with one concise declaration per concrete type. Small settings, timing, availability and Stop notes use bold lead-ins or a table. Create a heading for a navigable subject, not for every short paragraph. Make overviews explain their subject before presenting reading paths; do not create redirect-only pages or pages that only repeat an index.

**Writing:** Follow the [shared writing conventions][doc:conventions.documentation-structure-and-writing] (v2.0.1), choosing the form that fits the reader’s task. Preserve contracts, limits, availability and Stop behavior; mark unavailable work explicitly. Remove implementation diaries, copied signatures and redundant warnings.

**Translations and moves:** Keep English and Chinese paths, examples and meaning aligned. Before moving a page, find Markdown links, source/configuration literals, fixture expectations and generated markers. Rebase links in moved text, update inbound references and remove the old file after migration. Preserve asset paths. Reader-facing Markdown outside the main trees also has a sibling Chinese mirror, including examples and fixture guides. AGENTS.md is operational agent input. The docs scope checks mirror presence and heading structure across these guides. The formatter owns navigation and marked EI tables; change their sources rather than editing generated blocks.

**Packages:** Package-owned nodes stay in package documentation. Its README gives purpose, supported platform, exact release, setup and Run/Stop, declarations, migration and qualification. It links shared SDK/types instead of copying them. A direct-only library belongs in SDK; node references contain only repository-supplied graph types.

<a id="version-changes"></a><a id="doc-contributing-version-and-contract-changes"></a>

## Version and contract changes

The [changelog][doc:versions.current-version-identities] owns current independent version identities. A product version change updates workspace/EI/UI manifests, the standalone `isos-foundation` Python package and platform-wheel metadata, contract/version-support.toml, lockfiles and release metadata together. An incompatible public payload, type or ABI needs a distinct supported identity; never replace an immutable package release or migrate a graph by changing only its version string.

The foundation C ABI identity is independent: an incompatible change updates the canonical header, native exports, Python loader's accepted ABI, conformance fixtures and [foundation contract][doc:sdk.foundation] in both languages. Foundation wheels are built from the matching workspace source and contain the native library; install/runtime failures must not silently select a Python fallback.

Before choosing a new saved-graph format version, inspect the latest applicable public release's version map (`contract/version-support.toml`, or `config/version-support.toml` in older releases) and increment its graph identity. Product tags and unreleased development format numbers do not establish that baseline. Record the selected release and graph version in the changelog.

Define compatibility and affected readers first, update authored contracts, then implementation, consumers, fixtures and both languages. Inspect generated diffs. Package qualification and publication requirements belong to the [package contract][doc:sdk.package].

<a id="development-checks"></a><a id="doc-contributing-verify-the-changed-boundary"></a>

## Verify the changed boundary

Run focused checks first, then broader checks justified by the changed behavior. Save exact commands, selected source/binary/package identities, environment and complete output under ignored `data/test/<run-id>/`. Record a concise outcome in the owning guide or review description. Record only the boundary outcome, material limits and a reproducible command. Keep full logs, temporary suite counts and source/asset hashes in ignored evidence. Use “debug” for actual logging levels or commands, not as a label for ordinary operation; describe checks by what they establish. Distinguish existing failures, unrun gates and new regressions; a past passing count is not qualification of the current source.

Use one entry point from the repository root. Repeat the scope flag to combine checks; omit it to run all scopes. Preview commands with --list. Add --format to format selected docs, EI or Rust files before checking.

```sh
python3 scripts/check.py --scope docs
python3 scripts/check.py --scope ei --scope ui
python3 scripts/check.py --scope rust
python3 scripts/check.py --suite camera-control
python3 scripts/check.py --scope docs --format
python3 scripts/check.py --scope all --list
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

The runner selects the prepared EI interpreter; EI_PYTHON overrides it. Install dependencies before running. Commands, working directories, exit statuses and complete output go into a new ignored data/test directory; --output selects another new directory and existing evidence is never overwritten. The runner stops at the first failure. The Rust scope delegates to the existing workspace runner, which builds owner executables, honors CARGO_TARGET_DIR and selects development owners; its detailed logs remain in the directory printed in that scope's output. Checks may build outputs and tool caches; formatting changes source only with --format.

The Rust scope builds owner executables before catalog checks. Prepare EI's environment as described in [EI first use][doc:ei.first-use] before running its catalog probe. A missing `aether-profile` or EI launcher is a setup failure; preserve that output and rerun after correcting the binary selection.

Run generators without `--check` only when updating their authored inputs. The EOS binding generator stages a complete package and swaps it only after protoc succeeds. Inspect the resulting diff and distribution contents; private programs and test fixtures must not enter a public wheel or product archive accidentally.

Runtime work needs success, malformed/rejected input, dependency failure, duplicate/stale identity, cancellation and Stop at the actual owner boundary as applicable. Mock tests cannot establish real controller latency or physical Stop proof. EOS work should exercise durable reservation, uncertain results, reserved Stop capacity and worker reap; EI work should exercise complete discovery, evidence bounds and operation reconciliation; clients should reconcile run changes and retain command uncertainty. A local counter or log message cannot replace owner health or terminal evidence.

**Recorded results and cleanup:** [Test and benchmark results][doc:testing] preserves selected dated outcomes, measurement limits and the evidence-retirement procedure. Raw local logs are temporary review material.

**Configuration acceptance:** Run `ei/.venv/bin/python -m pytest -q ei/tests/ei/test_standard_config.py ei/tests/ei/test_backends_config.py tests/test_product_release.py crates/isos/tests/test_product_installer.py tests/test_rust_build_cache.py tests/test_public_snapshot_policy.py`, then `cargo test -p isos app::config::tests`, `cargo test -p isos app::isosui::tests` and `cargo test -p isos app::cli::product::tests`. Verify combined defaults preserve effective values, partial overrides inherit defaults, malformed sources reject, legacy local overlays retain precedence, and poisoned private files never enter bundles. The dated result is preserved in [test results][doc:testing]; the legacy raw runs were retired after summarization.

**Datatype registry acceptance:** Run `cargo test --locked -p node-sdk -p eos-node-sdk -p aether-node-profile -p isos-node -p aether-node`, `cargo test --locked -p isos --test edge_admission`, and `ei/.venv/bin/python -m pytest -q ei/tests/ei/test_datatype_registry.py ei/tests/ei/test_sdk_definition.py ei/tests/ei/test_sdk_export.py ei/tests/ei/test_node_registry.py ei/tests/ei/test_node_payload_contracts.py`. Both SDKs consume the same conformance fixture; the suites cover canonical compatibility, contribution conflicts, descriptor completeness, payload rejection and owner semantics. The node-debug acceptance below also checks the selected datatype descriptor and provenance at the real server boundary. Save logs under ignored `data/test/<run-id>/`.

**Graph requirements and profiles:** With an isolated `XDG_DATA_HOME`, create two profiles from graphs pinning different versions of the same test package, install each graph, and inspect each selected catalog. Verify conflicting versions in one graph are rejected, incompatible IsOS ranges fail before downloads, hand-edited summaries refresh only through `pkg requirements`, and save/migration preserves topology and authored version ranges. Exercise uninstall rejection for profile selections, applied snapshots and active runs, then successful removal of an unreferenced release. Record the exact commands, versions and complete outputs under `data/test/<run-id>/`; these local checks do not qualify a package publication.

**Source packages and dependency plans:** Run `cargo test -p isos domain::packages`, `cargo test -p isos --test package_profiles_cli`, and `ei/.venv/bin/python -m pytest -q ei/tests/ei/test_node_registry.py`. These checks cover current-disk source builds without Git, consent before dependency acquisition, complete profile selections, archive bounds, failed-build preservation and graph import without overwriting edits. Use a freshly built EOS profile binary for the wider manager suite: `cargo build -p aether-runtime --bin aether-profile`, then `ISOS_AETHER_BIN_DIR="$PWD/target/debug" cargo test -p isos`. These checks do not qualify a published release or physical hardware.

**Graph package verification:** `cargo test -p isos --test graph_requirements_cli --test package_profiles_cli` passed for portable requirements, isolated selections, exact-version removal, and legacy-home protection. A fresh profile also passed exact-revision Apply, automatic `run --no-ui`, and confirmed deployment Stop through real EI and EOS mock owners. Incompatible product ranges and stale Apply revisions were rejected. These checks establish the mock runtime boundary; retain full commands and owner receipts in ignored `data/test/graph-package-profiles/`.

**Demo migration acceptance:** Run `ISOS_AETHER_BIN_DIR="$PWD/target/debug" ISOS_EI_BIN_DIR="$PWD/ei/bin" cargo test --locked -p isos --bin isos -- --test-threads=1` and `ei/.venv/bin/python scripts/test_robot_graph.py` after building the current owners. These checks compare CLI and API drafts to the canonical demo node map, preserve existing saved files and verify layout coverage, camera paths and graph composition. For package admission, use an isolated home with the current verified MuJoCo candidate, then validate and Apply the exact initialized graph revision through the [first-use workflow][doc:isos.first-use.vision-model-robot-graph]. This admission check does not start the simulator or model service and does not qualify physical execution. EOS profile tests cover fractional camera rates and declared numeric bounds. Retain complete output in ignored `data/test/<run-id>/`.

**Demo disk-loading acceptance:** Run `cargo test --locked -p isos domain::graph::starter::tests`, `cargo test --locked -p isos app::server::routes::graph_pool::tests`, and `cd ui && npm test -- src/components/isos/NodeGraphManager.selected-catalog.test.tsx`. These unit and mocked-client checks passed for disk graph/settings and position/mirror reloads, exact-revision saves to `demo`, stale-write rejection, missing files and Git conflict markers without replacing the source files. They do not start hardware. Retain full logs under ignored `data/test/<run-id>/`.

**Node-debug acceptance:** Build the current owner executables with `cargo build --locked -p isos -p aether-runtime`, then run `ei/.venv/bin/python crates/isos/tests/node_debug_cli.py`. This isolated real-server/mock-runtime check verifies EI typed publication and passive echo, EOS observation echo, invalid payload/port/allowlist rejection, stale run and saved revision rejection, Ctrl-C detachment and Stop. The owner unit suites additionally cover EOS normal worker delivery, worker failure and overwritten EI samples. Run `cargo test --locked -p aether-system --lib` and `ei/.venv/bin/python -m pytest -q ei/tests/ei/test_node_debug.py`. These checks passed for this delivery; they qualify this mock/runtime boundary, not hardware or a published package. Set `ISOS_DEBUG_EVIDENCE` to an ignored absolute directory to retain the integration home and logs.

**Server connection acceptance:** The same real-server smoke also exercises wrapped graph inputs through button → EI → EOS mock arm, terminal results, duplicate-event deduplication, manager restart with retained owner identity, and status/Stop while incomplete clients occupy each control socket. Run `cargo test --locked -p isos-foundation`, `cargo test --locked -p aether-system --lib`, and `cargo test --locked -p aether-server` for framing, bounded backlogs, slow peers, complete-request queues and shutdown regressions. After building current owner binaries, run `ISOS_AETHER_PROFILE_BIN="$PWD/target/debug/aether-profile" ei/.venv/bin/python -m pytest -q ei/tests/ei/test_cpu_bridge_owner.py ei/tests/ei/test_owner_transport.py ei/tests/ei/test_owner_bridge.py ei/tests/ei/test_owner_service.py ei/tests/ei/test_eos_link.py`. The explicit binary selection makes a missing real-owner executable fail rather than skip. These checks cover inline/shared-memory exchange, concurrent channel reuse, rejection without replay, Stop cancellation and reopening discovery; they do not qualify physical hardware latency. Keep complete logs in `data/test/<run-id>/`.

**Demo startup recovery acceptance:** Run the following mock/boundary checks for saved graph and revision retention with missing packages, initial owner setup retries, no automatic restart after connected-owner failure, EOS source slots with tampered-library rejection, and UI recovery without lifecycle replay. Development checks must explicitly select current debug owners. An isolated HTTP smoke verified availability with a missing package and catalog recovery after restoring verified package bytes without a restart. The live source demo passed Apply, RoboCasa/EOS/EI readiness, passive observations, live camera delivery and confirmed Stop; this does not qualify physical hardware or model task success. Complete commands and receipts are retained under ignored `data/test/demo-open-launch-20261127/`.

```sh
ISOS_AETHER_BIN_DIR="$PWD/target/debug" ISOS_EI_BIN_DIR="$PWD/ei/bin" \
  cargo test --locked -p isos --bin isos -- --test-threads=1
cargo test --locked -p aether-node-profile
(cd ui && npm test && npm run typecheck && npm run build:local && npm run build:tui)
```

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project]

**Read next:**

- [R03 IsOS control-grant handoff cases][doc:crates.isos.tests.fixtures.control-grants]
- [R06 IsOS dependent stop cases][doc:crates.isos.tests.fixtures.dependent-stop]
- [EI stage graph fixture][doc:crates.isos.tests.fixtures.ei-stage-reader]
- [P04 generated configuration fixtures][doc:crates.isos.tests.fixtures.generated-config-preflight]
- [R04 selected EOS skill events — design fixtures][doc:crates.isos.tests.fixtures.r04-skill-events]
- [IsOS skill selection cases][doc:crates.isos.tests.fixtures.skill-selection]
- [Coding and Documentation Conventions][doc:conventions]
- [EI Q03 fixed owner benchmarks][doc:ei.tests.benchmarks]
- [Edge contract fixtures][doc:tests.fixtures.edge-contract]
- [EI HTTP inference replay][doc:tests.fixtures.ei-model-inference]
- [EOS Vision provenance Q01 cases][doc:tests.fixtures.q01-vision-provenance]
- [R02 gRPC gateway cases][doc:tests.fixtures.r02-grpc-gateway]
- [R03 admission fixture][doc:tests.fixtures.r03-admission-revision]
- [R07 UI browser result design cases][doc:ui.tests.fixtures.browser-results]
- [Test and benchmark results][doc:testing]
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
  - [Coding and Documentation Conventions](conventions.v2.0.1.md)
  - [IsOS package manager](package.md)
  - [Test and benchmark results](testing.md)
- Subfolders:
  - [api/](api/README.md)
  - [core/](core/README.md)
  - [node/](node/README.md)
  - [start/](start/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contracts]: <contract.md>
[doc:contributing:zh]: <../docs_cn/contributing_cn.md>
[doc:conventions]: <conventions.v2.0.1.md>
[doc:conventions.change-and-release-workflow]: <conventions.v2.0.1.md#doc-conventions-change-and-release-workflow>
[doc:conventions.documentation-structure-and-writing]: <conventions.v2.0.1.md#doc-conventions-documentation-structure-and-writing>
[doc:crates.isos.tests.fixtures.control-grants]: <../crates/isos/tests/fixtures/control_grants/README.md>
[doc:crates.isos.tests.fixtures.dependent-stop]: <../crates/isos/tests/fixtures/dependent_stop/README.md>
[doc:crates.isos.tests.fixtures.ei-stage-reader]: <../crates/isos/tests/fixtures/ei_stage_reader/README.md>
[doc:crates.isos.tests.fixtures.generated-config-preflight]: <../crates/isos/tests/fixtures/generated_config_preflight/README.md>
[doc:crates.isos.tests.fixtures.r04-skill-events]: <../crates/isos/tests/fixtures/r04_skill_events/README.md>
[doc:crates.isos.tests.fixtures.skill-selection]: <../crates/isos/tests/fixtures/skill_selection/README.md>
[doc:docs]: <README.md>
[doc:ei.first-use]: <start/ei.md>
[doc:ei.tests.benchmarks]: <../ei/tests/benchmarks/README.md>
[doc:isos.first-use]: <start/isos.md>
[doc:isos.first-use.vision-model-robot-graph]: <start/isos.md#doc-isos-first-use-vision-model-robot-graph>
[doc:project]: <../README.md>
[doc:sdk.foundation]: <api/sdk/foundation.md>
[doc:sdk.node.unified-datatype-registration]: <api/sdk/node.md#doc-sdk-node-unified-datatype-registration>
[doc:sdk.package]: <api/sdk/package.md>
[doc:testing]: <testing.md>
[doc:tests.fixtures.edge-contract]: <../tests/fixtures/edge_contract/README.md>
[doc:tests.fixtures.ei-model-inference]: <../tests/fixtures/ei_model_inference/README.md>
[doc:tests.fixtures.q01-vision-provenance]: <../tests/fixtures/q01_vision_provenance/README.md>
[doc:tests.fixtures.r02-grpc-gateway]: <../tests/fixtures/r02_grpc_gateway/README.md>
[doc:tests.fixtures.r03-admission-revision]: <../tests/fixtures/r03_admission_revision/README.md>
[doc:ui.tests.fixtures.browser-results]: <../ui/tests/fixtures/browser_results/README.md>
[doc:versions.current-version-identities]: <changelog.md#doc-versions-current-version-identities>
<!-- doc-links:end -->
