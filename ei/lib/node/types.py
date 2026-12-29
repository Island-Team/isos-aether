"""Built-in definition and lifecycle values shared with EI's composition root."""

from __future__ import annotations

from collections.abc import Callable, Mapping
from dataclasses import dataclass, field
from functools import cached_property
from pathlib import Path
from typing import TYPE_CHECKING, Any, Protocol

from pydantic import BaseModel

from ei.lib.node.models import ExecutionSettings
from ei.lib.node.private_settings import (
  normalized_public_settings,
  private_fields,
  public_settings,
)

if TYPE_CHECKING:
  from ei.lib.node.diagnostics import NodeLogSink
  from ei.lib.prompt import EnvironmentPrompt

Emit = Callable[[dict[str, Any]], None]


class Node(Protocol):
  def input(self, value: dict[str, Any]) -> None: ...
  def ready(self) -> bool: ...
  def stop(self) -> None: ...


@dataclass(frozen=True)
class NodeContext:
  instance: dict[str, Any]
  run_id: str
  revision: str
  diagnostics: NodeLogSink | None = None
  environment_prompt: EnvironmentPrompt | None = None
  record_input: Callable[[str], None] | None = None
  path: str | None = None
  inputs_for: Callable[[str], dict[str, Any]] | None = None
  resource_paths: Mapping[str, Mapping[str, Path]] = field(default_factory=dict)

  @cached_property
  def environment(self) -> EnvironmentPrompt:
    """Managed Runs inject the applied template. Direct hosts use the factory file."""
    if self.environment_prompt is not None:
      return self.environment_prompt
    from ei.lib.config import load_environment_prompt
    from ei.lib.layout import Layout

    return load_environment_prompt(Layout.resolve(environ={}).ei_defaults)


@dataclass(frozen=True)
class NodeDefinition:
  """One trusted descriptor; importing it never constructs its runtime."""

  id: str
  catalog_factory: Callable[[str, str, str], dict[str, Any]]
  runtime_factory: str | None
  documentation: str
  settings_model: type[BaseModel] | None = None
  graph_error: str | None = None
  graph_inputs: frozenset[str] | None = None
  bridge: bool = False
  routes: tuple[dict[str, Any], ...] = ()
  data_types: tuple[dict[str, Any], ...] = ()
  validate_input_binding: (
    Callable[[dict[str, Any], str, list[dict[str, Any]]], None] | None
  ) = None

  owner_handlers: Mapping[str, Callable[..., Any]] = field(default_factory=dict)
  dependency_checks: Mapping[str, tuple[str, Callable[[], None]]] = field(
    default_factory=dict
  )

  @property
  def placement(self) -> tuple[str, str]:
    _, layer, group, _ = self.id.split(".", 3)
    return layer, group

  def catalog(self) -> dict[str, Any]:
    catalog = self.catalog_factory(self.id, *self.placement)
    if self.settings_model is not None:
      schema = self.settings_model.model_json_schema()
      fields = []
      private = private_fields(self.settings_model)
      for name, declared in schema["properties"].items():
        alternatives = [
          item for item in declared.get("anyOf", []) if item.get("type") != "null"
        ]
        if len(alternatives) > 1 or any(
          key in declared for key in ("exclusiveMinimum", "exclusiveMaximum")
        ):
          raise ValueError(f"unsupported built-in settings schema: {name}")
        field = alternatives[0] if alternatives else declared
        if "$ref" in field:
          reference = field["$ref"]
          if not reference.startswith("#/$defs/"):
            raise ValueError(f"unsupported built-in settings reference: {name}")
          field = schema["$defs"][reference.removeprefix("#/$defs/")]
        kind = field.get("type")
        if kind not in {"string", "number", "integer", "boolean", "array", "object"}:
          raise ValueError(f"unsupported built-in settings schema: {name}")
        value = {
          "name": name,
          "data_type": kind,
          "required": name in schema.get("required", []),
        }
        if name in private:
          value["private"] = True
          if private[name]:
            value["secret"] = True
          if any(item.get("type") == "null" for item in declared.get("anyOf", [])):
            value["nullable"] = True
        if kind == "string" and "enum" in field:
          value["choices"] = field["enum"]
        for source, target in (
          ("default", "default"),
          ("minimum", "min"),
          ("maximum", "max"),
          ("description", "description"),
          ("unit", "unit"),
        ):
          if (
            source in declared
            and declared[source] is not None
            and not (private.get(name, False) and source == "default")
          ):
            value[target] = declared[source]
        model_field = self.settings_model.model_fields[name]
        if model_field.default_factory is not None and not private.get(name, False):
          default = model_field.get_default(call_default_factory=True)
          value["default"] = (
            default.model_dump(mode="json")
            if isinstance(default, BaseModel)
            else default
          )
        fields.append(value)
      catalog["settings_fields"] = fields
    return catalog

  def validate_settings(self, settings: Any) -> dict[str, Any]:
    if self.settings_model is not None:
      validated = public_settings(self.settings_model, settings)
      execution = getattr(validated, "execution", None)
      if isinstance(execution, ExecutionSettings):
        unknown = set(execution.inputs) - self.input_names()
        if unknown:
          raise ValueError(
            f"execution settings reference undeclared inputs: {sorted(unknown)}"
          )
      return normalized_public_settings(self.settings_model, validated)
    if not isinstance(settings, dict) or settings:
      raise ValueError("built-in settings must be empty")
    return {}

  def input_names(self) -> set[str]:
    if self.graph_inputs is not None:
      return set(self.graph_inputs)
    return {port["name"] for port in self.catalog()["inputs"]}
