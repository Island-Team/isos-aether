//! Typed output storage and resource admission at the EOS host boundary.
use std::{
  collections::BTreeMap,
  sync::Arc,
  time::{Duration, Instant},
};
use serde_json::{json, Value};
use crate::pool::{
  Cancellation, Cursor, Isolation, NodeConfig, PoolBroker, PoolConfig, ProducerHandle, ReadRequest,
  RunIdentity, SampleMeta, Selection, OwnedSample, BorrowedSample, TaskPermit, CopyReservation,
  SharedSample,
};

pub(super) struct ResourceRead {
  pub value: Value,
  converted_media: Option<Vec<u8>>,
  _copies: Vec<OwnedSample>,
  _borrows: Vec<BorrowedSample>,
  freshness_deadline: Instant,
  task: TaskPermit,
  _scratch: Option<CopyReservation>,
}
impl ResourceRead {
  pub fn received(&self) -> Instant {
    self
      ._copies
      .first()
      .map(|s| s.info().received)
      .or_else(|| self._borrows.first().map(|s| s.info().received))
      .unwrap_or_else(Instant::now)
  }
  pub fn media_view(&self) -> Result<Option<crate::media::MediaView<'_>>, String> {
    match self.encoded_payload() {
      Some(bytes) => crate::media::decode(bytes),
      None => Ok(None),
    }
  }
  pub fn shared_sample(&self) -> Option<SharedSample> {
    if self._borrows.len() == 1 {
      self._borrows[0].shared_sample().ok()
    } else {
      None
    }
  }
  pub fn encoded_payload(&self) -> Option<&[u8]> {
    if let Some(packet) = self.converted_media.as_ref() {
      Some(packet)
    } else if self._copies.len() == 1 {
      Some(self._copies[0].as_bytes())
    } else if self._borrows.len() == 1 {
      Some(self._borrows[0].as_bytes())
    } else {
      None
    }
  }
  pub fn accept_result(&self) -> Result<(), String> {
    self.task.accept_result().map_err(|error| error.to_string())
  }
  pub fn validate_input_freshness(&self) -> Result<(), String> {
    self.accept_result()?;
    if Instant::now() >= self.freshness_deadline {
      Err("pool_Stale".into())
    } else {
      Ok(())
    }
  }
  pub fn cursor(&self) -> Option<Cursor> {
    let value = self.value.get("cursor").or_else(|| {
      self.value["samples"]
        .as_array()
        .and_then(|samples| samples.last())
        .and_then(|sample| sample.get("cursor"))
    })?;
    serde_json::from_value(value.clone()).ok()
  }
}
/// Run-local metadata for a cached combined export. The full payload stays in
/// the budgeted output pool. No member lease survives the composition step.
#[derive(Debug)]
pub(super) struct SnapshotStamp {
  pub id: String,
  sampled_at: Instant,
  expires_at: Option<Instant>,
}

impl SnapshotStamp {
  pub fn refresh_ages(&self, payload: &mut Value, now: Instant) -> Option<()> {
    if payload["snapshot_id"] != self.id || self.expires_at.is_some_and(|end| now >= end) {
      return None;
    }
    let elapsed = now.saturating_duration_since(self.sampled_at).as_millis() as u64;
    for member in payload["members"].as_array_mut()? {
      let age = member["received_age_ms"].as_u64()?.checked_add(elapsed)?;
      member["received_age_ms"] = json!(age);
    }
    // Additional digits in updated ages still count against the carrier bound.
    (serde_json::to_vec(payload).ok()?.len() <= 32768).then_some(())
  }
}

