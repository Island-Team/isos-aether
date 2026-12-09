//! Real IsOS service and action probes within the selected UI worker run.

mod contract;
pub(super) use contract::{Probe, Target, read_probe, targets, validate_types};

use super::{Paths, software::exchange_evidence};
use crate::app::server::replay_debug_endpoint;
use anyhow::{Context, Result, ensure};
use node_sdk::EndpointRole;
use serde_json::{Value, json};
use std::{
  path::Path,
  thread,
  time::{Duration, Instant},
};

const SERVICE_DEADLINE_MS: u64 = 5000;
const ACTION_WAIT: Duration = Duration::from_secs(8);
const POLL_INTERVAL: Duration = Duration::from_millis(40);

pub(super) struct Owner<'a> {
  pub(super) paths: &'a Paths,
  pub(super) name: &'a str,
  pub(super) run_id: &'a str,
  pub(super) revision: &'a str,
}

struct Invocation<'a> {
  owner: &'a Owner<'a>,
  target: &'a Target<'a>,
  id: String,
}

impl Invocation<'_> {
  fn submit_op(&self) -> &'static str {
    match self.target.role {
      EndpointRole::Service => "call",
      EndpointRole::Action => "action_send",
    }
  }

  fn request(&self, op: &str, payload: &Value, fences: (&str, &str)) -> Result<(u16, Value)> {
    let request = json!({
      "schema_version":1,"node":self.target.path,"port":self.target.case.endpoint,"op":op,
      "run_id":fences.0,"active_revision":fences.1,"payload":payload,"id":self.id,
      "deadline_ms":(op == "call").then_some(SERVICE_DEADLINE_MS),
    });
    Ok(replay_debug_endpoint(
      self.owner.paths,
      self.owner.name,
      &serde_json::to_vec(&request)?,
    ))
  }

  fn active(&self, op: &str, payload: &Value) -> Result<(u16, Value)> {
    self.request(op, payload, (self.owner.run_id, self.owner.revision))
  }

  fn confirm_reply<'a>(&self, reply: &'a (u16, Value)) -> Result<&'a Value> {
    let data = &reply.1["data"];
    ensure!(
      reply.0 == 200
        && reply.1["ok"] == true
        && data["schema_version"] == 1
        && data["run_id"] == self.owner.run_id
        && data["revision"] == self.owner.revision
        && data["node"] == self.target.path
        && data["port"] == self.target.case.endpoint
        && data["node_type"] == self.target.case.node_type
        && data["id"] == self.id,
      "IsOS endpoint {} did not return a correlated reply for {}: status {}, {}",
      self.target.case.endpoint,
      self.target.path,
      reply.0,
      reply.1["error"]["code"]
    );
    Ok(data)
  }

  fn wait_for(
    &self,
    terminal: &str,
    intermediate: &str,
    mut observe: impl FnMut(&(u16, Value)) -> Result<()>,
  ) -> Result<(u16, Value)> {
    let deadline = Instant::now() + ACTION_WAIT;
    loop {
      let reply = self.active("action_status", &Value::Null)?;
      ensure!(
        Instant::now() <= deadline,
        "IsOS action {} did not reach {terminal} before the qualification deadline",
        self.target.case.endpoint
      );
      let data = self.confirm_reply(&reply)?;
      observe(&reply)?;
      if data["status"] == terminal {
        return Ok(reply);
      }
      ensure!(
        data["status"] == intermediate,
        "IsOS action {} reached {} while waiting for {terminal}",
        self.target.case.endpoint,
        data["status"]
      );
      thread::sleep(POLL_INTERVAL.min(deadline.saturating_duration_since(Instant::now())));
    }
  }
}

fn fenced(reply: &(u16, Value)) -> bool {
  reply.0 == 409 && reply.1["ok"] == false && reply.1["error"]["code"] == "revision_conflict"
}

fn write_reply(root: &Path, index: usize, label: &str, reply: &(u16, Value)) -> Result<()> {
  exchange_evidence(root, &format!("endpoint-{index}-{label}.json"), reply)
}

fn qualify_rejections(negative: &Invocation<'_>, root: &Path, index: usize) -> Result<()> {
  let target = negative.target;
  let invalid = negative.active(negative.submit_op(), &target.case.invalid_input)?;
  write_reply(root, index, "invalid", &invalid)?;
  ensure!(
    invalid.1["ok"] == false
      && matches!(
        (invalid.0, invalid.1["error"]["code"].as_str()),
        (422, Some("admission_rejected")) | (413, Some("request_failed"))
      ),
    "IsOS manager did not reject invalid input for endpoint {}",
    target.case.endpoint
  );

  let owner = negative.owner;
  let stale_revision = if owner.revision == "0".repeat(64) {
    "1".repeat(64)
  } else {
    "0".repeat(64)
  };
  let stale = negative.request(
    negative.submit_op(),
    &target.case.input,
    (owner.run_id, &stale_revision),
  )?;
  write_reply(root, index, "stale", &stale)?;
  ensure!(
    fenced(&stale),
    "IsOS manager did not fence a stale endpoint revision"
  );
  let stale_run = format!("stale-{}", owner.run_id);
  let stale = negative.request(
    negative.submit_op(),
    &target.case.input,
    (&stale_run, owner.revision),
  )?;
  write_reply(root, index, "stale-run", &stale)?;
  ensure!(
    fenced(&stale),
    "IsOS manager did not fence a stale endpoint run"
  );

  if target.role == EndpointRole::Action {
    let lookup = negative.active("action_status", &Value::Null)?;
    write_reply(root, index, "rejected-goal-status", &lookup)?;
    ensure!(
      lookup.0 == 422
        && lookup.1["ok"] == false
        && lookup.1["error"]["code"] == "admission_rejected"
        && lookup.1["error"]["message"] == "external worker rejected operation",
      "IsOS manager retained an action goal for a rejected submission"
    );
  }
  Ok(())
}

