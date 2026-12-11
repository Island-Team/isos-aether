//! Match a routed EOS consumer's typed witness against the owner-retained sample.

pub(super) mod contract;

use super::{digest, eos_software::Owner, software::exchange_evidence, software::write_evidence};
use anyhow::{Context, Result, ensure};
use contract::{SourceKind, Target};
use serde_json::{Value, json};
use std::{
  collections::BTreeMap,
  path::Path,
  thread,
  time::{Duration, Instant},
};

const PROOF_WAIT: Duration = Duration::from_secs(10);
const POLL_INTERVAL: Duration = Duration::from_millis(15);
const MATCH_WINDOW: usize = 32;
const REQUIRED_MATCHES: usize = 2;

struct Route<'a> {
  owner: &'a Owner<'a>,
  target: &'a Target<'a>,
  source: String,
  export: String,
  consumer: String,
}

impl<'a> Route<'a> {
  fn new(owner: &'a Owner<'a>, target: &'a Target<'a>) -> Result<Self> {
    Ok(Self {
      owner,
      target,
      source: owner.local_path(target.source)?,
      export: owner.local_path(target.export)?,
      consumer: owner.local_path(target.path)?,
    })
  }

  fn pool(&self, revision: &str, after: Option<&Value>, timeout: Duration) -> Result<(u16, Value)> {
    let mut request = json!({
      "schema_version":1,"core":"eos","op":"pool_read","run_id":self.owner.run_id,
      "revision":revision,"core_session_id":self.owner.session,
      "node":self.export,"resource":"data","method":"latest",
    });
    if let Some(cursor) = after {
      request["method"] = json!("newer");
      request["after"] = cursor.clone();
    }
    self
      .owner
      .request_bounded(
        "POST",
        "/v1/pool_read",
        &serde_json::to_vec(&request)?,
        timeout,
      )
      .with_context(|| format!("read EOS routed pool {}", self.target.pool))
  }

  fn consumer(&self, revision: &str, after: u64, timeout: Duration) -> Result<(u16, Value)> {
    let request = json!({
      "schema_version":1,"core":"eos","op":"debug-read","run_id":self.owner.run_id,
      "revision":revision,"core_session_id":self.owner.session,
      "node":self.consumer,"port":self.target.case.output_port,"payload":null,"after_sequence":after,
    });
    self
      .owner
      .request_bounded(
        "POST",
        "/v1/debug-read",
        &serde_json::to_vec(&request)?,
        timeout,
      )
      .with_context(|| format!("read EOS routed witness output for {}", self.target.path))
  }

