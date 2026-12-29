"""Graph ports shared by EI model providers."""

from ei.lib.node import Setup, shared_payload
from ei.node.cognition.context.context import TEXT_CONTRACT
from ei.node.cognition.model.graph_runtime import GraphRuntime, GraphSettings


class GraphInference(GraphRuntime[GraphSettings]):
  def setup(self, setup: Setup) -> None:
    setup.input(
      "text",
      shared_payload("text_message@v0.1"),
      self.on_text,
      required=False,
      contract=TEXT_CONTRACT,
    )
    setup.input(
      "image",
      shared_payload("image_frame@v0.2"),
      self.on_image,
      required=False,
      contract={"owner": "eos", "id": "image_frame@v0.2", "version": "0.2"},
    )
    setup.input(
      "request",
      shared_payload("model_input@v0.1"),
      self.on_request,
      required=False,
      contract={"owner": "ei", "id": "model-input", "version": "1"},
    )
    setup.input(
      "observation",
      shared_payload("model_input@v0.1"),
      self.on_observation,
      required=False,
      cardinality="one",
      contract={"owner": "ei", "id": "model-input", "version": "1"},
    )
    setup.input(
      "cancel",
      shared_payload("model_control@v0.2"),
      self.on_cancel,
      required=False,
      contract={"owner": "ei", "id": "cancel-local", "version": "1"},
    )
    self.text = setup.output(
      "text", shared_payload("text_message@v0.1"), contract=TEXT_CONTRACT
    )

    self.speech = setup.output(
      "speech",
      shared_payload("text_message@v0.1"),
      transport="unix_socket",
      contract={"owner": "shared", "id": "speech-text", "version": "1"},
    )
    setup.route("speech", "eos.hardware.speech.speak@v0.2", "text", owner_delivery=True)

    self.result = setup.output(
      "result",
      shared_payload("model_result@v0.2"),
      snapshot_topic="model_request_v1",
      contract={"owner": "ei", "id": "result-local", "version": "1"},
    )
    self.info = setup.output(
      "info",
      shared_payload("model_result@v0.2"),
      snapshot_topic="model_request_v1",
      contract={"owner": "ei", "id": "info-local", "version": "1"},
    )
