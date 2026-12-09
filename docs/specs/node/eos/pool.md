<a id="eos-resource-nodes"></a>

# Write and read typed samples in EOS pools

The ingest writer publishes admitted graph data into a pool; vision, status and point-cloud exports provide typed read-only access.

<a id="eos-resource-export-layer"></a>

## EOS resource export layer

The pool layer exports admitted resource samples as typed read-only outputs. It does not capture sensors, transform coordinates, perform inference or grant command authority. Source nodes own domain payloads; EOS core owns storage, lifetime and leases.

Resource declarations, selection, budgets and custom extension contracts are in [SDK][doc:sdk.eos.pools]. Runtime mechanisms are in [pool design][doc:design.eos.pools].

## Detailed references

- [Pool ingestion nodes][doc:node.eos-pool.ingest]
- [Read-only pool exports][doc:node.eos-pool.export]

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Hardware, observations and command dispatch][doc:nodes.eos]

**Read next:**

- [Pool ingestion nodes][doc:node.eos-pool.ingest]
- [Read-only pool exports][doc:node.eos-pool.export]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/node/eos</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Admit commands for robot hardware](dispatcher.md)
  - [Control and observe the mock arm](hardware.md)
  - [Run vision, audio and language inference in EOS](inference.md)
  - [Receive commands and export EOS observations](interface.md)
  - [Generate a joint target from a mock-arm activation](skill.md)
- Subfolders:
  - [dispatcher/](dispatcher/)
  - [hardware/](hardware/)
  - [inference/](inference/)
  - [interface/](interface/)
  - [pool/](pool/)
  - [skill/](skill/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.eos.pools]: <../../core/eos/pools.md>
[doc:node.eos-pool.export]: <pool/export.md>
[doc:node.eos-pool.ingest]: <pool/ingest.md>
[doc:nodes.eos]: <../eos.md>
[doc:project]: <../../../../README.md>
[doc:sdk.eos.pools]: <../../core/eos/pool-sdk.md>
<!-- doc-links:end -->
