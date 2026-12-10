"""CLI regression coverage for complete, partial and rejected task evidence."""

import hashlib
import json
import subprocess
import sys
from copy import deepcopy
from pathlib import Path


def test_trial_cost_report(tmp_path: Path) -> None:
    source = tmp_path / "trials.json"
    command = [
        sys.executable,
        str((Path(__file__).resolve().parents[1] / "scripts" / "task_cost_report.py")),
        str(source),
    ]

    def run(trials: list[dict]) -> subprocess.CompletedProcess:
        source.write_text(
            json.dumps(
                {"currency": "USD", "cost_categories": ["compute"], "trials": trials}
            )
        )
        return subprocess.run(command, text=True, capture_output=True, check=False)

    success = {
        "id": "one",
        "outcome": "success",
        "interventions": 0,
        "cost": {"compute": "2.00"},
    }
    failure = {
        "id": "two",
        "outcome": "failure",
        "interventions": 1,
        "cost": {"compute": "1.00"},
    }
    result = run([success, failure])
    assert result.returncode == 0, result.stderr
    summary = json.loads(result.stdout)
    assert summary["cost_per_success"] == "3.00"
    assert summary["outcomes"] == {"success": 1, "failure": 1, "uncertain": 0}
    assert summary["interventions"] == 1

    assert json.loads(run([failure]).stdout)["cost_per_success"] is None
    incomplete = json.loads(run([success, {**failure, "cost": {}}]).stdout)
    assert incomplete["cost_per_success"] is None
    assert incomplete["unknown_cost_count_by_category"] == {"compute": 1}
    assert run([success, success]).returncode == 2


SCORER = {"id": "fixture-scorer", "version": "1.0.0"}
MANAGER = "a" * 64
PRODUCT_VERSION = "0.2.3"
GRAPH = "b" * 64
PIN = {"id": "lab/test-node", "version": "1.0.0", "receipt_sha256": "c" * 64}


def workload_trial(identifier: str, outcome: str, stop: str = "confirmed") -> dict:
    run = f"run-{identifier}"
    return {
        "id": identifier,
        "running": {
            "state": "running",
            "active_revision": GRAPH,
            "run_id": run,
            "manager": {"executable_sha256": MANAGER, "isos_version": PRODUCT_VERSION},
        },
        "owner_run": {
            "run_id": run,
            "revision": GRAPH,
            "package_inventory": [dict(PIN)],
            "pending": False,
        },
        "stop": {"terminal": {"run_id": run, "outcome": stop}},
        "score": {"scorer": dict(SCORER), "run_id": run, "outcome": outcome},
        "interventions": 0,
        "cost": {"compute": "2"},
    }


def workload_fixture(tmp_path: Path):
    plan = tmp_path / "workload.json"
    evidence = tmp_path / "evidence.json"
    command = [
        sys.executable,
        str((Path(__file__).resolve().parents[1] / "scripts" / "task_cost_report.py")),
        str(evidence),
        "--workload",
        str(plan),
    ]
    cases = []
    for profile in ("arm-a", "arm-b"):
        for scene in ("plain", "changed"):
            case = f"{profile}-{scene}"
            cases.append(
                {
                    "id": case,
                    "profile": profile,
                    "scene": scene,
                    "graph_revision": GRAPH,
                    "package_inventory": [PIN],
                    "trial_ids": [f"{case}-1"],
                    "minimum_successes": 1,
                }
            )
    plan.write_text(
        json.dumps(
            {
                "contract": "isos.task-workload@v1",
                "scope": "simulation",
                "scorer": SCORER,
                "manager_sha256": MANAGER,
                "product_version": PRODUCT_VERSION,
                "cases": cases,
            }
        )
        + "\n"
    )
    trials = [workload_trial(case["trial_ids"][0], "success") for case in cases]

    def run(
        rows: list[dict],
        *,
        digest: str | None = None,
        raw_duplicate: bool = False,
        require_pass: bool = False,
    ):
        data = json.dumps(
            {
                "contract": "isos.task-trials@v1",
                "workload_sha256": digest
                or hashlib.sha256(plan.read_bytes()).hexdigest(),
                "currency": "USD",
                "cost_categories": ["compute"],
                "trials": rows,
            }
        )
        if raw_duplicate:
            data = data.replace(
                '"currency": "USD"', '"currency": "USD", "currency": "JPY"'
            )
        evidence.write_text(data)
        args = [*command, "--require-pass"] if require_pass else command
        return subprocess.run(args, text=True, capture_output=True, check=False)

    return cases, trials, run