pub(super) struct OutputPools {
  pub broker: Arc<PoolBroker>,
  started: Instant,
  identity: RunIdentity,
  sources: BTreeMap<(String, String), Vec<(String, ProducerHandle)>>,
  host_sources: BTreeMap<(String, String), String>,
  bindings: BTreeMap<(String, String), Value>,
  history_limits: BTreeMap<String, (usize, usize)>,
  max_ages: BTreeMap<String, Duration>,
}
impl OutputPools {
  #[cfg(test)]
  pub fn new(
    run: &str,
    revision: &str,
    outputs: &[(String, String, String, usize)],
  ) -> Result<Self, String> {
    Self::configured(run, revision, outputs, &json!({}))
  }
  pub fn configured(
    run: &str,
    revision: &str,
    outputs: &[(String, String, String, usize)],
    settings: &Value,
  ) -> Result<Self, String> {
    Self::configured_in_domain(run, revision, outputs, settings, None)
  }
  pub fn configured_in_domain(
    run: &str,
    revision: &str,
    outputs: &[(String, String, String, usize)],
    settings: &Value,
    domain: Option<&crate::pool::PoolDomain>,
  ) -> Result<Self, String> {
    let mut configs = Vec::new();
    let mut sources = BTreeMap::<_, Vec<_>>::new();
    if let Some(pools) = settings["pools"].as_object() {
      for (id, pool) in pools {
        configs.push(PoolConfig {
          id: id.clone(),
          type_id: pool["type_id"].as_str().ok_or("pool_type_missing")?.into(),
          producer_node: pool["source_node"]
            .as_str()
            .ok_or("pool_source_missing")?
            .into(),
          producer_port: pool["source_port"]
            .as_str()
            .ok_or("pool_port_missing")?
            .into(),
          max_sample_bytes: pool["max_sample_bytes"]
            .as_u64()
            .ok_or("pool_sample_size_missing")? as usize,
          capacity_bytes: pool["capacity_bytes"]
            .as_u64()
            .ok_or("pool_capacity_missing")? as usize,
          history_samples: pool["history"]["max_samples"].as_u64().unwrap_or(0) as usize,
          history_bytes: pool["history"]["max_bytes"].as_u64().unwrap_or(0) as usize,
          history_max_age_ms: pool["history"]["max_age_ms"]
            .as_u64()
            .filter(|ms| *ms > 0)
            .unwrap_or(1000),
          max_age_ms: pool["max_age_ms"].as_u64().unwrap_or(1000),
          require_source_age: pool["require_source_age"].as_bool().unwrap_or(false),
        });
      }
    }
    let mut host_sources = BTreeMap::new();
    for (index, (node, port, type_id, bytes)) in outputs.iter().enumerate() {
      // Ordinary typed output delivery has a canonical cache independent from
      // authored resource retention, size limits and per-resource validity.
      if host_sources
        .insert((node.clone(), port.clone()), format!("@output_{index}"))
        .is_some()
      {
        return Err("pool_output_duplicate".into());
      }
      configs.push(PoolConfig {
        id: format!("@output_{index}"),
        type_id: type_id.clone(),
        producer_node: node.clone(),
        producer_port: port.clone(),
        max_sample_bytes: *bytes,
        capacity_bytes: bytes.checked_mul(2).ok_or("pool_size_overflow")?,
        history_samples: 0,
        history_bytes: 0,
        history_max_age_ms: 1000,
        max_age_ms: 60_000,
        require_source_age: false,
      });
    }
    let mut nodes = Vec::new();
    let mut bindings = BTreeMap::new();
    if let Some(definitions) = settings["nodes"].as_array() {
      for definition in definitions {
        let node = definition["path"].as_str().ok_or("node_path_missing")?;
        let Some(resources) = definition["node"]["resources"]
          .as_object()
          .filter(|r| !r.is_empty())
        else {
          continue;
        };
        let mut declared = Vec::new();
        let mut bytes = 0usize;
        let snapshot = definition["node"]["node_type"] == "eos.pool.status.status_snapshot@v0.2";
        let mut copies = if snapshot { 196608usize } else { 0 };
        let mut leases = 0usize;
        let mut copy_handles = usize::from(snapshot);
        let mut tasks = usize::MAX;
        let mut waiters = 0usize;
        let mut lease_ms = u64::MAX;
        let mut grace_ms = u64::MAX;
        for (resource, binding) in resources {
          let pool = binding["pool"].as_str().ok_or("resource_pool_missing")?;
          if !configs.iter().any(|p| p.id == pool) {
            return Err("resource_pool_unknown".into());
          }
          let export = definition["builtin"] == "pool_export";
          if binding["access"] == "borrow" && !export {
            return Err("resource_borrow_unsupported_by_node_abi".into());
          }
          bindings.insert((node.into(), resource.clone()), binding.clone());
          declared.push(pool.into());
          bytes = bytes
            .checked_add(
              binding["max_borrowed_bytes"]
                .as_u64()
                .unwrap_or(24 * 1024 * 1024) as usize,
            )
            .ok_or("pool_size_overflow")?;
          copies = copies
            .checked_add(
              binding["max_copy_bytes"]
                .as_u64()
                .unwrap_or(24 * 1024 * 1024) as usize,
            )
            .ok_or("pool_size_overflow")?;
          copy_handles += binding["max_copy_handles"].as_u64().unwrap_or(1) as usize;
          leases += binding["max_handles"].as_u64().unwrap_or(1) as usize;
          tasks = tasks.min(binding["max_tasks"].as_u64().unwrap_or(1) as usize);
          waiters += binding["max_waiters"].as_u64().unwrap_or(1) as usize;
          lease_ms = lease_ms.min(binding["lease_ms"].as_u64().unwrap_or(100));
          grace_ms = grace_ms.min(binding["release_grace_ms"].as_u64().unwrap_or(100));
        }
        declared.sort();
        declared.dedup();
        nodes.push(NodeConfig {
          id: node.into(),
          pools: declared,
          max_copies: copy_handles,
          max_borrowed_bytes: bytes,
          max_copy_bytes: copies,
          max_leases: leases,
          max_tasks: tasks,
          max_waiters: waiters,
          lease_ms,
          release_grace_ms: grace_ms,
          isolation: if definition["builtin"] == "pool_export"
            && resources
              .values()
              .any(|binding| binding["access"] != "copy")
          {
            Isolation::Cooperative
          } else {
            Isolation::CopyOnly
          },
        });
      }
    }
    let max = configs
      .iter()
      .map(|pool| pool.max_sample_bytes)
      .max()
      .unwrap_or(1);
    nodes.push(NodeConfig {
      id: "@host".into(),
      max_copies: 1,
      pools: configs.iter().map(|pool| pool.id.clone()).collect(),
      max_borrowed_bytes: 0,
      max_copy_bytes: max
        .checked_mul(6)
        .and_then(|n| n.checked_add(65536))
        .ok_or("pool_size_overflow")?,
      max_leases: 1,
      max_tasks: 1,
      max_waiters: 1,
      lease_ms: 1000,
      release_grace_ms: 100,
      isolation: Isolation::CopyOnly,
    });
    let required =
      PoolBroker::required_budget(&configs, &nodes).map_err(|error| error.to_string())?;
    let budget = settings["pool_budget_bytes"]
      .as_u64()
      .unwrap_or(1024 * 1024 * 1024) as usize;
    if required > budget {
      return Err("eos_pool_budget_exceeded".into());
    }
    let history_limits = configs
      .iter()
      .map(|pool| (pool.id.clone(), (pool.history_samples, pool.history_bytes)))
      .collect();
    let max_ages = configs
      .iter()
      .map(|pool| (pool.id.clone(), Duration::from_millis(pool.max_age_ms)))
      .collect();
    let identity = RunIdentity {
      robot: settings["robot_id"].as_str().unwrap_or("runtime").into(),
      eos: settings["eos_instance"].as_str().unwrap_or("eos").into(),
      run_id: run.into(),
      revision: revision.into(),
    };
    let broker = Arc::new(
      match domain {
        Some(domain) => PoolBroker::new_in_domain(identity.clone(), configs.clone(), nodes, domain),
        None => PoolBroker::new(identity.clone(), configs.clone(), nodes, budget),
      }
      .map_err(|error| error.to_string())?,
    );
    for config in configs {
      let producer = broker
        .producer(&config.id, &config.producer_node, &config.producer_port)
        .map_err(|error| error.to_string())?;
      sources
        .entry((config.producer_node, config.producer_port))
        .or_default()
        .push((config.id, producer));
    }
    Ok(Self {
      started: Instant::now(),
      broker,
      identity,
      sources,
      host_sources,
      bindings,
      history_limits,
      max_ages,
    })
  }
  pub fn publish(
    &self,
    node: &str,
    port: &str,
    sequence: u64,
    output: &Value,
  ) -> Result<(), String> {
    self.publish_at(node, port, sequence, output, Instant::now())
  }
  pub fn publish_at(
    &self,
    node: &str,
    port: &str,
    sequence: u64,
    output: &Value,
    received: Instant,
  ) -> Result<(), String> {
    let payload = &output["payload"];
    let bytes = serde_json::to_vec(payload).map_err(|error| error.to_string())?;
    self
      .publish_encoded(node, port, sequence, payload, bytes, received)
      .1
  }
  pub fn publish_validated(
    &self,
    node: &str,
    port: &str,
    sequence: u64,
    validated: eos_profile::ValidatedPayload<'_>,
    received: Instant,
  ) -> (Option<SharedSample>, Result<(), String>) {
    let (payload, bytes) = validated.into_parts();
    self.publish_encoded(node, port, sequence, payload, bytes, received)
  }
  fn publish_encoded(
    &self,
    node: &str,
    port: &str,
    sequence: u64,
    payload: &Value,
    bytes: Vec<u8>,
    received: Instant,
  ) -> (Option<SharedSample>, Result<(), String>) {
    let mut meta = source_meta(payload, sequence);
    meta.source_age_ms = meta
      .source_age_ms
      .map(|age| age.saturating_sub(received.elapsed().as_millis() as u64));
    let result = (|| {
      let producers = self
        .sources
        .get(&(node.into(), port.into()))
        .ok_or("pool_source_undeclared")?;
      let canonical = self
        .host_sources
        .get(&(node.into(), port.into()))
        .ok_or("pool_source_undeclared")?;
      let producer = producers
        .iter()
        .find(|(id, _)| id == canonical)
        .ok_or("pool_source_undeclared")?;
      // The broker bounds allocation capacity as well as encoded length.
      let bytes = bytes.into_boxed_slice().into_vec();
      self
        .broker
        .publish_shared_sample_at(&producer.1, meta, bytes, received)
        .map_err(|error| error.to_string())
    })();
    match result {
      Ok(sample) => self.publish_forwarded(node, port, &sample, true),
      Err(error) => (None, Err(error)),
    }
  }
  /// Trusted ABI3 packets have already passed exact metadata and raw codec validation.
  /// Keep the immutable owned packet in host storage, with no JSON or sealed-map copy.
  pub fn publish_media_cached(
    &self,
    node: &str,
    port: &str,
    sequence: u64,
    metadata: &Value,
    packet: Vec<u8>,
    received: Instant,
  ) -> (Option<SharedSample>, Result<(), String>) {
    let result = (|| {
      let frame = crate::media::decode(&packet)?.ok_or("pool_media_packet_required")?;
      if &frame.metadata["payload"] != metadata {
        return Err("pool_media_metadata_mismatch".into());
      }
      let producers = self
        .sources
        .get(&(node.into(), port.into()))
        .ok_or("pool_source_undeclared")?;
      let canonical = self
        .host_sources
        .get(&(node.into(), port.into()))
        .ok_or("pool_source_undeclared")?;
      let producer = producers
        .iter()
        .find(|(id, _)| id == canonical)
        .ok_or("pool_source_undeclared")?;
      let mut meta = source_meta(metadata, sequence);
      // Source age is measured now; the broker adds residence from emission.
      meta.source_age_ms = meta
        .source_age_ms
        .map(|age| age.saturating_sub(received.elapsed().as_millis() as u64));
      self
        .broker
        .publish_host_sample_at(&producer.1, meta, packet, received)
        .map_err(|error| error.to_string())
    })();
    match result {
      Ok(sample) => self.publish_forwarded(node, port, &sample, true),
      Err(error) => (None, Err(error)),
    }
  }
  pub fn publish_forwarded(
    &self,
    node: &str,
    port: &str,
    sample: &SharedSample,
    canonical_published: bool,
  ) -> (Option<SharedSample>, Result<(), String>) {
    let Some(producers) = self.sources.get(&(node.into(), port.into())) else {
      return (None, Err("pool_source_undeclared".into()));
    };
    let canonical = self.host_sources.get(&(node.into(), port.into()));
    let mut forwarded = canonical_published.then(|| sample.clone());
    let mut failure = None;
    for (id, producer) in producers {
      if canonical_published && Some(id) == canonical {
        continue;
      }
      match self.broker.publish_alias(producer, sample) {
        Ok(alias) => {
          if Some(id) == canonical {
            forwarded = Some(alias);
          }
        }
        Err(error) => {
          failure.get_or_insert_with(|| error.to_string());
        }
      }
    }
    (forwarded, failure.map_or(Ok(()), Err))
  }
  pub(super) fn latest_encoded(
    &self,
    node: &str,
    port: &str,
    age: Duration,
    after: Option<&Cursor>,
  ) -> Result<OwnedSample, crate::pool::PoolError> {
    let pool = self
      .host_sources
      .get(&(node.into(), port.into()))
      .ok_or(crate::pool::PoolError::UnknownPool)?;
    match after {
      Some(after) => self.broker.copy_recycled_if_newer(
        "@host",
        pool,
        ReadRequest::latest(age),
        &Cancellation::default(),
        Some(after),
      ),
      None => self.broker.copy(
        "@host",
        pool,
        ReadRequest::latest(age),
        &Cancellation::default(),
      ),
    }
  }

