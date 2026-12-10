<a id="eos-built-in-hardware"></a>

# Control and observe the mock arm

[中文][doc:nodes.eos.hardware:zh] | [System architecture][doc:system.overview] > Control and observe the mock arm

The mock arm accepts absolute joint targets and samples observations separately. The observer reads the sampler, and the status pool exposes an admitted resource when a reader requests it.

## Detailed references

**[Mock hardware nodes][doc:node.eos-hardware.mock].** Expose the six-joint adapter and its independent observer.

**[Hardware status nodes][doc:node.eos-hardware.status].** Read retained hardware observations.

<!-- doc-links:start -->
[doc:node.eos-hardware.mock]: <hardware/mock.md>
[doc:node.eos-hardware.status]: <hardware/status.md>
[doc:nodes.eos.hardware:zh]: <../../../../docs_cn/specs/node/eos/hardware_cn.md>
[doc:system.overview]: <../../../architecture.md>
<!-- doc-links:end -->
