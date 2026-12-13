"""Configuration loading from TOML settings and ordered Markdown prompts.

Implements the ``etc/`` contract from ``docs/specs/core/ei/supervision.md``: the config
root is resolved from ``--etc`` or ``EI_ETC`` at startup; a missing root
aborts launch before any module initializes. Launch-mode presets name external
EOS gRPC endpoints; resource and primitive routes are discovered at runtime.

Sits in ``ei/lib/``: imports no other ``ei`` module.
"""

from __future__ import annotations

import os
import tomllib
from pathlib import Path
from typing import Any, Literal

from pydantic import BaseModel, ConfigDict, Field, model_validator

from ei.lib.layout import Layout
from ei.lib.prompt import EnvironmentPrompt, read_prompt_document

DEFAULT_EI_PORT = 17001
DEFAULT_EOS_GRPC_PORT = 17002

__all__ = [
  "DEFAULT_EI_PORT",
  "DEFAULT_EOS_GRPC_PORT",
  "AgentPromptConfig",
  "BackendEndpointConfig",
  "ConsoleLogConfig",
  "CoordinationConfig",
  "DecisionConfig",
  "GatewayConfig",
  "LaunchConfig",
  "LaunchPolicyConfig",
  "LoggingConfig",
  "MemoryConfig",
  "MissionTemplateCatalog",
  "MissionTemplateConfig",
  "MissionTemplateStepConfig",
  "ModelConfig",
  "ModelSelection",
  "MonitorConfig",
  "PerceptionConfig",
  "PrimitivesConfig",
  "PriorityConfig",
  "PromptConfig",
  "PromptInstructionSection",
  "PromptSectionConfig",
  "ProposerConfig",
  "ServerConfig",
  "load_environment_prompt",
  "load_launch_config",
  "load_logging_config",
  "load_mission_templates",
  "load_mode_config",
  "load_model_bindings",
  "load_model_config",
  "load_model_selection",
  "load_prompt_config",
]


class ServerConfig(BaseModel):
  """Northbound bind address for the EI server (``config/ei.toml``)."""

  host: str = "127.0.0.1"
  port: int = Field(default=DEFAULT_EI_PORT, ge=1, le=65535)
  status_frequency_hz: float = Field(
    default=0.5,
    gt=0,
    description="health endpoint push rate in Hz (0.5 = one frame every 2s)",
  )


class GatewayConfig(BaseModel):
  """One native EOS gRPC listener, reached over TCP or a private UDS."""

  model_config = ConfigDict(extra="forbid", str_strip_whitespace=True)

  transport: Literal["tcp", "uds"] = "tcp"
  host: str | None = None
  grpc_port: int = Field(
    default=DEFAULT_EOS_GRPC_PORT,
    ge=1,
    le=65535,
  )
  path: str | None = None

  @model_validator(mode="after")
  def _valid_endpoint(self) -> GatewayConfig:
    if self.transport == "tcp":
      if not self.host:
        raise ValueError("TCP gateway requires a non-empty host")
      if self.path is not None:
        raise ValueError("TCP gateway cannot set a UDS path")
    else:
      if self.host is not None:
        raise ValueError("UDS gateway cannot set a TCP host")
      if (
        self.path is None
        or not Path(self.path).is_absolute()
        or ".." in Path(self.path).parts
      ):
        raise ValueError("UDS gateway path must be an absolute path without '..'")
    return self

  @property
  def endpoint(self) -> str:
    if self.transport == "uds":
      return f"unix://{self.path}"
    return f"{self.host}:{self.grpc_port}"


class AdmissionConfig(BaseModel):
  """EI-side ingest and queue admission rates."""

  parts_poll_frequency_hz: float = Field(
    default=10.0, gt=0, le=120, description="per-part GET poll fallback rate in Hz"
  )


class PrimitivesConfig(BaseModel):
  """Planner visibility policy for discovered EOS primitives."""

  model_config = ConfigDict(extra="forbid")

  expose_operator: bool = False


class ConsoleLogConfig(BaseModel):
  """Optional operational console output; files always use the shared policy."""

  model_config = ConfigDict(extra="forbid")

  enabled: bool = True
  level: Literal["DEBUG", "INFO", "WARNING", "ERROR"] | None = None


class LoggingConfig(BaseModel):
  """Logging sinks and verbosity (``[logging]`` in ``config/ei.toml``)."""

  model_config = ConfigDict(extra="forbid")

  level: Literal["DEBUG", "INFO", "WARNING", "ERROR"] = "INFO"
  detail: Literal["minimal", "standard", "verbose"] = "standard"
  flow_interval_ms: int = Field(default=1000, ge=100, le=60000)
  max_bytes: int = Field(default=8_388_608, ge=65536, le=100000000)
  backups: int = Field(default=5, ge=1, le=10)
  console: ConsoleLogConfig = Field(default_factory=ConsoleLogConfig)
  dedup: bool = Field(
    default=True,
    description="collapse identical repeated events in file sinks into counted lines",
  )
  dedup_window_s: float = Field(
    default=30.0,
    gt=0,
    description="identical event payloads inside this window are suppressed; "
    "the first occurrence after the window carries repeats=N",
  )
  dedup_capacity: int = Field(
    default=4096,
    ge=1,
    le=65_536,
    description="maximum distinct event identities retained by each sink",
  )


class ModelSelection(BaseModel):
  """Which ``models.toml`` binding to use (``[model]`` in ``config/ei.toml``)."""

  name: str = "local"


