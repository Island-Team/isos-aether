"""Shipped direct-only node declaration."""

from ei.lib.node import node
from ei.node.cognition.policy.policy import PolicyHandler, PolicySettings
from ei.node.node import DirectDeclaration


@node(
  "ei.cognition.policy.vla@v0.2",
  settings=PolicySettings,
  documentation="ei/cognition/policy.mdx",
  graph_error="isolated_node_only",
  availability="requires_verified_model",
  package_required=True,
  implementation="built_in",
)
class Vla(DirectDeclaration):
  """Use a verified model in a direct call to ground an instruction in an image and robot state."""

  handler = PolicyHandler
  input_type = "vla_input@v0.2"
  output_type = "grounded_goal@v0.2"

  output_data_class = "proposal"
