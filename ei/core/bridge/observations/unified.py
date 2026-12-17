"""Versioned, provenance-preserving evidence for bounded EI decision windows."""

from __future__ import annotations

from datetime import datetime, timedelta
from math import isfinite, prod
from sys import float_info
from typing import Annotated, Literal

from pydantic import (
  BaseModel,
  ConfigDict,
  Field,
  StrictFloat,
  StrictInt,
  field_validator,
  model_validator,
)

from ei.lib.compat import StrEnum

__all__ = [
  "EvidenceModality",
  "EvidenceSample",
  "EvidenceWindow",
  "ModalityEvidence",
  "ResourceReference",
  "SemanticEvent",
  "TensorPayload",
  "TextPayload",
  "align_evidence",
]

MAX_TENSOR_VALUES = 262_144
MAX_WINDOW_SAMPLES = 512
MAX_WINDOW_MS = 60_000
MAX_FLOAT32_MAGNITUDE = float.fromhex("0x1.fffffep+127")
MAX_SEMANTIC_STRING_CHARACTERS = 4096


class EvidenceModality(StrEnum):
  """Supported evidence channels in the shared temporal representation."""

  IMAGE = "image"
  DEPTH = "depth"
  LANGUAGE = "language"
  PROPRIOCEPTION = "proprioception"
  FORCE = "force"
  TOUCH = "touch"
  EOS_EVENT = "eos_event"

  @classmethod
  def values(cls) -> tuple[str, ...]:
    return tuple(modality.value for modality in cls)


class TensorPayload(BaseModel):
  """A modality-shaped numeric array; dimensions are never implicitly fused."""

  model_config = ConfigDict(extra="forbid", frozen=True, allow_inf_nan=False)

  kind: Literal["tensor"]
  dtype: Literal["float32", "float64", "uint8", "int32"]
  shape: tuple[Annotated[StrictInt, Field(gt=0)], ...] = Field(
    min_length=1, max_length=8
  )
  values: tuple[StrictFloat | StrictInt, ...] = Field(
    min_length=1, max_length=MAX_TENSOR_VALUES
  )
  element_mask: tuple[bool, ...] | None = None

  @model_validator(mode="after")
  def validate_tensor(self) -> TensorPayload:
    if prod(self.shape) != len(self.values):
      raise ValueError("tensor shape must match the number of values")
    if self.element_mask is not None and len(self.element_mask) != len(self.values):
      raise ValueError("tensor element_mask must match the number of values")
    if self.dtype in {"uint8", "int32"}:
      lower, upper = (0, 255) if self.dtype == "uint8" else (-(2**31), 2**31 - 1)
      if any(
        isinstance(value, bool)
        or not isinstance(value, int)
        or value < lower
        or value > upper
        for value in self.values
      ):
        raise ValueError(f"{self.dtype} tensor values must be in [{lower}, {upper}]")
    else:
      magnitude_limit = (
        MAX_FLOAT32_MAGNITUDE if self.dtype == "float32" else float_info.max
      )
      if any(abs(value) > magnitude_limit for value in self.values):
        raise ValueError(f"{self.dtype} tensor values exceed finite dtype range")
      if any(not isfinite(float(value)) for value in self.values):
        raise ValueError("tensor values must be finite")
    return self


class TextPayload(BaseModel):
  """Bounded natural-language evidence."""

  model_config = ConfigDict(extra="forbid", frozen=True)

  kind: Literal["text"]
  text: str = Field(min_length=1, max_length=4096)
  language: str = Field(min_length=2, max_length=16)

  @field_validator("text", "language")
  @classmethod
  def reject_blank_text(cls, value: str) -> str:
    if not value.strip():
      raise ValueError("text and language must not be blank")
    return value


class ResourceReference(BaseModel):
  """Content-addressed image/depth resource; bytes are not embedded or fetched."""

  model_config = ConfigDict(extra="forbid", frozen=True)

  kind: Literal["resource_ref"]
  resource_id: str = Field(min_length=1, max_length=128)
  sha256: str = Field(pattern=r"^[0-9a-f]{64}$")
  encoding: Literal["jpeg", "png", "rgb8", "depth16"]
  width: Annotated[StrictInt, Field(gt=0, le=8192)]
  height: Annotated[StrictInt, Field(gt=0, le=8192)]


