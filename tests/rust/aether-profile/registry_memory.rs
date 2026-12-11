//! Explicit startup-memory probe; run each mode in a separate process.
use serde_json::{json, Value};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

struct ProbeAllocator;
static LIVE_BYTES: [AtomicUsize; 32] = [const { AtomicUsize::new(0) }; 32];
static LIVE_COUNT: [AtomicUsize; 32] = [const { AtomicUsize::new(0) }; 32];
fn bucket(size: usize) -> usize {
  (usize::BITS - size.max(1).leading_zeros() - 1).min(31) as usize
}
fn allocated(size: usize) {
  let b = bucket(size);
  LIVE_BYTES[b].fetch_add(size, Ordering::Relaxed);
  LIVE_COUNT[b].fetch_add(1, Ordering::Relaxed);
}
fn freed(size: usize) {
  let b = bucket(size);
  LIVE_BYTES[b].fetch_sub(size, Ordering::Relaxed);
  LIVE_COUNT[b].fetch_sub(1, Ordering::Relaxed);
}
// This allocator observes only this opt-in diagnostic test executable.
unsafe impl GlobalAlloc for ProbeAllocator {
  unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
    let p = unsafe { System.alloc(layout) };
    if !p.is_null() {
      allocated(layout.size())
    }
    p
  }
  unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
    let p = unsafe { System.alloc_zeroed(layout) };
    if !p.is_null() {
      allocated(layout.size())
    }
    p
  }
  unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
    freed(layout.size());
    unsafe { System.dealloc(p, layout) }
  }
  unsafe fn realloc(&self, p: *mut u8, layout: Layout, size: usize) -> *mut u8 {
    let q = unsafe { System.realloc(p, layout, size) };
    if !q.is_null() {
      freed(layout.size());
      allocated(size)
    }
    q
  }
}
#[global_allocator]
static ALLOCATOR: ProbeAllocator = ProbeAllocator;
fn allocations() -> Value {
  let bins:Vec<_>=(0..32).filter_map(|b| { let bytes=LIVE_BYTES[b].load(Ordering::Relaxed);(bytes>0).then(||json!({"min_allocation":1usize<<b,"live_bytes":bytes,"count":LIVE_COUNT[b].load(Ordering::Relaxed)})) }).collect();
  json!(bins)
}

fn memory() -> Value {
  let text = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
  let field = |name: &str| {
    text
      .lines()
      .find(|line| line.starts_with(name))
      .and_then(|line| line.split_whitespace().nth(1))
      .and_then(|value| value.parse::<u64>().ok())
  };
  json!({"rss_kib":field("VmRSS:"),"peak_rss_kib":field("VmHWM:")})
}

#[test]
#[ignore = "isolated startup RSS measurement, not a timing assertion"]
fn registry_startup_memory() {
  let mode = std::env::var("POOL_REGISTRY_PROBE").unwrap_or_else(|_| "builtin".into());
  let before = memory();
  match mode.as_str() {
    "simple" => {
      let schema = json!({"type":"object","properties":{"value":{"type":"string"}}});
      let validator = jsonschema::validator_for(&schema).unwrap();
      assert!(validator.is_valid(&json!({"value":"ok"})));
      eprintln!("{}", json!({"mode":mode,"before":before,"after":memory()}));
    }
    "idl" => {
      let schema: Value = serde_json::from_str(include_str!(
        "../../../contract/foundation/schemas/graph/node-type.v2.schema.json"
      ))
      .unwrap();
      let _validator = jsonschema::validator_for(&schema).unwrap();
      eprintln!("{}", json!({"mode":mode,"before":before,"after":memory()}));
    }
    "builtin" => {
      let first = eos_profile::NodeTypeRegistry::builtin();
      let after_first = memory();
      let _second = eos_profile::NodeTypeRegistry::builtin();
      let after_second = memory();
      eprintln!(
        "{}",
        json!({"mode":mode,"types":first.data_types().count(),"before":before,"after_first":after_first,"after_second":after_second,"allocations":allocations()})
      );
    }
    _ => panic!("unknown probe mode"),
  }
}