  pub fn latest(&self, node: &str, port: &str, age: Duration) -> Result<Value, String> {
    let mut sample = self
      .latest_encoded(node, port, age, None)
      .map_err(|error| {
        if error == crate::pool::PoolError::UnknownPool {
          "pool_source_undeclared".into()
        } else {
          error.to_string()
        }
      })?;
    let decoded_bytes = decoded_bound(sample.as_bytes())?;
    sample
      .account_additional_bytes(decoded_bytes.checked_mul(3).ok_or("pool_size_overflow")?)
      .map_err(|error| error.to_string())?;
    let payload = payload_value(sample.as_bytes())?;
    Ok(json!({
      "node": node,
      "output": {"port": port, "payload": payload},
      "sequence": sample.info().cursor.sequence,
      "origin": sample_origin(sample.info()),
    }))
  }
  /// Combine admitted status resources in the pool owner. Reads never capture or mutate hardware.
  pub fn status_snapshot(
    &self,
    node: &str,
    settings: &Value,
  ) -> Result<(Value, SnapshotStamp), String> {
    use sha2::{Digest, Sha256};
    let sampled_at = Instant::now();
    let mut expires_at: Option<Instant> = None;
    let _workspace = self
      .broker
      .reserve_copy_bytes(node, 196608)
      .map_err(|error| error.to_string())?;
    let mut combined_bytes = 0usize;
    let mut members = Vec::new();
    let mut diagnostics = Vec::new();
    for ((reader, id), binding) in &self.bindings {
      if reader != node {
        continue;
      }
      match self.read_resource(node, id, None, true) {
        Ok(read) => {
          read.validate_input_freshness()?;
          let mut value = read.value.clone();
          // Snapshot members use the closed robot_snapshot payload schema.
          if let Some(member) = value.as_object_mut() {
            member.remove("origin");
          }
          value["id"] = json!(id);
          value["pool"] = binding["pool"].clone();
          value["received_age_ms"] = json!(sampled_at
            .saturating_duration_since(read.received())
            .as_millis() as u64);
          expires_at = Some(expires_at.map_or(read.freshness_deadline, |end| {
            end.min(read.freshness_deadline)
          }));
          combined_bytes = combined_bytes
            .checked_add(serde_json::to_vec(&value).map_err(|e| e.to_string())?.len())
            .ok_or("pool_size_overflow")?;
          if combined_bytes > 32768 {
            return Err("pool_snapshot_size_exceeded".into());
          }
          members.push(value);
        }
        Err(reason) if reason.contains("Stopped") || reason.contains("NodeDisabled") => {
          return Err(reason)
        }
        Err(reason) => diagnostics.push(json!({"id":id,"reason":reason})),
      }
    }
    let warmup = &settings["warmup"];
    if self.started.elapsed() < Duration::from_millis(warmup["timeout_ms"].as_u64().unwrap_or(0))
      && warmup["required_members"].as_array().is_some_and(|ids| {
        ids
          .iter()
          .any(|id| !members.iter().any(|member| member["id"] == *id))
      })
    {
      return Err("pool_snapshot_warming_up".into());
    }
    if members.len() < settings["min_members"].as_u64().unwrap_or(1) as usize {
      return Err("pool_snapshot_warming_up".into());
    }
    let mut capabilities = settings
      .get("capabilities")
      .cloned()
      .unwrap_or_else(|| json!({}));
    capability_availability(&mut capabilities, &members);
    // Exclude residence age: an unchanged measurement vector keeps its evidence identity.
    let identities: Vec<_> = members
      .iter()
      .map(|m| json!({"id":m["id"],"cursor":m["cursor"]}))
      .collect();
    let key = serde_json::to_vec(&json!([
      self.identity.run_id,
      self.identity.revision,
      identities,
      diagnostics,
      capabilities
    ]))
    .map_err(|e| e.to_string())?;
    let stamp = SnapshotStamp {
      id: format!("{:x}", Sha256::digest(key)),
      sampled_at,
      expires_at,
    };
    let value = json!({"snapshot_id":stamp.id,"run_id":self.identity.run_id,"revision":self.identity.revision,"robot_id":self.identity.robot,"members":members,"diagnostics":diagnostics,"capabilities":capabilities});
    if serde_json::to_vec(&value).map_err(|e| e.to_string())?.len() > 32768 {
      return Err("pool_snapshot_size_exceeded".into());
    }
    if expires_at.is_some_and(|end| Instant::now() >= end) {
      return Err("pool_Stale".into());
    }
    Ok((value, stamp))
  }
  pub fn binding(&self, node: &str, resource: &str) -> Option<&Value> {
    self.bindings.get(&(node.into(), resource.into()))
  }
  pub fn read_resource(
    &self,
    node: &str,
    resource: &str,
    after: Option<Cursor>,
    copy: bool,
  ) -> Result<ResourceRead, String> {
    self.read_resource_inner(node, resource, after, copy, false)
  }
  fn read_resource_inner(
    &self,
    node: &str,
    resource: &str,
    after: Option<Cursor>,
    copy: bool,
    encoded: bool,
  ) -> Result<ResourceRead, String> {
    let binding = self
      .binding(node, resource)
      .ok_or("pool_resource_unauthorized")?;
    let pool = binding["pool"].as_str().ok_or("pool_resource_invalid")?;
    let task = self
      .broker
      .begin_task(node, Duration::from_millis(2000))
      .map_err(|error| error.to_string())?;
    // Poll newer values without waiting on the serialized owner/worker control lane.
    // Independent node tasks may use the broker's deadline/cancellation wait API.
    let request = ReadRequest {
      selection: Selection::Latest,
      max_age: Duration::from_millis(binding["max_age_ms"].as_u64().unwrap_or(1000)),
      deadline: Instant::now() + Duration::from_millis(1000),
    };
    let cancellation = Cancellation::default();
    let max_age = Duration::from_millis(binding["max_age_ms"].as_u64().unwrap_or(1000))
      .min(self.max_ages[pool]);
    let (value, copies, borrows, scratch, freshness_deadline) =
      if copy || binding["access"] == "copy" {
        let mut sample = if encoded {
          self
            .broker
            .copy_recycled_if_newer(node, pool, request, &cancellation, after.as_ref())
        } else {
          self.broker.copy(node, pool, request, &cancellation)
        }
        .map_err(|error| error.to_string())?;
        check_cursor(after.as_ref(), &sample.info().cursor)?;
        let value = if encoded {
          sample
            .account_additional_bytes(
              sample
                .as_bytes()
                .len()
                .checked_add(65536)
                .ok_or("pool_size_overflow")?,
            )
            .map_err(|error| error.to_string())?;
          sample_reference(sample.info())
        } else {
          let decoded_bytes = decoded_bound(sample.as_bytes())?;
          sample
            .account_additional_bytes(decoded_bytes.checked_mul(3).ok_or("pool_size_overflow")?)
            .map_err(|error| error.to_string())?;
          sample_value(sample.info(), sample.as_bytes())?
        };
        let freshness_deadline = sample_deadline(sample.info(), max_age);
        (value, vec![sample], vec![], None, freshness_deadline)
      } else {
        let sample = self
          .broker
          .borrow(node, pool, request, &cancellation)
          .map_err(|error| error.to_string())?;
        check_cursor(after.as_ref(), &sample.info().cursor)?;
        let decoded_bytes = if encoded {
          65536
        } else {
          decoded_bound(sample.as_bytes())?
        };
        let scratch = self
          .broker
          .reserve_copy_bytes(
            node,
            decoded_bytes.checked_mul(3).ok_or("pool_size_overflow")?,
          )
          .map_err(|error| error.to_string())?;
        let value = if encoded {
          sample_reference(sample.info())
        } else {
          sample_value(sample.info(), sample.as_bytes())?
        };
        let freshness_deadline = sample_deadline(sample.info(), max_age);
        (
          value,
          vec![],
          vec![sample],
          Some(scratch),
          freshness_deadline,
        )
      };
    checked_read(ResourceRead {
      value,
      converted_media: None,
      _copies: copies,
      _borrows: borrows,
      freshness_deadline,
      task,
      _scratch: scratch,
    })
  }
  pub fn acquire_media_binding(
    &self,
    node: &str,
    resource: &str,
    previous: Option<Cursor>,
    run_id: &str,
    copy: bool,
  ) -> Result<ResourceRead, String> {
    let binding = self
      .binding(node, resource)
      .ok_or("pool_resource_unauthorized")?;
    let mut read = match binding["selection"].as_str().unwrap_or("latest") {
      "latest" | "newer" => self.read_resource_inner(node, resource, previous, copy, true),
      _ => self.acquire_binding(node, resource, previous, run_id, copy),
    }?;
    if read.media_view()?.is_none() {
      // JSON compatibility is paid only at this ABI boundary, never on native binary routes.
      // Reserve before constructing a DOM, decoded bytes, and the replacement packet.
      let sample = read
        ._copies
        .first_mut()
        .ok_or("pool_media_conversion_requires_copy")?;
      let limit = sample.as_bytes().len();
      sample
        .account_additional_bytes(limit.checked_mul(2).ok_or("pool_size_overflow")?)
        .map_err(|error| error.to_string())?;
      let mut payload: Value =
        serde_json::from_slice(sample.as_bytes()).map_err(|error| error.to_string())?;
      let encoded = payload
        .as_object_mut()
        .and_then(|p| p.remove("data"))
        .ok_or("pool_media_data_missing")?;
      use base64::Engine;
      let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded.as_str().ok_or("pool_media_data_invalid")?)
        .map_err(|_| "pool_media_data_invalid")?;
      let metadata = serde_json::to_vec(&json!({"port":resource,"payload":payload}))
        .map_err(|error| error.to_string())?;
      let packet_limit = bytes
        .len()
        .checked_add(crate::media::METADATA_MAX)
        .ok_or("pool_size_overflow")?;
      read.converted_media = Some(crate::media::encode(&metadata, &bytes, packet_limit)?);
    }
    Ok(read)
  }
  pub fn acquire_encoded_binding(
    &self,
    node: &str,
    resource: &str,
    previous: Option<Cursor>,
    run_id: &str,
  ) -> Result<ResourceRead, String> {
    let binding = self
      .binding(node, resource)
      .ok_or("pool_resource_unauthorized")?;
    match binding["selection"].as_str().unwrap_or("latest") {
      "latest" => self.read_resource_inner(node, resource, previous, true, true),
      "newer" => self.read_resource_inner(node, resource, previous, true, true),
      _ => self.acquire_binding(node, resource, previous, run_id, true),
    }
  }
  pub fn acquire_binding(
    &self,
    node: &str,
    resource: &str,
    previous: Option<Cursor>,
    run_id: &str,
    copy: bool,
  ) -> Result<ResourceRead, String> {
    let binding = self
      .binding(node, resource)
      .ok_or("pool_resource_unauthorized")?;
    match binding["selection"].as_str().unwrap_or("latest") {
      "latest" => self.read_resource(node, resource, None, copy),
      "newer" => self.read_resource(node, resource, previous, copy),
      "history" => {
        let pool = binding["pool"].as_str().ok_or("pool_resource_invalid")?;
        let limits = self
          .history_limits
          .get(pool)
          .ok_or("pool_history_unavailable")?;
        let after = match previous {
          Some(cursor) => cursor,
          None => self
            .broker
            .initial_cursor(pool, run_id)
            .map_err(|error| error.to_string())?,
        };
        if !copy && binding["access"] == "borrow" {
          self.borrow_history_resource(node, resource, after, limits.0, limits.1)
        } else {
          self.history_resource(node, resource, after, limits.0, limits.1)
        }
      }
      _ => Err("pool_selection_invalid".into()),
    }
  }
  pub fn history_resource(
    &self,
    node: &str,
    resource: &str,
    after: Cursor,
    max_samples: usize,
    max_bytes: usize,
  ) -> Result<ResourceRead, String> {
    let binding = self
      .binding(node, resource)
      .ok_or("pool_resource_unauthorized")?;
    let pool = binding["pool"].as_str().ok_or("pool_resource_invalid")?;
    let task = self
      .broker
      .begin_task(node, Duration::from_millis(2000))
      .map_err(|error| error.to_string())?;
    let mut copies = self
      .broker
      .history(
        node,
        pool,
        &after,
        max_samples,
        max_bytes,
        Duration::from_millis(binding["max_age_ms"].as_u64().unwrap_or(1000)),
      )
      .map_err(|error| error.to_string())?;
    for sample in &mut copies {
      let decoded_bytes = decoded_bound(sample.as_bytes())?;
      sample
        .account_additional_bytes(decoded_bytes.checked_mul(3).ok_or("pool_size_overflow")?)
        .map_err(|error| error.to_string())?;
    }
    let values = copies
      .iter()
      .map(|sample| sample_value(sample.info(), sample.as_bytes()))
      .collect::<Result<Vec<_>, _>>()?;
    let max_age = Duration::from_millis(binding["max_age_ms"].as_u64().unwrap_or(1000))
      .min(self.max_ages[pool]);
    let freshness_deadline = copies
      .iter()
      .map(|sample| sample_deadline(sample.info(), max_age))
      .min()
      .ok_or("pool_Empty")?;
    checked_read(ResourceRead {
      value: json!({"samples":values}),
      converted_media: None,
      _copies: copies,
      _borrows: vec![],
      freshness_deadline,
      task,
      _scratch: None,
    })
  }
  fn borrow_history_resource(
    &self,
    node: &str,
    resource: &str,
    after: Cursor,
    max_samples: usize,
    max_bytes: usize,
  ) -> Result<ResourceRead, String> {
    let binding = self
      .binding(node, resource)
      .ok_or("pool_resource_unauthorized")?;
    let pool = binding["pool"].as_str().ok_or("pool_resource_invalid")?;
    let max_age = Duration::from_millis(binding["max_age_ms"].as_u64().unwrap_or(1000))
      .min(self.max_ages[pool]);
    let task = self
      .broker
      .begin_task(node, Duration::from_secs(2))
      .map_err(|error| error.to_string())?;
    let borrows = self
      .broker
      .borrow_history(
        node,
        pool,
        crate::pool::HistoryRequest {
          after,
          max_samples,
          max_bytes,
          max_age,
          deadline: Instant::now() + Duration::from_secs(1),
        },
        &Cancellation::default(),
      )
      .map_err(|error| error.to_string())?;
    let decoded_bytes = borrows.iter().try_fold(0usize, |total, sample| {
      total
        .checked_add(decoded_bound(sample.as_bytes())?)
        .ok_or_else(|| "pool_size_overflow".to_string())
    })?;
    let scratch = self
      .broker
      .reserve_copy_bytes(
        node,
        decoded_bytes.checked_mul(3).ok_or("pool_size_overflow")?,
      )
      .map_err(|error| error.to_string())?;
    let values = borrows
      .iter()
      .map(|sample| sample_value(sample.info(), sample.as_bytes()))
      .collect::<Result<Vec<_>, _>>()?;
    let freshness_deadline = borrows
      .iter()
      .map(|sample| sample_deadline(sample.info(), max_age))
      .min()
      .ok_or("pool_Empty")?;
    checked_read(ResourceRead {
      value: json!({"samples":values}),
      converted_media: None,
      _copies: vec![],
      _borrows: borrows,
      freshness_deadline,
      task,
      _scratch: Some(scratch),
    })
  }
  pub fn request_resource(&self, request: &Value) -> Result<ResourceRead, String> {
    let node = request["node"].as_str().ok_or("pool_node_required")?;
    let resource = request["resource"]
      .as_str()
      .ok_or("pool_resource_required")?;
    let after = request
      .get("after")
      .map(|cursor| serde_json::from_value(cursor.clone()))
      .transpose()
      .map_err(|_| "pool_cursor_invalid")?;
    match request["method"].as_str().unwrap_or("latest") {
      "latest" if after.is_none() => self.read_resource(node, resource, None, true),
      "newer" => self.read_resource(
        node,
        resource,
        Some(after.ok_or("pool_cursor_required")?),
        true,
      ),
      "history" => self.history_resource(
        node,
        resource,
        after.ok_or("pool_cursor_required")?,
        request["max_samples"]
          .as_u64()
          .ok_or("pool_history_limit_required")? as usize,
        request["max_bytes"]
          .as_u64()
          .ok_or("pool_history_limit_required")? as usize,
      ),
      _ => Err("pool_method_invalid".into()),
    }
  }
  pub fn unavailable(&self, node: &str) {
    for ((source, _), producers) in &self.sources {
      if source == node {
        for (_, producer) in producers {
          let _ = self.broker.source_unavailable(producer);
        }
      }
    }
  }
  pub fn stop(&self) {
    self.broker.stop();
  }
}

