<a id="eos-demo-skill"></a>

# Generate a joint target from a mock-arm activation

[中文][doc:nodes.eos.skill:zh] | [System architecture][doc:system.overview] > Generate a joint target from a mock-arm activation

The demo skill produces one mock-arm target for each activation. It reads the current six-joint snapshot, adds its fixed offsets, and sends the absolute joint target to Dispatcher for admission.

## Detailed references

**[Demo skill nodes][doc:node.eos-skill.demo].** Turn one admitted activation and current joint state into one target.

<!-- doc-links:start -->
[doc:node.eos-skill.demo]: <skill/demo.md>
[doc:nodes.eos.skill:zh]: <../../../../docs_cn/specs/node/eos/skill_cn.md>
[doc:system.overview]: <../../../architecture.md>
<!-- doc-links:end -->
