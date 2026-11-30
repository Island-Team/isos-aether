//! Explicit host and simulation clock domains. Watchdogs always use host monotonic time.

use std::sync::{Mutex, OnceLock};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};
#[cfg(not(unix))]
use std::time::Instant;

/// A clock that can be replaced in tests without sleeping.
pub trait Clock: Send + Sync {
  /// Monotonic nanoseconds. Compare only within a matching clock identity.
  fn monotonic_ns(&self) -> u64;

  /// Unix nanoseconds when a wall clock is available.
  fn unix_timestamp_ns(&self) -> Option<i64>;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
  fn monotonic_ns(&self) -> u64 {
    monotonic_now_ns().expect("host monotonic clock is unavailable")
  }

  fn unix_timestamp_ns(&self) -> Option<i64> {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
    checked_unix_nanoseconds(elapsed.as_secs(), elapsed.subsec_nanos())
  }
}

#[derive(Debug)]
pub struct ManualClock {
  state: Mutex<ManualTime>,
}

#[derive(Debug, Clone, Copy)]
struct ManualTime {
  monotonic_ns: u64,
  unix_timestamp_ns: Option<i64>,
}

impl ManualClock {
  pub fn new(monotonic_ns: u64, unix_timestamp_ns: Option<i64>) -> Self {
    Self {
      state: Mutex::new(ManualTime {
        monotonic_ns,
        unix_timestamp_ns,
      }),
    }
  }

  pub fn set_monotonic_ns(&self, value: u64) {
    self
      .state
      .lock()
      .expect("manual clock poisoned")
      .monotonic_ns = value;
  }

  pub fn advance_ns(&self, delta: u64) {
    let mut state = self.state.lock().expect("manual clock poisoned");
    state.monotonic_ns = state.monotonic_ns.saturating_add(delta);
    if let Some(unix) = state.unix_timestamp_ns {
      state.unix_timestamp_ns = i64::try_from(i128::from(unix) + i128::from(delta)).ok();
    }
  }

  pub fn set_unix_timestamp_ns(&self, value: Option<i64>) {
    self
      .state
      .lock()
      .expect("manual clock poisoned")
      .unix_timestamp_ns = value;
  }
}

impl Clock for ManualClock {
  fn monotonic_ns(&self) -> u64 {
    self
      .state
      .lock()
      .expect("manual clock poisoned")
      .monotonic_ns
  }

  fn unix_timestamp_ns(&self) -> Option<i64> {
    self
      .state
      .lock()
      .expect("manual clock poisoned")
      .unix_timestamp_ns
  }
}

/// True only while `now` is strictly before a process-local deadline.
pub fn before_deadline(now_ns: u64, deadline_ns: u64) -> bool {
  now_ns < deadline_ns
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn manual_clock_advances_both_domains_without_sleep() {
    let clock = ManualClock::new(5, Some(100));
    clock.advance_ns(7);
    assert_eq!(clock.monotonic_ns(), 12);
    assert_eq!(clock.unix_timestamp_ns(), Some(107));
    clock.set_unix_timestamp_ns(None);
    assert_eq!(clock.unix_timestamp_ns(), None);
  }

  #[test]
  fn deadline_is_exclusive() {
    assert!(before_deadline(9, 10));
    assert!(!before_deadline(10, 10));
    assert!(!before_deadline(11, 10));
  }
}

/// Fallible native monotonic read. Unix never silently changes clock domains.
pub fn monotonic_now_ns() -> Result<u64, String> {
  #[cfg(unix)]
  {
    let mut value = libc::timespec {
      tv_sec: 0,
      tv_nsec: 0,
    };
    if unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut value) } != 0 {
      return Err("host monotonic clock is unavailable".into());
    }
    if value.tv_sec < 0 || value.tv_nsec < 0 {
      return Err("invalid host monotonic reading".into());
    }
    Ok(
      (value.tv_sec as u64)
        .saturating_mul(1_000_000_000)
        .saturating_add(value.tv_nsec as u64),
    )
  }
  #[cfg(not(unix))]
  {
    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    Ok(u64::try_from(ORIGIN.get_or_init(Instant::now).elapsed().as_nanos()).unwrap_or(u64::MAX))
  }
}

