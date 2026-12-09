# Test and benchmark results

This page preserves selected results from completed development runs. Use [development checks][doc:contributing.verify-the-changed-boundary] to validate a new checkout; these dated results do not qualify later source, physical hardware or a published release. Public interface definitions remain with their owning guides.

[中文][doc:testing:zh]

## Verified boundaries

| Date | Source / change | Observed result | What it establishes |
| --- | --- | --- | --- |
| 2026-11-29 | `957200df0`, five flat owner config files | Full EI: 1,376 passed, one existing expected failure; layout compatibility matrix: 54 passed. Packaging: 41 tests plus 75 subtests; EI staging: 23 passed. Rust config/UI/install: 27 passed; CLI guide: seven; generated admission: 27; version metadata: two. Strict Clippy, Ruff, Pyright, nine import contracts and formatter/check passed. | Exactly `ei.toml`, `prompt.toml`, `eos.toml`, `isos.toml`, `ui.toml` remain under `config/`. A clean checkout loads both modes and resource roots. Real current-format Validate/Apply passes with actual EI/EOS setup adapters; scoped snapshots exclude UI/manager/auth/graph files, and unrelated UI edits retain the generation. No deployment Run or physical actuation was exercised. |
| 2026-11-29 | `349945416`, runtime TOML consolidation | Full EI: 1,366 passed, one existing expected failure; focused prompt/config: 47 passed. Packaging: 41 tests plus 74 subtests; EI staging: 23 passed; resource selection: six passed; script runtime: five passed. Ruff, Pyright, nine import contracts and formatter/check passed. | Seven shared runtime TOMLs reduced to three. Operational defaults remain commented, active prompt data moves into `[prompts]`, and one resource map remains. Exact prompt bodies/array order and effective local live/fleet configuration are preserved. Four redundant local EI files were archived as private backups. A tracked-only checkout loads both modes without local overrides. |
| 2026-11-29 | `8937d08c2`, built-in defaults and commented settings references | Full EI: 1,363 passed, one existing expected failure. Focused EI configuration: 66 passed. Rust configuration/UI/install: 26 passed; packaging/policy/cache: 41 passed plus 73 subtests. Strict Clippy, Ruff, Pyright, nine import contracts and the full formatter/check passed. | Both settings TOMLs parse as empty documents. Code supplies defaults; explicit overrides remain effective and invalid profiles reject. Immutable pre-change comparisons preserve live/fleet, model bindings and Unix-socket settings. TCP defaults do not leak into an explicit Unix-socket endpoint. Prompt/resource data remain active and private files remain excluded. |
| 2026-11-29 | `47eab8066`, source-development `.env` overrides | Bootstrap loader: three passed; EI dotenv: six passed. Packaging/installer: 41 passed plus 73 subtests; EI staging: 23 passed. Ruff, implementation Pyright and the full formatter/check passed. | Source scripts read repository-root `.env` as fallback without shell expansion. Exported variables, including empty values, are not replaced by the file. Development setup preserves other entries and writes only `ISOS_MODE=dev`; installed launchers do not discover a working-directory `.env`. The committed TOML values remain unchanged. |
| 2026-11-29 | `c3927515a`, directly usable IsOS configuration | Rust configuration/UI/install: 26 passed. Packaging/policy/cache: 39 passed plus 65 subtests. EI backend/staging: 23 passed. Robot graph compositor: 12 passed; script runtime: five passed. | One active annotated `isos.toml` serves source and installed manager/UI/installer without a copied example. Shared and consumer-specific selector precedence, unknown-section rejection, private-file exclusion and exact bundled content passed. Git reported zero tracked files matching ignore rules. |
| 2026-11-28 | Standard configuration | Full EI suite: 1,348 passed, one expected failure. Rust configuration/UI/install: 26 passed. Packaging/policy/cache: 37 passed plus 54 subtests. Script runtime: five passed. | Combined defaults, partial overlays, legacy override precedence and malformed-source rejection. A clean tracked checkout loaded both EI modes and installer defaults; poisoned private files were excluded from bundles and installer roundtrip passed. Seven existing private settings files were unchanged and ignored. |
| 2026-11-28 | Unified identities | Foundation: 51 passed; manager identity: three; log collector: 15; focused EI: 194. Native binding smoke passed. | Canonical grammar/index handling, owner scopes, collector queries and robot request/command correlation. Correlation does not establish physical task success. |
| 2026-11-27 | Foundation integration | Platform wheel built and installed into an isolated target; isolated Python outside the checkout loaded the native library and verified ABI 1, host clocks and exact JSONL append. C client and integer/depth/bounds fixtures passed. | Packaged native loading and shared primitive compatibility. Simulator alignment remained a library API; no simulator or hardware qualification was performed. |

