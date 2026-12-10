# Examples

[中文][doc:examples:zh] | [System architecture][doc:system.overview] > Examples

Use these examples to try a graph deployment, run an SDK worker, or inspect a typed hardware capability. Each example links to its owning guide for the commands and prerequisites.

**SDK worker.** The [SDK graph fixture](../tests/fixtures/graph/isos-sdk.nodes.json) selects the single-file `isos.ui.example.scale@v0.2` worker from local teaching package `example/isos-sdk@0.2.3`. Build its executable and local-link manifest with `examples/isos-sdk/build.sh FRESH_OUTPUT_DIRECTORY`; follow [IsOS node authoring][doc:sdk.isos.run-the-single-file-example] for exact link, inspect and input/read commands. It uses independent typed input/read without graph edges.

**Deployment templates.** See the [root README][doc:project] for the maintained templates.

**Typed hardware capabilities.** The [Protobuf posture example][doc:examples.eos-capability] generates registered command descriptors without a hand-written JSON Schema. It performs no device I/O.

Continue with [EI SDK examples][doc:ei.examples].

<!-- doc-links:start -->
[doc:ei.examples]: <../ei/examples/README.md>
[doc:examples.eos-capability]: <eos-capability/README.md>
[doc:examples:zh]: <README_cn.md>
[doc:project]: <../README.md>
[doc:sdk.isos.run-the-single-file-example]: <../docs/specs/core/isos/node-sdk.md#doc-sdk-isos-run-the-single-file-example>
[doc:system.overview]: <../docs/architecture.md>
<!-- doc-links:end -->
