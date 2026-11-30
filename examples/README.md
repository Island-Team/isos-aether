# Examples

[中文][doc:examples:zh]

Runtime examples are maintained with their owning tests and first-use guides. See the [IsOS deployment guide][doc:isos.first-use], [EOS first-use guide][doc:eos.first-use], and [Rust skill contract][doc:sdk.eos.rust-skill-executable-contract] for current examples.

**Inference:** The [inference example](inference.nodes.json) extends the mock-arm control path with a package camera and `eos.inference.vision.objects@v0.2`, consuming the declared RoboCasa camera frame. Install the local MuJoCo 0.2.8 candidate, import its package configuration, and configure the `objects` provider before Apply. See the [inference contract][doc:nodes.eos.inference] and [provider setup][doc:design.eos.providers]. The requested frame-input rate is a delivery cap; source capture remains owned by the camera.

**Pooled inference:** `pooled-inference.nodes.json` declares a bounded camera resource and gives the inference node direct internal pool access. A `pool/vision` export feeds the existing Vision egress. It needs the same MuJoCo 0.2.8 source candidate and private `objects` provider as the inference example; see the [pool contract][doc:sdk.eos.pools].

**Mock control:** The preserved [mock control example](mock-control.nodes.json) uses built-in nodes for a button-to-mock-arm control path and a separate cognition example: reusable part formatting, explicit context compilation, HTTP inference and a request-fenced semantic-action translator. The cognition path ends at a validated primitive proposal; only the button path commands the mock arm. The unconnected Mission queue demonstrates its current declaration without claiming model-driven scheduling. Model requests require an external llama.cpp HTTP service at the configured endpoint; the mock control path has no camera package dependency. See [EI first use][doc:ei.first-use.part-context-and-semantic-actions].

**SDK worker:** The [IsOS SDK graph](isos-sdk.nodes.json) selects the single-file `isos.ui.example.scale@v0.2` worker from local teaching package `example/isos-sdk@0.2.3`. Build its executable and local-link manifest with `examples/isos-sdk/build.sh FRESH_OUTPUT_DIRECTORY`; follow [IsOS node authoring][doc:sdk.isos.run-the-single-file-example] for exact link, inspect and input/read commands. It uses independent typed input/read without graph edges. This optional package example does not add a dependency to the separate package-free mock control example.

**Robot demo:** The current [demo graph](../config/graph-pool/demo.nodes.json) is the MuJoCo System-1 robot session: typed goals, combined status, one agent vision pool, generic EI control and EOS Dispatcher admission. Only the independent free spectator feeds Vision. Both CLI initialization and the UI demo draft use this same graph; it requires the configured exact MuJoCo candidate. Use `isos config init --template mock` in a fresh isolated home for the package-free example. See [robot setup][doc:isos.first-use.vision-model-robot-graph].

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Documentation map][doc:docs]

**Read next:**

- [EI SDK examples][doc:ei.examples]
<!-- doc-reading:end -->

<!-- doc-links:start -->
[doc:design.eos.providers]: <../docs/core/eos/providers.md>
[doc:docs]: <../docs/README.md>
[doc:ei.examples]: <../ei/examples/README.md>
[doc:ei.first-use.part-context-and-semantic-actions]: <../docs/start/ei.md#doc-ei-first-use-part-context-and-semantic-actions>
[doc:eos.first-use]: <../docs/start/eos.md>
[doc:examples:zh]: <README_cn.md>
[doc:isos.first-use]: <../docs/start/isos.md>
[doc:isos.first-use.vision-model-robot-graph]: <../docs/start/isos.md#doc-isos-first-use-vision-model-robot-graph>
[doc:nodes.eos.inference]: <../docs/node/eos/inference.md>
[doc:project]: <../README.md>
[doc:sdk.eos.pools]: <../docs/api/sdk/eos/pools.md>
[doc:sdk.eos.rust-skill-executable-contract]: <../docs/api/sdk/eos.md#doc-sdk-eos-rust-skill-executable-contract>
[doc:sdk.isos.run-the-single-file-example]: <../docs/api/sdk/isos.md#doc-sdk-isos-run-the-single-file-example>
<!-- doc-links:end -->