class PerceptionConfig(BaseModel):
  """EI-side perception settings (``[perception]`` in ``config/ei.toml``).

  The table is flat on the wire: ``capacity``/``history_per_kind`` are the
  admission bounds (the former ``[queue]`` section).
  """

  model_config = ConfigDict(extra="forbid")

  capacity: int = Field(default=64, ge=1, le=10_000, description="admission FIFO bound")
  history_per_kind: int = Field(
    default=8,
    ge=1,
    le=10_000,
    description="per-kind history depth for the perception-history prompt",
  )


class PriorityConfig(BaseModel):
  """Mission-table scoring weights (``[decision.priority]``, §3.9).

  ``score = w_urgency·urgency + w_value·value − w_cost·est_cost_s
  + w_age·min(age_s/age_tau_s, 1)``. Origin is a class, not a term —
  operator missions always outrank self-proposed ones regardless of score.
  """

  w_urgency: float = Field(default=1.0, ge=0)
  w_value: float = Field(default=1.0, ge=0)
  w_cost: float = Field(default=0.001, ge=0, description="per estimated second")
  w_age: float = Field(default=0.25, ge=0)
  age_tau_s: float = Field(default=300.0, gt=0)
  default_cost_s: float = Field(
    default=60.0, gt=0, description="cost fallback when no similar plan is recalled"
  )
  operator_urgency: float = Field(default=0.8, ge=0, le=1)
  operator_value: float = Field(default=0.8, ge=0, le=1)
  preempt_margin: float = Field(
    default=0.5,
    ge=0,
    description="score margin a same-class pending mission needs to preempt at a step boundary",
  )
  max_preemptions: int = Field(
    default=2,
    ge=0,
    description="per-mission cap; beyond it the mission fails rather than ping-pong",
  )


class ProposerConfig(BaseModel):
  """Autonomous mission origination (``[decision.proposer]``, §3.9)."""

  enabled: bool = Field(
    default=True, description="register the perception-driven mission proposer"
  )
  idle_reflect_interval_s: float = Field(
    default=30.0,
    gt=0,
    description="idle-time reflection period when no mission runs and the table is empty",
  )
  min_proposal_interval_s: float = Field(
    default=5.0, ge=0, description="debounce between proposal passes; 0 = none"
  )
  max_self_pending: int = Field(
    default=4, ge=0, description="pending self-originated missions allowed at once"
  )
  proposal_token_budget: int = Field(
    default=0,
    ge=0,
    description="invocation-policy budget for proposer model calls; 0 = unlimited (§3.8)",
  )
  proposal_max_tokens: int = Field(
    default=4096,
    ge=64,
    description=(
      "completion bound for one proposal reply; reasoning models spend tokens"
      " on chain-of-thought before the JSON, so keep this generous"
    ),
  )


class CoordinationConfig(BaseModel):
  """Primitive-market coordination (``[decision.coordination]`` in ei.toml).

  Off by default: the serial dual-model planner path is the mission contract.
  Enabled, the coordinator replaces the decision subsystem — missions
  decompose into stored profiles (§3.3), ready steps are auctioned to
  (backend, part) bidders (§3.5), and each executor serializes its own
  calls through the execution service — one executing step per executor, many
  executors in parallel.
  """

  enabled: bool = Field(
    default=False, description="replace the serial planner with the §3.5 market"
  )
  epsilon: float = Field(
    default=0.25,
    gt=0,
    description="auction epsilon — the optimality/latency dial (§3.5)",
  )
  congestion: float = Field(
    default=0.1,
    ge=0,
    description="lambda: price per second of a bidder's committed load",
  )
  board_capacity: int = Field(
    default=8, ge=1, le=1024, description="concurrent job bound on the task board"
  )
  rediscovery_interval_s: float = Field(
    default=30.0,
    ge=0,
    description=(
      "fleet rediscovery cadence: refresh each backend's primitive catalog "
      "and fold the result into the live market — a robot that "
      "was down at launch, rebooted with new parts, or disappeared is "
      "reflected without a restart; 0 keeps launch-time discovery only"
    ),
  )


class DecisionControllerConfig(BaseModel):
  """Fast non-reasoning controller lane."""

  model_config = ConfigDict(extra="forbid")

  model: str = Field(
    default="gemma4-fast", min_length=1, description="fast model binding name"
  )
  max_tokens: int = Field(default=512, ge=32, le=8192)
  reasoning_effort: Literal["none"] = "none"


class DecisionReasonerConfig(BaseModel):
  """Slow semantic-planning lane invoked only by the fast controller."""

  model_config = ConfigDict(extra="forbid")

  model: str = Field(
    default="gemma4-reasoning", min_length=1, description="reasoning model binding name"
  )
  max_tokens: int = Field(default=8192, ge=128)
  reasoning_effort: Literal["low", "medium", "high"] = "high"