/// Linux host-boot identity; fallback identity is deliberately process-local.
fn linux_clock_identity(boot: &str, namespace: &str) -> Option<String> {
  let boot = boot.trim();
  if boot.len() != 36
    || !boot
      .bytes()
      .all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
  {
    return None;
  }
  let inode = namespace.strip_prefix("time:[")?.strip_suffix(']')?;
  if inode.is_empty() || inode.len() > 20 || !inode.bytes().all(|byte| byte.is_ascii_digit()) {
    return None;
  }
  Some(format!("steady_boot:{boot}:time_ns:{inode}"))
}

pub fn clock_id() -> String {
  static ID: OnceLock<String> = OnceLock::new();
  ID.get_or_init(|| {
    #[cfg(target_os = "linux")]
    if let (Ok(boot), Ok(namespace)) = (
      std::fs::read_to_string("/proc/sys/kernel/random/boot_id"),
      std::fs::read_link("/proc/self/ns/time"),
    ) {
      if let Some(identity) = namespace
        .to_str()
        .and_then(|namespace| linux_clock_identity(&boot, namespace))
      {
        return identity;
      }
    }
    format!(
      "process:{}:{}",
      std::process::id(),
      SystemClock
        .unix_timestamp_ns()
        .map_or_else(|| "utc-unavailable".to_owned(), |ns| ns.to_string())
    )
  })
  .clone()
}

#[cfg(test)]
mod identity_tests {
  use super::*;
  #[test]
  fn host_clock_identity_includes_its_time_namespace() {
    let boot = "01234567-89ab-cdef-0123-456789abcdef";
    assert_ne!(
      linux_clock_identity(boot, "time:[100]"),
      linux_clock_identity(boot, "time:[101]")
    );
    assert!(linux_clock_identity(boot, "").is_none());
    assert!(linux_clock_identity(boot, "pid:[100]").is_none());
    let identity = clock_id();
    assert_eq!(identity, clock_id());
    assert!(
      identity.starts_with("process:")
        || identity.starts_with("steady_boot:") && identity.contains(":time_ns:")
    );
  }
}

fn checked_unix_nanoseconds(seconds: u64, nanos: u32) -> Option<i64> {
  if nanos >= 1_000_000_000 {
    return None;
  }
  i64::try_from(
    u128::from(seconds)
      .checked_mul(1_000_000_000)?
      .checked_add(u128::from(nanos))?,
  )
  .ok()
}

/// Format the current UTC clock, failing explicitly when it is unavailable.
pub fn utc_timestamp() -> Result<String, String> {
  utc_timestamp_with(&SystemClock)
}

/// Injectable UTC formatting preserves unavailable time instead of fabricating
/// the Unix epoch. An actual clock reading of zero remains a valid epoch stamp.
pub fn utc_timestamp_with(clock: &dyn Clock) -> Result<String, String> {
  format_unix_timestamp_ns(
    clock
      .unix_timestamp_ns()
      .ok_or("UTC clock is unavailable")?,
  )
}

/// Format a signed Unix nanosecond reading. Negative values represent valid
/// dates before the Unix epoch; no conversion failure becomes an epoch stamp.
pub fn format_unix_timestamp_ns(ns: i64) -> Result<String, String> {
  let seconds = libc::time_t::try_from(ns.div_euclid(1_000_000_000))
    .map_err(|_| "Unix timestamp exceeds platform calendar range")?;
  let millis = ns.rem_euclid(1_000_000_000) / 1_000_000;
  // SAFETY: gmtime_r writes the supplied, correctly sized tm.
  let mut utc: libc::tm = unsafe { std::mem::zeroed() };
  if unsafe { libc::gmtime_r(&seconds, &mut utc) }.is_null() {
    return Err("UTC calendar conversion failed".into());
  }
  Ok(format!(
    "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
    utc.tm_year + 1900,
    utc.tm_mon + 1,
    utc.tm_mday,
    utc.tm_hour,
    utc.tm_min,
    utc.tm_sec,
    millis
  ))
}

