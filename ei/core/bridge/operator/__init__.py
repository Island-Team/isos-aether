"""Operator-facing EI bridge and northbound WebSocket projections.

The adapter serves the existing ``docs/api/server/ei.md#runtime`` wire routes.
It projects shared cognition, runtime health, EOS catalog, and result state;
it does not own mission or planning algorithms. Cognition and lower bridge
modules do not import this adapter. System composition and launch connect it
to the runtime, while EOS transport lives in ``core/bridge/eos``.
"""

from ei.core.bridge.operator.northbound import (
  BACKEND_PATH,
  CHAT_PATH,
  CONTEXT_PATH,
  HEALTH_PATH,
  MISSIONS_COMMAND_PATH,
  MISSIONS_STREAM_PATH,
  MODEL_IO_PATH,
  PART_PATHS,
  PERCEPTIONS_PATH,
  PRIMITIVE_INVOKE_PATH,
  PRIMITIVES_PATH,
  PROMPTS_PATH,
  REVIEW_PATH,
  SKILLS_COMMAND_PATH,
  SKILLS_EXECUTION_PATH,
  SKILLS_PATH,
  HealthServer,
  NorthboundServer,
)
from ei.core.bridge.operator.state import ServerState
from ei.core.bridge.operator.store import (
  ContextStore,
  PartStore,
  PrimitivesStore,
  PromptsStore,
  SkillsStore,
)

__all__ = [
  "BACKEND_PATH",
  "CHAT_PATH",
  "CONTEXT_PATH",
  "HEALTH_PATH",
  "MISSIONS_COMMAND_PATH",
  "MISSIONS_STREAM_PATH",
  "MODEL_IO_PATH",
  "PART_PATHS",
  "PERCEPTIONS_PATH",
  "PRIMITIVES_PATH",
  "PRIMITIVE_INVOKE_PATH",
  "PROMPTS_PATH",
  "REVIEW_PATH",
  "SKILLS_COMMAND_PATH",
  "SKILLS_EXECUTION_PATH",
  "SKILLS_PATH",
  "ContextStore",
  "HealthServer",
  "NorthboundServer",
  "PartStore",
  "PrimitivesStore",
  "PromptsStore",
  "ServerState",
  "SkillsStore",
]