fn check_cursor(after: Option<&Cursor>, current: &Cursor) -> Result<(), String> {
  if let Some(after) = after {
    if !after.same_stream(current) {
      return Err("pool_SourceChanged".into());
    }
    if current.sequence <= after.sequence {
      return Err("pool_NoNewSample".into());
    }
  }
  Ok(())
}
fn payload_value(bytes: &[u8]) -> Result<Value, String> {
  if let Some(value) = crate::media::to_json(bytes)? {
    return Ok(value);
  }
  serde_json::from_slice(bytes).map_err(|error| error.to_string())
}
fn sample_value(info: &crate::pool::SampleInfo, bytes: &[u8]) -> Result<Value, String> {
  let mut sample = sample_reference(info);
  sample["payload"] = payload_value(bytes)?;
  Ok(sample)
}

fn sample_reference(info: &crate::pool::SampleInfo) -> Value {
  json!({
    "cursor": info.cursor,
    "type_id": info.type_id,
    "source_node": info.producer_node,
    "source_port": info.producer_port,
    "origin": sample_origin(info),
  })
}

fn sample_origin(info: &crate::pool::SampleInfo) -> Value {
  json!({
    "run_id": info.identity.run_id,
    "robot": info.identity.robot,
    "eos": info.identity.eos,
    "node": info.origin.node,
    "port": info.origin.port,
    "pool": info.origin.pool,
    "generation": info.origin.generation,
    "epoch": info.origin.epoch,
    "sequence": info.origin.sequence,
    "source_clock": info.source.clock,
    "source_time_ns": info.source.source_time_ns,
  })
}

