<a id="eos-built-in-hardware"></a>

# Control and observe the mock arm

[中文][doc:nodes.eos.hardware:zh] | [System architecture][doc:system.overview] > Control and observe the mock arm

EOS Hardware accepts admitted device commands and produces typed observations. For the mock arm, Dispatcher supplies absolute joint targets to the arm adapter. The arm samples its state independently, and the arm observer exposes those measurements to the observation path. [Mock hardware][doc:node.eos-hardware.mock], [Dispatcher parts][doc:nodes.eos.dispatcher]

## How the nodes work together

The hardware status reader reads the latest admitted sample for its selected source. Pool writers and exporters can carry observations onward to other nodes and owners. Readers share retained samples, with capture driven by the producer. The direct-call mock camera is an independent image source for library callers. [Hardware status][doc:node.eos-hardware.status], [EOS pools][doc:nodes.eos.pool]

EOS Speak forwards model reply text through the owner interface to Workbench. This node has no actuator input. [Speech][doc:node.ei-bridge.output]

<!-- doc-links:start -->
[doc:node.ei-bridge.output]: <hardware/speech.md>
[doc:node.eos-hardware.mock]: <hardware/mock.md>
[doc:node.eos-hardware.status]: <hardware/status.md>
[doc:nodes.eos.dispatcher]: <dispatcher/parts.md#doc-nodes-eos-dispatcher>
[doc:nodes.eos.hardware:zh]: <../../../../docs_cn/specs/node/eos/hardware_cn.md>
[doc:nodes.eos.pool]: <pool.md>
[doc:system.overview]: <../../../architecture.md>
<!-- doc-links:end -->
