"""Summarize local, independently scored task trials and their attributable costs."""

from __future__ import annotations

import argparse
import hashlib
import json
import re
from collections import Counter
from decimal import Decimal, InvalidOperation
from pathlib import Path

OUTCOMES = ("success", "failure", "uncertain")
MAX_INPUT = 8 * 1024 * 1024
WORKLOAD_CONTRACT = "isos.task-workload@v1"
EVIDENCE_CONTRACT = "isos.task-trials@v1"
REPORT_CONTRACT = "isos.task-report@v1"
SHA256 = re.compile(r"[0-9a-f]{64}")
IDENTIFIER = re.compile(r"[A-Za-z0-9][A-Za-z0-9._-]{0,127}")
PACKAGE_ID = re.compile(r"[a-z0-9-]+/[a-z0-9-]+")
PACKAGE_VERSION = re.compile(r"(?:source|[0-9][A-Za-z0-9.+-]*)")
PRODUCT_VERSION = re.compile(r"[0-9]+\.[0-9]+\.[0-9]+[A-Za-z0-9.+-]{0,96}")
PACKAGE_UUID = re.compile(
    r"[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}"
)


def report(evidence: dict, *, allow_empty: bool = False) -> dict:
    currency = evidence["currency"]
    if (
        not isinstance(currency, str)
        or len(currency) != 3
        or not currency.isascii()
        or not currency.isupper()
        or not currency.isalpha()
    ):
        raise ValueError("currency must be a three-letter uppercase code")
    categories = evidence["cost_categories"]
    if (
        not isinstance(categories, list)
        or not categories
        or any(not isinstance(name, str) or not name.strip() for name in categories)
        or len(set(categories)) != len(categories)
    ):
        raise ValueError("cost_categories must contain distinct nonempty names")
    trials = evidence["trials"]
    if not isinstance(trials, list) or (not trials and not allow_empty):
        raise ValueError("at least one scored trial is required")

    ids: set[str] = set()
    outcomes: Counter[str] = Counter()
    missing: Counter[str] = Counter()
    totals = dict.fromkeys(categories, Decimal(0))
    interventions = 0
    for trial in trials:
        trial_id = trial["id"]
        if not isinstance(trial_id, str) or not trial_id.strip() or trial_id in ids:
            raise ValueError("trial IDs must be distinct nonempty strings")
        ids.add(trial_id)
        outcome = trial["outcome"]
        if outcome not in OUTCOMES:
            raise ValueError(f"trial {trial_id} has an invalid outcome")
        outcomes[outcome] += 1
        count = trial["interventions"]
        if type(count) is not int or count < 0:
            raise ValueError(f"trial {trial_id} has an invalid intervention count")
        interventions += count
        costs = trial["cost"]
        if not isinstance(costs, dict) or costs.keys() - totals.keys():
            raise ValueError(f"trial {trial_id} uses undeclared cost categories")
        for name in categories:
            raw = costs.get(name)
            if raw is None:
                missing[name] += 1
                continue
            if not isinstance(raw, str) or len(raw) > 32:
                raise ValueError(
                    f"trial {trial_id} requires a decimal string for {name}"
                )
            amount = Decimal(raw)
            if (
                not amount.is_finite()
                or not 0 <= amount <= Decimal(1000000000)
                or amount.as_tuple().exponent < -6
            ):
                raise ValueError(f"trial {trial_id} has an invalid cost for {name}")
            totals[name] += amount

    total = sum(totals.values(), Decimal(0))
    success = outcomes["success"]
    return {
        "currency": currency,
        "trials": len(trials),
        "outcomes": {key: outcomes[key] for key in OUTCOMES},
        "interventions": interventions,
        "known_cost_by_category": {
            name: format(value, "f") for name, value in totals.items()
        },
        "unknown_cost_count_by_category": {name: missing[name] for name in categories},
        "known_cost": format(total, "f"),
        "cost_per_success": format(total / success, "f")
        if success and not missing
        else None,
    }