  fn pool_frame(&self, mut reply: (u16, Value)) -> Result<Option<PoolFrame>> {
    if reply.0 == 422
      && matches!(
        reply.1["error"].as_str(),
        Some("pool_Empty" | "pool_Stale" | "pool_NoNewSample")
      )
    {
      return Ok(None);
    }
    // Pool reads carry the worker's reply body plus the owner's core session.
    ensure!(
      reply.0 == 200
        && reply.1["ok"] == true
        && reply.1["run_id"] == self.owner.run_id
        && reply.1["revision"] == self.owner.revision
        && reply.1["core_session_id"] == self.owner.session,
      "EOS routed pool read did not confirm the active owner session: {}",
      reply.1["error"]
    );
    let sample = &mut reply.1["sample"];
    let cursor = sample["cursor"].clone();
    let origin = sample["origin"].clone();
    let payload = &sample["payload"];
    let kind = self.target.kind;
    let witness = match kind {
      SourceKind::Camera => frame_witness(payload)?,
      SourceKind::ServiceJoints => joint_witness(payload)?,
      SourceKind::MockArm => {
        ensure!(
          payload["run_id"] == self.owner.run_id
            && payload["revision"] == self.owner.revision
            && payload["state"] == "ready"
            && nonempty(&payload["source_node"]),
          "EOS routed Mock arm observation did not confirm the active run and ready state"
        );
        json!({"observation":payload})
      }
    };
    let identity_fields = source_identity(kind, &witness);
    let source_sequence = source_sequence(kind, &witness)?;
    let broker_sequence = integer(&cursor["sequence"], "pool cursor sequence")?;
    let origin_sequence = integer(&origin["sequence"], "first publication sequence")?;
    let source_time = integer(&identity_fields["source_time_ns"], "payload source time")?;
    // The retained origin belongs to the source publication, rather than to the pool cursor.
    let identity = [
      ("sample.type_id", sample["type_id"] == kind.data_type()),
      ("sample.source_node", sample["source_node"] == self.source),
      (
        "sample.source_port",
        sample["source_port"] == kind.source_port(),
      ),
      ("cursor.run_id", cursor["run_id"] == self.owner.run_id),
      ("cursor.revision", cursor["revision"] == self.owner.revision),
      ("cursor.eos", cursor["eos"] == self.owner.instance),
      ("cursor.pool", cursor["pool"] == self.target.pool),
      ("cursor.robot", nonempty(&cursor["robot"])),
      ("cursor.generation", nonempty(&cursor["generation"])),
      ("cursor.epoch", cursor["epoch"].is_u64()),
      ("origin.run_id", origin["run_id"] == cursor["run_id"]),
      ("origin.eos", origin["eos"] == cursor["eos"]),
      ("origin.robot", origin["robot"] == cursor["robot"]),
      ("origin.node", origin["node"] == self.source),
      ("origin.port", origin["port"] == kind.source_port()),
      ("origin.pool", nonempty(&origin["pool"])),
      (
        "origin.generation",
        origin["generation"] == cursor["generation"],
      ),
      ("origin.epoch", origin["epoch"].is_u64()),
      (
        "origin.source_clock",
        origin["source_clock"] == identity_fields["clock"],
      ),
      (
        "origin.source_time_ns",
        origin["source_time_ns"] == source_time,
      ),
    ];
    let mismatched = identity
      .iter()
      .filter_map(|(field, matches)| (!matches).then_some(*field))
      .collect::<Vec<_>>();
    ensure!(
      mismatched.is_empty(),
      "EOS routed pool sample did not come from the selected source and pool: {}",
      mismatched.join(", ")
    );
    // Seal the projected witness and provenance.
    sample["payload"] = witness;
    Ok(Some(PoolFrame {
      reply,
      cursor,
      origin,
      source_sequence,
      broker_sequence,
      origin_sequence,
      source_time,
    }))
  }

  fn consumer_frame(&self, reply: (u16, Value), after: u64) -> Result<Option<ConsumerFrame>> {
    self.owner.assert_live(&reply)?;
    let sample = reply
      .1
      .get("sample")
      .context("EOS consumer read omitted its sample field")?;
    if sample.is_null() {
      return Ok(None);
    }
    let sequence = integer(&sample["sequence"], "consumer output sequence")?;
    ensure!(
      sequence > after
        && sample["node"] == self.consumer
        && sample["output"]["port"] == self.target.case.output_port,
      "EOS route consumer read did not return a fresh sample from the selected output"
    );
    let source_sequence = source_sequence(self.target.kind, &sample["output"]["payload"])?;
    Ok(Some(ConsumerFrame {
      reply,
      sequence,
      source_sequence,
    }))
  }
}

fn nonempty(value: &Value) -> bool {
  value.as_str().is_some_and(|text| !text.is_empty())
}

fn integer(value: &Value, field: &str) -> Result<u64> {
  value
    .as_u64()
    .with_context(|| format!("EOS routed qualification has no {field}"))
}

fn source_sequence(kind: SourceKind, witness: &Value) -> Result<u64> {
  let metadata = match kind {
    SourceKind::Camera => &witness["sample"],
    SourceKind::MockArm => &witness["observation"],
    SourceKind::ServiceJoints => &witness["observation"]["sample"],
  };
  integer(&metadata["sequence"], "witness source sequence")
}