fn source_meta(payload: &Value, fallback_sequence: u64) -> SampleMeta {
  let sample = &payload["sample"];
  let timestamp = sample["source_time_ns"]
    .as_u64()
    .or_else(|| payload["source_time_ns"].as_u64())
    .or_else(|| payload["sampled_at_monotonic_ns"].as_u64());
  let clock = sample["clock"]
    .as_str()
    .or_else(|| payload["clock"].as_str())
    .unwrap_or(if payload["sampled_at_monotonic_ns"].is_u64() {
      "monotonic"
    } else {
      "unknown"
    });
  let source_age_ms = timestamp.and_then(|source| {
    let now = match clock {
      "monotonic" => {
        let mut time = libc::timespec {
          tv_sec: 0,
          tv_nsec: 0,
        };
        if unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut time) } != 0 {
          return None;
        }
        (time.tv_sec as u64)
          .checked_mul(1_000_000_000)?
          .checked_add(time.tv_nsec as u64)?
      }
      "system" => u64::try_from(
        std::time::SystemTime::now()
          .duration_since(std::time::UNIX_EPOCH)
          .ok()?
          .as_nanos(),
      )
      .ok()?,
      _ => return None,
    };
    now.checked_sub(source).map(|age| age / 1_000_000)
  });
  SampleMeta {
    source_sequence: sample["sequence"]
      .as_u64()
      .or_else(|| payload["sequence"].as_u64())
      .unwrap_or(fallback_sequence),
    source_time_ns: timestamp,
    clock: clock.into(),
    source_age_ms,
    valid: true,
  }
}

