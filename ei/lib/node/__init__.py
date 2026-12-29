"""Single-file authoring, schema compilation and supervised node execution."""

from __future__ import annotations

from typing import Any

from pydantic import BaseModel

from ei.lib.clock import SYSTEM_CLOCK, Clock
from ei.lib.node.bindings import input_sources
from ei.lib.node.datatype import DataTypeRegistry
from ei.lib.node.definition import CompiledNode, Setup, compile_node, module_nodes, node
from ei.lib.node.endpoints import BoundAction, Cancelled, EndpointContext
from ei.lib.node.models import (
  Codec,
  ExecutionSettings,
  Field,
  InputExecutionSettings,
  Payload,
  Settings,
  payload,
  shared_payload,
)
from ei.lib.node.package_types import package_payload
from ei.lib.node.private_settings import PrivateSettings
from ei.lib.node.runtime import Node, Publisher, Reject, Retry, Runtime
from ei.lib.node.types import Emit, NodeContext
from ei.lib.node.types import Node as NodeLifecycle

__all__ = [
  "BoundAction",
  "Cancelled",
  "Codec",
  "CompiledNode",
  "DataTypeRegistry",
  "Emit",
  "EndpointContext",
  "ExecutionSettings",
  "Field",
  "InputExecutionSettings",
  "Node",
  "NodeContext",
  "NodeLifecycle",
  "Payload",
  "PrivateSettings",
  "Publisher",
  "Reject",
  "Retry",
  "Runtime",
  "Settings",
  "Setup",
  "compile_node",
  "input_sources",
  "module_nodes",
  "node",
  "package_payload",
  "payload",
  "shared_payload",
  "start",
]


def start(
  node_class: type[Node[Any]],
  *,
  settings: BaseModel | dict[str, Any] | None = None,
  emit: Emit | None = None,
  run_id: str = "sdk-local",
  revision: str = "0" * 64,
  clock: Clock = SYSTEM_CLOCK,
) -> Runtime:
  """Start one locally owned instance; this does not grant deployment authority."""
  spec = compile_node(node_class)
  values = (
    settings.model_dump(exclude_unset=isinstance(settings, PrivateSettings))
    if isinstance(settings, BaseModel)
    else settings
  )
  if values is not None and not isinstance(values, dict):
    raise TypeError("SDK settings must be a model or object")
  context = NodeContext(
    {"node_type": spec.id, "settings": values if values is not None else {}},
    run_id,
    revision,
  )
  return Runtime(
    node_class, spec, context, emit if emit is not None else lambda _: None, clock=clock
  ).start()
