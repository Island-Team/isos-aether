//! Broker smoke and measurement baseline for hardware-independent ingest design.
//! Synthetic bytes exclude hardware, schema validation, graph routing and IPC costs.
use aether_system::pool::*;
use serde_json::json;
use std::hint::black_box;
use std::time::{Duration, Instant};

fn setup(bytes: usize, readers: usize) -> (PoolBroker, ProducerHandle, usize) {
  let pools = vec![PoolConfig {
    id: "telemetry".into(),
    type_id: "synthetic-status@v1".into(),
    producer_node: "ingest".into(),
    producer_port: "data".into(),
    max_sample_bytes: bytes,
    capacity_bytes: bytes * (readers + 2),
    history_samples: 0,
    history_bytes: 0,
    history_max_age_ms: 1000,
    max_age_ms: 60_000,
    require_source_age: true,
  }];
  let nodes = (0..readers)
    .map(|i| NodeConfig {
      id: format!("reader_{i}"),
      pools: vec!["telemetry".into()],
      max_borrowed_bytes: bytes,
      max_copy_bytes: bytes,
      max_copies: 1,
      max_leases: 1,
      max_tasks: 1,
      max_waiters: 1,
      lease_ms: 60_000,
      release_grace_ms: 100,
      isolation: Isolation::Cooperative,
    })
    .collect::<Vec<_>>();
  let budget = PoolBroker::required_budget(&pools, &nodes).unwrap();
  let broker = PoolBroker::new(
    RunIdentity {
      robot: "smoke".into(),
      eos: "primary".into(),
      run_id: "baseline".into(),
      revision: "a".repeat(64),
    },
    pools,
    nodes,
    budget,
  )
  .unwrap();
  let producer = broker.producer("telemetry", "ingest", "data").unwrap();
  (broker, producer, budget)
}

fn read() -> ReadRequest {
  ReadRequest::latest(Duration::from_secs(60))
}

#[test]
fn latest_fanout_shares_storage_and_slow_reader_cannot_grow_the_pool() {
  let bytes = 1024;
  let (broker, producer, budget) = setup(bytes, 8);
  let cancel = Cancellation::default();
  broker
    .publish(&producer, SampleMeta::default(), vec![1; bytes])
    .unwrap();
  let held = (0..8)
    .map(|i| {
      broker
        .borrow(&format!("reader_{i}"), "telemetry", read(), &cancel)
        .unwrap()
    })
    .collect::<Vec<_>>();
  for sample in &held {
    assert_eq!(sample.as_bytes().as_ptr(), held[0].as_bytes().as_ptr());
  }
  assert!(matches!(
    broker.producer("telemetry", "other", "data"),
    Err(PoolError::Unauthorized)
  ));
  assert!(matches!(
    broker.borrow("reader_0", "telemetry", read(), &cancel),
    Err(PoolError::ResourceExhausted)
  ));
  // One old immutable payload is shared by all readers, with one latest payload.
  for sequence in 2..=10_000 {
    broker
      .publish(
        &producer,
        SampleMeta {
          source_sequence: sequence,
          ..SampleMeta::default()
        },
        vec![2; bytes],
      )
      .unwrap();
    assert!(broker.metrics().physical_reserved_bytes <= bytes * 2);
  }
  assert_eq!(held[0].as_bytes()[0], 1);
  assert_eq!(broker.metrics().copy_bytes, 0);
  assert_eq!(broker.domain_reserved_bytes(), budget);
  broker.stop();
  assert!(matches!(
    broker.publish(&producer, SampleMeta::default(), vec![3; bytes]),
    Err(PoolError::Stopped)
  ));
  assert!(matches!(
    broker.borrow("reader_0", "telemetry", read(), &cancel),
    Err(PoolError::Stopped)
  ));
  assert_eq!(broker.metrics().physical_reserved_bytes, bytes);
  drop(held);
  assert_eq!(broker.metrics().physical_reserved_bytes, 0);
  assert_eq!(broker.metrics().active_leases, 0);
}

#[test]
fn concurrent_readers_observe_coherent_samples_and_bounded_storage() {
  let bytes = 256;
  let (broker, producer, _) = setup(bytes, 4);
  broker
    .publish(&producer, SampleMeta::default(), vec![0; bytes])
    .unwrap();
  let start = std::sync::Barrier::new(5);
  std::thread::scope(|scope| {
    for i in 0..4 {
      let broker = &broker;
      let start = &start;
      scope.spawn(move || {
        let cancel = Cancellation::default();
        start.wait();
        let mut previous = 0;
        for _ in 0..2000 {
          let sample = broker
            .borrow(&format!("reader_{i}"), "telemetry", read(), &cancel)
            .unwrap();
          let sequence = sample.info().source.source_sequence;
          assert!(sequence >= previous);
          assert!(sample.as_bytes().iter().all(|b| *b == sequence as u8));
          previous = sequence;
        }
      });
    }
    start.wait();
    for sequence in 1..=2000 {
      let result = broker.publish(
        &producer,
        SampleMeta {
          source_sequence: sequence,
          ..SampleMeta::default()
        },
        vec![sequence as u8; bytes],
      );
      // Distinct slow-reader generations may consume all slots; dropping is bounded.
      assert!(result.is_ok() || matches!(result, Err(PoolError::ResourceExhausted)));
      assert!(broker.metrics().physical_reserved_bytes <= bytes * 6);
    }
  });
  assert_eq!(broker.metrics().active_leases, 0);
  assert_eq!(broker.metrics().copy_bytes, 0);
  broker.stop();
  assert_eq!(broker.metrics().physical_reserved_bytes, 0);
}