fn source_identity(kind: SourceKind, witness: &Value) -> Value {
  match kind {
    SourceKind::Camera => witness["sample"].clone(),
    SourceKind::ServiceJoints => witness["observation"]["sample"].clone(),
    SourceKind::MockArm => json!({
      "clock":"monotonic",
      "frame_id":witness["observation"]["source_node"],
      "source_time_ns":witness["observation"]["sampled_at_monotonic_ns"],
    }),
  }
}

fn joint_witness(observation: &Value) -> Result<Value> {
  validate_joint_observation(observation)?;
  Ok(json!({"observation":observation}))
}

pub(super) fn validate_joint_observation(observation: &Value) -> Result<()> {
  let descriptor: island_node_sdk::DataTypeDescriptor = serde_json::from_value(
    island_node_sdk::contracts::data_type(SourceKind::ServiceJoints.data_type())
      .context("canonical joint-state descriptor is missing")?,
  )?;
  island_node_sdk::validate_data_payload(&descriptor, observation, descriptor.max_payload_bytes)
    .context("EOS routed joint observation does not match the canonical joint-state contract")
}

pub(super) fn frame_witness(frame: &Value) -> Result<Value> {
  let sample = &frame["sample"];
  let data = frame["data"]
    .as_str()
    .filter(|value| !value.is_empty())
    .context("EOS routed pool frame has no encoded data")?;
  ensure!(
    sample["frame_id"].as_str().is_some_and(|id| !id.is_empty())
      && matches!(
        sample["clock"].as_str(),
        Some("system" | "simulation" | "monotonic")
      )
      && frame["width_px"].as_u64().is_some_and(|size| size > 0)
      && frame["height_px"].as_u64().is_some_and(|size| size > 0)
      && matches!(frame["encoding"].as_str(), Some("jpeg" | "rgb8")),
    "EOS routed pool frame has invalid geometry, encoding or source metadata"
  );
  Ok(json!({
    "sample":sample,"width_px":frame["width_px"],"height_px":frame["height_px"],
    "encoding":frame["encoding"],"data_sha256":digest(data.as_bytes()),
  }))
}

struct PoolFrame {
  reply: (u16, Value),
  cursor: Value,
  origin: Value,
  source_sequence: u64,
  broker_sequence: u64,
  origin_sequence: u64,
  source_time: u64,
}

struct ConsumerFrame {
  reply: (u16, Value),
  sequence: u64,
  source_sequence: u64,
}

struct MatchProgress {
  source_sequence: u64,
  source_time: u64,
  broker_sequence: u64,
  origin_sequence: u64,
  consumer_sequence: u64,
  cursor: Value,
  origin: Value,
  sample: Value,
}

impl MatchProgress {
  fn advances(&self, previous: &Self) -> bool {
    self.source_sequence > previous.source_sequence
      && self.source_time > previous.source_time
      && self.broker_sequence > previous.broker_sequence
      && self.origin_sequence > previous.origin_sequence
      && self.consumer_sequence > previous.consumer_sequence
      && [
        "robot",
        "eos",
        "revision",
        "run_id",
        "pool",
        "generation",
        "epoch",
      ]
      .iter()
      .all(|field| self.cursor[*field] == previous.cursor[*field])
      && ["pool", "generation", "epoch", "node", "port"]
        .iter()
        .all(|field| self.origin[*field] == previous.origin[*field])
      && ["clock", "frame_id"]
        .iter()
        .all(|field| self.sample[*field] == previous.sample[*field])
  }
}

fn retain_sample<T>(samples: &mut BTreeMap<u64, T>, sequence: u64, frame: T) {
  samples.insert(sequence, frame);
  if samples.len() > MATCH_WINDOW {
    samples.pop_first();
  }
}

fn remaining(deadline: Instant) -> Result<Duration> {
  deadline
    .checked_duration_since(Instant::now())
    .filter(|duration| !duration.is_zero())
    .map(|duration| duration.min(Duration::from_secs(2)))
    .context("EOS routed qualification did not match two source samples before the deadline")
}

