"""Shipped direct-only node declaration."""

from ei.lib.node import node
from ei.node.cognition.policy.policy import PolicySettings
from ei.node.node import DirectDeclaration


@node(
  "ei.cognition.policy.vla@v0.2",
  settings=PolicySettings,
  documentation="../../api/sdk/ei/library.md",
  graph_error="isolated_node_only",
  availability="requires_verified_model",
  package_required=True,
  implementation="built_in",
)
class Vla(DirectDeclaration):
  """Isolated EI cognition node; direct owner invocation only."""

  input_type = "vla_input@v0.2"
  output_type = "grounded_goal@v0.2"

  output_data_class = "proposal"