#[cfg(test)]
mod utc_tests {
  use super::*;
  #[test]
  fn unavailable_utc_is_an_error_but_actual_epoch_is_valid() {
    assert!(utc_timestamp_with(&ManualClock::new(0, None)).is_err());
    assert_eq!(
      utc_timestamp_with(&ManualClock::new(0, Some(0))).unwrap(),
      "1970-01-01T00:00:00.000Z"
    );
    assert_eq!(
      format_unix_timestamp_ns(-1).unwrap(),
      "1969-12-31T23:59:59.999Z"
    );
    assert_eq!(
      format_unix_timestamp_ns(-1_000_000_001).unwrap(),
      "1969-12-31T23:59:58.999Z"
    );
  }
  #[test]
  fn overflow_and_invalid_fractional_readings_remain_unavailable() {
    assert_eq!(checked_unix_nanoseconds(u64::MAX, 0), None);
    assert_eq!(checked_unix_nanoseconds(0, 1_000_000_000), None);
    assert_eq!(checked_unix_nanoseconds(0, 0), Some(0));
    let clock = ManualClock::new(0, Some(i64::MAX));
    clock.advance_ns(1);
    assert_eq!(clock.unix_timestamp_ns(), None);
    assert!(utc_timestamp_with(&clock).is_err());
  }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SimulationSample {
  pub clock_id: String,
  pub host_clock_id: String,
  pub epoch: u64,
  pub step: u64,
  pub simulation_ns: u64,
  pub host_monotonic_ns: u64,
  pub paused: bool,
  pub uncertainty_ns: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AlignmentConfig {
  pub max_sample_age_ns: u64,
  pub min_rate: f64,
  pub max_rate: f64,
  pub max_uncertainty_ns: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ClockAlignment {
  pub clock_id: String,
  pub host_clock_id: String,
  pub epoch: u64,
  pub simulation_ns: u64,
  pub source_simulation_ns: u64,
  pub host_reference_ns: u64,
  pub rate: f64,
  pub uncertainty_ns: u64,
  pub paused: bool,
  pub sample_age_ns: u64,
}

/// Estimate a simulation clock from bounded authoritative observations. Never
/// changes host time, scheduling deadlines, physics steps or source timestamps.
pub fn align_clock(
  samples: &[SimulationSample],
  config: &AlignmentConfig,
  now_ns: u64,
) -> Result<ClockAlignment, String> {
  if samples.is_empty() || samples.len() > 64 {
    return Err("alignment requires 1..64 samples".into());
  }
  if config.max_sample_age_ns == 0
    || !config.min_rate.is_finite()
    || !config.max_rate.is_finite()
    || config.min_rate < 0.0
    || config.min_rate > config.max_rate
    || config.max_rate > 1_000_000.0
  {
    return Err("invalid alignment configuration".into());
  }
  let last = samples.last().unwrap();
  if last.clock_id.is_empty()
    || last.clock_id.len() > 128
    || last.clock_id.chars().any(char::is_control)
    || last.host_clock_id.is_empty()
    || last.host_clock_id.len() > 128
    || last.host_clock_id.chars().any(char::is_control)
  {
    return Err("invalid clock identity".into());
  }
  for pair in samples.windows(2) {
    let (a, b) = (&pair[0], &pair[1]);
    if a.clock_id != b.clock_id || a.host_clock_id != b.host_clock_id {
      return Err("clock identity changed".into());
    }
    if b.epoch < a.epoch || b.host_monotonic_ns <= a.host_monotonic_ns {
      return Err("clock observations are not ordered".into());
    }
    if b.epoch == a.epoch
      && (b.simulation_ns < a.simulation_ns
        || b.step < a.step
        || (a.paused && b.paused && b.simulation_ns != a.simulation_ns))
    {
      return Err("simulation clock rewound without a new epoch".into());
    }
  }
  let age = now_ns
    .checked_sub(last.host_monotonic_ns)
    .ok_or("clock observation is from the future")?;
  if age > config.max_sample_age_ns {
    return Err("simulation clock observation is stale".into());
  }
  let current: Vec<_> = samples
    .iter()
    .rev()
    .take_while(|s| s.epoch == last.epoch)
    .collect();
  let mut uncertainty = current.iter().map(|s| s.uncertainty_ns).max().unwrap();
  let rate = if last.paused {
    0.0
  } else {
    let active: Vec<_> = current.iter().take_while(|s| !s.paused).collect();
    if active.len() < 2 {
      return Err("simulation clock needs two active samples".into());
    }
    let first = active.last().unwrap();
    let rate = (last.simulation_ns - first.simulation_ns) as f64
      / (last.host_monotonic_ns - first.host_monotonic_ns) as f64;
    if rate < config.min_rate || rate > config.max_rate {
      return Err("simulation rate outside configured bounds".into());
    }
    let mut residual = 0.0_f64;
    let duration = (last.host_monotonic_ns - first.host_monotonic_ns) as f64;
    let mut rate_error = (last.uncertainty_ns as f64 + first.uncertainty_ns as f64) / duration;
    for pair in active.windows(2) {
      let (newer, older) = (pair[0], pair[1]);
      let dt = (newer.host_monotonic_ns - older.host_monotonic_ns) as f64;
      let segment = (newer.simulation_ns - older.simulation_ns) as f64 / dt;
      rate_error = rate_error.max(
        (segment - rate).abs() + (newer.uncertainty_ns as f64 + older.uncertainty_ns as f64) / dt,
      );
    }
    for sample in &active {
      let estimate = first.simulation_ns as f64
        + rate * (sample.host_monotonic_ns - first.host_monotonic_ns) as f64;
      residual = residual.max((estimate - sample.simulation_ns as f64).abs());
    }
    let rounding = f64::EPSILON * 4.0 * (last.simulation_ns as f64 + rate.abs() * age as f64);
    uncertainty =
      uncertainty.saturating_add((residual + rate_error * age as f64 + rounding).ceil() as u64);
    rate
  };
  if uncertainty > config.max_uncertainty_ns {
    return Err("simulation clock uncertainty exceeds configured bound".into());
  }
  let advance = (rate * age as f64).round();
  if !advance.is_finite() || advance > (u64::MAX - last.simulation_ns) as f64 {
    return Err("simulation clock estimate overflow".into());
  }
  Ok(ClockAlignment {
    clock_id: last.clock_id.clone(),
    host_clock_id: last.host_clock_id.clone(),
    epoch: last.epoch,
    simulation_ns: last
      .simulation_ns
      .checked_add(advance as u64)
      .ok_or("simulation clock estimate overflow")?,
    source_simulation_ns: last.simulation_ns,
    host_reference_ns: last.host_monotonic_ns,
    rate,
    uncertainty_ns: uncertainty,
    paused: last.paused,
    sample_age_ns: age,
  })
}

#[cfg(test)]
mod alignment_tests {
  use super::*;
  fn sample(host: u64, sim: u64) -> SimulationSample {
    SimulationSample {
      clock_id: "simulation:test".into(),
      host_clock_id: "steady_boot:test".into(),
      epoch: 1,
      step: sim,
      simulation_ns: sim,
      host_monotonic_ns: host,
      paused: false,
      uncertainty_ns: 1,
    }
  }
  fn config() -> AlignmentConfig {
    AlignmentConfig {
      max_sample_age_ns: 100,
      min_rate: 0.0,
      max_rate: 10.0,
      max_uncertainty_ns: 10,
    }
  }
  #[test]
  fn aligns_fixed_rate_and_rejects_stale_or_rewound_samples() {
    let samples = [sample(100, 10), sample(110, 30)];
    let mapped = align_clock(&samples, &config(), 115).unwrap();
    assert_eq!(
      (mapped.simulation_ns, mapped.rate, mapped.uncertainty_ns),
      (40, 2.0, 3)
    );
    assert!(align_clock(&samples, &config(), 211).is_err());
    assert!(align_clock(&[sample(100, 10), sample(110, 5)], &config(), 115).is_err());
  }
  #[test]
  fn pause_freezes_time_and_reset_discards_old_mapping() {
    let mut paused = sample(110, 30);
    paused.paused = true;
    assert_eq!(
      align_clock(&[sample(100, 10), paused], &config(), 120)
        .unwrap()
        .simulation_ns,
      30
    );
    let mut reset = sample(120, 0);
    reset.epoch = 2;
    reset.paused = true;
    assert_eq!(
      align_clock(&[sample(100, 10), reset], &config(), 125)
        .unwrap()
        .simulation_ns,
      0
    );
  }
  #[test]
  fn mixed_domains_and_resume_without_rate_are_rejected() {
    let mut different = sample(110, 20);
    different.clock_id = "other".into();
    assert!(align_clock(&[sample(100, 10), different], &config(), 120).is_err());
    let mut paused = sample(100, 10);
    paused.paused = true;
    assert!(align_clock(&[paused, sample(110, 10)], &config(), 120).is_err());
  }
}