fn rss_kib() -> Option<u64> {
  std::fs::read_to_string("/proc/self/status")
    .ok()?
    .lines()
    .find_map(|line| {
      line
        .strip_prefix("VmRSS:")?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
    })
}

fn percentile(sorted: &[u64], percentile: usize) -> u64 {
  sorted[((sorted.len() * percentile).div_ceil(100)).saturating_sub(1)]
}

#[test]
#[ignore = "explicit release-mode performance baseline; no scheduler-dependent CI threshold"]
fn measure_pool_publish_and_snapshot_fanout() {
  for bytes in [1024, 1024 * 1024] {
    for readers in [1, 8] {
      for mode in ["host_borrow", "host_copy", "sealed_borrow"] {
        if mode == "sealed_borrow" && !cfg!(target_os = "linux") {
          continue;
        }
        let iterations = if bytes == 1024 { 10_000 } else { 256 };
        let (broker, producer, budget) = setup(bytes, readers);
        let cancel = Cancellation::default();
        let reader_ids = (0..readers)
          .map(|i| format!("reader_{i}"))
          .collect::<Vec<_>>();
        let mut timings = Vec::with_capacity(iterations);
        let mut borrow_guards = Vec::with_capacity(readers);
        let mut copy_guards = Vec::with_capacity(readers);
        let mut peak_physical = 0;
        let mut peak_copy = 0;
        let mut peak_leases = 0;
        // Warm allocator, descriptor and broker paths without retaining sample history.
        for _ in 0..32 {
          let data = vec![7; bytes];
          if mode == "sealed_borrow" {
            broker
              .publish_shared(&producer, SampleMeta::default(), data)
              .unwrap();
          } else {
            broker
              .publish(&producer, SampleMeta::default(), data)
              .unwrap();
          }
        }
        let rss_before = rss_kib();
        let mut rss_at_holds = None;
        let wall = Instant::now();
        for sequence in 0..iterations {
          let begin = Instant::now();
          let data = vec![7; bytes];
          let meta = SampleMeta {
            source_sequence: sequence as u64,
            ..SampleMeta::default()
          };
          if mode == "sealed_borrow" {
            broker.publish_shared(&producer, meta, data).unwrap();
          } else {
            broker.publish(&producer, meta, data).unwrap();
          }
          for reader in &reader_ids {
            if mode == "host_copy" {
              copy_guards.push(broker.copy(reader, "telemetry", read(), &cancel).unwrap());
            } else {
              borrow_guards.push(broker.borrow(reader, "telemetry", read(), &cancel).unwrap());
            }
          }
          for sample in &borrow_guards {
            assert_eq!(
              sample.as_bytes().as_ptr(),
              borrow_guards[0].as_bytes().as_ptr()
            );
            black_box(sample.as_bytes()[bytes - 1]);
          }
          for sample in &copy_guards {
            black_box(sample.as_bytes()[bytes - 1]);
          }
          if sequence + 1 == iterations {
            rss_at_holds = rss_kib();
          }
          let metrics = broker.metrics();
          peak_physical = peak_physical.max(metrics.physical_reserved_bytes);
          peak_copy = peak_copy.max(metrics.copy_bytes);
          peak_leases = peak_leases.max(metrics.active_leases);
          copy_guards.clear();
          borrow_guards.clear();
          timings.push(begin.elapsed().as_nanos() as u64);
        }
        let elapsed = wall.elapsed();
        timings.sort_unstable();
        assert_eq!(peak_physical, bytes);
        assert_eq!(
          peak_copy,
          if mode == "host_copy" {
            bytes * readers
          } else {
            0
          }
        );
        assert_eq!(broker.metrics().copy_bytes, 0);
        assert_eq!(broker.metrics().active_leases, 0);
        broker.stop();
        assert_eq!(broker.metrics().physical_reserved_bytes, 0);
        println!(
          "{}",
          json!({"mode":mode,"payload_bytes":bytes,"readers":readers,"iterations":iterations,
          "publications_per_second":iterations as f64/elapsed.as_secs_f64(),
          "logical_read_mib_per_second":(bytes*iterations*readers) as f64/1048576.0/elapsed.as_secs_f64(),
          "roundtrip_median_ns":percentile(&timings,50),"roundtrip_p99_ns":percentile(&timings,99),
          "physical_payload_bytes_at_holds":peak_physical,"copy_bytes_at_holds":peak_copy,
          "max_leases":peak_leases,"metadata_reserved_bytes":broker.metadata_reserved_bytes(),
          "admitted_budget_bytes":budget,"rss_before_kib":rss_before,"rss_at_holds_kib":rss_at_holds,"rss_after_kib":rss_kib(),
          "physical_payload_bytes_after_stop":broker.metrics().physical_reserved_bytes})
        );
      }
    }
  }
}
