# EI stage graph fixture

[中文][doc:crates.isos.tests.fixtures.ei-stage-reader:zh] | [Contributing][doc:contributing] > EI stage graph fixture

This graph fixture gives reader tests a registered EI stage chain and the edges that carry its local evidence.

`valid_ei.json` contains the seven registered EI stage nodes and their local evidence edges in graph format `0.2.0`. The graph has one `isos` core with `ei_*` layers and current `isos.ei_*.*@v0.2` node type IDs. The gateway port is `16200`, matching the selected EOS gRPC endpoint.

`unified_owner_replay_cli.py` adds these layers to a fresh IsOS starter graph, then exercises real EI and EOS owner validation, revision-bound rendering, and rejection without changing the saved graph. After building the selected binaries and installing EI's Python dependencies, run:

```sh
PYTHONPATH=crates/isos/tests python3 -m unittest -q unified_owner_replay_cli
```

<!-- doc-links:start -->
[doc:contributing]: <../../../../../docs/contributing.md>
[doc:crates.isos.tests.fixtures.ei-stage-reader:zh]: <README_cn.md>
<!-- doc-links:end -->
