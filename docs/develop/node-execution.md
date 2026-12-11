# Develop a node for its execution path

[中文][doc:develop.node-execution:zh] | [Contributing][doc:contributing] > Develop a node for its execution path

Start with one [node declaration][doc:sdk.node] and exercise it through the same saved graph workflow in a source build and an installed release. The declaration specifies settings, typed ports, and implementation. The owning runtime resolves the profile, constructs the node, and confirms Stop.

| What you are building | Developer guide | How operators receive it |
| --- | --- | --- |
| A Rust node compiled into IsOS or EOS | [IsOS SDK][doc:sdk.isos], [EOS SDK][doc:sdk.eos] | A product build containing the compiled declaration and generated registry |
| A Python node executed directly by EI | [EI authoring SDK][doc:sdk.ei.authoring] | A product build containing the registered Python node |
| An external native library | [Native plugin C ABI][doc:sdk.native] | A verified package and a release that advertises the exact owner ABI |
| A supervised external worker or a device service | [EI worker SDK][doc:sdk.ei.worker], [Package contributions][doc:sdk.package] | A verified package and a release that supports the declared protocol |

Built-in discovery generates the registry from SDK declarations at build time. Each factory is compiled into the owner that executes it. External packages select one of the published owner interfaces in the table.

For a server-owned UI node, add the Rust declaration and use a supported Workbench component to submit its typed input event. Exercise a button press or submitted input, invalid data, stale run and revision, and Stop through the real server. Include the same profile and component code in the product build.

For a package, use the [scaffold source contract][doc:sdk.package.scaffolds] and [qualify the exact archive][doc:sdk.package.qualification] through its owning runtime. Run the installed product with the source checkout hidden. Record the product version, package digest, graph revision, typed result, and Stop outcome.

<!-- doc-links:start -->
[doc:contributing]: <../contributing.md>
[doc:develop.node-execution:zh]: <../../docs_cn/develop/node-execution_cn.md>
[doc:sdk.ei.authoring]: <../specs/core/ei/node-sdk.md>
[doc:sdk.ei.worker]: <../specs/core/ei/worker.md>
[doc:sdk.eos]: <../specs/core/eos/node-sdk.md>
[doc:sdk.isos]: <../specs/core/isos/node-sdk.md>
[doc:sdk.native]: <../api/node/native.md>
[doc:sdk.node]: <../api.md#doc-api-nodes>
[doc:sdk.package]: <../api.md#doc-api-packages>
[doc:sdk.package.qualification]: <../api/package/qualification.md>
[doc:sdk.package.scaffolds]: <../api/package/scaffolds.md>
<!-- doc-links:end -->