def fields(value: object, names: set[str], context: str) -> None:
    if not isinstance(value, dict) or set(value) != names:
        raise ValueError(f"{context} requires exactly {', '.join(sorted(names))}")


def matches(value: object, pattern: re.Pattern[str], context: str) -> str:
    if not isinstance(value, str) or not pattern.fullmatch(value):
        raise ValueError(f"{context} is invalid")
    return value


def scorer_fields(scorer: dict, context: str) -> None:
    fields(scorer, {"id", "version"}, context)
    matches(scorer["id"], IDENTIFIER, f"{context} ID")
    matches(scorer["version"], IDENTIFIER, f"{context} version")


def package_pins(
    inventory: object, context: str
) -> dict[str, tuple[str, str, str | None]]:
    if not isinstance(inventory, list):
        raise TypeError(f"{context} package_inventory must be an array")
    pins = {}
    uuids = set()
    for entry in inventory:
        if not isinstance(entry, dict):
            raise TypeError(f"{context} package inventory entry must be an object")
        required = {"id", "version", "receipt_sha256"}
        fields(
            entry,
            required | ({"package_uuid"} & entry.keys()),
            f"{context} package pin",
        )
        name = matches(entry["id"], PACKAGE_ID, f"{context} package ID")
        version = matches(
            entry["version"], PACKAGE_VERSION, f"{context} package version"
        )
        digest = matches(
            entry["receipt_sha256"], SHA256, f"{context} package receipt SHA-256"
        )
        uuid = entry.get("package_uuid")
        if uuid is not None:
            matches(uuid, PACKAGE_UUID, f"{context} package UUID")
        if name in pins or (uuid is not None and uuid in uuids):
            raise ValueError(f"{context} package inventory repeats a package pin")
        if uuid is not None:
            uuids.add(uuid)
        pins[name] = (version, digest, uuid)
    return pins


def planned_trials(workload: dict) -> dict[str, dict]:
    fields(
        workload,
        {"contract", "scope", "scorer", "manager_sha256", "product_version", "cases"},
        "workload",
    )
    if workload["contract"] != WORKLOAD_CONTRACT:
        raise ValueError(f"workload contract must be {WORKLOAD_CONTRACT}")
    if workload["scope"] not in ("simulation", "physical"):
        raise ValueError("workload scope must be simulation or physical")
    scorer_fields(workload["scorer"], "workload scorer")
    matches(workload["product_version"], PRODUCT_VERSION, "workload product version")
    matches(workload["manager_sha256"], SHA256, "workload manager SHA-256")
    cases = workload["cases"]
    if not isinstance(cases, list) or not cases:
        raise ValueError("workload must predeclare at least one case")

    trial_cases = {}
    case_ids = set()
    pairs = set()
    for case in cases:
        fields(
            case,
            {
                "id",
                "profile",
                "scene",
                "graph_revision",
                "package_inventory",
                "trial_ids",
                "minimum_successes",
            },
            "workload case",
        )
        case_id = matches(case["id"], IDENTIFIER, "case ID")
        pair = (
            matches(case["profile"], IDENTIFIER, f"case {case_id} profile"),
            matches(case["scene"], IDENTIFIER, f"case {case_id} scene"),
        )
        if case_id in case_ids or pair in pairs:
            raise ValueError(
                "workload case IDs and profile/scene pairs must be distinct"
            )
        case_ids.add(case_id)
        pairs.add(pair)
        matches(case["graph_revision"], SHA256, f"case {case_id} graph revision")
        package_pins(case["package_inventory"], f"case {case_id}")
        trial_ids = case["trial_ids"]
        if not isinstance(trial_ids, list) or not trial_ids:
            raise ValueError(f"case {case_id} must predeclare at least one trial")
        minimum = case["minimum_successes"]
        if type(minimum) is not int or not 0 <= minimum <= len(trial_ids):
            raise ValueError(
                f"case {case_id} minimum_successes exceeds the trial bounds"
            )
        for trial_id in trial_ids:
            matches(trial_id, IDENTIFIER, f"case {case_id} trial ID")
            if trial_id in trial_cases:
                raise ValueError(f"workload repeats trial ID {trial_id}")
            trial_cases[trial_id] = case
    return trial_cases