class DecisionConfig(BaseModel):
  """Mission planner bounds (``[decision]`` in ``config/ei.toml``).

  The shipped runtime is continuous: step and token bounds default to
  unlimited, while consecutive invalid model replies are bounded and transport
  failures retry with capped backoff. Optional positive execution bounds are
  operator planning policy.
  """

  model_config = ConfigDict(extra="forbid")

  max_steps: int = Field(
    default=0,
    ge=0,
    description="hard mission-step bound; 0 = unlimited",
  )
  max_invalid_replies: int = Field(
    default=3,
    ge=1,
    description="consecutive invalid controller completions before mission failure",
  )
  model_retry_initial_s: float = Field(
    default=1.0,
    gt=0,
    description=(
      "first delay after a model transport failure; shutdown and priority "
      "interrupts cancel the retry wait"
    ),
  )
  model_retry_max_s: float = Field(
    default=30.0,
    gt=0,
    description="maximum exponential-backoff delay for model transport retries",
  )
  temperature: float = Field(default=0.2, ge=0, le=2)
  step_timeout_s: float = Field(
    default=30.0, gt=0, description="per-step egress timeout enforced by the planner"
  )
  mission_capacity: int = Field(
    default=8, ge=1, le=1024, description="pending mission queue bound"
  )
  mission_preload: bool = Field(
    default=False,
    description="restore persisted non-terminal missions when a fresh process launches",
  )
  load_mission_templates: bool = Field(
    default=False,
    description="load model-selectable canonical Missions from missions.toml",
  )
  recall_limit: int = Field(
    default=3,
    ge=0,
    le=16,
    description="prior plans recalled into the prompt before decomposition; 0 disables",
  )
  mission_token_budget: int = Field(
    default=0,
    ge=0,
    description=(
      "invocation-policy budget: total model tokens per mission before further"
      " calls are denied; 0 = unlimited (docs/specs/core/ei/supervision.md)"
    ),
  )
  min_call_interval_s: float = Field(
    default=0.0,
    ge=0,
    description=(
      "invocation-policy cooldown between ordinary model calls; fault interrupts"
      " bypass it; 0 = no cooldown (docs/specs/core/ei/supervision.md)"
    ),
  )
  controller: DecisionControllerConfig = Field(default_factory=DecisionControllerConfig)
  reasoner: DecisionReasonerConfig = Field(default_factory=DecisionReasonerConfig)
  priority: PriorityConfig = Field(default_factory=PriorityConfig)
  proposer: ProposerConfig = Field(default_factory=ProposerConfig)
  coordination: CoordinationConfig = Field(default_factory=CoordinationConfig)

  @model_validator(mode="after")
  def _distinct_cognition_bindings(self) -> DecisionConfig:
    if self.controller.model == self.reasoner.model:
      raise ValueError("controller and reasoner must use distinct model bindings")
    return self


class MemoryConfig(BaseModel):
  """Vector recall and docs-corpus settings (``[memory]`` in ``config/ei.toml``).

  Both recall paths ride the sqlite-vec index in ``core/memory``; when the
  extra is absent the composition root passes no index and recall degrades
  to keyword search without breaking startup.
  """

  vector_recall: bool = Field(
    default=True,
    description="build the sqlite-vec recall index at launch when available",
  )
  docs_corpus: str = Field(
    default="",
    description=(
      "directory of plain .md/.txt files indexed for docs RAG "
      "(relative to the resolved docs/ei root, so '.' selects all EI "
      "documentation, or absolute); empty disables docs retrieval"
    ),
  )


class LaunchPolicyConfig(BaseModel):
  """Top-level process and backend activation switches (``[launch]``)."""

  backend: bool = True
  memory: bool = True


class MonitorConfig(BaseModel):
  """Backend connectivity and mission progress settings (``[monitor]`` in ``config/ei.toml``)."""

  heartbeat_interval_s: float = Field(default=5.0, gt=0)
  failure_threshold: int = Field(
    default=3, ge=1, description="consecutive heartbeat failures before escalation"
  )
  stall_timeout_s: float = Field(
    default=60.0,
    gt=0,
    description="running mission with no fresh primitive result this long is a deviation",
  )


class PromptSectionConfig(BaseModel):
  """One prompt slot mapped to an observation kind.

  ``priority`` orders survival under token-budget pressure: higher values are
  kept longer; equal values drop in config order (earliest first). Runtime
  change frequency independently orders stable dynamic content before volatile
  content so priority does not destabilize the cacheable prefix.
  """

  kind: str
  dynamic: Literal[True] = True
  format: str = Field(description="render template; must contain {data}")
  empty: str = "no data received"
  omitted: str = Field(
    default="[{kind} omitted: token budget]",
    description="fallback line rendered when budget truncation drops this section",
  )
  priority: int = Field(
    default=0,
    description="higher values survive token-budget truncation longer",
  )
  enabled: bool = True

  @model_validator(mode="after")
  def _format_contains_data(self) -> PromptSectionConfig:
    if "{data}" not in self.format:
      raise ValueError(f"prompt section {self.kind!r}: format must contain {{data}}")
    return self

  @model_validator(mode="after")
  def _omitted_renders(self) -> PromptSectionConfig:
    try:
      self.omitted.format(kind=self.kind)
    except (KeyError, IndexError, ValueError) as exc:
      raise ValueError(
        f"prompt section {self.kind!r}: omitted template is invalid: {exc}"
      ) from exc
    return self


class PromptInstructionSection(BaseModel):
  """Named section of the system prompt source file."""

  name: str = Field(min_length=1)
  text: str = Field(min_length=1)
  dynamic: Literal[False] = False
  priority: int = 0


class MissionTemplateStepConfig(BaseModel):
  """One protected semantic outcome in a configured Mission template."""

  model_config = ConfigDict(extra="forbid", str_strip_whitespace=True)

  id: str = Field(min_length=1, pattern=r"^[a-z][a-z0-9-]*$")
  outcome: str = Field(min_length=1)
  required: bool = True
  after: list[str] = Field(default_factory=list)
  terminal: bool = False

  @model_validator(mode="after")
  def _valid_dependencies(self) -> MissionTemplateStepConfig:
    if self.id in self.after:
      raise ValueError(f"template step {self.id!r} cannot depend on itself")
    if len(self.after) != len(set(self.after)):
      raise ValueError(f"template step {self.id!r} has duplicate dependencies")
    if self.terminal and not self.required:
      raise ValueError(f"terminal template step {self.id!r} must be required")
    return self


