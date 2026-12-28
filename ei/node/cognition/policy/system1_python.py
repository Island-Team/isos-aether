"""Shipped direct-only node declaration."""

from ei.lib.node import node
from ei.node.cognition.policy.policy import PolicyHandler, PolicySettings
from ei.node.node import DirectDeclaration


@node(
  "ei.cognition.policy.system1_python@v0.2",
  settings=PolicySettings,
  documentation="ei/cognition/policy.mdx",
  graph_error="isolated_node_only",
  availability="requires_verified_model",
  package_required=True,
  implementation="built_in",
)
class System1Python(DirectDeclaration):
  """Call a verified Python policy directly to turn a grounded goal into a motion proposal."""

  handler = PolicyHandler
  input_type = "grounded_goal@v0.2"
  output_type = "motion_proposal@v0.2"
  output_data_class = "proposal"
