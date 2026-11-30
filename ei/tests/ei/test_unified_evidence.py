from __future__ import annotations

from datetime import UTC, datetime, timedelta

import pytest
from ei.core.bridge.observations.unified import (
  EvidenceModality,
  EvidenceSample,
  ResourceReference,
  SemanticEvent,
  TensorPayload,
  TextPayload,
  align_evidence,
)
from pydantic import ValidationError

DECISION_TIME = datetime(2026, 11, 28, 1, 0, tzinfo=UTC)


def _sample(
  modality: str,
  *,
  source_id: str = "sensor-a",
  sequence: int = 1,
  capture_offset_ms: int = -10,
  arrival_offset_ms: int = -5,
  valid: bool = True,
  payload: dict[str, object] | None = None,
) -> EvidenceSample:
  default_payload: dict[str, object] = {
    "kind": "tensor",
    "dtype": "float32",
    "shape": [2],
    "values": [0.1, 0.2],
  }
  frame_id = "base_link"
  unit = "rad"
  calibration_version = None
  if modality == EvidenceModality.IMAGE:
    default_payload = {
      "kind": "resource_ref",
      "resource_id": "camera/frame-1",
      "sha256": "a" * 64,
      "encoding": "jpeg",
      "width": 640,
      "height": 480,
    }
    calibration_version = "camera-cal-v1"
    frame_id = "camera_optical_frame"
    unit = "pixel"
  elif modality == EvidenceModality.DEPTH:
    calibration_version = "depth-cal-v1"
    frame_id = "camera_optical_frame"
    unit = "m"
  elif modality == EvidenceModality.FORCE:
    unit = "N"
  elif modality == EvidenceModality.TOUCH:
    unit = "normalized"
  elif modality == EvidenceModality.LANGUAGE:
    default_payload = {
      "kind": "text",
      "text": "move to the marked area",
      "language": "en",
    }
    frame_id = ""
    unit = ""
  elif modality == EvidenceModality.EOS_EVENT:
    default_payload = {
      "kind": "semantic_event",
      "name": "contact_detected",
      "attributes": {"device_id": "gripper-0"},
    }
    frame_id = ""
    unit = ""
  return EvidenceSample.model_validate(
    {
      "modality": modality,
      "source_id": source_id,
      "calibration_version": calibration_version,
      "frame_id": frame_id or None,
      "unit": unit or None,
      "capture_time": DECISION_TIME + timedelta(milliseconds=capture_offset_ms),
      "arrival_time": DECISION_TIME + timedelta(milliseconds=arrival_offset_ms),
      "sequence": sequence,
      "valid": valid,
      "payload": payload or default_payload,
    }
  )


def test_align_evidence_preserves_async_samples_and_marks_missing_modalities() -> None:
  older = _sample(
    EvidenceModality.PROPRIOCEPTION,
    source_id="joint-a",
    sequence=2,
    capture_offset_ms=-100,
  )
  newer = _sample(
    EvidenceModality.PROPRIOCEPTION,
    source_id="joint-a",
    sequence=3,
    capture_offset_ms=-20,
  )
  image = _sample(EvidenceModality.IMAGE)

  window = align_evidence(
    [newer, image, older],
    decision_time=DECISION_TIME,
    window_ms=200,
    modalities=[
      EvidenceModality.IMAGE,
      EvidenceModality.PROPRIOCEPTION,
      EvidenceModality.LANGUAGE,
    ],
  )

  assert [entry.modality for entry in window.modalities] == [
    EvidenceModality.IMAGE,
    EvidenceModality.PROPRIOCEPTION,
    EvidenceModality.LANGUAGE,
  ]
  assert window.modalities[0].present is True
  assert [item.sequence for item in window.modalities[1].samples] == [2, 3]
  assert window.modalities[1].validity_mask == (True, True)
  assert window.modalities[2].samples == ()
  assert window.modalities[2].validity_mask == ()
  assert window.modalities[2].present is False
  assert window.model_dump(mode="json")["modalities"][2]["present"] is False
  assert window.modalities[0].samples[0].payload == ResourceReference(
    kind="resource_ref",
    resource_id="camera/frame-1",
    sha256="a" * 64,
    encoding="jpeg",
    width=640,
    height=480,
  )


def test_alignment_excludes_samples_older_than_window_and_preserves_invalid_mask() -> (
  None
):
  stale = _sample(EvidenceModality.FORCE, capture_offset_ms=-500)
  invalid = _sample(
    EvidenceModality.FORCE,
    source_id="sensor-b",
    sequence=2,
    capture_offset_ms=-20,
    valid=False,
  )
  window = align_evidence(
    [stale, invalid],
    decision_time=DECISION_TIME,
    window_ms=100,
    modalities=[EvidenceModality.FORCE],
  )

  force = window.modalities[0]
  assert [item.source_id for item in force.samples] == ["sensor-b"]
  assert force.validity_mask == (False,)
  assert force.present is False


def test_tensor_requires_shape_mask_and_finite_values() -> None:
  with pytest.raises(ValidationError, match="shape must match"):
    TensorPayload(
      kind="tensor",
      dtype="float32",
      shape=(2, 2),
      values=(1.0, 2.0),
    )
  with pytest.raises(ValidationError, match="element_mask"):
    TensorPayload(
      kind="tensor",
      dtype="float32",
      shape=(2,),
      values=(1.0, 2.0),
      element_mask=(True,),
    )
  with pytest.raises(ValidationError):
    TensorPayload(
      kind="tensor",
      dtype="float32",
      shape=(1,),
      values=(float("inf"),),
    )