def test_workload_consumes_fixed_matrix_and_keeps_independent_scores(
    tmp_path: Path,
) -> None:
    cases, trials, run = workload_fixture(tmp_path)
    passing = run(trials)
    assert passing.returncode == 0, passing.stderr
    summary = json.loads(passing.stdout)
    assert summary["gate"] == "pass"
    assert run(trials, require_pass=True).returncode == 0
    assert summary["product_version"] == PRODUCT_VERSION
    assert summary["cost_per_success"] == "2"
    assert summary["planned_trials"] == summary["trials"] == 4
    assert summary["missing_trial_ids"] == []
    assert [cell["id"] for cell in summary["cases"]] == [case["id"] for case in cases]
    assert all(cell["gate"] == "pass" for cell in summary["cases"])

    trials[0]["stop"]["terminal"]["outcome"] = "unknown"
    trials[1]["score"]["outcome"] = "failure"
    trials[1]["interventions"] = 1
    complete = run(trials)
    assert complete.returncode == 0, complete.stderr
    summary = json.loads(complete.stdout)
    assert summary["gate"] == "fail"
    assert run(trials, require_pass=True).returncode == 1
    assert summary["cost_per_success"] == "4"
    assert summary["outcomes"] == {"success": 2, "failure": 1, "uncertain": 1}
    assert summary["independent_outcomes"] == {
        "success": 3,
        "failure": 1,
        "uncertain": 0,
    }
    assert summary["unconfirmed_stop_trial_ids"] == [trials[0]["id"]]
    assert summary["interventions"] == 1
    assert summary["cases"][0]["gate"] == "fail"

    trials[-1]["cost"].clear()
    incomplete = run(trials[1:])
    assert incomplete.returncode == 0, incomplete.stderr
    summary = json.loads(incomplete.stdout)
    assert summary["gate"] == "incomplete"
    required = run(trials[1:], require_pass=True)
    assert (
        required.returncode == 1 and json.loads(required.stdout)["gate"] == "incomplete"
    )
    assert summary["cost_per_success"] is None
    assert summary["missing_trial_ids"] == [trials[0]["id"]]
    assert summary["known_cost"] == "4"
    assert summary["unknown_cost_count_by_category"] == {"compute": 1}
    assert summary["cases"][0]["gate"] == "incomplete"
    assert summary["cases"][0]["planned_trials"] == 1
    assert summary["cases"][0]["trials"] == 0
    assert summary["cases"][0]["cost_per_success"] is None
    assert json.loads(run([]).stdout)["missing_trial_ids"] == sorted(
        t["id"] for t in trials
    )


def test_workload_rejects_mismatched_or_reused_evidence(tmp_path: Path) -> None:
    _cases, trials, run = workload_fixture(tmp_path)
    for row_key, fields, value, message in (
        (
            "running",
            ["manager", "executable_sha256"],
            "d" * 64,
            "manager does not match",
        ),
        ("running", ["active_revision"], "d" * 64, "graph revision does not match"),
        ("owner_run", ["run_id"], "another-run", "another run"),
        ("owner_run", ["revision"], "d" * 64, "graph revision does not match"),
        ("owner_run", ["package_inventory"], [], "package inventory does not match"),
        (
            "owner_run",
            ["package_inventory", 0, "receipt_sha256"],
            "d" * 64,
            "package inventory does not match",
        ),
        ("stop", ["terminal", "run_id"], "another-run", "Stop receipt does not select"),
        ("stop", ["terminal", "outcome"], "invented", "invalid Stop outcome"),
        (
            "score",
            ["scorer", "version"],
            "2.0.0",
            "does not match the frozen scorer and run",
        ),
        (
            "score",
            ["run_id"],
            "another-run",
            "does not match the frozen scorer and run",
        ),
    ):
        changed = deepcopy(trials)
        target = changed[0][row_key]
        for key in fields[:-1]:
            target = target[key]
        target[fields[-1]] = value
        result = run(changed)
        assert result.returncode == 2, result.stdout
        assert message in result.stderr

    repeated = deepcopy(trials[0])
    repeated["id"] = trials[1]["id"]
    duplicate_run = run([trials[0], repeated])
    assert duplicate_run.returncode == 2
    assert "reuses an owner run" in duplicate_run.stderr
    duplicate_id = run([trials[0], trials[0]])
    assert duplicate_id.returncode == 2
    assert "repeats or adds an unplanned trial ID" in duplicate_id.stderr
    unexpected = run([{**trials[0], "id": "post-hoc-trial"}])
    assert unexpected.returncode == 2
    assert "unplanned trial ID" in unexpected.stderr
    raw_duplicate = run(trials, raw_duplicate=True)
    assert raw_duplicate.returncode == 2
    assert "duplicate JSON field currency" in raw_duplicate.stderr
    wrong_digest = run(trials, digest="0" * 64)
    assert wrong_digest.returncode == 2
    assert "exact workload SHA-256" in wrong_digest.stderr
