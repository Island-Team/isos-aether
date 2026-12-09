# Examples

[中文][doc:examples:zh]

Runtime examples are maintained with their owning tests and first-use guides. See the [IsOS deployment guide][doc:isos.first-use], [EOS first-use guide][doc:eos.first-use], and [Rust skill contract][doc:sdk.eos.rust-skill-executable-contract] for current examples.

**SDK worker:** The [SDK graph fixture](../tests/fixtures/graph/isos-sdk.nodes.json) selects the single-file `isos.ui.example.scale@v0.2` worker from local teaching package `example/isos-sdk@0.2.3`. Build its executable and local-link manifest with `examples/isos-sdk/build.sh FRESH_OUTPUT_DIRECTORY`; follow [IsOS node authoring][doc:sdk.isos.run-the-single-file-example] for exact link, inspect and input/read commands. It uses independent typed input/read without graph edges.

**Deployment demos.** Start with the [software-only demo](../config/graph-pool/demo.nodes.json). The [MuJoCo demo](../config/graph-pool/demo-mujoco.nodes.json) adds simulated hardware after [simulator setup][doc:isos.first-use.vision-model-robot-graph].

**Typed hardware capabilities:** The [Protobuf posture example][doc:examples.eos-capability] generates registered command descriptors without a hand-written JSON Schema. It performs no device I/O.

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Documentation map][doc:docs]

**Read next:**

- [EI SDK examples][doc:ei.examples]
<!-- doc-reading:end -->

<!-- doc-links:start -->
[doc:docs]: <../docs/README.md>
[doc:ei.examples]: <../ei/examples/README.md>
[doc:eos.first-use]: <../docs/start/cli/eos.md>
[doc:examples.eos-capability]: <eos-capability/README.md>
[doc:examples:zh]: <README_cn.md>
[doc:isos.first-use]: <../docs/start.md>
[doc:isos.first-use.vision-model-robot-graph]: <../docs/start/cli/mujoco.md#doc-isos-first-use-vision-model-robot-graph>
[doc:project]: <../README.md>
[doc:sdk.eos.rust-skill-executable-contract]: <../docs/specs/core/eos/node-sdk.md#doc-sdk-eos-rust-skill-executable-contract>
[doc:sdk.isos.run-the-single-file-example]: <../docs/specs/core/isos/node-sdk.md#doc-sdk-isos-run-the-single-file-example>
<!-- doc-links:end -->