pub(super) fn replay(
  owner: &Owner<'_>,
  target: &Target<'_>,
  root: &Path,
  index: usize,
) -> Result<()> {
  let route = Route::new(owner, target)?;
  let deadline = Instant::now() + PROOF_WAIT;
  let mut cursor = None;
  let mut consumer_after = 0;
  let mut frames = BTreeMap::new();
  let mut outputs = BTreeMap::new();
  let mut last = None;
  let mut matched = 0;
  while matched < REQUIRED_MATCHES {
    let next_frame = route.pool(owner.revision, cursor.as_ref(), remaining(deadline)?)?;
    if let Some(frame) = route.pool_frame(next_frame)? {
      cursor = Some(frame.cursor.clone());
      retain_sample(&mut frames, frame.source_sequence, frame);
    }
    let next_output = route.consumer(owner.revision, consumer_after, remaining(deadline)?)?;
    if let Some(output) = route.consumer_frame(next_output, consumer_after)? {
      consumer_after = output.sequence;
      retain_sample(&mut outputs, output.source_sequence, output);
    }
    let common = frames
      .keys()
      .copied()
      .filter(|key| outputs.contains_key(key))
      .collect::<Vec<_>>();
    for source_sequence in common {
      let frame = frames.remove(&source_sequence).expect("matched pool frame");
      let output = outputs
        .remove(&source_sequence)
        .expect("matched consumer witness");
      let expected = &frame.reply.1["sample"]["payload"];
      let actual = &output.reply.1["sample"]["output"]["payload"];
      let evidence = json!({
        "pool":{"status":frame.reply.0,"reply":frame.reply.1},
        "consumer":{"status":output.reply.0,"reply":output.reply.1},
      });
      if actual != expected {
        write_evidence(
          root,
          &format!("routed-{index}-witness-mismatch.json"),
          &evidence,
        )?;
        anyhow::bail!(
          "EOS routed consumer witness differs from the retained source sample for {}",
          target.path
        );
      }
      let progress = MatchProgress {
        source_sequence,
        source_time: frame.source_time,
        broker_sequence: frame.broker_sequence,
        origin_sequence: frame.origin_sequence,
        consumer_sequence: output.sequence,
        cursor: frame.cursor,
        origin: frame.origin,
        sample: source_identity(target.kind, expected),
      };
      ensure!(
        last
          .as_ref()
          .is_none_or(|previous| progress.advances(previous)),
        "EOS routed qualification did not observe increasing samples in the same source, pool and consumer streams"
      );
      write_evidence(
        root,
        &format!("routed-{index}-witness-{matched}.json"),
        &evidence,
      )?;
      last = Some(progress);
      matched += 1;
      if matched == REQUIRED_MATCHES {
        break;
      }
      frames.retain(|key, _| *key > source_sequence);
      outputs.retain(|key, _| *key > source_sequence);
    }
    if matched < REQUIRED_MATCHES {
      thread::sleep(POLL_INTERVAL.min(remaining(deadline)?));
    }
  }

  let stale_revision = if owner.revision == "0".repeat(64) {
    "1".repeat(64)
  } else {
    "0".repeat(64)
  };
  check_fences(&route, root, index, &stale_revision, false)
}

pub(super) fn confirm_stopped(
  owner: &Owner<'_>,
  target: &Target<'_>,
  root: &Path,
  index: usize,
) -> Result<()> {
  check_fences(
    &Route::new(owner, target)?,
    root,
    index,
    owner.revision,
    true,
  )
}