class MissionTemplateConfig(BaseModel):
  """One named canonical Mission and its protected initial semantic plan."""

  model_config = ConfigDict(extra="forbid", str_strip_whitespace=True)

  id: str = Field(min_length=1, pattern=r"^[a-z][a-z0-9_]*$")
  version: int = Field(ge=1)
  description: str = Field(min_length=1)
  mission: str = Field(min_length=1)
  steps: list[MissionTemplateStepConfig] = Field(min_length=1)

  @model_validator(mode="after")
  def _valid_plan(self) -> MissionTemplateConfig:
    step_ids = [step.id for step in self.steps]
    if len(step_ids) != len(set(step_ids)):
      raise ValueError(f"Mission template {self.id!r} has duplicate step IDs")
    known = set(step_ids)
    for step in self.steps:
      unknown = sorted(set(step.after) - known)
      if unknown:
        raise ValueError(
          f"Mission template {self.id!r} step {step.id!r} has unknown "
          f"dependencies: {', '.join(unknown)}"
        )

    by_id = {step.id: step for step in self.steps}
    visiting: set[str] = set()
    visited: set[str] = set()

    def visit(step_id: str) -> None:
      if step_id in visiting:
        raise ValueError(f"Mission template {self.id!r} contains a dependency cycle")
      if step_id in visited:
        return
      visiting.add(step_id)
      for dependency in by_id[step_id].after:
        visit(dependency)
      visiting.remove(step_id)
      visited.add(step_id)

    for step_id in step_ids:
      visit(step_id)
    return self


class MissionTemplateCatalog(BaseModel):
  """Strict configured whitelist of model-selectable Mission templates."""

  model_config = ConfigDict(extra="forbid")

  templates: list[MissionTemplateConfig] = Field(default_factory=list)

  @model_validator(mode="after")
  def _unique_templates(self) -> MissionTemplateCatalog:
    ids = [template.id for template in self.templates]
    if len(ids) != len(set(ids)):
      raise ValueError("Mission template IDs must be unique")
    return self

  def resolve(self, template_id: str) -> MissionTemplateConfig | None:
    """Return one configured template by exact ID."""
    return next(
      (template for template in self.templates if template.id == template_id), None
    )


class AgentPromptConfig(BaseModel):
  """Static instructions and lane-specific dynamic sections for one model lane."""

  sections: list[PromptInstructionSection] = Field(default_factory=list)
  dynamic_sections: list[PromptSectionConfig] = Field(default_factory=list)

  @model_validator(mode="after")
  def _valid_sections(self) -> AgentPromptConfig:
    names = [section.name for section in self.sections]
    if not names or len(names) != len(set(names)):
      raise ValueError("agent prompt sections must be non-empty and unique")
    dynamic_names = [section.kind for section in self.dynamic_sections]
    if len(dynamic_names) != len(set(dynamic_names)):
      raise ValueError("agent dynamic prompt sections must be unique")
    return self

  @property
  def instruction(self) -> str:
    """Render static sections in document order."""
    return "\n\n".join(
      f"{section.name.replace('_', ' ').title()}:\n{section.text.strip()}"
      for section in self.sections
    )


class PromptConfig(BaseModel):
  """Model lanes and the Environment template from ``config/prompt.md``."""

  environment: EnvironmentPrompt | None = None

  version: str = "4"
  token_budget: int = Field(default=32768, ge=256)
  context: list[PromptSectionConfig]
  planner: AgentPromptConfig
  reasoner: AgentPromptConfig
  summarizer: AgentPromptConfig
  proposer: AgentPromptConfig
  profile_writer: AgentPromptConfig

  @model_validator(mode="after")
  def _unique_sections(self) -> PromptConfig:
    dynamic = [section.kind for section in self.context] + [
      section.kind
      for lane in (
        self.planner,
        self.reasoner,
        self.summarizer,
        self.proposer,
        self.profile_writer,
      )
      for section in lane.dynamic_sections
    ]
    if not dynamic or len(dynamic) != len(set(dynamic)):
      raise ValueError("dynamic prompt section names must be globally unique")
    static = [
      f"{lane}.{section.name}"
      for lane in (
        "planner",
        "reasoner",
        "summarizer",
        "proposer",
        "profile_writer",
      )
      for section in getattr(self, lane).sections
    ]
    if len(static) != len(set(static)):
      raise ValueError("static prompt section names must be unique per lane")
    return self


class ModelConfig(BaseModel):
  """Decision-model binding in combined ei.toml or legacy models.toml."""

  endpoint: str
  model: str
  api_key_env: str = "EI_MODEL_API_KEY"
  timeout_seconds: float = Field(default=60.0, gt=0)
  connect_timeout_seconds: float = Field(default=2.0, gt=0)
  max_request_bytes: int = Field(default=16 * 1024 * 1024, ge=1)
  max_response_bytes: int = Field(default=16 * 1024 * 1024, ge=1)
  max_line_bytes: int = Field(default=1024 * 1024, ge=1)
  context_window_tokens: int = Field(
    default=262144,
    ge=4096,
    description="maximum input plus output tokens accepted by the model",
  )
  max_tokens: int = Field(default=2048, ge=1)
  send_max_tokens: bool = Field(
    default=True,
    description="include max_tokens in completion requests",
  )
  temperature: float | None = Field(
    default=None,
    ge=0,
    le=2,
    description=(
      "pin the request temperature when the endpoint only accepts one value"
      " (reasoning models such as kimi-k2.6 allow only 1); overrides caller"
    ),
  )
  send_temperature: bool = Field(
    default=True,
    description="include temperature in completion requests",
  )
  reasoning_effort: Literal["none", "low", "medium", "high"] | None = Field(
    default=None,
    description=(
      "provider-neutral reasoning mode; clients map it to the endpoint's wire format"
    ),
  )
  reasoning_options: list[Literal["none", "low", "medium", "high"]] = Field(
    default_factory=list,
    description="reasoning modes this binding permits the planner to select",
  )

  @model_validator(mode="after")
  def _completion_fits_context_window(self) -> ModelConfig:
    if self.max_tokens >= self.context_window_tokens:
      raise ValueError("model max_tokens must be smaller than context_window_tokens")
    return self