def test_sample_rejects_modality_payload_mismatch_and_naive_time() -> None:
  with pytest.raises(ValidationError, match="payload kind is not valid"):
    _sample(
      EvidenceModality.LANGUAGE,
      payload={
        "kind": "tensor",
        "dtype": "float32",
        "shape": [1],
        "values": [0.1],
      },
    )
  with pytest.raises(ValidationError, match="timezone"):
    EvidenceSample(
      modality=EvidenceModality.LANGUAGE,
      source_id="operator",
      capture_time=DECISION_TIME.replace(tzinfo=None),
      arrival_time=DECISION_TIME,
      sequence=1,
      payload=TextPayload(kind="text", text="hello", language="en"),
    )


@pytest.mark.parametrize(
  "changes",
  [
    {"frame_id": None},
    {"unit": None},
    {"calibration_version": None},
    {
      "payload": {
        "kind": "resource_ref",
        "resource_id": "camera/frame-1",
        "sha256": "a" * 64,
        "encoding": "depth16",
        "width": 640,
        "height": 480,
      }
    },
  ],
)
def test_image_rejects_missing_provenance_and_depth_encoding(
  changes: dict[str, object],
) -> None:
  sample = _sample(EvidenceModality.IMAGE)
  with pytest.raises(ValidationError):
    EvidenceSample.model_validate({**sample.model_dump(mode="python"), **changes})


def test_invalid_resource_digest_is_rejected() -> None:
  with pytest.raises(ValidationError, match="sha256"):
    ResourceReference(
      kind="resource_ref",
      resource_id="camera/frame-1",
      sha256="not-a-digest",
      encoding="jpeg",
      width=640,
      height=480,
    )


def test_alignment_rejects_future_and_duplicate_samples() -> None:
  future = _sample(
    EvidenceModality.PROPRIOCEPTION,
    capture_offset_ms=1,
    arrival_offset_ms=1,
  )
  with pytest.raises(ValueError, match="future evidence"):
    align_evidence(
      [future],
      decision_time=DECISION_TIME,
      window_ms=100,
      modalities=[EvidenceModality.PROPRIOCEPTION],
    )

  duplicate = _sample(EvidenceModality.PROPRIOCEPTION)
  with pytest.raises(ValueError, match="duplicate evidence"):
    align_evidence(
      [duplicate, duplicate],
      decision_time=DECISION_TIME,
      window_ms=100,
      modalities=[EvidenceModality.PROPRIOCEPTION],
    )


def test_alignment_rejects_invalid_window_and_unrequested_modality() -> None:
  sample = _sample(EvidenceModality.PROPRIOCEPTION)
  with pytest.raises(ValueError, match="window_ms"):
    align_evidence(
      [sample],
      decision_time=DECISION_TIME,
      window_ms=0,
      modalities=[EvidenceModality.PROPRIOCEPTION],
    )
  with pytest.raises(ValueError, match="was not requested"):
    align_evidence(
      [sample],
      decision_time=DECISION_TIME,
      window_ms=100,
      modalities=[EvidenceModality.LANGUAGE],
    )


def test_alignment_bounds_total_samples() -> None:
  sample = _sample(EvidenceModality.PROPRIOCEPTION)
  samples = [
    sample.model_copy(update={"source_id": f"sensor-{index}", "sequence": index})
    for index in range(513)
  ]
  with pytest.raises(ValueError, match="at most 512 samples"):
    align_evidence(
      samples,
      decision_time=DECISION_TIME,
      window_ms=100,
      modalities=[EvidenceModality.PROPRIOCEPTION],
    )


@pytest.mark.parametrize("value", [1e300, -1e300, 2**1024, -(2**1024)])
def test_float32_rejects_values_outside_finite_dtype_range(value: float) -> None:
  with pytest.raises(ValidationError, match="finite dtype range"):
    TensorPayload(kind="tensor", dtype="float32", shape=(1,), values=(value,))


def test_float32_accepts_finite_extremes_and_float64_keeps_its_range() -> None:
  maximum = 3.4028234663852886e38
  tensor = TensorPayload(
    kind="tensor", dtype="float32", shape=(2,), values=(-maximum, maximum)
  )
  assert tensor.values == (-maximum, maximum)
  assert TensorPayload(
    kind="tensor", dtype="float64", shape=(1,), values=(1e300,)
  ).values == (1e300,)


@pytest.mark.parametrize("dtype", ["float32", "float64"])
@pytest.mark.parametrize("value", [float("inf"), float("-inf"), float("nan")])
def test_float_tensors_reject_nonfinite_values(dtype: str, value: float) -> None:
  with pytest.raises(ValidationError):
    TensorPayload.model_validate(
      {"kind": "tensor", "dtype": dtype, "shape": [1], "values": [value]}
    )


def test_float64_rejects_integer_overflow_as_validation_error() -> None:
  with pytest.raises(ValidationError, match="finite dtype range"):
    TensorPayload(kind="tensor", dtype="float64", shape=(1,), values=(2**1024,))


def test_semantic_event_bounds_string_attributes_in_characters() -> None:
  text = "界" * 4096
  event = SemanticEvent(
    kind="semantic_event", name="fixture", attributes={"text": text}
  )
  assert event.attributes["text"] == text
  with pytest.raises(ValidationError, match="4096"):
    SemanticEvent(
      kind="semantic_event", name="fixture", attributes={"text": text + "界"}
    )


@pytest.mark.parametrize("value", [float("inf"), float("-inf"), float("nan")])
def test_semantic_event_rejects_nonfinite_numeric_attributes(value: float) -> None:
  with pytest.raises(ValidationError):
    SemanticEvent(kind="semantic_event", name="fixture", attributes={"value": value})
