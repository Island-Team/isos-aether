"""The authored demo context binding works in a production owner subprocess."""

from tests.ei.benchmarks.demo_context import COMPILER, DEMO, PART, demo_projection, run


def test_demo_context_subprocess_preserves_binding_and_semantics(tmp_path):
  projection, proof = demo_projection()
  nodes = projection["cores"]["ei"]["layers"]["cognition"]["groups"]["context"]["nodes"]
  assert nodes["compiler"]["inputs"]["section"] == {"node": PART, "output": "section"}
  assert proof["source"] == str(DEMO)
  assert set(proof["selected_nodes"]) == {PART, COMPILER}
  result = run(tmp_path / "evidence", items=2, interval_ms=0)
  assert result["passed"] and result["source_unchanged"]
  assert len(result["receipts"]) == 2
  assert result["after_stop"]["status"] == 409
