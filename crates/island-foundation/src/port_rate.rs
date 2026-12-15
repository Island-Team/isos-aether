//! Monotonic per-port measurement windows for owner runtimes.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

const MAX_PORTS: usize = 8192;

#[derive(Clone, Copy)]
pub struct Policy {
  pub initial_seconds: u64,
  pub max_seconds: u64,
  pub half_life_seconds: u64,
}

impl Default for Policy {
  fn default() -> Self {
    Self {
      initial_seconds: 1,
      max_seconds: 30,
      half_life_seconds: 15,
    }
  }
}

impl Policy {
  pub fn validate(self) -> Result<Self, &'static str> {
    if [
      self.initial_seconds,
      self.max_seconds,
      self.half_life_seconds,
    ]
    .into_iter()
    .all(|value| (1..=3600).contains(&value))
      && self.initial_seconds <= self.max_seconds
    {
      Ok(self)
    } else {
      Err("port rate intervals must be 1..=3600 seconds and max must be at least initial")
    }
  }

  pub fn from_env() -> Result<Self, &'static str> {
    fn seconds(key: &str, default: u64) -> Result<u64, &'static str> {
      match std::env::var(key) {
        Ok(value) => value.parse().map_err(|_| "invalid port rate setting"),
        Err(std::env::VarError::NotPresent) => Ok(default),
        Err(_) => Err("invalid port rate setting"),
      }
    }
    let defaults = Self::default();
    Self {
      initial_seconds: seconds("ISOS_PORT_RATE_INITIAL_SECONDS", defaults.initial_seconds)?,
      max_seconds: seconds("ISOS_PORT_RATE_MAX_SECONDS", defaults.max_seconds)?,
      half_life_seconds: seconds(
        "ISOS_PORT_RATE_HALF_LIFE_SECONDS",
        defaults.half_life_seconds,
      )?,
    }
    .validate()
  }

  fn interval(self, elapsed: Duration) -> Duration {
    let decay = (-elapsed.as_secs_f64() / self.half_life_seconds as f64).exp2();
    let floor_hz = 1.0 / self.max_seconds as f64;
    let initial_hz = 1.0 / self.initial_seconds as f64;
    Duration::from_secs_f64(1.0 / (floor_hz + (initial_hz - floor_hz) * decay))
  }
}

#[derive(Default)]
struct Counter {
  count: u64,
  previous_hz: Option<f64>,
}

pub struct Sample<'a> {
  pub node: &'a str,
  pub port: &'a str,
  pub direction: &'static str,
  pub count: u64,
  pub rate_hz: f64,
  pub window_seconds: f64,
  pub stability: Option<f64>,
}

pub struct PortRates {
  policy: Policy,
  started: Instant,
  last: Instant,
  next: Instant,
  counter_count: usize,
  nodes: BTreeMap<String, BTreeMap<&'static str, BTreeMap<String, Counter>>>,
}

impl PortRates {
  pub fn new(policy: Policy, now: Instant) -> Self {
    Self {
      policy,
      started: now,
      last: now,
      next: now + policy.interval(Duration::ZERO),
      nodes: BTreeMap::new(),
      counter_count: 0,
    }
  }

  pub fn register(&mut self, node: &str, direction: &'static str, port: &str) {
    self.update(node, direction, port, 0);
  }

  pub fn count(&mut self, node: &str, direction: &'static str, port: &str) {
    self.update(node, direction, port, 1);
  }

  fn update(&mut self, node: &str, direction: &'static str, port: &str, amount: u64) {
    if let Some(ports) = self
      .nodes
      .get_mut(node)
      .and_then(|directions| directions.get_mut(direction))
    {
      if let Some(counter) = ports.get_mut(port) {
        counter.count = counter.count.saturating_add(amount);
        return;
      }
    }
    if self.counter_count < MAX_PORTS {
      self
        .nodes
        .entry(node.to_owned())
        .or_default()
        .entry(direction)
        .or_default()
        .insert(
          port.to_owned(),
          Counter {
            count: amount,
            previous_hz: None,
          },
        );
      self.counter_count += 1;
    }
  }

  pub fn deadline(&self) -> Instant {
    self.next
  }

  pub fn flush(&mut self, now: Instant, mut emit: impl FnMut(Sample<'_>)) {
    if now < self.next {
      return;
    }
    let window_seconds = now.duration_since(self.last).as_secs_f64();
    self.last = now;
    self.next = now + self.policy.interval(now.duration_since(self.started));
    for (node, ports) in &mut self.nodes {
      for (direction, ports) in ports {
        for (port, counter) in ports {
          let count = std::mem::take(&mut counter.count);
          let rate_hz = count as f64 / window_seconds;
          let stability = counter.previous_hz.replace(rate_hz).map(|previous| {
            let high = rate_hz.max(previous);
            if high == 0.0 {
              1.0
            } else {
              rate_hz.min(previous) / high
            }
          });
          emit(Sample {
            node,
            port,
            direction,
            count,
            rate_hz,
            window_seconds,
            stability,
          });
        }
      }
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn emission_frequency_decays_towards_floor() {
    let policy = Policy::default();
    let initial = policy.interval(Duration::ZERO).as_secs_f64().recip();
    let floor = (policy.max_seconds as f64).recip();
    let halfway = policy
      .interval(Duration::from_secs(policy.half_life_seconds))
      .as_secs_f64()
      .recip();
    assert!((halfway - (initial + floor) / 2.0).abs() < 1e-8);
    assert_eq!(
      policy.interval(Duration::from_secs(3600)).as_secs(),
      policy.max_seconds
    );
  }

  #[test]
  fn samples_use_elapsed_time_and_report_idle_ports() {
    let start = Instant::now();
    let mut rates = PortRates::new(Policy::default(), start);
    rates.register("node", "input", "frame");
    rates.count("node", "input", "frame");
    rates.count("node", "input", "frame");
    rates.flush(start, |_| panic!("window still open"));
    let mut samples = Vec::new();
    rates.flush(start + Duration::from_secs(2), |sample| {
      samples.push((sample.count, sample.rate_hz, sample.stability));
    });
    rates.flush(start + Duration::from_secs(4), |sample| {
      samples.push((sample.count, sample.rate_hz, sample.stability));
    });
    assert_eq!(samples, [(2, 1.0, None), (0, 0.0, Some(0.0))]);
  }
}
