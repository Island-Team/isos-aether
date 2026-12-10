# Examples

Runtime examples are maintained with their owning tests and first-use guides. See the [IsOS deployment guide][doc:isos.first-use], [EOS first-use guide][doc:eos.first-use], and [Rust skill contract][doc:sdk.eos.rust-skill-executable-contract] for current examples.

[中文][doc:examples:zh]

**SDK worker.** The [SDK graph fixture](../tests/fixtures/graph/isos-sdk.nodes.json) selects the single-file `isos.ui.example.scale@v0.2` worker from local teaching package `example/isos-sdk@0.2.3`. Build its executable and local-link manifest with `examples/isos-sdk/build.sh FRESH_OUTPUT_DIRECTORY`; follow [IsOS node authoring][doc:sdk.isos.run-the-single-file-example] for exact link, inspect and input/read commands. It uses independent typed input/read without graph edges.

**Deployment templates.** See the [root README][doc:project] for the maintained templates.

**Typed hardware capabilities.** The [Protobuf posture example][doc:examples.eos-capability] generates registered command descriptors without a hand-written JSON Schema. It performs no device I/O.

<!-- doc-links:start -->
[doc:eos.first-use]: <../docs/start/cli/eos.md>
[doc:examples.eos-capability]: <eos-capability/README.md>
[doc:examples:zh]: <README_cn.md>
[doc:isos.first-use]: <../docs/start.md>
[doc:project]: <../README.md>
[doc:sdk.eos.rust-skill-executable-contract]: <../docs/specs/core/eos/node-sdk.md#doc-sdk-eos-rust-skill-executable-contract>
[doc:sdk.isos.run-the-single-file-example]: <../docs/specs/core/isos/node-sdk.md#doc-sdk-isos-run-the-single-file-example>
<!-- doc-links:end -->
