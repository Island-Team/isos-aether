<a id="ei-bridge-nodes"></a>

# Receive and forward EI observations and events

Bridge nodes receive operator events and EOS observations, forward admitted activations to EOS, and expose read-only health or model results. Choose the input or output by the owner boundary it crosses.

## Detailed references

**[EI bridge inputs][doc:node.ei-bridge.input].** Admit arm observations and operator activations. **[EI gateway link][doc:node.ei-bridge.link].** Carry explicitly supplied EOS resource, health and result records. **[EI bridge monitors][doc:node.ei-bridge.monitor].** Expose read-only arm observations and health status. **[EI bridge outputs][doc:node.ei-bridge.output].** Forward activations and carry retained model results.

<!-- doc-navigation:start -->
<details>
<summary>Folder: specs/node/ei</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [EI cognition nodes](cognition.md)
  - [Select pending missions by priority](mission.md)
- Subfolders:
  - [bridge/](bridge/)
  - [cognition/](cognition/)
  - [mission/](mission/)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:node.ei-bridge.input]: <bridge/input.md>
[doc:node.ei-bridge.link]: <bridge/link.md>
[doc:node.ei-bridge.monitor]: <bridge/monitor.md>
[doc:node.ei-bridge.output]: <bridge/output.md>
<!-- doc-links:end -->