class BackendEndpointConfig(BaseModel):
  """One configured EOS endpoint with a stable EI robot alias."""

  model_config = ConfigDict(extra="forbid", str_strip_whitespace=True)

  id: str = Field(min_length=1)
  gateway: GatewayConfig
  type: str | None = None
  name: str | None = None
  intro: str | None = None


class ModeConfig(BaseModel):
  """One resolved [modes.<name>] preset from combined/legacy EI settings.

  The backend-facing half of the configuration: external EOS gRPC endpoint,
  ingest rates, operator policy, and optional fleet endpoint aliases.
  """

  mode: str
  gateway: GatewayConfig
  admission: AdmissionConfig
  primitives: PrimitivesConfig = Field(default_factory=PrimitivesConfig)
  backends: list[BackendEndpointConfig] = Field(default_factory=list)


class LaunchConfig(BaseModel):
  """Resolved launch configuration for one mode preset."""

  mode: str
  launch: LaunchPolicyConfig = Field(default_factory=LaunchPolicyConfig)
  server: ServerConfig
  gateway: GatewayConfig
  admission: AdmissionConfig = Field(default_factory=AdmissionConfig)
  primitives: PrimitivesConfig = Field(default_factory=PrimitivesConfig)
  logging: LoggingConfig = LoggingConfig()
  decision: DecisionConfig = Field(default_factory=DecisionConfig)
  memory: MemoryConfig = Field(default_factory=MemoryConfig)
  monitor: MonitorConfig = Field(default_factory=MonitorConfig)
  perception: PerceptionConfig = Field(default_factory=PerceptionConfig)
  prompts: PromptConfig
  missions: MissionTemplateCatalog = Field(default_factory=MissionTemplateCatalog)
  backends: list[BackendEndpointConfig] = Field(default_factory=list)

  def endpoints(self) -> list[BackendEndpointConfig]:
    """Resolve the backend endpoint list the pipeline wires one client for.

    An empty list synthesizes the default alias for the mode-level endpoint.
    """
    if not self.backends:
      return [BackendEndpointConfig(id="default", gateway=self.gateway)]
    return list(self.backends)


def _builtin_settings() -> dict[str, Any]:
  """Portable product defaults; user TOML contains optional overrides only.

  Generic validated models retain their reusable constructor defaults. This
  named product preset selects the shipped model lanes and external EOS modes
  without discovering an endpoint or starting any service.
  """
  lanes: tuple[tuple[str, int, Literal["none", "high"]], ...] = (
    ("gemma4-fast", 512, "none"),
    ("gemma4-reasoning", 8192, "high"),
  )
  models = {
    name: ModelConfig(
      endpoint="http://127.0.0.1:18011/v1",
      model="Gemma4-26B",
      api_key_env="",
      timeout_seconds=120,
      max_tokens=tokens,
      reasoning_effort=effort,
      reasoning_options=[effort],
    ).model_dump(exclude_none=True)
    for name, tokens, effort in lanes
  }
  modes = {
    name: ModeConfig(
      mode=name,
      gateway=GatewayConfig(host="127.0.0.1"),
      admission=AdmissionConfig(),
      backends=backends,
    ).model_dump(exclude={"mode"}, exclude_none=True)
    for name, backends in (
      ("live", []),
      (
        "fleet",
        [
          BackendEndpointConfig(
            id=f"robot-{index}",
            name=f"robot {index}",
            gateway=GatewayConfig(host="127.0.0.1", grpc_port=port),
          )
          for index, port in ((1, 17013), (2, 17023))
        ],
      ),
    )
  }
  return {
    "default": "live",
    "launch": LaunchPolicyConfig(memory=False).model_dump(),
    "server": ServerConfig(status_frequency_hz=2).model_dump(),
    "model": ModelSelection(name="gemma4-fast").model_dump(),
    "perception": PerceptionConfig().model_dump(),
    "decision": DecisionConfig(
      controller=DecisionControllerConfig(max_tokens=128),
      proposer=ProposerConfig(proposal_max_tokens=256),
    ).model_dump(),
    "memory": MemoryConfig(docs_corpus=".").model_dump(),
    "monitor": MonitorConfig(stall_timeout_s=150).model_dump(),
    "logging": LoggingConfig().model_dump(),
    "models": models,
    "modes": modes,
  }


class ConfigError(Exception):
  """Raised when the config root or a required binding cannot be resolved."""


def _load_toml(path: Path) -> dict[str, object]:
  with path.open("rb") as fh:
    return tomllib.load(fh)


def _deep_merge(base: dict[str, Any], override: dict[str, Any]) -> dict[str, Any]:
  """Recursively overlay dictionaries while replacing non-dictionary values."""
  merged = dict(base)
  for key, value in override.items():
    if isinstance(value, dict) and isinstance(merged.get(key), dict):
      merged[key] = _deep_merge(merged[key], value)
    else:
      merged[key] = value
  return merged


def _table(entry: dict[str, object], key: str) -> dict[str, object]:
  raw = entry.get(key, {})
  return raw if isinstance(raw, dict) else {}