def checked_trial(row: dict, case: dict, workload: dict) -> tuple[str, str, str]:
    trial_id = row["id"]
    fields(
        row,
        {"id", "running", "owner_run", "stop", "score", "interventions", "cost"},
        f"trial {trial_id}",
    )
    running, owner, stop = (row[name] for name in ("running", "owner_run", "stop"))
    if not all(isinstance(record, dict) for record in (running, owner, stop)):
        raise ValueError(f"trial {trial_id} requires three manager artifacts")
    if running.get("state") != "running" or running.get("terminal") is not None:
        raise ValueError(f"trial {trial_id} manager status is not running")
    manager = running.get("manager", {})
    if (
        manager.get("executable_sha256") != workload["manager_sha256"]
        or manager.get("isos_version") != workload["product_version"]
    ):
        raise ValueError(f"trial {trial_id} manager does not match the frozen workload")
    run_id = matches(running.get("run_id"), IDENTIFIER, f"trial {trial_id} run ID")
    if owner.get("run_id") != run_id or owner.get("pending", False) is not False:
        raise ValueError(
            f"trial {trial_id} owner receipt is pending or selects another run"
        )
    if (
        running.get("active_revision") != case["graph_revision"]
        or owner.get("revision") != case["graph_revision"]
    ):
        raise ValueError(
            f"trial {trial_id} graph revision does not match the frozen case"
        )
    if package_pins(
        owner.get("package_inventory"), f"trial {trial_id}"
    ) != package_pins(case["package_inventory"], f"case {case['id']}"):
        raise ValueError(
            f"trial {trial_id} package inventory does not match the frozen case"
        )

    terminal = stop.get("terminal")
    if not isinstance(terminal, dict) or terminal.get("run_id") != run_id:
        raise ValueError(
            f"trial {trial_id} Stop receipt does not select the running trial"
        )
    stop_outcome = terminal.get("outcome")
    if stop_outcome not in ("confirmed", "unknown"):
        raise ValueError(f"trial {trial_id} has an invalid Stop outcome")
    score = row["score"]
    fields(score, {"scorer", "run_id", "outcome"}, f"trial {trial_id} score")
    if score["scorer"] != workload["scorer"] or score["run_id"] != run_id:
        raise ValueError(
            f"trial {trial_id} score does not match the frozen scorer and run"
        )
    if score["outcome"] not in OUTCOMES:
        raise ValueError(f"trial {trial_id} has an invalid independent outcome")
    return run_id, score["outcome"], stop_outcome


def summarize_workload(
    evidence: dict, expected: list[str], observed: dict[str, tuple[str, str, dict]]
) -> dict:
    missing_ids = sorted(set(expected) - observed.keys())
    original = Counter()
    unconfirmed = []
    scored = []
    for trial_id in expected:
        if trial_id not in observed:
            continue
        independent, stop, trial = observed[trial_id]
        scored.append(trial)
        original[independent] += 1
        if stop != "confirmed":
            unconfirmed.append(trial_id)
    summary = report(
        {
            "currency": evidence["currency"],
            "cost_categories": evidence["cost_categories"],
            "trials": scored,
        },
        allow_empty=True,
    )
    if missing_ids:
        summary["cost_per_success"] = None
    return {
        "planned_trials": len(expected),
        "missing_trial_ids": missing_ids,
        "independent_outcomes": {outcome: original[outcome] for outcome in OUTCOMES},
        "unconfirmed_stop_trial_ids": sorted(unconfirmed),
        **summary,
    }


