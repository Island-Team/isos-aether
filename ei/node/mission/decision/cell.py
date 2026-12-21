"""Trusted entry point for the isolated Mission CPython process."""

from __future__ import annotations

import io
import json
import resource
import sys
from typing import Any, BinaryIO

_MEMORY_BYTES = 256 * 1024 * 1024
_ERROR_SPACE = 4096
_CELL_FILENAME = "<mission>"
_READY = b"EI-PYTHON-CELL/1\n"


class Notebook(io.TextIOBase):
  def __init__(self, byte_budget: int) -> None:
    self.byte_budget = byte_budget
    self.edits: list[dict[str, Any]] = []
    self.outputs: list[Any] = []
    self._characters = ""

  def _record(self, target: list[Any], value: Any) -> None:
    # Take a JSON snapshot at the call so later Python mutations cannot revise it.
    encoded = json.dumps(value, allow_nan=False, separators=(",", ":"))
    size = len(encoded) + 1
    if size > self.byte_budget:
      raise ValueError("Mission Python output exceeds its byte budget")
    target.append(json.loads(encoded))
    self.byte_budget -= size

  def edit(self, op: str, **fields: Any) -> None:
    self._record(self.edits, {"op": op, **fields})

  def display(self, value: Any) -> None:
    self.flush()
    self._record(self.outputs, value)

  def write(self, text: str) -> int:
    if len(text) + len(self._characters) > self.byte_budget:
      raise ValueError("Mission Python output exceeds its byte budget")
    *lines, self._characters = (self._characters + text).split("\n")
    for line in lines:
      self._record(self.outputs, line)
    return len(text)

  def flush(self) -> None:
    if self._characters:
      text, self._characters = self._characters, ""
      self._record(self.outputs, text)

  def replace_mission(self, markdown: str) -> None:
    self.edit("replace_mission", markdown=markdown)

  def set_task(self, id: str, text: str) -> str:
    self.edit("set_task", id=id, text=text)
    return id

  def append_step(self, task_id: str, step_id: str, *actions: Any) -> None:
    self.edit("append_step", task_id=task_id, step_id=step_id, actions=actions)

  def replace_step(self, task_id: str, step_id: str, *actions: Any) -> None:
    self.edit("replace_step", task_id=task_id, step_id=step_id, actions=actions)

  def remove_step(self, task_id: str, step_id: str) -> None:
    self.edit("remove_step", task_id=task_id, step_id=step_id)

  def finish_task(self, task_id: str, result: Any) -> None:
    self.edit("finish_task", task_id=task_id, result=result)


def _control(name: str) -> Any:
  def command(arguments: dict[str, Any]) -> dict[str, Any]:
    return {"callable": name, "arguments": arguments}

  return command


def _diagnostic(error: BaseException) -> str:
  line = error.lineno if isinstance(error, SyntaxError) else None
  traceback = error.__traceback__
  while traceback is not None:
    if traceback.tb_frame.f_code.co_filename == _CELL_FILENAME:
      line = traceback.tb_lineno
    traceback = traceback.tb_next
  location = f" at line {line}" if line is not None else ""
  return f"{type(error).__name__}{location}: {error}"[:256]


def _evaluate(request: dict[str, Any], notebook: Notebook) -> str | None:
  namespace = {name: _control(name) for name in request["callables"]}
  if request["context"].get("skill_tools") is True:
    # The worker proposes reads. Only the host can access the catalog.
    namespace.update(
      {
        "search_skills": lambda query: notebook.edit("search_skills", query=query),
        "list_skills": lambda: notebook.edit("list_skills"),
        "load_skill": lambda name: notebook.edit("load_skill", name=name),
        "unload_skill": lambda name: notebook.edit("unload_skill", name=name),
      }
    )
  namespace.update(
    {
      "__name__": "__mission__",
      "context": request["context"],
      "replace_mission": notebook.replace_mission,
      "set_task": notebook.set_task,
      "append_step": notebook.append_step,
      "replace_step": notebook.replace_step,
      "remove_step": notebook.remove_step,
      "finish_task": notebook.finish_task,
      "display": notebook.display,
      "speak": lambda text: _control("speak")({"text": text}),
    }
  )
  try:
    code = compile(request["source"], _CELL_FILENAME, "exec", dont_inherit=True)
    exec(code, namespace)  # noqa: S102 -- this process runs behind the OS sandbox
    if "main" in namespace:
      value = namespace["main"]()
      if value is not None:
        notebook.display(value)
    notebook.flush()
  except BaseException as error:  # noqa: BLE001 -- arbitrary Python cell exceptions are results
    try:
      notebook.flush()
    except ValueError:
      pass
    return _diagnostic(error)
  return None


def _bound(resource_id: int, limit: int) -> None:
  resource.setrlimit(resource_id, (limit, limit))


def main() -> None:
  result_limit, cpu_seconds = map(int, sys.argv[1:])
  _bound(resource.RLIMIT_AS, _MEMORY_BYTES)
  _bound(resource.RLIMIT_CPU, cpu_seconds)
  _bound(resource.RLIMIT_CORE, 0)
  _bound(resource.RLIMIT_FSIZE, len(_READY) + result_limit + 1)
  result_pipe: BinaryIO = sys.stdout.buffer
  request = json.load(sys.stdin)
  result_pipe.write(_READY)
  result_pipe.flush()
  notebook = Notebook(result_limit - _ERROR_SPACE)
  sys.stdout = notebook
  error = _evaluate(request, notebook)
  result = {
    "edits": notebook.edits if error is None else [],
    "outputs": notebook.outputs,
    "error": error,
  }
  encoded = json.dumps(result, allow_nan=False, separators=(",", ":")).encode()
  result_pipe.write(encoded)
  result_pipe.flush()


if __name__ == "__main__":
  main()