The configuration run also passed strict Clippy, Ruff, Pyright, all nine import contracts and the full formatter/check, including 211 documentation pages without stale references or broken links. Its expected failure was the declared dense-JSON canonical host-copy grant benchmark; it was not counted as a pass. Test-suite duration is not a runtime performance benchmark.

The 2026-11-29 run also passed strict manager Clippy, Ruff, Rust formatting and the full formatter/check with 213 documentation pages. Its read-only demo audit compared compiled EI node settings/ports and current built-in carrier wiring; no built-in graph migration was needed. Runtime operation identities are allocated by the nodes, rather than saved as graph fields. This audit did not perform external hardware-package admission or start a simulator/model service. The existing compositor regression command is `ei/.venv/bin/python -m pytest -q scripts/test_robot_graph.py`.

**Reproduce:** [Configuration acceptance][doc:contributing.verify-the-changed-boundary] owns the focused config commands. The full EI run was `(cd ei && .venv/bin/python -m pytest -q)`. For identity boundaries, run from a prepared repository root:

```sh
EI_PYTHON=ei/.venv/bin/python cargo test -p isos-foundation
EI_PYTHON=ei/.venv/bin/python cargo test -p isos --bin isos runtime::manager::identity_tests
cargo test -p isos --bin isos runtime::logs
ei/.venv/bin/python -m pytest -q ei/tests/ei/test_foundation_identity.py ei/tests/ei/test_unified_evidence.py ei/tests/ei/test_robot_identity.py
```

The focused commands cover selected boundaries; they do not recreate every historical suite total. The [foundation contract][doc:sdk.foundation] owns ABI and binding requirements. [Contributing][doc:contributing] records mock-server, node-debug, graph-profile and package-admission verification methods.

## Startup timing sample

On 2026-11-27, one before/after operating comparison used the same saved demo revision, without rebuilding packages. The change shared pending selected-catalog verification and overlapped independent preparation work; [IsOS runtime design][doc:design.isos.runtime] owns those mechanisms.

| Boundary | Before | After |
| --- | ---: | ---: |
| Run HTTP request | 59.661 s | 35.346 s |
| Graph preparation | 42.473 s | 16.578 s |
| Launch selection | Not separately measured | 3.144 s |
| Package-service cold start | Not separately measured | 12.725 s |
| EOS owner startup | Not separately measured | 0.806 s |
| EI owner startup | Not separately measured | 0.128 s |

The final sample followed confirmed Stop, manager restart and one explicit Run, while independent browser reads were active. A concurrent GET burst measured global catalog 1.686 s, graph 5.648 s and selected catalog 5.660 s. These observations are not percentiles, maximum capacity, a release threshold or hardware execution proof. The stage values do not exhaust HTTP elapsed time. The retained evidence did not define a repeatable hardware/load profile, so the values cannot support a cross-machine speed claim.

**Repeat the method:** Use the [first-use Apply/Run/Stop workflow][doc:isos.first-deployment] with explicitly selected home and API origin. Pin the saved graph revision, package versions, component binaries and configuration. Confirm Stop before restarting the manager, await idle owner readiness, then measure monotonic elapsed time around one `POST /api/isos/v1/runtime/control` Run request using that exact revision. Verify the reply and owner states, and collect `deployment_run_stage` records for graph preparation, launch selection, package services and each owner through the [server log interface][doc:interfaces.server.isos]. Record cold/warm conditions and competing reads. A new benchmark needs repeated trials and resource/load metadata; the old one-shot diagnostic script was retired.

## Graph check timing sample

