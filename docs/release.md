# Unified IsOS release

[中文][doc:release:zh] · [IsOS design][doc:design.isos] · [Install and upgrade][doc:isos.first-use]

The repository produces one versioned IsOS product release. A qualified bundle release includes the IsOS manager, EOS programs and invoked adapters, EI programs and their dependencies, and the Web and terminal clients. EI and EOS are components of this release, not separately qualified products. Source version, graph format, HTTP schema, protobuf services, node type IDs, and external package identities remain independently versioned. The [IsOS package release contract][doc:sdk.package.package-release-contract] defines verified external package pins; it is not this product release procedure.

## Prepare the candidate

1. Select the exact candidate commit.
2. [Qualify the candidate on both target architectures](#qualify-candidate).
3. [Publish the tagged product](#publish-tagged-product).
4. [Install and verify the published bundle][doc:release.install-and-verify-a-published-bundle].

Start from a reviewed commit on the public repository. Record its full commit SHA, toolchain versions, contract versions, supported platforms, and intended tag. Check that the tracked tree and bundle contain the code, documentation, and portable configuration needed to install and operate that commit. Run `python3 scripts/public_snapshot_policy.py .` against the staged public tree, review its reachable history and inspect the exported archive before publication.

Before tagging, run the root Rust formatting check, strict workspace Clippy, serial workspace tests, locked binary build, applicable CMake/CTest adapter checks, EI Ruff, Pyright, import rules, schema checks, full tests, UI typecheck/tests/builds, and the bilingual documentation audits. Inspect the EI wheel to confirm that tests and private files are excluded. Verify that browser Origin admission remains restricted to the configured public client and that a missing EI configuration root fails explicitly. Exercise the real EOS–EI boundary with the exact selected wire and generated bindings: discovery, admission, duplicate operation IDs, terminal acknowledgement, timeout, cancellation, skill discovery, resource streams, and uncertain Stop. Run IsOS package verification, Apply, Run, Restart, Stop, and `isos doctor` against a clean installed candidate. Save complete outputs and tool versions under ignored `data/test/<run-id>/`; state any unrun gate or known failure in the release receipt.

For a clean public checkout, the core gate is:

```sh
# Run from the repository root; replace with an absolute path with sufficient space.
BUILD_DIR="$PWD/data/build/release"
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets -- --test-threads=1
cargo build --locked --workspace --bins
cmake -S . -B "$BUILD_DIR" -DISLAND_BUILD_TESTS=ON
cmake --build "$BUILD_DIR"
ctest --test-dir "$BUILD_DIR" --output-on-failure
python3 scripts/check_doc_links.py --all
python3 crates/isos/tools/check_isos_docs.py
```

Set `BUILD_DIR`, `TMPDIR`, and `CARGO_TARGET_DIR` to suitable absolute locations when the checkout filesystem is small. Owner-specific test commands and any applicable hardware or simulator replay belong in the candidate receipt; record qualification separately for the published tag.

With `ISLAND_BUILD_TESTS=ON`, root CTest runs the `aether-runtime` Rust tests as an EOS runtime check. It does not replace the full workspace or managed deployment replay above.

After installing the candidate archive into a fresh prefix, exercise the shipped launcher with the disposable Mock qualification fixture. The harness runs `isos doctor`, starts the installed EI and EOS owners, runs Check, Apply and Run, and requires a confirmed Stop. It uses loopback endpoints, a new IsOS home, and the installed defaults and owner paths. Save simulator and hardware results separately with the candidate evidence.

```sh
python3 crates/isos/tests/mock_product_lifecycle.py \
  --product-prefix /absolute/candidate-prefix --evidence data/test/candidate-mock
```

## Build and publish the one product

Before distributing a bundle that requires authenticated package publication preflight, deploy the Package Center endpoint first. Qualify the first checked publication through that endpoint before declaring the online publishing workflow available. See [package operations][doc:packages.qualification-and-publication].

<a id="qualify-candidate"></a>

### Qualify a candidate on GitHub Actions

Use the registered [Release IsOS workflow](../.github/workflows/release-isos.yml) to run the same gate on native Linux x86_64 and aarch64 runners. Select a public branch pointing to the exact candidate commit with the candidate-mode workflow. When the default branch still shows only tag inputs in the Actions form, dispatch the candidate branch explicitly with the GitHub CLI.

Run this from the checkout of the exact candidate commit. Set `CANDIDATE_REF` to the branch name on GitHub and leave the tag input empty.

```sh
REPOSITORY=OWNER/REPOSITORY
CANDIDATE_REF=BRANCH
SOURCE_SHA="$(git rev-parse --verify HEAD)"
gh workflow run release-isos.yml --repo "$REPOSITORY" --ref "$CANDIDATE_REF" \
  --raw-field mode=candidate --raw-field "source_sha=$SOURCE_SHA"
```

The workflow rejects a full SHA that differs from the selected ref's dispatch commit. Both runners check out that commit, build its bundle and reinstall the bundle into a fresh prefix. Candidate mode uploads Actions artifacts and skips the publication job. Pre-review evidence belongs to that exact commit and does not replace independent review or the gate for the final tagged commit.

For this dispatch, take `RUN_ID` from its Actions URL. Check the run's `headSha` against `SOURCE_SHA`, confirm both platform jobs passed, and download their artifacts before they expire.

```sh
RUN_ID=RUN_ID_FROM_ACTIONS_URL
gh run view "$RUN_ID" --repo "$REPOSITORY" --json headSha,conclusion,jobs,url
gh run download "$RUN_ID" --repo "$REPOSITORY" --dir "data/test/$RUN_ID" \
  --name isos-x86_64 --name isos-aarch64 \
  --name qualification-x86_64 --name qualification-aarch64
for arch in x86_64 aarch64; do
  (cd "data/test/$RUN_ID/isos-$arch" && sha256sum -c -- *.sha256) || exit 1
done
```

The `isos-x86_64` and `isos-aarch64` artifacts each contain the platform bundle and its adjacent `.sha256` file. In each matching `qualification-x86_64` or `qualification-aarch64` artifact, compare `installed-release.json` to the selected SHA and platform. Retain `commands.log`, the recorded checksums and `network.json`. The installed tests mask the source checkout and use a network namespace with loopback as its only interface. Evidence uploads are attempted on failure as well. These workflow artifacts have a seven-day retention period.

- **Mock qualification fixture.** Inspect `doctor.json`, the recorded arm observation in `arm-observation.json`, and the Check, Apply and Run transcript. Compare the revision and run ID in `running.json` and `owner-run.json`, then match that run ID to the confirmed Stop in `stop.json`.
- **External EI package.** In `external-package/`, compare `external-checker-kit.json` to the job’s `checker-kit.sha256` to verify offline import of the platform’s qualification kit. Compare `external-install-plan.json` and the verified receipt in `external-package.json` to the Run inventory in `owner-run.json`. Inspect the draft and selection results in `external-checker-*.json`. The worker and probe records show the live packaged EI process, typed output, and invalid and stale request rejection. Confirm Stop for the same run in `stop.json`, then check worker exit and request fencing in `external-stopped-processes.json` and `external-probe-after-stop.json`.

### Capture checker kit candidates

For checker kit review, add `--raw-field checker_kit_assets=true` to the candidate dispatch. Each runner records the Ubuntu packages that supplied its runtime files and standard-library ZIP members. It downloads the exact corresponding source package versions from signed Ubuntu source indexes in an isolated APT directory. Missing versions, unowned runtime bytes and checksum mismatches fail the capture.

Download `verified-checker-kits` after its read-only verification job passes. That job checks both kit archives and their companions from `checker-kit-x86_64` and `checker-kit-aarch64` against the matching product and installed qualification. Match the installed kit digest in `external-package/external-checker-kit.json` to the runtime archive in `*-provenance.json`, and match that manifest’s commit and architecture to `installed-release.json`. The separate source archive contains the runtime inventory, notices and exact Ubuntu source descriptors and their files. Keep the two archives, their adjacent checksums and provenance together for review.

To capture a local candidate on Ubuntu Noble with the same checks, prepare a runtime with the installed manager, then run `bash scripts/capture_checker_kit.sh /usr/bin/python3.12 RUNTIME INSTALLED_RELEASE_JSON FRESH_OUTPUT`. The three `scripts/test_*checker_kit*.py` modules exercise inventory and source mismatches, archive integrity and reproducibility across file modes.

<a id="publish-tagged-product"></a>

### Publish a tagged product

In `release` mode, provide an existing `vMAJOR.MINOR.PATCH` tag and leave `source_sha` empty. The workflow requires the tag, checked-out commit, and remote `master` to match. Rust, EI and UI source versions must match the tag. The two platform jobs build with [the root installer](../install.sh) and run the installed qualification above on the exact tagged source. Publication starts after both jobs succeed. It downloads the two bundle artifacts, checks their checksums and refuses to replace an existing GitHub release. Dispatch publication in the public repository.

Set `checker_kit_assets=true` after reviewing the kit’s source and notices to include the checker kits on that tag. The tagged workflow recaptures the kit and verifies both platforms using their exact tagged product archives and installed qualification. A missing or mismatched platform prevents publication of the requested release. The existing default publishes the product bundles. For a local check of downloaded candidate artifacts, use `python3 scripts/verify_checker_kit_release.py --artifacts DIR --commit SHA --version VERSION --output FRESH_DIR`.

Each bundle contains `RELEASE.json` with product version, source commit, OS, and architecture, plus `MANIFEST.sha256` covering installed files and release identity. Record the reviewed manifest and external checksums in the release receipt. Do not tag or publish an unqualified development snapshot to satisfy a checklist.

IsosUI builds a local browser bundle, a hosted browser bundle, and a terminal client. The product archive includes the local browser bundle and terminal client. IsOS serves the local bundle at `/en/isos` and `/cn/isos` and supplies its API origin through `/isosui-runtime.json`; both clients connect to the IsOS server. The hosted bundle is an output for separately managed websites, not a second product installer. UI assets inherit the product version and source commit in `RELEASE.json`.

**Client checks:**

```sh
# Use a subshell so the working directory remains the repository root afterward.
(
  cd ui
  npm ci
  npm test
  npm run typecheck
  npm run build
)
isos doctor # Then verify installed Web and TUI attachment.
```

**Source iteration:**

```sh
(cd ui && npm run dev) # webpack watches source changes and keeps a local filesystem cache.
```

**Tagged build:** The release workflow runs `./install.sh` on the exact tagged checkout; its UI build creates production local, hosted, and TUI outputs once in that job. The installer copies the built local and TUI files into the product archive and records their hashes in `MANIFEST.sha256`. Install the archive with `./install.sh --bundle /absolute/archive.tar.gz` to use those published files without rebuilding the frontend. Do not substitute a development server output for the tagged build.

EI runtime dependencies in the bundle come from the reviewed `ei/uv.lock`. The installer checks their artifact hashes and adds the matching local EI and foundation wheels without resolving replacement dependencies.

**Local build reuse:** For a repeated source install from the same checkout, `install.sh` checks Rust, EI, and UI source and build-input fingerprints before reusing their existing outputs; a fresh release job has no stamps and builds them. `--no-build` is the explicit path for staging already qualified outputs without any build step. Reusing a local build is a development convenience, not release qualification; the release workflow's fresh checkout always builds and runs its required checks.

<a id="doc-release-install-and-verify-a-published-bundle"></a>

## Install and verify a published bundle

Export the qualified product and retain its adjacent `.sha256` as the external checksum:

```sh
# Replace the qualified version, target architecture and absolute output path.
PRODUCT_VERSION="REPLACE_WITH_QUALIFIED_VERSION"
PRODUCT_ARCH="x86_64" # Or aarch64; must match the qualified build.
./install.sh --bundle-output \
  "/absolute/isos-${PRODUCT_VERSION}-linux-${PRODUCT_ARCH}.tar.gz"
```

Follow [release installation][doc:isos.production] for the operator checksum, installation and upgrade procedure. Qualify the published bytes in a fresh prefix with `isos doctor` and an [Apply → Run → Stop replay][doc:isos.first-deployment], retaining the selected release identity and full results in the release receipt. Confirm that corrupt-bundle rejection leaves the current installation unchanged.

Release notes state version and date, operator-visible changes, supported interfaces, installation or upgrade steps, known limits, and reproducible verification. Published tags and artifacts remain immutable.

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
  - [API reading map](api.md)
  - [System architecture](architecture.md)
  - [Repository changelog](changelog.md)
  - [Shared contracts and source resources](contract.md)
  - [Contributing](contributing.md)
  - [Coding and Documentation Conventions](conventions.v2.0.2.md)
  - [Runtime specifications](specs.md)
  - [IsOS first use](start.md)
  - [Test and benchmark results](testing.md)
- Subfolders:
  - [api/](api/)
  - [specs/](specs/)
  - [start/](start/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.isos]: <specs/core/isos.md>
[doc:docs]: <README.md>
[doc:isos.first-deployment]: <start.md#doc-isos-first-deployment>
[doc:isos.first-use]: <start.md>
[doc:isos.production]: <start.md#doc-isos-production>
[doc:packages.qualification-and-publication]: <start/cli/packages.md#doc-packages-qualification-and-publication>
[doc:project]: <../README.md>
[doc:release.install-and-verify-a-published-bundle]: <release.md#doc-release-install-and-verify-a-published-bundle>
[doc:release:zh]: <../docs_cn/release_cn.md>
[doc:sdk.package.package-release-contract]: <api/package/manifest.md#doc-sdk-package-package-release-contract>
<!-- doc-links:end -->
