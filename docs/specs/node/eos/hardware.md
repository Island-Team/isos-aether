<a id="eos-built-in-hardware"></a>

# Control and observe the mock arm

The mock arm accepts absolute joint targets and publishes observations on a separate sampling path. Use the observer to read that sampler independently and the status pool to expose an admitted resource on demand.

## Detailed references

**[Mock hardware nodes][doc:node.eos-hardware.mock].** Expose the six-joint adapter and its independent observer. **[Hardware status nodes][doc:node.eos-hardware.status].** Read retained hardware observations.



<!-- doc-links:start -->
[doc:node.eos-hardware.mock]: <hardware/mock.md>
[doc:node.eos-hardware.status]: <hardware/status.md>
<!-- doc-links:end -->