On 2026-11-29, the `fix/graph-check-performance` change reduced the local demo's median Check time from 8.512 s to 3.557 s (58.2% less elapsed time). The measurement compared the existing development binary with the rebuilt manager on Linux x86-64, Intel Core i5-12490F, Rust 1.98.1, using one EOS instance, EI and an installed simulator payload of approximately 37 MB. Three successful warm trials per binary measured the read-only `target/debug/isos config validate config/graph-pool/demo-mujoco.nodes.json` command in the same checkout with the same graph, packages and owner services. Baseline trials were 8.807, 8.512 and 8.499 s; optimized trials were 3.551, 3.566 and 3.557 s. A separate successful `strace -f -e trace=openat` trial showed repeated opens of one unchanged payload file falling from 38 to 2. The remaining reads cover the selected graph and the separately checked applied graph. These local samples establish reduced repeated verification, not tail latency, a cross-machine target or hardware execution proof. The [runtime design][doc:design.isos.runtime] owns the request-local reuse mechanism.

**Verification:** The matching-owner serial manager run passed 531 unit tests and 41 integration tests, with three existing ignored tests. Strict Clippy and the Rust/documentation formatter checks passed. An initial run against stale owner binaries failed catalog identity matching; a parallel run also hit an existing one-second queue-test deadline, so the final run used the repository’s serial setting.

**Reproduce:** Build matching binaries with `cargo build --locked --workspace --bins`, then run `ISOS_AETHER_BIN_DIR="$PWD/target/debug" ISOS_EI_BIN_DIR="$PWD/ei/bin" cargo test --locked -p isos -- --test-threads=1` and `cargo clippy --locked -p isos --all-targets -- -D warnings`. Repeat the validation command above with the same configured home and exact package pins, recording monotonic elapsed time and each exit status; keep the installed owner binaries and service state fixed between versions. Save complete results under ignored `data/test/<run-id>/`. The regression cases cover shared/transitive dependencies, projection isolation, conflicts/cycles, changed payloads on the next request, and capability refusal before catalog, validation or rendering requests.

## Other benchmark owners

| Measurement | Authoritative guide |
| --- | --- |
| EI stage delivery, admission, contention and exploratory IPC comparisons | [EI benchmarks][doc:ei.tests.benchmarks] |
| Synthetic image-pool fanout, slow readers, throughput, tail latency and Stop limits | [EOS pool measured limits][doc:design.eos.pools] |
| Owner CPU bridge transport and its copy/clock limits | [CPU bridge][doc:sdk.infra] |

Keep the workload, delivery semantics, rejected/replaced counts and measurement boundary beside each result. A callback return, owner acknowledgement, durable admission and physical completion measure different things.

## Evidence retention and cleanup

The 2026-11-28 cleanup extracted these summaries before deleting legacy local test runs, runtime logs and temporary diagnostic files. Historical raw traces are no longer available in this checkout; the tables above are preserved summaries, not independently replayable datasets. Existing detailed benchmark summaries remain at their owners. The temporary root datatype draft was retired; implemented payloads remain in the [shared type references][doc:types], with planned work in the standalone roadmap.

For new work, save complete output in a fresh ignored `data/test/<run-id>/` during investigation and review. Before retiring that run, record its source identity, reproducible commands, meaningful outcome, workload and material limits in the owning test/benchmark guide. Keep unresolved failures and evidence needed by active reviews until they are resolved. Remove obsolete raw runs and tool caches after preservation; preserve saved graphs, private configuration, package state, owner memory and deliberate user backups. Do not remove files still in use by a running owner.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Contributing][doc:contributing]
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
  - [IsOS first use](start.md)
- Subfolders:
  - [api/](api/)
  - [specs/](specs/)
  - [start/](start/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:contributing]: <contributing.md>
[doc:contributing.verify-the-changed-boundary]: <contributing.md#doc-contributing-verify-the-changed-boundary>
[doc:design.eos.pools]: <specs/core/eos/pools.md>
[doc:design.isos.runtime]: <specs/core/isos/deployment.md>
[doc:ei.tests.benchmarks]: <../ei/tests/benchmarks/README.md>
[doc:interfaces.server.isos]: <api/server/isos.md>
[doc:isos.first-deployment]: <start.md#doc-isos-first-deployment>
[doc:project]: <../README.md>
[doc:sdk.foundation]: <api/node/foundation.md>
[doc:sdk.infra]: <api/node/infra.md>
[doc:testing:zh]: <../docs_cn/testing_cn.md>
[doc:types]: <api/type.md>
<!-- doc-links:end -->
