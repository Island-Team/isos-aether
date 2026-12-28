# Reader feature cases

[中文][doc:crates.isos.tests.fixtures.reader-features:zh] | [API][doc:interfaces] > Reader feature cases

These cases define how the IsOS manager admits readers against the graph format and registered types they advertise.

`cases.json` describes IsOS reader admission for graph format `0.2.0`. Selected EOS readers and EI setup advertise exact graph and registered type arrays. EI runtime remains a graph-independent process. Rejections preserve saved graph bytes and active children.

The [package verification contract][doc:sdk.package.verified-package-admission] defines the public behavior.

<!-- doc-links:start -->
[doc:crates.isos.tests.fixtures.reader-features:zh]: <README_cn.md>
[doc:interfaces]: <../../../../../docs/api.mdx>
[doc:sdk.package.verified-package-admission]: <../../../../../docs/api/server/package-admission.mdx#doc-sdk-package-verified-package-admission>
<!-- doc-links:end -->
