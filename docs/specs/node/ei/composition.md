<a id="ei-bridge-nodes"></a>

# Receive and forward EI observations and events

[中文][doc:nodes.ei.bridge:zh] | [System architecture][doc:system.overview] > Receive and forward EI observations and events

Mission admits operator activations and sends them to the EOS skill, which routes commands through Dispatcher admission. Cognition owns EOS observations, health monitoring, and speech. System hosts the model monitor carrier transfer for IsOS.

## Detailed references

**[EI bridge inputs][doc:node.ei-bridge.input].** Admit arm observations and operator activations.

**[EI gateway link][doc:node.ei-bridge.link].** Carry explicitly supplied EOS resource, health and result records.

**[EI bridge monitors][doc:node.ei-bridge.monitor].** Expose read-only arm observations and health status.

**[EI bridge outputs][doc:node.ei-bridge.output].** Publish speech and carry retained model results.

Continue with [Translate model answers and submit robot commands][doc:nodes.ei.bridge.command].

<!-- doc-links:start -->
[doc:node.ei-bridge.input]: <mission/input.md>
[doc:node.ei-bridge.link]: <cognition/link.md>
[doc:node.ei-bridge.monitor]: <cognition/monitor.md>
[doc:node.ei-bridge.output]: <cognition/output.md>
[doc:nodes.ei.bridge.command]: <mission/command.md>
[doc:nodes.ei.bridge:zh]: <../../../../docs_cn/specs/node/ei/composition_cn.md>
[doc:system.overview]: <../../../architecture.md>
<!-- doc-links:end -->