pub(crate) fn decoded_bound(bytes: &[u8]) -> Result<usize, String> {
  if let Some(frame) = crate::media::decode(bytes)? {
    // Charge the encoded metadata's allocation bound, not the protocol maximum:
    // small images must fit the same admitted host grant as their JSON equivalent.
    let metadata_bound = json_decoded_bound(frame.metadata_bytes)?;
    return frame
      .bytes
      .len()
      .div_ceil(3)
      .checked_mul(4)
      .and_then(|n| n.checked_add(metadata_bound))
      .ok_or_else(|| "pool_size_overflow".into());
  }
  json_decoded_bound(bytes)
}

// JSON strings consume at most their encoded bytes. Outside strings each delimiter
// bounds a Value/container/key allocation; 128 bytes per token plus fixed envelope
// allowance conservatively covers serde_json's owned representation before parsing.
fn json_decoded_bound(bytes: &[u8]) -> Result<usize, String> {
  let mut quoted = false;
  let mut escaped = false;
  let mut tokens = 1usize;
  for byte in bytes {
    if quoted {
      if escaped {
        escaped = false;
      } else if *byte == b'\\' {
        escaped = true;
      } else if *byte == b'"' {
        quoted = false;
      }
    } else if *byte == b'"' {
      quoted = true;
    } else if matches!(*byte, b'{' | b'}' | b'[' | b']' | b',' | b':') {
      tokens = tokens.checked_add(1).ok_or("pool_size_overflow")?;
    }
  }
  tokens
    .checked_mul(128)
    .and_then(|n| n.checked_add(bytes.len()))
    .and_then(|n| n.checked_add(8192))
    .ok_or_else(|| "pool_size_overflow".to_string())
}

fn sample_deadline(info: &crate::pool::SampleInfo, max_age: Duration) -> Instant {
  info.received
    + max_age.saturating_sub(Duration::from_millis(
      info.source.source_age_ms.unwrap_or(0),
    ))
}

fn checked_read(mut read: ResourceRead) -> Result<ResourceRead, String> {
  for cursor in read
    ._copies
    .iter()
    .map(|sample| &sample.info().cursor)
    .chain(read._borrows.iter().map(|sample| &sample.info().cursor))
  {
    read
      .task
      .track_source(cursor)
      .map_err(|error| error.to_string())?;
  }
  read.validate_input_freshness()?;
  Ok(read)
}

