use super::*;
use std::time::{Duration, Instant};
use std::sync::{Arc, Barrier};

fn setup(isolation: Isolation, lease: u64, history: usize) -> (PoolBroker, ProducerHandle) {
  let broker = PoolBroker::new(
    RunIdentity {
      robot: "robot".into(),
      eos: "primary".into(),
      run_id: "run1".into(),
      revision: "rev".into(),
    },
    vec![PoolConfig {
      id: "camera".into(),
      type_id: "image@v1".into(),
      producer_node: "camera".into(),
      producer_port: "frame".into(),
      max_sample_bytes: 16,
      capacity_bytes: 128,
      history_samples: history,
      history_bytes: history * 16,
      history_max_age_ms: 1000,
      max_age_ms: 1000,
      require_source_age: true,
    }],
    vec![NodeConfig {
      id: "node".into(),
      pools: vec!["camera".into()],
      max_borrowed_bytes: 16,
      max_copy_bytes: 32,
      max_copies: 2,
      max_leases: 1,
      max_tasks: 1,
      max_waiters: 1,
      lease_ms: lease,
      release_grace_ms: 5,
      isolation,
    }],
    16 * 1024 * 1024,
  )
  .unwrap();
  let h = broker.producer("camera", "camera", "frame").unwrap();
  (broker, h)
}
fn read() -> ReadRequest {
  ReadRequest::latest(Duration::from_secs(1))
}
fn publish(b: &PoolBroker, h: &ProducerHandle, seq: u64) -> Cursor {
  b.publish(
    h,
    SampleMeta {
      source_sequence: seq,
      ..SampleMeta::default()
    },
    vec![seq as u8; 16],
  )
  .unwrap()
}
fn err<T>(r: Result<T>) -> PoolError {
  match r {
    Err(e) => e,
    Ok(_) => panic!("expected error"),
  }
}

