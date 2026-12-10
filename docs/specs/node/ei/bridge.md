<a id="ei-bridge-nodes"></a>

# Receive and forward EI observations and events

[中文][doc:nodes.ei.bridge:zh] | [System architecture][doc:system.overview] > Receive and forward EI observations and events

Bridge nodes connect EI to operator events, EOS observations, and read-only consumers. Inputs admit data and events, outputs forward admitted activations or retain model results, and monitors expose health and observations.

## Detailed references

**[EI bridge inputs][doc:node.ei-bridge.input].** Admit arm observations and operator activations.

**[EI gateway link][doc:node.ei-bridge.link].** Carry explicitly supplied EOS resource, health and result records.

**[EI bridge monitors][doc:node.ei-bridge.monitor].** Expose read-only arm observations and health status.

**[EI bridge outputs][doc:node.ei-bridge.output].** Forward activations and carry retained model results.

Continue with [Translate model answers and submit robot commands][doc:nodes.ei.bridge.command].

<!-- doc-links:start -->
[doc:node.ei-bridge.input]: <bridge/input.md>
[doc:node.ei-bridge.link]: <bridge/link.md>
[doc:node.ei-bridge.monitor]: <bridge/monitor.md>
[doc:node.ei-bridge.output]: <bridge/output.md>
[doc:nodes.ei.bridge.command]: <bridge/command.md>
[doc:nodes.ei.bridge:zh]: <../../../../docs_cn/specs/node/ei/bridge_cn.md>
[doc:system.overview]: <../../../architecture.md>
<!-- doc-links:end -->
