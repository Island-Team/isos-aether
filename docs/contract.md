# Shared contracts and source resources

[中文][doc:contracts:zh] · [Documentation][doc:docs]

IsOS manages the root [`contract/`](../contract) tree. EI and EOS consume these shared contracts read-only. The owning [interface pages][doc:sdk] explain public payloads with readable JSON examples; contract files are the machine-readable source for validation and generation. Product and EI factory configuration live under root [`config/`](../config). The installed product keeps its own `share/isos/` layout.

| Source directory | Owner and contents | Source status |
| --- | --- | --- |
| [`contract/catalog.json`](../contract/catalog.json) | IsOS contract catalogs and labels; [catalog rules](#contract-catalog) | Authored classification |
| [`contract/node/`][doc:contract.node] | IsOS node type and instance JSON Schemas | Authored contracts |
| [`contract/proto/`][doc:contract.proto] | IsOS-managed shared Protobuf services and typed payload source | Authored contracts |
| [`contract/proto/google/api/`](../contract/proto/google/api/annotations.proto) | Minimal compatible declarations for standard Google API HTTP annotation imports | Authored dependency declarations |
| `contract/schemas/actions/`, `body/`, `world/` | Shared EOS runtime JSON Schemas; `schemas/eos.manifest.json` records identities and checksums | Ignored Build outputs; generated from Proto, included in installed bundles |
| [`contract/schemas/models/`](../contract/schemas/models) | Private provider-neutral model request and response validation | Authored contracts |
| [`contract/schemas/northbound/`](../contract/schemas/northbound) | Shared EI northbound JSON Schemas | Checked against EI wire models |
| [`contract/schemas/north-http.openapi.json`](../contract/schemas/north-http.openapi.json) | Shared North HTTP adapter description | Generated from the shared EOS HTTP annotations |

IsOS maintains this source tree and the shared contract source and generated schemas. EI and EOS read these resources; their execution responsibilities stay with those components. Operational defaults live in typed implementations and named presets. `config/ei.toml` contains commented settings; `config/prompt.toml` owns active prompt data. Explicit private override directories remain separate. Factory resources never link to mutable deployment files. The source checkout has no `share/` tree. Build and install rules preserve installed `share/isos/` paths. Teaching examples live under [`examples/`][doc:examples]; public field meanings belong to each component's `interfaces/` pages.

**Generated output storage:** The 40 action, body and world JSON Schemas and the EOS manifest are not committed to Git. Build writes runtime resources at the ignored paths above; development builds, EI builds and product packaging prepare them, while `--no-build` installation only validates existing artifacts. A fresh checkout must Build before catalog, fingerprint and generated-output checks. Check, Apply, Run and Runtime do not generate missing files. Installed releases retain these fixed resources and need no compiler.

<a id="contract-catalog"></a>

## Contract catalog

IsOS maintains [`contract/catalog.json`](../contract/catalog.json). This is a discovery and ownership catalog for shared contract artifacts, independent of the graph's `<core>/<layer>/<group>/<node>` type and instance identities. A catalog entry has a stable `id`, `purpose`, `origin`, `kind`, `owner`, `consumers`, `domains`, and `paths`. `owner` names the source maintainer; `consumers` name readers. `origin` says whether files are authored, checked against another model, generated, or vendored. These labels do not grant runtime authority or replace the owning wire interfaces.

| To find | Look in | Edit |
| --- | --- | --- |
| Graph node rules and native ABI | `node/` | The schema or header there |
| Cross-owner service or payload | `proto/` | The matching Protobuf source |
| EOS runtime JSON validation | `schemas/actions/`, `schemas/body/`, `schemas/world/` | The matching `<domain>/<name>.proto` source |
| EI northbound validation | `schemas/northbound/` | The shared schema and EI wire model together |
| Private model-provider validation | `schemas/models/` | The matching private JSON Schema |
| North HTTP API description | `schemas/north-http.openapi.json` | The EOS HTTP Protobuf annotations |

One artifact belongs to exactly one catalog. `paths` are repository-relative glob patterns under `contract/`. Every `.proto`, `.h`, and `.json` and `.ts` artifact there must be classified; Markdown guides and the catalog file are excluded. A pattern must match at least one file. The supported kinds are `graph-schema`, `native-abi`, `protobuf-service`, `protobuf-message`, `protobuf-dependency`, `json-schema`, `generated-json-schema`, and `generated-openapi`. Catalog IDs and domain labels use lowercase hyphenated names. Owners and consumers use `isos`, `ei`, or `eos`.

The initial catalogs separate node interfaces, native ABI, owner services, typed payloads, external interfaces, private model schemas, Google API compatibility declarations, generated EOS runtime schemas, EI northbound schemas, and generated North HTTP OpenAPI. Project imports are relative to `proto/`; the `island.eos.*` package names remain unchanged. This changes Protobuf descriptor file names and requires regenerated consumers. `proto/google/api/` holds minimal compatible HTTP annotation declarations under their standard import paths. When adding a contract, select the catalog by its purpose and consumers, then update its path patterns or add a catalog and run the validator. Keep the owning interface page and generated outputs current.

**Inspect the catalog:** Run from the repository root:

```sh
# Build the ignored EOS payload resources before checking the catalog.
ei/.venv/bin/python scripts/generate_eos_contracts.py
ei/.venv/bin/python scripts/generate_eos_contracts.py --check
# Check metadata, coverage and duplicate assignments; summarize purpose and counts.
python3 scripts/check_contract_catalog.py
# Explain one file and its generating Protobuf source.
python3 scripts/check_contract_catalog.py --explain schemas/actions/arm_movej.v1.json
# Filter assignments by labels; --catalog is also available.
python3 scripts/check_contract_catalog.py --list --domain perception --consumer ei
# Cover accepted, unclassified, duplicate and file-explanation cases.
python3 -m unittest tests/test_contract_catalog.py
```

The catalog is copied with contracts into installed `share/isos/contract/`; its paths remain relative to that contract root. The single North HTTP description lives directly under `schemas/`; Protobuf package names remain stable; consumers regenerate bindings for the flat import paths.

<a id="doc-contracts-unified-contract-validation"></a>

## Unified contract validation

`contract/schemas/node/` owns the 84 built-in payload descriptors and schemas consumed by Rust and Python. `schemas/northbound/` checks all 50 public EI operator models. `client/isos.v0.1.6.ts` owns shared UI client types; package provenance and aggregate preparation previews use the separate `client/packages.v0.1.4.ts` contract and generated `schemas/isos/packages-models.v0.1.4.json` projection; `schemas/isos/client-models.v0.1.6.json` is its generated runtime projection. The previous `0.1.0` client identity remains immutable; HTTP envelope schema stays `0.1.0`. IsOS control envelopes and manager/setup messages live in `schemas/isos/`; `transport/aib1.json`, `schemas/transport/` and shared fixtures own the CPU bridge.

`manifest.lock.json` pins catalog coverage, artifact digests and schema identities. Duplicate identities with different definitions, unclassified artifacts, unresolved or remote references and changes to an already pinned schema identity fail validation. Give changed schemas new identities; this conservative check is not a proof of semantic backward compatibility.

**Refresh generated outputs:** After reviewing additions and assigning new identities to changed schemas:

```sh
# Update the reviewed lock, then generate constants; never edit generated Rust/Python constants.
python3 scripts/check_contract_catalog.py --write-lock
python3 scripts/generate_transport_contracts.py
# Detect client and northbound model drift.
node scripts/generate_client_contracts.mjs --check
python3 scripts/ei/check_northbound_schemas.py
```

CPU bridge session version 2 requires the same full manifest digest on both owners before DATA. The AIB1 frame header remains version 1. Upgrade EI and EOS together: older sessions and differing manifests are rejected without replay or automatic downgrade. Matching the whole manifest is deliberately conservative, so even unrelated client-schema changes require matching builds. Hash negotiation happens at session setup; it does not hash each tensor or image frame. EI also checks loaded contract JSON against the compiled manifest fingerprint and pinned artifact digest.

The EI context chain also defines `text_message@v0.1`, `part_status@v0.1`, `context_section@v0.1` and `semantic_action@v0.1` in `schemas/node/`, using the existing `ei` descriptor group. See [shared cognition types][doc:types.cognition.context-and-semantic-action-values] for fields and bounds. These text and action contracts require no implicit coordinate frame and grant no bypass of EOS admission.

Private implementation records remain inside their components. External package payload schemas remain in verified immutable package releases and join the logical registry under package namespaces. Registration rejects conflicting payload identities; schema agreement never replaces graph routes, dispatcher admission or hardware authority. CPU inline sockets and immutable SHM are implemented; GPU/CUDA handles and synchronization remain roadmap work.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Documentation map][doc:docs]

**Read next:**

- [Contract source][doc:contracts.resources]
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
  - [Contributing](contributing.md)
  - [Coding and Documentation Conventions](conventions.v2.0.2.md)
  - [Unified IsOS release](release.md)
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
[doc:contract.node]: <../contract/node/README.md>
[doc:contract.proto]: <../contract/proto/README.md>
[doc:contracts.resources]: <../contract/README.md>
[doc:contracts:zh]: <../docs_cn/contract_cn.md>
[doc:docs]: <README.md>
[doc:examples]: <../examples/README.md>
[doc:project]: <../README.md>
[doc:sdk]: <api/node/authoring.md>
[doc:types.cognition.context-and-semantic-action-values]: <api/type/cognition.md#doc-types-cognition-context-and-semantic-action-values>
<!-- doc-links:end -->
