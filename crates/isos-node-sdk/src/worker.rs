use crate::{CompiledNode, Host, Result, Router, Runtime, SdkError};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
  collections::BTreeMap,
  fs,
  io::{BufRead, BufReader, Read, Write},
  os::unix::{
    fs::PermissionsExt,
    net::{UnixListener, UnixStream},
  },
  path::PathBuf,
  sync::{Arc, Mutex},
  time::Duration,
};
const LIMIT: usize = 65_536;
const TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Clone, Debug)]
pub struct WorkerConfig {
  pub socket: PathBuf,
  pub node_path: String,
  pub run_id: String,
  pub revision: String,
  pub settings: Value,
}
impl WorkerConfig {
  pub fn from_env() -> Result<Self> {
    let required = |key| std::env::var(key).map_err(|_| SdkError(format!("missing {key}")));
    let settings = match std::env::var("ISOS_NODE_SETTINGS") {
      Ok(value) if value.len() <= LIMIT => serde_json::from_str(&value)?,
      Ok(_) => return Err(SdkError("settings exceed 64 KiB".into())),
      Err(std::env::VarError::NotPresent) => json!({}),
      Err(_) => return Err(SdkError("invalid settings environment".into())),
    };
    Ok(Self {
      socket: required("ISOS_NODE_SOCKET")?.into(),
      node_path: required("ISOS_NODE_PATH")?,
      run_id: required("ISOS_RUN_ID")?,
      revision: required("ISOS_GRAPH_REVISION")?,
      settings,
    })
  }
  fn validate(&self, definition: &CompiledNode) -> Result<()> {
    let parts: Vec<_> = self.node_path.split('/').collect();
    if !self.socket.is_absolute()
      || parts.len() != 4
      || parts[0] != "isos"
      || definition.metadata()["layer"] != parts[1]
      || definition.metadata()["group"] != parts[2]
      || parts.iter().any(|p| {
        p.is_empty()
          || p.len() > 48
          || !p
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
      })
      || self.run_id.is_empty()
      || self.run_id.len() > 256
      || self.revision.len() != 64
      || !self.revision.bytes().all(|b| b.is_ascii_hexdigit())
      || definition.metadata()["core"] != "isos"
      || definition.metadata()["implementation"]
        != json!({"kind":"external","interface":"isos.ui.external.v1","version":"1","lifecycle_adapter":"unix-socket-v1"})
    {
      return Err(SdkError(
        "invalid IsOS worker identity or implementation".into(),
      ));
    }
    Ok(())
  }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
  schema_version: u32,
  op: String,
  run_id: String,
  revision: String,
  node_path: String,
  payload: Value,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PortRequest {
  port: String,
  value: Value,
}

fn reply(config: &WorkerConfig, ok: bool, payload: Value) -> Value {
  json!({"schema_version":1,"ok":ok,"run_id":config.run_id,
    "revision":config.revision,"node_path":config.node_path,"payload":payload})
}

/// A caller-driven host. Outputs are validated by the shared SDK and retained
/// as the latest read value; publication does not grant a graph route.
pub struct Worker {
  config: WorkerConfig,
  host: Host,
  outputs: Arc<Mutex<BTreeMap<String, Value>>>,
  stopped: bool,
}
impl Worker {
  pub fn new(definition: &CompiledNode, config: WorkerConfig) -> Result<Self> {
    config.validate(definition)?;
    let outputs = Arc::new(Mutex::new(BTreeMap::new()));
    let latest = Arc::clone(&outputs);
    let identity = config.clone();
    let runtime = Runtime::new(definition, Router::new(1), &config.node_path)?.with_emitter(
      Arc::new(move |port, value| {
        if serde_json::to_vec(&reply(&identity, true, value.clone()))?.len() + 1 > LIMIT {
          return Err(SdkError("output exceeds worker reply limit".into()));
        }
        latest
          .lock()
          .map_err(|_| SdkError("output cache poisoned".into()))?
          .insert(
            port.rsplit('/').next().unwrap_or(port).into(),
            value.clone(),
          );
        Ok(())
      }),
    );
    let host = definition.instantiate(config.settings.clone(), runtime)?;
    Ok(Self {
      config,
      host,
      outputs,
      stopped: false,
    })
  }
  fn dispatch(&mut self, bytes: &[u8]) -> Result<Value> {
    let request: Request = serde_json::from_slice(bytes)?;
    if request.schema_version != 1
      || request.run_id != self.config.run_id
      || request.revision != self.config.revision
      || request.node_path != self.config.node_path
    {
      return Err(SdkError("worker request identity mismatch".into()));
    }
    match request.op.as_str() {
      "health" if request.payload.is_null() && self.host.ready() => Ok(Value::Null),
      "stop" if request.payload.is_null() => {
        self.host.stop()?;
        self.stopped = true;
        Ok(Value::Null)
      }
      "input" if self.host.ready() => {
        let input: PortRequest = serde_json::from_value(request.payload)?;
        self.host.input(&input.port, input.value)?;
        Ok(Value::Null)
      }
      "read" if self.host.ready() => {
        let input: PortRequest = serde_json::from_value(request.payload)?;
        if !input.value.is_null() {
          return Err(SdkError("read value must be null".into()));
        }
        self
          .outputs
          .lock()
          .map_err(|_| SdkError("output cache poisoned".into()))?
          .get(&input.port)
          .cloned()
          .ok_or_else(|| SdkError("output is unavailable".into()))
      }
      _ => Err(SdkError("unsupported request or host is not ready".into())),
    }
  }
  fn exchange(&mut self, stream: &mut UnixStream) -> Result<()> {
    stream.set_read_timeout(Some(TIMEOUT))?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    let mut reader = BufReader::new(stream.try_clone()?).take((LIMIT + 1) as u64);
    let mut bytes = Vec::new();
    let read = reader.read_until(b'\n', &mut bytes)?;
    let outcome = if read == 0 || bytes.len() > LIMIT || bytes.last() != Some(&b'\n') {
      Err(SdkError("request must be one bounded JSON line".into()))
    } else {
      self.dispatch(&bytes)
    };
    let response = reply(
      &self.config,
      outcome.is_ok(),
      outcome.unwrap_or(Value::Null),
    );
    let mut bytes = serde_json::to_vec(&response)?;
    bytes.push(b'\n');
    if bytes.len() > LIMIT {
      return Err(SdkError("reply exceeds 64 KiB".into()));
    }
    stream.write_all(&bytes)?;
    Ok(())
  }
  /// Bind a fresh socket. The owner removes the socket after the child exits.
  /// Invalid requests are rejected independently; node callback failures fence
  /// readiness until Stop, whose cleanup can be retried.
  pub fn serve(mut self) -> Result<()> {
    let listener = UnixListener::bind(&self.config.socket)?;
    fs::set_permissions(&self.config.socket, fs::Permissions::from_mode(0o600))?;
    if let Err(error) = self.host.start() {
      let _ = self.host.stop();
      return Err(error);
    }
    let result = (|| {
      while !self.stopped {
        let (mut stream, _) = listener.accept()?;
        let _ = self.exchange(&mut stream);
      }
      Ok(())
    })();
    if !self.stopped {
      self.host.stop()?;
    }
    result
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::{compile, Node, Setup};
  crate::settings! { struct Config { scale:u32 } }
  crate::payload! { struct Sample("example.sample@v0.2",128) { value:f64 } }
  struct Scale {
    config: Config,
    runtime: Runtime,
    stops: u32,
  }
  impl Node for Scale {
    type Settings = Config;
    fn metadata() -> Value {
      json!({"id":"isos.ui.example.scale@v0.2","core":"isos","layer":"ui","group":"example",
        "implementation":{"kind":"external","interface":"isos.ui.external.v1","version":"1","lifecycle_adapter":"unix-socket-v1"}})
    }
    fn declare(setup: &mut Setup) -> Result<()> {
      setup.input::<Sample>("sample")?;
      setup.output::<Sample>("scaled")
    }
    fn create(config: Config, runtime: Runtime) -> Result<Self> {
      Ok(Self {
        config,
        runtime,
        stops: 0,
      })
    }
    fn input(&mut self, _: &str, value: Value) -> Result<()> {
      let sample: Sample = serde_json::from_value(value)?;
      if sample.value < 0.0 {
        return Err(SdkError("callback failed".into()));
      }
      self.runtime.output("scaled")?.publish(
        &Sample {
          value: sample.value * f64::from(self.config.scale),
        },
        TIMEOUT,
      )
    }
    fn stop(&mut self) -> Result<()> {
      self.stops += 1;
      if self.stops == 1 && self.config.scale == 0 {
        return Err(SdkError("cleanup failed".into()));
      }
      Ok(())
    }
  }
  fn worker(scale: u32) -> Worker {
    Worker::new(
      &compile::<Scale>().unwrap(),
      WorkerConfig {
        socket: PathBuf::from("/unused.sock"),
        node_path: "isos/ui/example/scale".into(),
        run_id: "run".into(),
        revision: "a".repeat(64),
        settings: json!({"scale":scale}),
      },
    )
    .unwrap()
  }
  fn request(op: &str, payload: Value) -> Value {
    json!({"schema_version":1,"op":op,"payload":payload,"run_id":"run","revision":"a".repeat(64),"node_path":"isos/ui/example/scale"})
  }
  fn call(worker: &mut Worker, op: &str, payload: Value) -> Result<Value> {
    worker.dispatch(&serde_json::to_vec(&request(op, payload)).unwrap())
  }
  #[test]
  fn typed_settings_input_and_cached_read() {
    let mut worker = worker(2);
    worker.host.start().unwrap();
    call(
      &mut worker,
      "input",
      json!({"port":"sample","value":{"value":3.0}}),
    )
    .unwrap();
    assert_eq!(
      call(&mut worker, "read", json!({"port":"scaled","value":null})).unwrap(),
      json!({"value":6.0})
    );
    assert!(call(&mut worker, "read", json!({"port":"missing","value":null})).is_err());
    call(&mut worker, "stop", Value::Null).unwrap();
    assert!(call(
      &mut worker,
      "input",
      json!({"port":"sample","value":{"value":1.0}})
    )
    .is_err());
  }
  #[test]
  fn rejection_does_not_mutate_or_fence_ready_host() {
    let mut worker = worker(2);
    worker.host.start().unwrap();
    for key in ["schema_version", "run_id", "revision", "node_path"] {
      let mut wrong = request("stop", Value::Null);
      wrong[key] = json!("wrong");
      assert!(worker
        .dispatch(&serde_json::to_vec(&wrong).unwrap())
        .is_err());
      assert!(worker.host.ready());
      assert!(!worker.stopped);
    }
    assert!(worker.dispatch(b"{bad").is_err());
    assert!(call(
      &mut worker,
      "input",
      json!({"port":"sample","value":{"value":"invalid"}})
    )
    .is_err());
    assert!(call(
      &mut worker,
      "input",
      json!({"port":"missing","value":{"value":1.0}})
    )
    .is_err());
    assert!(call(&mut worker, "health", Value::Null).is_ok());
    assert!(call(&mut worker, "read", json!({"port":"scaled","value":null})).is_err());
  }
  #[test]
  fn callback_failure_fences_and_stop_cleanup_retries() {
    let mut worker = worker(0);
    worker.host.start().unwrap();
    assert!(call(
      &mut worker,
      "input",
      json!({"port":"sample","value":{"value":-1.0}})
    )
    .is_err());
    assert!(call(&mut worker, "health", Value::Null).is_err());
    assert!(call(&mut worker, "stop", Value::Null).is_err());
    assert!(!worker.stopped);
    call(&mut worker, "stop", Value::Null).unwrap();
    assert!(worker.stopped);
  }
  #[test]
  fn socket_exchange_bounds_and_strict_fields() {
    let mut worker = worker(2);
    worker.host.start().unwrap();
    for bytes in [vec![b'x'; LIMIT + 1], b"{}\n".to_vec(), {
      let mut value = request("health", Value::Null);
      value["extra"] = json!(true);
      let mut bytes = serde_json::to_vec(&value).unwrap();
      bytes.push(b'\n');
      bytes
    }] {
      let (mut client, mut server) = UnixStream::pair().unwrap();
      let thread = std::thread::spawn(move || {
        client.write_all(&bytes).unwrap();
        let mut reply = String::new();
        BufReader::new(client).read_line(&mut reply).unwrap();
        serde_json::from_str::<Value>(&reply).unwrap()
      });
      worker.exchange(&mut server).unwrap();
      assert_eq!(thread.join().unwrap()["ok"], false);
      assert!(worker.host.ready());
    }
  }
  #[test]
  fn output_limit_includes_identity_envelope_and_newline() {
    crate::payload! { struct Large("example.large@v0.2",70000) { text:String } }
    struct Bulk {
      size: usize,
      runtime: Runtime,
    }
    impl Node for Bulk {
      type Settings = Config;
      fn metadata() -> Value {
        Scale::metadata()
      }
      fn declare(setup: &mut Setup) -> Result<()> {
        setup.output::<Large>("large")
      }
      fn create(settings: Config, runtime: Runtime) -> Result<Self> {
        Ok(Self {
          size: settings.scale as usize,
          runtime,
        })
      }
      fn input(&mut self, _: &str, _: Value) -> Result<()> {
        Ok(())
      }
      fn start(&mut self) -> Result<()> {
        self.runtime.output("large")?.publish(
          &Large {
            text: "x".repeat(self.size),
          },
          TIMEOUT,
        )
      }
    }
    let mut config = worker(1).config;
    let overhead = serde_json::to_vec(&reply(&config, true, json!({"text":""})))
      .unwrap()
      .len()
      + 1;
    let fits = LIMIT - overhead;
    config.settings = json!({"scale":fits});
    let mut fitting = Worker::new(&compile::<Bulk>().unwrap(), config.clone()).unwrap();
    fitting.host.start().unwrap();
    let value = call(&mut fitting, "read", json!({"port":"large","value":null})).unwrap();
    assert_eq!(
      serde_json::to_vec(&reply(&config, true, value))
        .unwrap()
        .len()
        + 1,
      LIMIT
    );
    config.settings = json!({"scale":fits+1});
    let mut oversized = Worker::new(&compile::<Bulk>().unwrap(), config).unwrap();
    assert!(oversized.host.start().is_err());
    assert!(!oversized.host.ready());
    assert!(oversized.outputs.lock().unwrap().is_empty());
    oversized.host.stop().unwrap();
  }
  #[test]
  fn settings_and_owner_identity_reject_before_start() {
    let definition = compile::<Scale>().unwrap();
    let config = worker(1).config;
    let mut invalid = config.clone();
    invalid.settings = json!({"scale":"bad"});
    assert!(Worker::new(&definition, invalid).is_err());
    let mut invalid = config.clone();
    invalid.socket = "relative.sock".into();
    assert!(Worker::new(&definition, invalid).is_err());
    let mut invalid = config.clone();
    invalid.node_path = "isos/ui/other/scale".into();
    assert!(Worker::new(&definition, invalid).is_err());
    let mut invalid = config;
    invalid.revision = "bad".into();
    assert!(Worker::new(&definition, invalid).is_err());
  }
}