fn qualify_cancellation(cancellation: &Invocation<'_>, root: &Path, index: usize) -> Result<()> {
  let input = cancellation
    .target
    .case
    .cancel_input
    .as_ref()
    .context("missing qualification input for action cancellation")?;
  let sent = cancellation.active("action_send", input)?;
  write_reply(root, index, "cancel-send", &sent)?;
  ensure!(
    cancellation.confirm_reply(&sent)?["status"] == "running",
    "IsOS action {} did not remain running for cancellation",
    cancellation.target.case.endpoint
  );
  let cancel = cancellation.active("action_cancel", &Value::Null)?;
  write_reply(root, index, "action-cancel", &cancel)?;
  ensure!(
    matches!(
      cancellation.confirm_reply(&cancel)?["status"].as_str(),
      Some("cancel_requested" | "cancelled")
    ),
    "IsOS action {} did not acknowledge cancellation",
    cancellation.target.case.endpoint
  );
  let cancelled = cancellation.wait_for("cancelled", "cancel_requested", |_| Ok(()))?;
  write_reply(root, index, "action-cancelled", &cancelled)
}

pub(super) fn replay(owner: &Owner<'_>, targets: &[Target<'_>], root: &Path) -> Result<()> {
  for (index, target) in targets.iter().enumerate() {
    let invocation = |purpose| Invocation {
      owner,
      target,
      id: format!("qualification-{index}-{purpose}"),
    };
    qualify_rejections(&invocation("negative"), root, index)?;
    let positive = invocation("result");
    let mut feedback_seen = target.case.expected_feedback.is_none();
    let mut observe_feedback = |reply: &(u16, Value)| -> Result<()> {
      if !feedback_seen
        && target.case.expected_feedback.as_ref() == reply.1["data"].get("feedback")
        && !reply.1["data"]["feedback"].is_null()
      {
        write_reply(root, index, "feedback", reply)?;
        feedback_seen = true;
      }
      Ok(())
    };

    let sent = positive.active(positive.submit_op(), &target.case.input)?;
    let result = match target.role {
      EndpointRole::Service => {
        write_reply(root, index, "call", &sent)?;
        positive.confirm_reply(&sent)?;
        observe_feedback(&sent)?;
        sent
      }
      EndpointRole::Action => {
        write_reply(root, index, "action-send", &sent)?;
        ensure!(
          matches!(
            positive.confirm_reply(&sent)?["status"].as_str(),
            Some("running" | "succeeded")
          ),
          "IsOS action {} did not start",
          target.case.endpoint
        );
        observe_feedback(&sent)?;
        let done = positive.wait_for("succeeded", "running", &mut observe_feedback)?;
        write_reply(root, index, "action-succeeded", &done)?;
        done
      }
    };
    let data = positive.confirm_reply(&result)?;
    ensure!(
      data["status"] == "succeeded" && data.get("result") == Some(&target.case.expected_output),
      "IsOS endpoint {} did not return the expected typed output",
      target.case.endpoint
    );
    ensure!(
      feedback_seen,
      "IsOS endpoint {} did not expose the expected typed feedback",
      target.case.endpoint
    );
    if target.role == EndpointRole::Action {
      qualify_cancellation(&invocation("cancel"), root, index)?;
    }
  }
  Ok(())
}

pub(super) fn confirm_stopped(
  owner: &Owner<'_>,
  targets: &[Target<'_>],
  root: &Path,
) -> Result<()> {
  for (index, target) in targets.iter().enumerate() {
    let invocation = Invocation {
      owner,
      target,
      id: format!("qualification-{index}-result"),
    };
    let rejected = invocation.active(invocation.submit_op(), &target.case.input)?;
    write_reply(root, index, "after-stop", &rejected)?;
    ensure!(
      fenced(&rejected),
      "IsOS manager did not fence endpoint input after Stop"
    );
    if target.role == EndpointRole::Action {
      let rejected = invocation.active("action_status", &Value::Null)?;
      write_reply(root, index, "action-status-after-stop", &rejected)?;
      ensure!(
        fenced(&rejected),
        "IsOS manager did not fence action status after Stop"
      );
    }
  }
  Ok(())
}