fn check_fences(
  route: &Route<'_>,
  root: &Path,
  index: usize,
  revision: &str,
  stopped: bool,
) -> Result<()> {
  let (label, status, error) = if stopped {
    ("after-stop", 409, "core_session_mismatch")
  } else {
    ("stale", 422, "stale_or_missing_run")
  };
  for (interface, reply) in [
    ("pool", route.pool(revision, None, Duration::from_secs(2))?),
    (
      "consumer",
      route.consumer(revision, 0, Duration::from_secs(2))?,
    ),
  ] {
    exchange_evidence(
      root,
      &format!("routed-{index}-{interface}-{label}.json"),
      &reply,
    )?;
    ensure!(
      reply.0 == status && reply.1["error"] == error && reply.1["sample"].is_null(),
      "EOS routed {interface} did not fence the {label} probe"
    );
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn witness_hashes_the_encoded_frame_without_retaining_it() {
    let frame = json!({
      "sample":{"clock":"simulation","frame_id":"front","sequence":2,"source_time_ns":3},
      "width_px":320,"height_px":240,"encoding":"jpeg","data":"/9j/2Q==",
    });
    let witness = frame_witness(&frame).unwrap();
    assert_eq!(witness["data_sha256"], digest(b"/9j/2Q=="));
    assert_eq!(witness["sample"], frame["sample"]);
    assert_eq!(witness["width_px"], 320);
    assert_eq!(witness["height_px"], 240);
    assert_eq!(witness["encoding"], "jpeg");
    assert!(witness.get("data").is_none());
  }

  #[test]
  fn joint_witness_retains_the_observation_and_uses_only_its_canonical_sample() {
    let mut observation = json!({
      "sample":{"clock":"simulation","frame_id":"robot_base","sequence":7,"source_time_ns":10},
      "joint_names":["shoulder"],"position_rad":[0.9092974268256817],
      "velocity_rad_s":[-0.00019047046394526102],
    });
    let witness = joint_witness(&observation).unwrap();
    assert_eq!(witness, json!({"observation":observation}));
    let mut forwarded = witness.clone();
    for _ in 0..3 {
      forwarded = serde_json::from_slice(&serde_json::to_vec(&forwarded).unwrap()).unwrap();
      assert_eq!(forwarded, witness);
    }
    assert_eq!(
      source_sequence(SourceKind::ServiceJoints, &witness).unwrap(),
      7
    );
    assert_eq!(
      source_identity(SourceKind::ServiceJoints, &witness),
      observation["sample"]
    );
    observation["sample"]["clock"] = json!("unknown");
    assert!(joint_witness(&observation).is_err());
  }

  #[test]
  fn matched_progress_cannot_cross_a_pool_epoch_or_source_clock() {
    let sample = |sequence, generation, epoch, clock| MatchProgress {
      source_sequence: sequence,
      source_time: sequence,
      broker_sequence: sequence,
      origin_sequence: sequence,
      consumer_sequence: sequence,
      cursor: json!({
        "robot":"robot","eos":"primary","revision":"revision","run_id":"run",
        "pool":"camera","generation":generation,"epoch":epoch,
      }),
      origin: json!({"pool":"first-publication","generation":generation,"epoch":9,"node":"camera","port":"frame"}),
      sample: json!({"clock":clock,"frame_id":"front"}),
    };
    let initial = sample(1, "generation", 1, "simulation");
    assert!(sample(2, "generation", 1, "simulation").advances(&initial));
    assert!(!sample(1, "generation", 1, "simulation").advances(&initial));
    assert!(!sample(2, "other", 1, "simulation").advances(&initial));
    assert!(!sample(2, "generation", 2, "simulation").advances(&initial));
    assert!(!sample(2, "generation", 1, "system").advances(&initial));
    let mut other_frame = sample(2, "generation", 1, "simulation");
    other_frame.sample["frame_id"] = json!("other");
    assert!(!other_frame.advances(&initial));
    let mut origin_reset = sample(2, "generation", 1, "simulation");
    origin_reset.origin["epoch"] = json!(10);
    assert!(!origin_reset.advances(&initial));
    let mut repeated_origin = sample(2, "generation", 1, "simulation");
    repeated_origin.origin_sequence = initial.origin_sequence;
    assert!(!repeated_origin.advances(&initial));
  }
}