#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn rejected_pool_does_not_block_other_pools_of_the_same_producer() {
    let source = "eos/hardware/custom/source";
    let narrow_reader = "eos/pool/custom/narrow";
    let healthy_reader = "eos/pool/custom/healthy";
    let settings = json!({"pools":{
      "a_narrow":{"type_id":"custom@v0.2","source_node":source,"source_port":"data","max_sample_bytes":32,"capacity_bytes":64},
      "b_healthy":{"type_id":"custom@v0.2","source_node":source,"source_port":"data","max_sample_bytes":1024,"capacity_bytes":2048}
    },"nodes":[
      {"path":narrow_reader,"builtin":"pool_export","node":{"resources":{"data":{"pool":"a_narrow","access":"copy","max_borrowed_bytes":32,"max_copy_bytes":262144}}}},
      {"path":healthy_reader,"builtin":"pool_export","node":{"resources":{"data":{"pool":"b_healthy","access":"copy","max_borrowed_bytes":1024,"max_copy_bytes":262144}}}}
    ]});
    let pools = OutputPools::configured(
      "run_1",
      &"a".repeat(64),
      &[(source.into(), "data".into(), "custom@v0.2".into(), 1024)],
      &settings,
    )
    .unwrap();
    let payload = json!({"value":"x".repeat(100)});
    assert!(pools
      .publish(source, "data", 1, &json!({"payload":payload}))
      .is_err());
    assert_eq!(
      pools
        .read_resource(narrow_reader, "data", None, true)
        .err()
        .unwrap(),
      "pool_InvalidSample"
    );
    let healthy = pools
      .read_resource(healthy_reader, "data", None, true)
      .unwrap();
    assert_eq!(healthy.value["payload"], payload);
    assert_eq!(healthy.value["cursor"]["sequence"], 1);
    healthy.accept_result().unwrap();
    drop(healthy);
    let latest = pools
      .latest(source, "data", Duration::from_secs(1))
      .unwrap();
    assert_eq!(latest["output"]["payload"], payload);
    assert_eq!(latest["sequence"], 1);
    pools
      .publish(source, "data", 2, &json!({"payload":{"value":2}}))
      .unwrap();
    assert_eq!(
      pools
        .latest(source, "data", Duration::from_secs(1))
        .unwrap()["sequence"],
      2
    );
    assert_eq!(
      pools
        .read_resource(narrow_reader, "data", None, true)
        .unwrap()
        .value["payload"]["value"],
      2
    );
  }
  #[test]
  fn ordinary_latest_cache_survives_rejection_by_every_authored_pool() {
    let source = "eos/hardware/custom/source";
    let settings = json!({"pools":{"narrow":{"type_id":"custom@v0.2","source_node":source,"source_port":"data","max_sample_bytes":32,"capacity_bytes":64}}});
    let pools = OutputPools::configured(
      "run_1",
      &"a".repeat(64),
      &[(source.into(), "data".into(), "custom@v0.2".into(), 1024)],
      &settings,
    )
    .unwrap();
    let payload = json!({"value":"x".repeat(100)});
    assert!(pools
      .publish(source, "data", 1, &json!({"payload":payload}))
      .is_err());
    let latest = pools
      .latest(source, "data", Duration::from_secs(1))
      .unwrap();
    assert_eq!(latest["output"]["payload"], payload);
    assert_eq!(latest["sequence"], 1);
    assert_eq!(pools.broker.metrics().published, 1);
    assert_eq!(pools.broker.metrics().rejected, 1);
  }
  #[test]
  fn copy_export_does_not_reserve_unsupported_borrow_capacity() {
    let source = "eos/hardware/custom/source";
    let reader = "eos/pool/custom/export";
    let settings = json!({"pools":{"state":{"type_id":"custom@v0.2","source_node":source,"source_port":"data","max_sample_bytes":1024,"capacity_bytes":2048}},"nodes":[{"path":reader,"builtin":"pool_export","node":{"resources":{"data":{"pool":"state","access":"copy","max_borrowed_bytes":1024,"max_copy_bytes":262144}}}}]});
    let pools = OutputPools::configured(
      "run_1",
      &"a".repeat(64),
      &[(source.into(), "data".into(), "custom@v0.2".into(), 1024)],
      &settings,
    )
    .unwrap();
    pools
      .publish(source, "data", 1, &json!({"payload":{"value":1}}))
      .unwrap();
    let read = pools
      .acquire_binding(reader, "data", None, "run_1", false)
      .unwrap();
    assert!(read._borrows.is_empty());
    assert_eq!(read._copies.len(), 1);
    assert_eq!(pools.broker.metrics().active_leases, 0);
  }
  #[test]
  fn fanout_reads_share_origin_with_source_clock_and_time() {
    let source = "eos/hardware/custom/source";
    let reader = "eos/pool/custom/export";
    let settings = json!({
      "pools": {
        "left": {"type_id":"custom@v0.2","source_node":source,"source_port":"data","max_sample_bytes":1024,"capacity_bytes":2048},
        "right": {"type_id":"custom@v0.2","source_node":source,"source_port":"data","max_sample_bytes":1024,"capacity_bytes":2048}
      },
      "nodes": [{"path":reader,"builtin":"pool_export","node":{"resources":{
        "left":{"pool":"left","access":"copy","max_copy_bytes":262144},
        "right":{"pool":"right","access":"copy","max_copy_bytes":262144}
      }}}]
    });
    let pools = OutputPools::configured(
      "run_1",
      &"a".repeat(64),
      &[(source.into(), "data".into(), "custom@v0.2".into(), 1024)],
      &settings,
    )
    .unwrap();
    let restarted = OutputPools::configured(
      "run_1",
      &"a".repeat(64),
      &[(source.into(), "data".into(), "custom@v0.2".into(), 1024)],
      &settings,
    )
    .unwrap();
    restarted
      .publish(source, "data", 1, &json!({"payload":{}}))
      .unwrap();
    let restarted_origin = restarted
      .latest(source, "data", Duration::from_secs(1))
      .unwrap();
    for sequence in 1..=2 {
      // The source's simulation clock can repeat while its output advances.
      pools
        .publish(
          source,
          "data",
          sequence,
          &json!({
            "payload":{"sample":{"clock":"simulation","source_time_ns":0}}
          }),
        )
        .unwrap();
      let left = pools
        .read_resource(reader, "left", None, true)
        .unwrap()
        .value;
      let right = pools
        .read_resource(reader, "right", None, true)
        .unwrap()
        .value;
      assert_ne!(left["cursor"]["pool"], right["cursor"]["pool"]);
      assert_eq!(left["origin"], right["origin"]);
      assert_ne!(
        left["origin"]["generation"],
        restarted_origin["origin"]["generation"]
      );
      assert_eq!(left["origin"]["run_id"], "run_1");
      assert_eq!(left["origin"]["node"], source);
      assert_eq!(left["origin"]["port"], "data");
      assert_eq!(left["origin"]["epoch"], 1);
      assert_eq!(left["origin"]["sequence"], sequence);
      assert_eq!(left["origin"]["source_clock"], "simulation");
      assert_eq!(left["origin"]["source_time_ns"], 0);
    }
  }
  #[test]
  fn binary_and_json_publication_preserve_the_same_original_receive_age() {
    let source = "eos/hardware/camera/source";
    let pools = OutputPools::new(
      "run_1",
      &"a".repeat(64),
      &[(
        source.into(),
        "frame".into(),
        "image_frame@v0.2".into(),
        1024,
      )],
    )
    .unwrap();
    let received = Instant::now() - Duration::from_secs(1);
    let mut time = libc::timespec {
      tv_sec: 0,
      tv_nsec: 0,
    };
    assert_eq!(
      unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut time) },
      0
    );
    let timestamp = time.tv_sec as u64 * 1_000_000_000 + time.tv_nsec as u64 - 1_000_000_000;
    let payload = json!({"sample":{"source_time_ns":timestamp,"clock":"monotonic","sequence":1,"frame_id":"camera"},"width_px":1,"height_px":1,"encoding":"rgb8"});
    let packet = crate::media::encode(
      &serde_json::to_vec(&json!({"port":"frame","payload":payload})).unwrap(),
      &[0; 3],
      1024,
    )
    .unwrap();
    let (binary, result) =
      pools.publish_media_cached(source, "frame", 1, &payload, packet, received);
    result.unwrap();
    let mut legacy = payload;
    legacy["data"] = json!("AAAA");
    let validated = eos_profile::NodeTypeRegistry::builtin()
      .validate_and_encode_data_payload("image_frame@v0.2", &legacy, 1024)
      .unwrap();
    let (json, result) = pools.publish_validated(source, "frame", 2, validated, received);
    result.unwrap();
    let binary = binary.unwrap();
    let json = json.unwrap();
    assert_eq!(json.as_bytes(), serde_json::to_vec(&legacy).unwrap());
    assert_eq!(binary.info().received, received);
    assert_eq!(json.info().received, received);
    assert!(
      binary
        .info()
        .source
        .source_age_ms
        .unwrap()
        .abs_diff(json.info().source.source_age_ms.unwrap())
        <= 2
    );
  }
  #[test]
  fn small_binary_images_materialize_with_the_automatic_host_copy_grant() {
    let source = "eos/hardware/camera/source";
    for (width, height) in [(1, 1), (40, 32)] {
      let pixels = width * height;
      let raw = [1, 2, 3].repeat(pixels);
      let limit = raw.len() + 1024;
      let pools = OutputPools::new(
        "run_1",
        &"a".repeat(64),
        &[(
          source.into(),
          "frame".into(),
          "image_frame@v0.2".into(),
          limit,
        )],
      )
      .unwrap();
      let mut payload = json!({"sample":{"source_time_ns":0,"clock":"simulation","sequence":1,"frame_id":"camera"},"width_px":width,"height_px":height,"encoding":"rgb8"});
      let packet = crate::media::encode(
        &serde_json::to_vec(&json!({"port":"frame","payload":payload})).unwrap(),
        &raw,
        limit,
      )
      .unwrap();
      pools
        .publish_media_cached(source, "frame", 1, &payload, packet, Instant::now())
        .1
        .unwrap();
      let latest = pools
        .latest(source, "frame", Duration::from_secs(1))
        .unwrap();
      payload["data"] = json!("AQID".repeat(pixels));
      assert_eq!(latest["output"]["payload"], payload);
      assert_eq!(latest["sequence"], 1);
    }
  }
  #[test]
  fn resource_result_cannot_revive_a_failed_or_restarted_source() {
    let source = "eos/hardware/custom/source";
    let reader = "eos/pool/custom/export";
    let settings = json!({"pools":{"state":{"type_id":"custom@v0.2","source_node":source,"source_port":"data","max_sample_bytes":1024,"capacity_bytes":2048}},"nodes":[{"path":reader,"builtin":"pool_export","node":{"resources":{"data":{"pool":"state","access":"copy","max_borrowed_bytes":1024,"max_copy_bytes":262144}}}}]});
    let pools = OutputPools::configured(
      "run_1",
      &"a".repeat(64),
      &[(source.into(), "data".into(), "custom@v0.2".into(), 1024)],
      &settings,
    )
    .unwrap();
    pools
      .publish(source, "data", 1, &json!({"payload":{"value":1}}))
      .unwrap();
    let read = pools
      .acquire_binding(reader, "data", None, "run_1", true)
      .unwrap();
    pools.unavailable(source);
    assert!(read
      .validate_input_freshness()
      .unwrap_err()
      .contains("ProducerUnavailable"));
    let producer = pools.broker.producer("state", source, "data").unwrap();
    pools.broker.restart_producer(&producer).unwrap();
    assert!(read
      .validate_input_freshness()
      .unwrap_err()
      .contains("SourceChanged"));
  }
  #[test]
  fn history_export_borrows_atomic_window_and_rechecks_input_age() {
    let source = "eos/hardware/custom/source";
    let reader = "eos/pool/custom/export";
    let settings = json!({"pools":{"window":{"type_id":"custom@v0.2","source_node":source,"source_port":"data","max_sample_bytes":1024,"capacity_bytes":6144,"max_age_ms":1000,"history":{"max_samples":2,"max_bytes":2048,"max_age_ms":1000}}},"nodes":[{"path":reader,"builtin":"pool_export","node":{"resources":{"data":{"pool":"window","selection":"history","access":"borrow","max_age_ms":20,"max_handles":2,"max_borrowed_bytes":2048,"max_copy_bytes":262144,"lease_ms":1000}}}}]});
    let pools = OutputPools::configured(
      "run_1",
      &"a".repeat(64),
      &[(source.into(), "data".into(), "custom@v0.2".into(), 1024)],
      &settings,
    )
    .unwrap();
    for sequence in [1, 2] {
      pools
        .publish(
          source,
          "data",
          sequence,
          &json!({"payload":{"value":sequence}}),
        )
        .unwrap();
    }
    let read = pools
      .acquire_binding(reader, "data", None, "run_1", false)
      .unwrap();
    assert_eq!(read._borrows.len(), 2);
    assert!(read._copies.is_empty());
    assert_eq!(pools.broker.metrics().active_leases, 2);
    assert!(read.validate_input_freshness().is_ok());
    std::thread::sleep(Duration::from_millis(30));
    assert_eq!(read.validate_input_freshness().unwrap_err(), "pool_Stale");
    drop(read);
    assert_eq!(pools.broker.metrics().active_leases, 0);
    assert_eq!(pools.broker.metrics().copy_bytes, 0);
  }
  #[test]
  fn host_newer_cursor_is_fenced_by_selected_eos_instance() {
    let source = "eos/hardware/custom/source";
    let reader = "eos/pool/custom/export";
    let settings = |instance| json!({"robot_id":"robot","eos_instance":instance,"pools":{"shared":{"type_id":"custom@v0.2","source_node":source,"source_port":"data","max_sample_bytes":1024,"capacity_bytes":3072}},"nodes":[{"path":reader,"builtin":"pool_export","node":{"resources":{"data":{"pool":"shared","max_borrowed_bytes":1024,"max_copy_bytes":262144}}}}]});
    let revision = "a".repeat(64);
    let outputs = [(source.into(), "data".into(), "custom@v0.2".into(), 1024)];
    let left = OutputPools::configured("run_1", &revision, &outputs, &settings("left")).unwrap();
    let right = OutputPools::configured("run_1", &revision, &outputs, &settings("right")).unwrap();
    for pools in [&left, &right] {
      pools
        .publish(source, "data", 1, &json!({"payload":{"value":1}}))
        .unwrap();
    }
    let cursor = left
      .read_resource(reader, "data", None, true)
      .unwrap()
      .cursor()
      .unwrap();
    assert_eq!(cursor.eos, "left");
    assert!(
      matches!(right.read_resource(reader,"data",Some(cursor),true),Err(error) if error=="pool_SourceChanged")
    );
  }
}