class SemanticEvent(BaseModel):
  """Small EOS semantic event without opaque nested or executable values."""

  model_config = ConfigDict(extra="forbid", frozen=True, allow_inf_nan=False)

  kind: Literal["semantic_event"]
  name: str = Field(min_length=1, max_length=128)
  attributes: dict[
    str,
    Annotated[str, Field(max_length=MAX_SEMANTIC_STRING_CHARACTERS)]
    | bool
    | StrictInt
    | StrictFloat,
  ] = Field(default_factory=dict)

  @model_validator(mode="after")
  def validate_attributes(self) -> SemanticEvent:
    if not self.name.strip():
      raise ValueError("semantic event name must not be blank")
    if len(self.attributes) > 64:
      raise ValueError("semantic event supports at most 64 attributes")
    if any(not key.strip() or len(key) > 128 for key in self.attributes):
      raise ValueError("semantic event attribute names must be 1-128 characters")
    return self


EvidencePayload = Annotated[
  TensorPayload | TextPayload | ResourceReference | SemanticEvent,
  Field(discriminator="kind"),
]


class EvidenceSample(BaseModel):
  """One raw or typed evidence item with source-clock and arrival provenance."""

  model_config = ConfigDict(extra="forbid", frozen=True, allow_inf_nan=False)

  modality: str
  source_id: str = Field(min_length=1, max_length=128)
  calibration_version: str | None = Field(default=None, max_length=128)
  frame_id: str | None = Field(default=None, max_length=128)
  unit: str | None = Field(default=None, max_length=64)
  capture_time: datetime
  arrival_time: datetime
  sequence: Annotated[StrictInt, Field(ge=0)]
  uncertainty: StrictFloat | StrictInt | None = Field(default=None, ge=0)
  valid: bool = True
  payload: EvidencePayload

  @field_validator("capture_time", "arrival_time")
  @classmethod
  def require_timezone(cls, value: datetime) -> datetime:
    if value.tzinfo is None or value.utcoffset() is None:
      raise ValueError("evidence timestamps must include a timezone")
    return value

  @field_validator("modality")
  @classmethod
  def require_supported_modality(cls, value: str) -> str:
    if value not in EvidenceModality.values():
      raise ValueError(f"unsupported evidence modality: {value}")
    return value

  @field_validator("source_id", "calibration_version", "frame_id", "unit")
  @classmethod
  def reject_blank_identifiers(cls, value: str | None) -> str | None:
    if value is not None and not value.strip():
      raise ValueError("provenance identifiers must not be blank")
    return value

  @model_validator(mode="after")
  def validate_modality_payload(self) -> EvidenceSample:
    required_payload_kinds: dict[str, frozenset[str]] = {
      EvidenceModality.IMAGE: frozenset({"resource_ref"}),
      EvidenceModality.DEPTH: frozenset({"tensor", "resource_ref"}),
      EvidenceModality.LANGUAGE: frozenset({"text"}),
      EvidenceModality.PROPRIOCEPTION: frozenset({"tensor"}),
      EvidenceModality.FORCE: frozenset({"tensor"}),
      EvidenceModality.TOUCH: frozenset({"tensor"}),
      EvidenceModality.EOS_EVENT: frozenset({"semantic_event"}),
    }
    if self.payload.kind not in required_payload_kinds[self.modality]:
      raise ValueError(f"payload kind is not valid for modality {self.modality}")
    if isinstance(self.payload, ResourceReference):
      image_encodings = {"jpeg", "png", "rgb8"}
      if (
        self.modality == EvidenceModality.IMAGE
        and self.payload.encoding not in image_encodings
      ):
        raise ValueError("image references require a jpeg, png, or rgb8 encoding")
      if self.modality == EvidenceModality.DEPTH and self.payload.encoding != "depth16":
        raise ValueError("depth references require depth16 encoding")
    if self.modality in {
      EvidenceModality.IMAGE,
      EvidenceModality.DEPTH,
      EvidenceModality.PROPRIOCEPTION,
      EvidenceModality.FORCE,
      EvidenceModality.TOUCH,
    } and (self.frame_id is None or self.unit is None):
      raise ValueError(f"{self.modality} evidence requires frame_id and unit")
    if (
      self.modality in {EvidenceModality.IMAGE, EvidenceModality.DEPTH}
      and self.calibration_version is None
    ):
      raise ValueError(f"{self.modality} evidence requires calibration_version")
    return self


