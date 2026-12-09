# IsOS node contract source

[中文][doc:contract.node:zh]

[Node profiles and registry][doc:sdk.node] · [节点配置与注册][doc:sdk.node:zh] · [Native ABI][doc:sdk.native]

This directory holds the authored node type and instance schemas and the Linux in-process ABI headers. The owning interface pages define their public meaning, admission, and compatibility.

`saved-node-instance.schema.json` describes the flat graph node value used by saved flat graph `0.2.1` (and the earlier development formats `0.3.0`/`0.3.1`), whose canonical map key supplies the instance ID. `node-instance.schema.json` describes the normalized owner instance, which includes `id` for the existing `0.2.1` owner projection.

The successor `node-instance.v2.schema.json` and `saved-node-instance.v2.schema.json` add optional explicit debug input admission. Original instance schemas remain pinned and unchanged. The [node contract][doc:sdk.node.debug-input-admission] owns the option's meaning; graph format remains independent.

`datatype-registry-v1.fixture.json` contains cross-SDK conformance vectors for the [datatype registry contract][doc:sdk.node.unified-datatype-registration].

Endpoint declarations use `node-type.v2.schema.json`. The normalized and saved instance schemas `node-instance.v3.schema.json` and `saved-node-instance.v3.schema.json` add endpoint admission.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Contract source][doc:contracts.resources]
<!-- doc-reading:end -->

<!-- doc-links:start -->
[doc:contract.node:zh]: <README_cn.md>
[doc:contracts.resources]: <../README.md>
[doc:project]: <../../README.md>
[doc:sdk.native]: <../../docs/api/node/native.md>
[doc:sdk.node]: <../../docs/api/node.md>
[doc:sdk.node.debug-input-admission]: <../../docs/api/node/registry-and-inspection.md#doc-sdk-node-debug-input-admission>
[doc:sdk.node.unified-datatype-registration]: <../../docs/api/type/descriptors.md#doc-sdk-node-unified-datatype-registration>
[doc:sdk.node:zh]: <../../docs_cn/api/node_cn.md>
<!-- doc-links:end -->