def resolve_etc_root(etc: str | None, *, layout: Layout | None = None) -> Path:
  """Resolve EI config without depending on the current working directory.

  An explicit component root wins, followed by the ``EI_ETC`` override.
  A relative value is interpreted below the checkout prefix; otherwise the
  shared Island layout selects ``etc/ei``.

  Args:
    etc: Explicit EI component-config root, if provided.
    layout: Already-resolved product layout from the composition root. Absolute
      component roots do not require it.
  """
  selected = etc or os.environ.get("EI_ETC")
  if selected is None:
    resolved_layout = layout or Layout.resolve()
    root = resolved_layout.component_etc("ei")
  else:
    root = Path(selected)
    if not root.is_absolute():
      resolved_layout = layout or Layout.resolve()
      root = resolved_layout.prefix / root
  root = root.expanduser().resolve()
  if not root.is_dir():
    raise ConfigError(f"config root not found: {root}")
  return root


def _defaults_root(defaults: Path | str | None) -> Path:
  """Resolve the immutable EI factory-config root."""
  if defaults is None:
    root = Layout.resolve().ei_defaults
  else:
    root = Path(defaults).expanduser()
    if not root.is_absolute():
      raise ConfigError(f"factory config root must be absolute: {defaults}")
  root = root.resolve()
  if not root.is_dir():
    raise ConfigError(f"factory config root not found: {root}")
  return root


def _optional_config_doc(path: Path) -> dict[str, Any]:
  """Read an optional regular TOML file without hiding invalid local sources."""
  if not path.exists():
    if path.is_symlink():
      raise ConfigError(f"configuration source is a broken link: {path}")
    return {}
  if not path.is_file():
    raise ConfigError(f"configuration source must be a regular file: {path}")
  return _load_toml(path)


def _config_doc(
  root: Path, relative: str | Path, defaults: Path | str | None
) -> dict[str, Any]:
  """Merge one factory TOML document with its deployment overlay."""
  factory_file = _defaults_root(defaults) / relative
  overlay_file = root / relative
  base = _optional_config_doc(factory_file)
  overlay = _optional_config_doc(overlay_file)
  merged = _deep_merge(base, overlay)
  return merged


def _settings_with_defaults(explicit: dict[str, Any]) -> dict[str, Any]:
  """Fill product defaults without crossing a gateway transport variant.

  Only inherited built-in TCP fields are removed for an explicit UDS endpoint.
  Conflicting fields from explicit documents remain intact for validation.
  """
  defaults = _builtin_settings()
  mode_overrides = explicit.get("modes", {})
  if isinstance(mode_overrides, dict):
    for name, mode in mode_overrides.items():
      if not isinstance(mode, dict) or name not in defaults["modes"]:
        continue
      gateway = mode.get("gateway")
      inherited = defaults["modes"][name]["gateway"]
      if (
        isinstance(gateway, dict)
        and "transport" in gateway
        and gateway["transport"] != inherited["transport"]
      ):
        defaults["modes"][name]["gateway"] = {}
  return _deep_merge(defaults, explicit)


def _settings_doc(
  root: Path,
  module: str,
  defaults: Path | str | None,
  *,
  profile_mode: str | None = None,
) -> dict[str, Any]:
  """Compose explicit source precedence, then fill the built-in preset.

  A selected legacy factory profile supplies a mode when no factory inline mode
  exists. Factory ei.toml and the legacy module follow, then local ei.toml,
  local legacy module and the selected local profile. Defaults fill that result.
  """
  factory = _defaults_root(defaults)
  relatives = ("ei.toml",) if module == "ei.toml" else ("ei.toml", module)
  factory_document: dict[str, Any] = {}
  for relative in relatives:
    factory_document = _deep_merge(
      factory_document, _optional_config_doc(factory / relative)
    )
  document: dict[str, Any] = {}
  if profile_mode is not None:
    profile = _profile_file(factory, profile_mode)
    inline = factory_document.get("modes", {})
    if profile is not None and (
      not isinstance(inline, dict) or profile_mode not in inline
    ):
      profile_document = _load_toml(profile)
      if profile_document:
        profile_modes = profile_document.get("modes")
        if not isinstance(profile_modes, dict):
          raise ConfigError(
            f"factory profile for {profile_mode!r} [modes] must be a table"
          )
        if not isinstance(profile_modes.get(profile_mode), dict):
          raise ConfigError(
            f"factory profile for {profile_mode!r} must define "
            f"[modes.{profile_mode}] as a table"
          )
        document = profile_document
  document = _deep_merge(document, factory_document)
  for relative in relatives:
    document = _deep_merge(document, _optional_config_doc(root / relative))
  if profile_mode is not None:
    profile = _profile_file(root, profile_mode)
    if profile is not None:
      profile_modes = _load_toml(profile).get("modes", {})
      if not isinstance(profile_modes, dict):
        raise ConfigError(f"profile for {profile_mode!r} [modes] must be a table")
      overlay_entry = profile_modes.get(profile_mode, {})
      if not isinstance(overlay_entry, dict):
        raise ConfigError(f"profile for {profile_mode!r} must be a table")
      modes = document.get("modes", {})
      if not isinstance(modes, dict):
        raise ConfigError("EI settings [modes] must be a table")
      entry = modes.get(profile_mode)
      if entry is not None and not isinstance(entry, dict):
        raise ConfigError(f"mode {profile_mode!r} must be a table")
      document = _deep_merge(document, {"modes": {profile_mode: overlay_entry}})
  return _settings_with_defaults(document)