def workload_report(evidence: dict, workload: dict, digest: str) -> dict:
    expected = planned_trials(workload)
    fields(
        evidence,
        {"contract", "workload_sha256", "currency", "cost_categories", "trials"},
        "workload evidence",
    )
    if evidence["contract"] != EVIDENCE_CONTRACT:
        raise ValueError(f"workload evidence contract must be {EVIDENCE_CONTRACT}")
    if evidence["workload_sha256"] != digest:
        raise ValueError("evidence does not match the exact workload SHA-256")
    trials = evidence["trials"]
    if not isinstance(trials, list):
        raise TypeError("workload trial evidence must be an array")
    observed = {}
    used_runs = set()
    for row in trials:
        trial_id = matches(row["id"], IDENTIFIER, "evidence trial ID")
        if trial_id not in expected or trial_id in observed:
            raise ValueError(
                f"evidence repeats or adds an unplanned trial ID {trial_id}"
            )
        run_id, score, stop = checked_trial(row, expected[trial_id], workload)
        if run_id in used_runs:
            raise ValueError(f"trial {trial_id} reuses an owner run")
        used_runs.add(run_id)
        observed[trial_id] = (
            score,
            stop,
            {
                "id": trial_id,
                "outcome": score if stop == "confirmed" else "uncertain",
                "interventions": row["interventions"],
                "cost": row["cost"],
            },
        )

    combined = summarize_workload(evidence, list(expected), observed)
    cases = []
    for case in workload["cases"]:
        summary = summarize_workload(evidence, case["trial_ids"], observed)
        gate = "incomplete"
        if not summary["missing_trial_ids"]:
            gate = (
                "pass"
                if summary["outcomes"]["success"] >= case["minimum_successes"]
                else "fail"
            )
        cases.append(
            {
                "id": case["id"],
                "profile": case["profile"],
                "scene": case["scene"],
                "graph_revision": case["graph_revision"],
                "minimum_successes": case["minimum_successes"],
                "gate": gate,
                **summary,
            }
        )
    gate = "incomplete"
    if not combined["missing_trial_ids"]:
        gate = "pass" if all(case["gate"] == "pass" for case in cases) else "fail"
    return {
        "contract": REPORT_CONTRACT,
        "workload_sha256": digest,
        "scope": workload["scope"],
        "scorer": workload["scorer"],
        "manager_sha256": workload["manager_sha256"],
        "product_version": workload["product_version"],
        "gate": gate,
        "cases": cases,
        **combined,
    }


def read_bounded(path: Path) -> bytes:
    with path.open("rb") as source:
        data = source.read(MAX_INPUT + 1)
    if len(data) > MAX_INPUT:
        raise ValueError(f"{path.name} exceeds 8 MiB")
    return data


def distinct_fields(pairs: list[tuple[str, object]]) -> dict[str, object]:
    value = {}
    for key, field in pairs:
        if key in value:
            raise ValueError(f"duplicate JSON field {key}")
        value[key] = field
    return value


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("evidence", type=Path)
    parser.add_argument(
        "--workload", type=Path, help="require a frozen versioned workload"
    )
    parser.add_argument(
        "--require-pass",
        action="store_true",
        help="exit with status 1 if a versioned workload fails or is incomplete",
    )
    args = parser.parse_args()
    if args.require_pass and args.workload is None:
        parser.error("--require-pass requires --workload")
    try:
        data = read_bounded(args.evidence)
        if args.workload is None:
            evidence = json.loads(data)
            if evidence.get("contract") == EVIDENCE_CONTRACT:
                raise ValueError("versioned task evidence requires --workload")
            result = report(evidence)
        else:
            workload = read_bounded(args.workload)
            result = workload_report(
                json.loads(data, object_pairs_hook=distinct_fields),
                json.loads(workload, object_pairs_hook=distinct_fields),
                hashlib.sha256(workload).hexdigest(),
            )
    except (
        OSError,
        ValueError,
        TypeError,
        KeyError,
        AttributeError,
        InvalidOperation,
    ) as error:
        parser.exit(2, f"invalid task evidence: {error}\n")
    print(json.dumps(result, indent=2))
    if args.require_pass and result["gate"] != "pass":
        parser.exit(1)


if __name__ == "__main__":
    main()
