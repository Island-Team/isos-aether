<a id="eos-demo-skill"></a>

# Generate a joint target from a mock-arm activation

One activation prepares one target for the mock arm. The demo skill reads the current six-joint snapshot, adds its fixed offsets and sends the resulting absolute joint positions to Dispatcher for admission.

## Detailed references

**[Demo skill nodes][doc:node.eos-skill.demo].** Turn one admitted activation and current joint state into one target.



<!-- doc-links:start -->
[doc:node.eos-skill.demo]: <skill/demo.md>
<!-- doc-links:end -->