def _profile_file(root: Path, mode: str) -> Path | None:
  """Return an actual profile; commented examples never supply runtime values."""
  directory = root / "profiles"
  if directory.exists() and not directory.is_dir():
    raise ConfigError(f"profile configuration root must be a directory: {directory}")
  candidate = directory / f"{mode}.toml"
  if candidate.exists() or candidate.is_symlink():
    _optional_config_doc(candidate)
    return candidate
  return None


def load_environment_prompt(root: Path) -> EnvironmentPrompt:
  """Validate the exact applied Markdown file, without consulting live overlays."""
  prompts = PromptConfig.model_validate(read_prompt_document(root / "prompt.md"))
  if prompts.environment is None:
    raise ConfigError("prompt.md is missing the Environment template")
  return prompts.environment


def load_prompt_config(
  etc: str | Path | None = None,
  *,
  defaults: Path | str | None = None,
) -> PromptConfig:
  """Select one complete Markdown document, preferring the deployment copy."""
  root = resolve_etc_root(str(etc) if isinstance(etc, Path) else etc)
  markdown = root / "prompt.md"
  if not markdown.exists() and not markdown.is_symlink():
    markdown = _defaults_root(defaults) / "prompt.md"
  if not markdown.exists() and not markdown.is_symlink():
    raise ConfigError(f"prompt config not found in {root} or selected factory root")
  try:
    return PromptConfig.model_validate(read_prompt_document(markdown))
  except ValueError as error:
    raise ConfigError(f"invalid prompt.md: {error}") from error


def load_mission_templates(
  etc: str | Path | None = None,
) -> MissionTemplateCatalog:
  """Load the optional strict Mission-template catalog from ``etc/ei``."""
  root = resolve_etc_root(str(etc) if isinstance(etc, Path) else etc)
  template_file = root / "missions.toml"
  if not template_file.is_file():
    return MissionTemplateCatalog()
  try:
    return MissionTemplateCatalog.model_validate(_load_toml(template_file))
  except ValueError as exc:
    raise ConfigError(
      f"invalid Mission template config {template_file}: {exc}"
    ) from exc


def load_mode_config(
  etc: str | Path | None = None,
  mode: str | None = None,
  *,
  defaults: Path | str | None = None,
) -> ModeConfig:
  """Resolve an inline mode with optional legacy local profile overrides.

  Built-in product settings own the defaults; ei.toml can override settings,
  model bindings, default selection and [modes]. Legacy modes.toml remains an explicit override under the same root;
  profiles/<mode>.toml then overlays that mode. Example notes are never loaded.
  A legacy selected factory profile supplies a mode only when inline settings
  do not already define it. Explicit mode selection wins over the default.
  """
  root = resolve_etc_root(str(etc) if isinstance(etc, Path) else etc)
  factory_root = _defaults_root(defaults)
  modes_doc = _settings_doc(root, "modes.toml", factory_root)
  if not modes_doc:
    raise ConfigError(f"EI mode settings not found in {root} or {factory_root}")
  selected = mode or str(modes_doc.get("default", "live"))
  if selected == "sandbox":
    raise ConfigError("sandbox mode was removed; select an external EOS profile")
  # Built-in inline modes must not hide an explicitly selected legacy factory
  # profile. Resolve that lower-priority source before local overlays.
  modes_doc = _settings_doc(root, "modes.toml", factory_root, profile_mode=selected)
  modes = modes_doc.get("modes", {})
  if not isinstance(modes, dict):
    raise ConfigError("EI settings [modes] must be a table")
  mode_entry = modes.get(selected)
  if not isinstance(mode_entry, dict):
    raise ConfigError(
      f"unknown launch mode {selected!r}: no [modes.{selected}] in ei.toml, "
      "legacy modes.toml or selected profile"
    )

  removed = sorted({"tools", "capabilities"}.intersection(mode_entry))
  if removed:
    raise ConfigError(
      f"mode {selected!r} uses removed configuration: {', '.join(removed)}; "
      "configure [primitives] instead"
    )

  gateway_table = _table(mode_entry, "gateway")
  if not gateway_table:
    raise ConfigError(f"mode {selected!r} missing [gateway] table")

  backends = _parse_backends(mode_entry, selected)

  return ModeConfig(
    mode=selected,
    gateway=GatewayConfig.model_validate(gateway_table),
    admission=AdmissionConfig.model_validate(_table(mode_entry, "admission")),
    primitives=PrimitivesConfig.model_validate(_table(mode_entry, "primitives")),
    backends=backends,
  )


def _parse_backends(
  mode_entry: dict[str, object],
  mode: str,
) -> list[BackendEndpointConfig]:
  """Validate the optional external EOS endpoint list."""
  raw = mode_entry.get("backends", [])
  if not isinstance(raw, list):
    raise ConfigError(
      f"mode {mode!r}: [[modes.{mode}.backends]] must be a list of tables"
    )
  endpoints: list[BackendEndpointConfig] = []
  seen: set[str] = set()
  seen_gateways: set[str] = set()
  for entry in raw:
    if not isinstance(entry, dict):
      raise ConfigError(
        f"mode {mode!r}: each [[modes.{mode}.backends]] entry must be a table"
      )
    try:
      endpoint = BackendEndpointConfig.model_validate(entry)
    except ValueError as exc:
      raise ConfigError(f"mode {mode!r}: invalid backends entry: {exc}") from exc
    if endpoint.id in seen:
      raise ConfigError(f"mode {mode!r}: duplicate backend id {endpoint.id!r}")
    if endpoint.gateway.endpoint in seen_gateways:
      raise ConfigError(
        f"mode {mode!r}: duplicate backend gateway {endpoint.gateway.endpoint!r}"
      )
    seen.add(endpoint.id)
    seen_gateways.add(endpoint.gateway.endpoint)
    endpoints.append(endpoint)
  return endpoints