#[test]
fn typed_producer_and_reader_grants_are_not_forgeable() {
  let (b, h) = setup(Isolation::Cooperative, 100, 0);
  publish(&b, &h, 1);
  assert_eq!(
    err(b.producer("camera", "other", "frame")),
    PoolError::Unauthorized
  );
  assert_eq!(
    err(b.copy("intruder", "camera", read(), &Cancellation::default())),
    PoolError::Unauthorized
  );
  let (other, _) = setup(Isolation::Cooperative, 100, 0);
  assert_eq!(
    err(other.publish(&h, SampleMeta::default(), vec![1])),
    PoolError::InvalidFence
  );
}
#[test]
fn scoped_borrow_is_immutable_and_copy_survives_republication() {
  let (b, h) = setup(Isolation::Cooperative, 1000, 0);
  publish(&b, &h, 1);
  let borrow = b
    .borrow("node", "camera", read(), &Cancellation::default())
    .unwrap();
  let mut copy = borrow.to_owned().unwrap();
  copy.as_mut_bytes()[0] = 99;
  for seq in 2..20 {
    publish(&b, &h, seq);
  }
  assert_eq!(borrow.as_bytes(), &[1; 16]);
  assert_eq!(copy.as_bytes()[0], 99);
  assert_eq!(b.metrics().physical_reserved_bytes, 32);
  drop(borrow);
  assert_eq!(b.metrics().physical_reserved_bytes, 16);
  drop(copy);
  assert_eq!(b.metrics().copy_bytes, 0);
}
#[test]
fn copy_only_boundary_rejects_explicit_borrow() {
  let (b, h) = setup(Isolation::CopyOnly, 100, 0);
  publish(&b, &h, 1);
  assert_eq!(
    err(b.borrow("node", "camera", read(), &Cancellation::default())),
    PoolError::BorrowUnsupported
  );
  assert!(b
    .copy("node", "camera", read(), &Cancellation::default())
    .is_ok());
}
#[test]
fn quota_admission_is_atomic_and_release_is_exact() {
  let (b, h) = setup(Isolation::Cooperative, 1000, 0);
  publish(&b, &h, 1);
  let borrow = b
    .borrow("node", "camera", read(), &Cancellation::default())
    .unwrap();
  assert_eq!(
    err(b.borrow("node", "camera", read(), &Cancellation::default())),
    PoolError::ResourceExhausted
  );
  let a = borrow.to_owned().unwrap();
  let c = borrow.to_owned().unwrap();
  assert_eq!(err(borrow.to_owned()), PoolError::ResourceExhausted);
  assert_eq!(b.metrics().active_leases, 1);
  assert_eq!(b.metrics().pinned_bytes, 16);
  assert_eq!(b.metrics().copy_bytes, 32);
  drop((a, c, borrow));
  assert_eq!(b.metrics().copy_bytes, 0);
  assert_eq!(b.metrics().active_leases, 0);
}
#[test]
fn expiration_cancels_fences_escalates_but_never_reuses_a_live_buffer() {
  let (b, h) = setup(
    Isolation::Supervised {
      worker: "worker".into(),
    },
    5,
    0,
  );
  publish(&b, &h, 1);
  let task = b.begin_task("node", Duration::from_secs(1)).unwrap();
  let borrowed = b
    .borrow("node", "camera", read(), &Cancellation::default())
    .unwrap();
  std::thread::sleep(Duration::from_millis(20));
  assert!(borrowed.is_expired());
  assert_eq!(
    err(b.copy("node", "camera", read(), &Cancellation::default())),
    PoolError::NodeDisabled
  );
  assert_eq!(err(task.accept_result()), PoolError::NodeDisabled);
  assert_eq!(b.metrics().quarantined_bytes, 16);
  assert_eq!(
    b.take_recovery_actions(),
    vec![
      RecoveryAction::CancelNode {
        node: "node".into()
      },
      RecoveryAction::StopWorker {
        worker: "worker".into()
      }
    ]
  );
  for seq in 2..50 {
    publish(&b, &h, seq);
    assert_eq!(borrowed.as_bytes(), &[1; 16]);
  }
  assert_eq!(err(b.restart_node("node")), PoolError::ResourceExhausted);
  drop((borrowed, task));
  b.restart_node("node").unwrap();
  assert_eq!(b.metrics().quarantined_bytes, 0);
}
#[test]
fn task_deadline_enforced_after_borrow_was_released() {
  let (b, h) = setup(Isolation::Cooperative, 100, 0);
  publish(&b, &h, 1);
  let task = b.begin_task("node", Duration::from_millis(2)).unwrap();
  std::thread::sleep(Duration::from_millis(10));
  assert_eq!(err(task.accept_result()), PoolError::NodeDisabled);
  assert_eq!(
    err(b.begin_task("node", Duration::from_secs(1))),
    PoolError::NodeDisabled
  );
}
#[test]
fn invalid_newest_source_loss_and_stale_data_do_not_fall_back() {
  let (b, h) = setup(Isolation::Cooperative, 100, 0);
  publish(&b, &h, 1);
  b.invalidate(&h).unwrap();
  assert_eq!(
    err(b.copy("node", "camera", read(), &Cancellation::default())),
    PoolError::InvalidSample
  );
  publish(&b, &h, 2);
  b.source_unavailable(&h).unwrap();
  assert_eq!(
    err(b.copy("node", "camera", read(), &Cancellation::default())),
    PoolError::ProducerUnavailable
  );
  b.publish(
    &h,
    SampleMeta {
      source_age_ms: Some(2000),
      ..SampleMeta::default()
    },
    vec![2],
  )
  .unwrap();
  assert_eq!(
    err(b.copy("node", "camera", read(), &Cancellation::default())),
    PoolError::Stale
  );
  b.publish(
    &h,
    SampleMeta {
      source_age_ms: None,
      ..SampleMeta::default()
    },
    vec![3],
  )
  .unwrap();
  assert_eq!(
    err(b.copy("node", "camera", read(), &Cancellation::default())),
    PoolError::FreshnessUnknown
  );
}
#[test]
fn wait_wakes_for_new_data_and_reports_epoch_changes_and_stop() {
  let (b, h) = setup(Isolation::Cooperative, 1000, 0);
  let cursor = publish(&b, &h, 1);
  let copy = b.clone();
  let barrier = Arc::new(Barrier::new(2));
  let child = barrier.clone();
  let waiter = std::thread::spawn(move || {
    child.wait();
    copy.copy(
      "node",
      "camera",
      ReadRequest {
        selection: Selection::Newer(cursor),
        max_age: Duration::from_secs(1),
        deadline: Instant::now() + Duration::from_secs(1),
      },
      &Cancellation::default(),
    )
  });
  barrier.wait();
  publish(&b, &h, 2);
  assert_eq!(waiter.join().unwrap().unwrap().as_bytes(), &[2; 16]);
  let cursor = publish(&b, &h, 3);
  let new = b.restart_producer(&h).unwrap();
  let request = ReadRequest {
    selection: Selection::Newer(cursor),
    ..read()
  };
  assert_eq!(
    err(b.copy("node", "camera", request, &Cancellation::default())),
    PoolError::SourceChanged
  );
  assert_eq!(
    err(b.publish(&h, SampleMeta::default(), vec![1])),
    PoolError::SourceChanged
  );
  publish(&b, &new, 1);
  b.stop();
  assert_eq!(
    err(b.copy("node", "camera", read(), &Cancellation::default())),
    PoolError::Stopped
  );
}
#[test]
fn bounded_wait_cancellation_timeout_and_stop_drain_registrations() {
  for mode in 0..3 {
    let (b, h) = setup(Isolation::Cooperative, 100, 0);
    let cursor = publish(&b, &h, 1);
    let other = b.clone();
    let cancel = Cancellation::default();
    let signal = cancel.clone();
    let thread = std::thread::spawn(move || {
      other.copy(
        "node",
        "camera",
        ReadRequest {
          selection: Selection::Newer(cursor),
          deadline: Instant::now() + Duration::from_millis(50),
          ..read()
        },
        &signal,
      )
    });
    let until = Instant::now() + Duration::from_secs(1);
    while b.metrics().waiters == 0 && Instant::now() < until {
      std::thread::yield_now();
    }
    match mode {
      0 => cancel.cancel(),
      1 => b.stop(),
      _ => {}
    }
    let expected = match mode {
      0 => PoolError::Cancelled,
      1 => PoolError::Stopped,
      _ => PoolError::Timeout,
    };
    assert_eq!(err(thread.join().unwrap()), expected);
    assert_eq!(b.metrics().waiters, 0);
  }
}
#[test]
fn bounded_history_reports_evicted_gap_and_respects_copy_budget() {
  let (b, h) = setup(Isolation::Cooperative, 1000, 2);
  let cursor = publish(&b, &h, 1);
  publish(&b, &h, 2);
  publish(&b, &h, 3);
  let copies = b
    .history("node", "camera", &cursor, 2, 32, Duration::from_secs(1))
    .unwrap();
  assert_eq!(copies.len(), 2);
  assert_eq!(copies[0].as_bytes(), &[2; 16]);
  drop(copies);
  for seq in 4..9 {
    publish(&b, &h, seq);
  }
  assert_eq!(
    err(b.history("node", "camera", &cursor, 2, 32, Duration::from_secs(1))),
    PoolError::Gap
  );
}
#[test]
fn stop_during_borrow_keeps_memory_and_fences_task() {
  let (b, h) = setup(Isolation::Cooperative, 100, 0);
  publish(&b, &h, 1);
  let task = b.begin_task("node", Duration::from_secs(1)).unwrap();
  let sample = b
    .borrow("node", "camera", read(), &Cancellation::default())
    .unwrap();
  b.stop();
  assert_eq!(sample.as_bytes(), &[1; 16]);
  assert_eq!(err(task.accept_result()), PoolError::Stopped);
  assert_eq!(b.metrics().physical_reserved_bytes, 16);
  drop(sample);
  assert_eq!(b.metrics().physical_reserved_bytes, 0);
}
#[test]
fn racing_readers_receive_only_one_reserved_handle() {
  let (b, h) = setup(Isolation::Cooperative, 1000, 0);
  publish(&b, &h, 1);
  let barrier = Arc::new(Barrier::new(3));
  let finish = Arc::new(Barrier::new(3));
  let mut threads = vec![];
  for _ in 0..2 {
    let b = b.clone();
    let start = barrier.clone();
    let finish = finish.clone();
    threads.push(std::thread::spawn(move || {
      start.wait();
      let sample = b.borrow("node", "camera", read(), &Cancellation::default());
      finish.wait();
      sample.is_ok()
    }));
  }
  barrier.wait();
  finish.wait();
  assert_eq!(
    threads
      .into_iter()
      .map(|t| t.join().unwrap())
      .filter(|ok| *ok)
      .count(),
    1
  );
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn isolated_worker_can_read_but_cannot_modify_fork_or_transfer_mapping() {
  let (b, h) = setup(
    Isolation::Supervised {
      worker: "worker".into(),
    },
    1000,
    0,
  );
  b.publish_shared(&h, SampleMeta::default(), vec![7; 16])
    .unwrap();
  let mut command = std::process::Command::new("python3");
  command.args([
    "-c",
    r#"import os,mmap,errno,socket
fd=int(os.environ['EOS_POOL_FD']); n=int(os.environ['EOS_POOL_BYTES'])
m=mmap.mmap(fd,n,access=mmap.ACCESS_READ);assert m[:]==bytes([7])*16
try: os.write(fd,b'X'); raise AssertionError('write escaped')
except OSError as e: assert e.errno==errno.EPERM
try: os.fork(); raise AssertionError('fork escaped')
except OSError as e: assert e.errno==errno.EPERM
try:
 a,c=socket.socketpair();a.sendmsg([b'X']);raise AssertionError('sendmsg escaped')
except OSError as e: assert e.errno==errno.EPERM
"#,
  ]);
  let job = b
    .spawn_isolated("node", "camera", read(), command, Duration::from_secs(2))
    .unwrap();
  assert!(job.wait(Duration::from_secs(3)).unwrap().success());
  assert_eq!(b.metrics().active_leases, 0);
}
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn ignored_worker_cancellation_is_killed_reaped_before_mapping_reclamation() {
  let (b, h) = setup(
    Isolation::Supervised {
      worker: "worker".into(),
    },
    10,
    0,
  );
  b.publish_shared(&h, SampleMeta::default(), vec![7; 16])
    .unwrap();
  let mut command = std::process::Command::new("python3");
  command.args(["-c", "while True: pass"]);
  let job = b
    .spawn_isolated("node", "camera", read(), command, Duration::from_secs(2))
    .unwrap();
  assert_eq!(err(job.wait(Duration::from_secs(3))), PoolError::Cancelled);
  assert_eq!(b.metrics().active_leases, 0);
  assert_eq!(b.metrics().quarantined_bytes, 0);
  assert_eq!(
    err(b.copy("node", "camera", read(), &Cancellation::default())),
    PoolError::NodeDisabled
  );
  b.restart_node("node").unwrap();
}

#[test]
fn oversized_allocation_cannot_hide_behind_small_payload_length() {
  let (b, h) = setup(Isolation::Cooperative, 100, 0);
  let mut bytes = Vec::with_capacity(1024 * 1024);
  bytes.push(1);
  assert_eq!(
    err(b.publish(&h, SampleMeta::default(), bytes)),
    PoolError::InvalidSample
  );
  assert_eq!(b.metrics().physical_reserved_bytes, 0);
}
#[test]
fn source_restart_fences_tasks_even_after_copy_release() {
  let (b, h) = setup(Isolation::Cooperative, 100, 0);
  publish(&b, &h, 1);
  let mut task = b.begin_task("node", Duration::from_secs(1)).unwrap();
  let sample = b
    .copy("node", "camera", read(), &Cancellation::default())
    .unwrap();
  let cursor = sample.info().cursor.clone();
  drop(sample);
  b.restart_producer(&h).unwrap();
  assert_eq!(err(task.accept_result()), PoolError::SourceChanged);
  assert_eq!(err(task.track_source(&cursor)), PoolError::SourceChanged);
}
#[test]
fn metadata_is_reserved_before_run_and_copy_handle_counts_are_bounded() {
  let (b, h) = setup(Isolation::Cooperative, 100, 0);
  publish(&b, &h, 1);
  assert!(b.metadata_reserved_bytes() > 16 * 1024);
  b.publish(&h, SampleMeta::default(), vec![1]).unwrap();
  let a = b
    .copy("node", "camera", read(), &Cancellation::default())
    .unwrap();
  let c = b
    .copy("node", "camera", read(), &Cancellation::default())
    .unwrap();
  assert_eq!(
    err(b.copy("node", "camera", read(), &Cancellation::default())),
    PoolError::ResourceExhausted
  );
  drop((a, c));
  assert!(b
    .copy("node", "camera", read(), &Cancellation::default())
    .is_ok());
}
#[test]
fn extra_decoded_memory_and_copy_reservations_are_charged_and_released() {
  let (b, h) = setup(Isolation::CopyOnly, 100, 0);
  publish(&b, &h, 1);
  let mut sample = b
    .copy("node", "camera", read(), &Cancellation::default())
    .unwrap();
  sample.account_additional_bytes(16).unwrap();
  assert_eq!(b.metrics().copy_bytes, 32);
  assert_eq!(
    err(sample.account_additional_bytes(1)),
    PoolError::ResourceExhausted
  );
  assert_eq!(
    err(b.reserve_copy_bytes("node", 1)),
    PoolError::ResourceExhausted
  );
  drop(sample);
  assert_eq!(b.metrics().copy_bytes, 0);
  let memory = b.reserve_copy_bytes("node", 20).unwrap();
  assert_eq!(b.metrics().copy_bytes, 20);
  drop(memory);
  assert_eq!(b.metrics().copy_bytes, 0);
}
#[test]
fn publication_staging_is_atomic_bounded_and_rolls_back_on_stop_or_restart() {
  let (b, h) = setup(Isolation::CopyOnly, 100, 0);
  let mut transactions = Vec::new();
  for _ in 0..8 {
    transactions.push(b.begin_publish(&h, 16).unwrap());
  }
  assert_eq!(err(b.begin_publish(&h, 16)), PoolError::ResourceExhausted);
  assert_eq!(
    err(b.copy("node", "camera", read(), &Cancellation::default())),
    PoolError::Empty
  );
  let mut staged = transactions.pop().unwrap();
  staged.as_mut_bytes().fill(8);
  staged.commit(SampleMeta::default()).unwrap();
  drop(transactions);
  assert_eq!(b.metrics().physical_reserved_bytes, 16);
  let staged = b.begin_publish(&h, 16).unwrap();
  let new = b.restart_producer(&h).unwrap();
  assert_eq!(
    err(staged.commit(SampleMeta::default())),
    PoolError::SourceChanged
  );
  assert_eq!(b.metrics().physical_reserved_bytes, 0);
  let staged = b.begin_publish(&new, 16).unwrap();
  b.stop();
  assert_eq!(
    err(staged.commit(SampleMeta::default())),
    PoolError::Stopped
  );
  assert_eq!(b.metrics().physical_reserved_bytes, 0);
}
#[test]
fn tiny_samples_cannot_amplify_the_physical_pin_reservation() {
  let (b, h) = setup(Isolation::Cooperative, 100, 0);
  b.publish(&h, SampleMeta::default(), vec![1]).unwrap();
  let guard = b
    .borrow("node", "camera", read(), &Cancellation::default())
    .unwrap();
  assert_eq!(b.metrics().pinned_bytes, 16);
  assert_eq!(guard.as_bytes(), &[1]);
}

#[test]
#[ignore = "measured host-memory qualification; run with --ignored --nocapture"]
fn measure_image_and_cloud_sized_borrow_copy_and_stop() {
  for bytes in [3 * 1024 * 1024, 8 * 1024 * 1024] {
    let pools = vec![PoolConfig {
      id: "resource".into(),
      type_id: "qualified-buffer@v1".into(),
      producer_node: "producer".into(),
      producer_port: "output".into(),
      max_sample_bytes: bytes,
      capacity_bytes: bytes * 4,
      history_samples: 0,
      history_bytes: 0,
      history_max_age_ms: 1000,
      max_age_ms: 1000,
      require_source_age: true,
    }];
    let nodes = vec![NodeConfig {
      id: "consumer".into(),
      pools: vec!["resource".into()],
      max_borrowed_bytes: bytes,
      max_copy_bytes: bytes * 2,
      max_copies: 1,
      max_leases: 1,
      max_tasks: 1,
      max_waiters: 1,
      lease_ms: 1000,
      release_grace_ms: 10,
      isolation: Isolation::Cooperative,
    }];
    let ceiling = PoolBroker::required_budget(&pools, &nodes).unwrap();
    let broker = PoolBroker::new(
      RunIdentity {
        robot: "robot".into(),
        eos: "primary".into(),
        run_id: "measurement".into(),
        revision: "rev".into(),
      },
      pools,
      nodes,
      ceiling,
    )
    .unwrap();
    let producer = broker.producer("resource", "producer", "output").unwrap();
    let begin = Instant::now();
    broker
      .publish_shared(&producer, SampleMeta::default(), vec![3; bytes])
      .unwrap();
    let publication = begin.elapsed();
    let mut borrow_time = Duration::ZERO;
    let mut copy_time = Duration::ZERO;
    for _ in 0..20 {
      let begin = Instant::now();
      let borrowed = broker
        .borrow("consumer", "resource", read(), &Cancellation::default())
        .unwrap();
      borrow_time += begin.elapsed();
      let begin = Instant::now();
      let copy = borrowed.to_owned().unwrap();
      copy_time += begin.elapsed();
      assert_eq!(copy.as_bytes().len(), bytes);
      drop((copy, borrowed));
    }
    assert_eq!(broker.metrics().copy_bytes, 0);
    assert!(broker.metrics().physical_reserved_bytes <= bytes * 4);
    let before = broker.metrics();
    let stop = Instant::now();
    broker.stop();
    let stop = stop.elapsed();
    assert_eq!(broker.metrics().physical_reserved_bytes, 0);
    let rss = std::fs::read_to_string("/proc/self/status")
      .unwrap_or_default()
      .lines()
      .find(|line| line.starts_with("VmRSS:"))
      .unwrap_or("VmRSS: unavailable")
      .to_string();
    eprintln!("pool_host_measurement payload_bytes={bytes} publication_us={} borrow_avg_ns={} copy_avg_us={} stop_us={} physical_reserved={} metadata_reserved={} eos_reserved={} {rss}",publication.as_micros(),borrow_time.as_nanos()/20,copy_time.as_micros()/20,stop.as_micros(),before.physical_reserved_bytes,before.metadata_reserved_bytes,ceiling);
  }
}
#[test]
fn history_deadline_and_cancellation_leave_no_partial_reservations() {
  let (b, h) = setup(Isolation::CopyOnly, 100, 2);
  let after = publish(&b, &h, 1);
  publish(&b, &h, 2);
  let request = HistoryRequest {
    after,
    max_samples: 2,
    max_bytes: 32,
    max_age: Duration::from_secs(1),
    deadline: Instant::now() - Duration::from_millis(1),
  };
  assert_eq!(
    err(b.history_request("node", "camera", request.clone(), &Cancellation::default())),
    PoolError::Timeout
  );
  let cancel = Cancellation::default();
  cancel.cancel();
  assert_eq!(
    err(b.history_request(
      "node",
      "camera",
      HistoryRequest {
        deadline: Instant::now() + Duration::from_secs(1),
        ..request
      },
      &cancel
    )),
    PoolError::Cancelled
  );
  assert_eq!(b.metrics().copy_bytes, 0);
}
#[test]
fn history_borrow_admits_every_handle_atomically_without_copying() {
  let (b, h) = setup(Isolation::Cooperative, 1000, 2);
  let after = publish(&b, &h, 1);
  publish(&b, &h, 2);
  let request = HistoryRequest {
    after,
    max_samples: 2,
    max_bytes: 32,
    max_age: Duration::from_secs(1),
    deadline: Instant::now() + Duration::from_secs(1),
  };
  let guards = b
    .borrow_history("node", "camera", request.clone(), &Cancellation::default())
    .unwrap();
  assert_eq!(guards.len(), 1);
  assert_eq!(guards[0].as_bytes(), &[2; 16]);
  assert_eq!(b.metrics().copy_bytes, 0);
  assert_eq!(
    err(b.borrow_history("node", "camera", request.clone(), &Cancellation::default())),
    PoolError::ResourceExhausted
  );
  assert_eq!(b.metrics().active_leases, 1);
  drop(guards);
  publish(&b, &h, 3);
  assert_eq!(
    err(b.borrow_history("node", "camera", request, &Cancellation::default())),
    PoolError::ResourceExhausted
  );
  assert_eq!(b.metrics().active_leases, 0);
}
#[test]
fn eos_domain_retains_cross_run_borrow_copy_and_extra_memory_until_actual_release() {
  let pools = vec![PoolConfig {
    id: "pool".into(),
    type_id: "bytes@v1".into(),
    producer_node: "producer".into(),
    producer_port: "output".into(),
    max_sample_bytes: 16,
    capacity_bytes: 64,
    history_samples: 0,
    history_bytes: 0,
    history_max_age_ms: 1000,
    max_age_ms: 1000,
    require_source_age: true,
  }];
  let nodes = vec![NodeConfig {
    id: "consumer".into(),
    pools: vec!["pool".into()],
    max_borrowed_bytes: 16,
    max_copy_bytes: 64,
    max_copies: 2,
    max_leases: 1,
    max_tasks: 1,
    max_waiters: 1,
    lease_ms: 1000,
    release_grace_ms: 10,
    isolation: Isolation::Cooperative,
  }];
  let budget = PoolBroker::required_budget(&pools, &nodes).unwrap();
  let domain = PoolDomain::new(budget);
  let identity = |run: &str| RunIdentity {
    robot: "robot".into(),
    eos: "primary".into(),
    run_id: run.into(),
    revision: "rev".into(),
  };
  let broker =
    PoolBroker::new_in_domain(identity("run1"), pools.clone(), nodes.clone(), &domain).unwrap();
  let producer = broker.producer("pool", "producer", "output").unwrap();
  broker
    .publish(&producer, SampleMeta::default(), vec![1; 16])
    .unwrap();
  let borrowed = broker
    .borrow("consumer", "pool", read(), &Cancellation::default())
    .unwrap();
  let mut copy = borrowed.to_owned().unwrap();
  copy.account_additional_bytes(16).unwrap();
  let extra = broker.reserve_copy_bytes("consumer", 16).unwrap();
  broker.stop();
  drop(broker);
  assert_eq!(domain.reserved_bytes(), budget);
  assert_eq!(
    err(domain.set_ceiling(budget - 1)),
    PoolError::ResourceExhausted
  );
  assert_eq!(
    err(PoolBroker::new_in_domain(
      identity("run2"),
      pools.clone(),
      nodes.clone(),
      &domain
    )),
    PoolError::ResourceExhausted
  );
  drop(borrowed);
  assert_eq!(domain.reserved_bytes(), budget);
  drop(copy);
  assert_eq!(domain.reserved_bytes(), budget);
  drop(extra);
  let until = Instant::now() + Duration::from_secs(1);
  while domain.reserved_bytes() != 0 && Instant::now() < until {
    std::thread::yield_now();
  }
  assert_eq!(domain.reserved_bytes(), 0);
  domain.set_ceiling(budget - 1).unwrap();
  assert_eq!(
    err(PoolBroker::new_in_domain(
      identity("run2"),
      pools.clone(),
      nodes.clone(),
      &domain
    )),
    PoolError::ResourceExhausted
  );
  domain.set_ceiling(budget).unwrap();
  let fresh = PoolBroker::new_in_domain(identity("run2"), pools, nodes, &domain).unwrap();
  assert_eq!(
    err(fresh.copy("consumer", "pool", read(), &Cancellation::default())),
    PoolError::Empty
  );
  fresh.stop();
}
#[test]
fn cursor_full_robot_eos_run_revision_and_generation_identity_is_fenced() {
  let (b, h) = setup(Isolation::Cooperative, 1000, 2);
  let cursor = publish(&b, &h, 1);
  publish(&b, &h, 2);
  let mut task = b.begin_task("node", Duration::from_secs(1)).unwrap();
  let (restarted, new_producer) = setup(Isolation::Cooperative, 1000, 2);
  let fresh = publish(&restarted, &new_producer, 1);
  assert_eq!(cursor.epoch, fresh.epoch);
  assert_eq!(cursor.sequence, fresh.sequence);
  assert_ne!(cursor.generation, fresh.generation);
  let mut legacy = serde_json::to_value(&cursor).unwrap();
  legacy.as_object_mut().unwrap().remove("generation");
  assert!(serde_json::from_value::<Cursor>(legacy).is_err());
  for field in 0..5 {
    let mut foreign = cursor.clone();
    match field {
      0 => foreign.robot = "other".into(),
      1 => foreign.eos = "secondary".into(),
      2 => foreign.revision = "other_revision".into(),
      3 => foreign.run_id = "other_run".into(),
      _ => foreign.generation = fresh.generation.clone(),
    }
    assert_eq!(
      err(b.copy(
        "node",
        "camera",
        ReadRequest {
          selection: Selection::Newer(foreign.clone()),
          ..read()
        },
        &Cancellation::default()
      )),
      PoolError::SourceChanged
    );
    let request = HistoryRequest {
      after: foreign.clone(),
      max_samples: 2,
      max_bytes: 32,
      max_age: Duration::from_secs(1),
      deadline: Instant::now() + Duration::from_secs(1),
    };
    assert_eq!(
      err(b.history_request("node", "camera", request.clone(), &Cancellation::default())),
      PoolError::SourceChanged
    );
    assert_eq!(
      err(b.borrow_history("node", "camera", request, &Cancellation::default())),
      PoolError::SourceChanged
    );
    assert_eq!(err(task.track_source(&foreign)), PoolError::InvalidFence);
  }
}
#[test]
fn history_budget_counts_reserved_slots_even_when_payloads_are_tiny() {
  let pools = vec![PoolConfig {
    id: "pool".into(),
    type_id: "bytes@v1".into(),
    producer_node: "producer".into(),
    producer_port: "output".into(),
    max_sample_bytes: 16,
    capacity_bytes: 48,
    history_samples: 4096,
    history_bytes: 16,
    history_max_age_ms: 1000,
    max_age_ms: 1000,
    require_source_age: true,
  }];
  let identity = RunIdentity {
    robot: "robot".into(),
    eos: "primary".into(),
    run_id: "run".into(),
    revision: "rev".into(),
  };
  let budget = PoolBroker::required_budget(&pools, &[]).unwrap();
  let broker = PoolBroker::new(identity, pools, vec![], budget).unwrap();
  let producer = broker.producer("pool", "producer", "output").unwrap();
  for value in 0..100 {
    broker
      .publish(&producer, SampleMeta::default(), vec![value])
      .unwrap();
    assert!(broker.metrics().physical_reserved_bytes <= 32);
  }
  assert_eq!(broker.metrics().dropped, 0);
  broker.stop();
}

#[test]
fn trusted_aliases_share_payload_across_pools_and_hold_memory_until_final_guard() {
  let pools: Vec<_> = ["source", "writer", "export"]
    .into_iter()
    .map(|id| PoolConfig {
      id: id.into(),
      type_id: "image@v1".into(),
      producer_node: id.into(),
      producer_port: "data".into(),
      max_sample_bytes: 16,
      capacity_bytes: 128,
      history_samples: 0,
      history_bytes: 0,
      history_max_age_ms: 1000,
      max_age_ms: 1000,
      require_source_age: true,
    })
    .collect();
  let broker = PoolBroker::new(
    RunIdentity {
      robot: "r".into(),
      eos: "e".into(),
      run_id: "run".into(),
      revision: "rev".into(),
    },
    pools,
    vec![NodeConfig {
      id: "reader".into(),
      pools: vec!["source".into(), "writer".into(), "export".into()],
      max_borrowed_bytes: 48,
      max_copy_bytes: 64,
      max_copies: 2,
      max_leases: 3,
      max_tasks: 1,
      max_waiters: 1,
      lease_ms: 1000,
      release_grace_ms: 5,
      isolation: Isolation::Cooperative,
    }],
    16 * 1024 * 1024,
  )
  .unwrap();
  let source = broker.producer("source", "source", "data").unwrap();
  let writer = broker.producer("writer", "writer", "data").unwrap();
  let export = broker.producer("export", "export", "data").unwrap();
  let sample = broker
    .publish_shared_sample_at(&source, SampleMeta::default(), vec![7; 16], Instant::now())
    .unwrap();
  let written = broker.publish_alias(&writer, &sample).unwrap();
  let exported = broker.publish_alias(&export, &written).unwrap();
  assert_eq!(sample.as_bytes().as_ptr(), written.as_bytes().as_ptr());
  assert_eq!(written.as_bytes().as_ptr(), exported.as_bytes().as_ptr());
  let guards: Vec<_> = ["source", "writer", "export"]
    .into_iter()
    .map(|id| {
      broker
        .borrow("reader", id, read(), &Cancellation::default())
        .unwrap()
    })
    .collect();
  assert_eq!(broker.metrics().physical_reserved_bytes, 16);
  assert_eq!(broker.metrics().logical_reserved_bytes, 48);
  let (other, other_source) = setup(Isolation::Cooperative, 1000, 0);
  assert!(matches!(
    other.publish_alias(&other_source, &sample),
    Err(PoolError::InvalidFence)
  ));
  drop(sample);
  drop(written);
  drop(exported);
  broker.stop();
  assert_eq!(broker.metrics().physical_reserved_bytes, 16);
  assert!(guards.iter().all(BorrowedSample::is_expired));
  drop(guards);
  assert_eq!(broker.metrics().physical_reserved_bytes, 0);
  assert_eq!(broker.metrics().logical_reserved_bytes, 0);
}

#[test]
fn trusted_aliases_obey_independent_pool_pin_capacity() {
  let (broker, producer) = setup(Isolation::Cooperative, 1000, 0);
  let sample = broker
    .publish_shared_sample_at(
      &producer,
      SampleMeta::default(),
      vec![1; 16],
      Instant::now(),
    )
    .unwrap();
  let mut held: Vec<_> = (0..7)
    .map(|_| broker.publish_alias(&producer, &sample).unwrap())
    .collect();
  assert_eq!(broker.metrics().physical_reserved_bytes, 16);
  assert_eq!(broker.metrics().logical_reserved_bytes, 128);
  assert!(matches!(
    broker.publish_alias(&producer, &sample),
    Err(PoolError::ResourceExhausted)
  ));
  held.remove(0);
  broker.publish_alias(&producer, &sample).unwrap();
  assert!(broker.metrics().logical_reserved_bytes <= 128);
  broker.stop();
  assert!(matches!(
    broker.publish_alias(&producer, &sample),
    Err(PoolError::Stopped)
  ));
  drop(held);
  drop(sample);
  assert_eq!(broker.metrics().physical_reserved_bytes, 0);
}

#[test]
fn trusted_alias_rejects_oversized_host_capacity_even_when_payload_length_fits() {
  // Source capacity exceeds its sample length; a narrow alias must reject it.
  let mut configs = vec![];
  for (id, limit) in [("source", 1024usize), ("destination", 16)] {
    configs.push(PoolConfig {
      id: id.into(),
      type_id: "image@v1".into(),
      producer_node: id.into(),
      producer_port: "data".into(),
      max_sample_bytes: limit,
      capacity_bytes: limit * 8,
      history_samples: 0,
      history_bytes: 0,
      history_max_age_ms: 1000,
      max_age_ms: 1000,
      require_source_age: true,
    });
  }
  let broker = PoolBroker::new(
    RunIdentity {
      robot: "r".into(),
      eos: "e".into(),
      run_id: "run".into(),
      revision: "rev".into(),
    },
    configs,
    vec![NodeConfig {
      id: "reader".into(),
      pools: vec!["source".into()],
      max_borrowed_bytes: 1024,
      max_copy_bytes: 1024,
      max_copies: 1,
      max_leases: 1,
      max_tasks: 1,
      max_waiters: 1,
      lease_ms: 1000,
      release_grace_ms: 5,
      isolation: Isolation::Cooperative,
    }],
    16 * 1024 * 1024,
  )
  .unwrap();
  let source = broker.producer("source", "source", "data").unwrap();
  let destination = broker
    .producer("destination", "destination", "data")
    .unwrap();
  let mut bytes = Vec::with_capacity(1024);
  bytes.extend_from_slice(&[1; 16]);
  broker
    .publish(&source, SampleMeta::default(), bytes)
    .unwrap();
  let borrowed = broker
    .borrow("reader", "source", read(), &Cancellation::default())
    .unwrap();
  let shared = borrowed.shared_sample().unwrap();
  assert_eq!(shared.as_bytes().len(), 16);
  assert!(matches!(
    broker.publish_alias(&destination, &shared),
    Err(PoolError::InvalidSample)
  ));
}

#[test]
fn recycled_private_copies_reuse_only_released_buffers_and_stay_in_grant() {
  let (broker, producer) = setup(Isolation::CopyOnly, 1000, 0);
  let first = publish(&broker, &producer, 1);
  let copy = broker
    .copy_recycled_if_newer("node", "camera", read(), &Cancellation::default(), None)
    .unwrap();
  let address = copy.as_bytes().as_ptr();
  drop(copy);
  assert_eq!(broker.metrics().cached_copy_bytes, 16);
  assert_eq!(
    err(broker.copy_recycled_if_newer(
      "node",
      "camera",
      read(),
      &Cancellation::default(),
      Some(&first)
    )),
    PoolError::Empty
  );
  assert_eq!(broker.metrics().copy_operations, 1);
  publish(&broker, &producer, 2);
  let held = broker
    .copy_recycled_if_newer(
      "node",
      "camera",
      read(),
      &Cancellation::default(),
      Some(&first),
    )
    .unwrap();
  assert_eq!(held.as_bytes().as_ptr(), address);
  publish(&broker, &producer, 3);
  let next = broker
    .copy_recycled("node", "camera", read(), &Cancellation::default())
    .unwrap();
  assert_eq!(held.as_bytes(), &[2; 16]);
  assert_eq!(next.as_bytes(), &[3; 16]);
  assert_ne!(held.as_bytes().as_ptr(), next.as_bytes().as_ptr());
  drop(next);
  assert!(broker.metrics().copy_bytes + broker.metrics().cached_copy_bytes <= 32);
  drop(held);
  assert_eq!(broker.metrics().reused_copy_buffers, 1);
  assert_eq!(broker.metrics().copy_buffer_allocations, 2);
  let scratch = broker.reserve_copy_bytes("node", 24).unwrap();
  assert_eq!(broker.metrics().cached_copy_bytes, 0);
  drop(scratch);
  let held = broker
    .copy_recycled("node", "camera", read(), &Cancellation::default())
    .unwrap();
  broker.stop();
  drop(held);
  assert_eq!(broker.metrics().cached_copy_bytes, 0);
  assert_eq!(broker.metrics().copy_bytes, 0);
}

#[test]
fn recycled_copy_tracks_capacity_across_changing_packet_lengths() {
  let (broker, producer) = setup(Isolation::CopyOnly, 1000, 0);
  for (sequence, length) in [8, 12, 10, 16, 9].into_iter().enumerate() {
    broker
      .publish(
        &producer,
        SampleMeta {
          source_sequence: sequence as u64,
          ..SampleMeta::default()
        },
        vec![length as u8; length],
      )
      .unwrap();
    let copy = broker
      .copy_recycled("node", "camera", read(), &Cancellation::default())
      .unwrap();
    assert_eq!(copy.as_bytes(), vec![length as u8; length]);
    assert!(broker.metrics().copy_bytes + broker.metrics().cached_copy_bytes <= 32);
    drop(copy);
  }
  assert_eq!(broker.metrics().copy_buffer_allocations, 3);
  assert_eq!(broker.metrics().reused_copy_buffers, 2);
  assert_eq!(broker.metrics().cached_copy_bytes, 16);
  broker.stop();
  assert_eq!(broker.metrics().cached_copy_bytes, 0);
}