class ModalityEvidence(BaseModel):
  """One modality's native-shape samples and per-sample validity mask."""

  model_config = ConfigDict(extra="forbid", frozen=True)

  modality: str
  samples: tuple[EvidenceSample, ...]
  validity_mask: tuple[bool, ...]
  present: bool

  @model_validator(mode="after")
  def validate_mask(self) -> ModalityEvidence:
    if len(self.samples) != len(self.validity_mask):
      raise ValueError("validity_mask must have one entry per sample")
    if any(sample.modality != self.modality for sample in self.samples):
      raise ValueError("all samples in a modality group must have matching modality")
    if self.validity_mask != tuple(sample.valid for sample in self.samples):
      raise ValueError("validity_mask must preserve each sample's valid flag")
    if self.present != any(self.validity_mask):
      raise ValueError("present must match whether any sample is valid")
    return self


class EvidenceWindow(BaseModel):
  """Versioned, asynchronous evidence aligned to one decision timestamp."""

  model_config = ConfigDict(extra="forbid", frozen=True)

  representation_version: Literal["0.1"]
  decision_time: datetime
  window_ms: Annotated[StrictInt, Field(gt=0, le=MAX_WINDOW_MS)]
  modalities: tuple[ModalityEvidence, ...] = Field(
    min_length=1, max_length=len(EvidenceModality.values())
  )

  @field_validator("decision_time")
  @classmethod
  def require_timezone(cls, value: datetime) -> datetime:
    if value.tzinfo is None or value.utcoffset() is None:
      raise ValueError("decision_time must include a timezone")
    return value

  @model_validator(mode="after")
  def validate_modalities(self) -> EvidenceWindow:
    modality_ids = [item.modality for item in self.modalities]
    if len(set(modality_ids)) != len(modality_ids):
      raise ValueError("evidence window modality IDs must be unique")
    if sum(len(item.samples) for item in self.modalities) > MAX_WINDOW_SAMPLES:
      raise ValueError(f"window supports at most {MAX_WINDOW_SAMPLES} samples")
    return self


def align_evidence(
  samples: list[EvidenceSample] | tuple[EvidenceSample, ...],
  *,
  decision_time: datetime,
  window_ms: int,
  modalities: list[str] | tuple[str, ...],
) -> EvidenceWindow:
  """Build modality groups over a bounded capture-time window without resampling."""
  if decision_time.tzinfo is None or decision_time.utcoffset() is None:
    raise ValueError("decision_time must include a timezone")
  if not 0 < window_ms <= MAX_WINDOW_MS:
    raise ValueError(f"window_ms must be between 1 and {MAX_WINDOW_MS}")
  if not modalities or len(set(modalities)) != len(modalities):
    raise ValueError("modalities must be a non-empty list of unique modality IDs")
  if any(modality not in EvidenceModality.values() for modality in modalities):
    raise ValueError("modalities contains an unsupported modality")
  if len(samples) > MAX_WINDOW_SAMPLES:
    raise ValueError(f"window supports at most {MAX_WINDOW_SAMPLES} samples")

  start_time = decision_time - timedelta(milliseconds=window_ms)
  grouped: dict[str, list[EvidenceSample]] = {modality: [] for modality in modalities}
  identities: set[tuple[str, str, int]] = set()
  for sample in samples:
    if sample.modality not in grouped:
      raise ValueError(f"sample modality {sample.modality} was not requested")
    if sample.capture_time > decision_time or sample.arrival_time > decision_time:
      raise ValueError("future evidence cannot enter a decision window")
    identity = (sample.modality, sample.source_id, sample.sequence)
    if identity in identities:
      raise ValueError(f"duplicate evidence identity: {identity}")
    identities.add(identity)
    if start_time <= sample.capture_time <= decision_time:
      grouped[sample.modality].append(sample)

  evidence = []
  for modality in modalities:
    ordered = tuple(
      sorted(
        grouped[modality],
        key=lambda sample: (
          sample.capture_time,
          sample.source_id,
          sample.sequence,
        ),
      )
    )
    evidence.append(
      ModalityEvidence(
        modality=modality,
        samples=ordered,
        validity_mask=tuple(sample.valid for sample in ordered),
        present=any(sample.valid for sample in ordered),
      )
    )
  return EvidenceWindow(
    representation_version="0.1",
    decision_time=decision_time,
    window_ms=window_ms,
    modalities=tuple(evidence),
  )