def load_launch_config(
  etc: str | None = None,
  mode: str | None = None,
  *,
  defaults: Path | str | None = None,
) -> LaunchConfig:
  """Load factory launch config with the resolved ``etc`` overlay applied."""
  root = resolve_etc_root(etc)

  ei_doc = _settings_doc(root, "ei.toml", defaults)
  removed = sorted({"tools", "capabilities"}.intersection(ei_doc))
  if removed:
    raise ConfigError(
      f"ei.toml uses removed configuration: {', '.join(removed)}; "
      "configure primitives in the selected mode profile"
    )
  for section in ("memory",):
    section_doc = ei_doc.get(section, {})
    if isinstance(section_doc, dict) and "enabled" in section_doc:
      raise ConfigError(
        f"[{section}].enabled was removed; use [launch] {section} = true|false"
      )
  launch_doc = ei_doc.get("launch", {})
  if "sandbox" in ei_doc or (isinstance(launch_doc, dict) and "sandbox" in launch_doc):
    raise ConfigError(
      "sandbox configuration was removed; configure external EOS endpoints"
    )
  launch_policy = LaunchPolicyConfig.model_validate(launch_doc)
  server = ServerConfig.model_validate(ei_doc.get("server", {}))
  log_cfg = LoggingConfig.model_validate(ei_doc.get("logging", {}))
  decision = DecisionConfig.model_validate(ei_doc.get("decision", {}))
  memory = MemoryConfig.model_validate(ei_doc.get("memory", {}))
  monitor = MonitorConfig.model_validate(ei_doc.get("monitor", {}))
  # The [perception] table is flat: capacity/history_per_kind (the former
  # [queue] section) land directly on PerceptionConfig.
  perception_table = ei_doc.get("perception", {})
  perception_doc: dict[str, object] = (
    dict(perception_table) if isinstance(perception_table, dict) else {}
  )
  perception = PerceptionConfig.model_validate(perception_doc)
  models_doc = _settings_doc(root, "models.toml", defaults)
  if "speech" in ei_doc or "speech" in models_doc:
    raise ConfigError("[speech] was removed from EI; configure ASR and TTS in EOS")
  raw_bindings = models_doc.get("models", {})
  bindings = (
    {
      name: ModelConfig.model_validate(entry)
      for name, entry in raw_bindings.items()
      if isinstance(entry, dict)
    }
    if isinstance(raw_bindings, dict)
    else {}
  )
  for lane, name, effort in (
    ("controller", decision.controller.model, decision.controller.reasoning_effort),
    ("reasoner", decision.reasoner.model, decision.reasoner.reasoning_effort),
  ):
    binding = bindings.get(name)
    if binding is None:
      raise ConfigError(f"decision {lane} model binding {name!r} is not configured")
    if effort not in binding.reasoning_options:
      raise ConfigError(
        f"decision {lane} binding {name!r} does not advertise reasoning mode {effort!r}"
      )
  prompts = load_prompt_config(root, defaults=defaults)
  missions = (
    load_mission_templates(root)
    if decision.load_mission_templates
    else MissionTemplateCatalog()
  )

  preset = load_mode_config(root, mode, defaults=defaults)

  return LaunchConfig(
    mode=preset.mode,
    launch=launch_policy,
    server=server,
    gateway=preset.gateway,
    admission=preset.admission,
    primitives=preset.primitives,
    logging=log_cfg,
    decision=decision,
    memory=memory,
    monitor=monitor,
    perception=perception,
    prompts=prompts,
    missions=missions,
    backends=preset.backends,
  )


def load_logging_config(
  etc: str | Path | None = None, *, defaults: Path | str | None = None
) -> LoggingConfig:
  """Load the repository-wide logging policy without composing the pipeline."""
  root = resolve_etc_root(str(etc) if isinstance(etc, Path) else etc)
  document = _settings_doc(root, "ei.toml", defaults)
  return LoggingConfig.model_validate(document.get("logging", {}))


def load_model_bindings(
  etc: str | None = None, *, defaults: Path | str | None = None
) -> dict[str, ModelConfig]:
  """Bindings in combined ei.toml plus legacy models.toml, keyed by name.

  Model bindings are independent of EOS primitive and skill discovery.
  """
  root = resolve_etc_root(etc)
  factory_root = _defaults_root(defaults)
  doc = _settings_doc(root, "models.toml", factory_root)
  models = doc.get("models", {})
  if not isinstance(models, dict):
    raise ConfigError("malformed model bindings in selected EI configuration")
  return {
    name: ModelConfig.model_validate(entry)
    for name, entry in models.items()
    if isinstance(entry, dict)
  }


def load_model_selection(
  etc: str | None = None, *, defaults: Path | str | None = None
) -> str | None:
  """The ``[model] name`` default selection from ``config/ei.toml``, if set."""
  root = resolve_etc_root(etc)
  ei_doc = _settings_doc(root, "ei.toml", defaults)
  return ModelSelection.model_validate(ei_doc.get("model", {})).name


def load_model_config(
  etc: str | None = None,
  name: str | None = None,
  *,
  defaults: Path | str | None = None,
) -> ModelConfig:
  """Load a named binding from combined settings and legacy model overrides."""
  root = resolve_etc_root(etc)
  selected = name or load_model_selection(etc, defaults=defaults)
  bindings = load_model_bindings(etc, defaults=defaults)
  entry = bindings.get(selected) if selected is not None else None
  if entry is None:
    raise ConfigError(f"no model binding named {selected!r} in EI settings at {root}")
  return entry