#[cfg(test)]
mod snapshot_tests {
  use super::*;
  fn pools() -> OutputPools {
    let mut settings = json!({"robot_id":"robot","pools":{},"nodes":[{"path":"eos/pool/status/body","builtin":"pool_export","node":{"resources":{}}}]});
    let mut outputs = Vec::new();
    for (id, ty) in [("base", "pose_state@v0.2"), ("hand", "gripper_state@v0.2")] {
      let node = format!("eos/hardware/test/{id}");
      outputs.push((node.clone(), "state".into(), ty.into(), 1024));
      settings["pools"][id] = json!({"type_id":ty,"source_node":node,"source_port":"state","max_sample_bytes":1024,"capacity_bytes":2048,"max_age_ms":1000});
      settings["nodes"][0]["node"]["resources"][id] = json!({"pool":id,"access":"copy","max_copy_bytes":262144,"max_borrowed_bytes":1024,"max_age_ms":1000});
    }
    OutputPools::configured("run", &"a".repeat(64), &outputs, &settings).unwrap()
  }
  #[test]
  fn combined_snapshot_preserves_types_degrades_and_fences_stop() {
    let pools = pools();
    let reader = "eos/pool/status/body";
    assert_eq!(
      pools.status_snapshot(reader, &json!({})).unwrap_err(),
      "pool_snapshot_warming_up"
    );
    let payload =
      json!({"sample":{"source_time_ns":123,"clock":"simulation","sequence":7},"pose":{"x":0.1}});
    pools
      .publish(
        "eos/hardware/test/base",
        "state",
        1,
        &json!({"payload":payload}),
      )
      .unwrap();
    assert!(pools
      .status_snapshot(
        reader,
        &json!({"warmup":{"required_members":["base","hand"],"timeout_ms":60000}})
      )
      .unwrap_err()
      .contains("warming_up"));
    let (snapshot, stamp) = pools
      .status_snapshot(reader, &json!({"capabilities":{"controls":[]}}))
      .unwrap();
    assert_eq!(snapshot["members"][0]["type_id"], "pose_state@v0.2");
    assert_eq!(snapshot["members"][0]["payload"], payload);
    assert_eq!(snapshot["diagnostics"][0]["id"], "hand");
    assert_eq!(
      snapshot["snapshot_id"],
      pools
        .status_snapshot(reader, &json!({"capabilities":{"controls":[]}}))
        .unwrap()
        .0["snapshot_id"]
    );
    let mut cached = snapshot.clone();
    stamp
      .refresh_ages(&mut cached, stamp.sampled_at + Duration::from_millis(100))
      .unwrap();
    assert_eq!(
      cached["members"][0]["received_age_ms"].as_u64().unwrap(),
      snapshot["members"][0]["received_age_ms"].as_u64().unwrap() + 100
    );
    assert!(stamp
      .refresh_ages(&mut cached, stamp.expires_at.unwrap())
      .is_none());
    pools
      .publish_at(
        "eos/hardware/test/hand",
        "state",
        1,
        &json!({"payload":{"fingers":[0.02]}}),
        Instant::now() - Duration::from_millis(2000),
      )
      .unwrap();
    let (snapshot, _) = pools.status_snapshot(reader, &json!({})).unwrap();
    assert_eq!(snapshot["members"].as_array().unwrap().len(), 1);
    assert!(snapshot["diagnostics"][0]["reason"]
      .as_str()
      .unwrap()
      .contains("Stale"));
    pools.broker.stop();
    assert!(pools
      .status_snapshot(reader, &json!({"min_members":0}))
      .is_err());
  }
}

/// Observation eligibility is distinct from live Dispatcher admission and Stop.
/// Retain every selected contract and attach reasons instead of dropping rules.
fn capability_availability(capabilities: &mut serde_json::Value, members: &[serde_json::Value]) {
  use serde_json::json;
  if capabilities["format"] != "protobuf_capabilities/1" {
    return;
  }
  let controls = capabilities["controls"]
    .as_array()
    .cloned()
    .unwrap_or_default();
  capabilities["availability"] = json!(controls.iter().map(|control| {
    let missing: Vec<_> = control["prerequisites"].as_array().into_iter().flatten()
      .filter(|id| !members.iter().any(|member| member["id"] == **id)).cloned().collect();
    json!({"control_id":control["id"], "state":if missing.is_empty() {"eligible"} else {"unavailable"},
      "reason_code":if missing.is_empty() {serde_json::Value::Null} else {json!("observation_unavailable")},
      "missing_members":missing})
  }).collect::<Vec<_>>());
}
