//! ABI v1 adapter. Owners serialize entry calls and retain failed Stop handles.
use std::{
  ffi::c_void,
  mem::size_of,
  panic::{catch_unwind, AssertUnwindSafe},
  ptr,
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
  },
  thread::{self, ThreadId},
};
use serde_json::{json, Value};
use crate::{CompiledNode, Host, Node, Router, Runtime, SdkError};

#[repr(C)]
pub struct HostV1 {
  pub abi_version: u32,
  pub struct_size: u32,
  pub context: *mut c_void,
  pub emit: Option<unsafe extern "C" fn(*mut c_void, *const u8, usize) -> i32>,
  pub log: Option<unsafe extern "C" fn(*mut c_void, u32, *const u8, usize)>,
}
#[repr(C)]
pub struct ApiV1 {
  pub abi_version: u32,
  pub struct_size: u32,
  pub create: unsafe extern "C" fn(*const u8, usize, *const HostV1, *mut *mut c_void) -> i32,
  pub start: unsafe extern "C" fn(*mut c_void) -> i32,
  pub input: unsafe extern "C" fn(*mut c_void, *const u8, usize) -> i32,
  pub health: unsafe extern "C" fn(*mut c_void) -> i32,
  pub stop: unsafe extern "C" fn(*mut c_void) -> i32,
  pub destroy: unsafe extern "C" fn(*mut c_void),
}
struct Handle {
  host: Host,
  runtime: Runtime,
  active: Arc<AtomicBool>,
  log_active: Arc<AtomicBool>,
  starting: Arc<AtomicBool>,
  startup_attempted: Arc<AtomicBool>,
  thread: ThreadId,
  failed: bool,
}
impl Handle {
  fn enter(&mut self, action: impl FnOnce(&mut Host) -> crate::Result<()>) -> i32 {
    if self.thread != thread::current().id() || self.failed {
      return -1;
    }
    self.active.store(true, Ordering::Release);
    self.log_active.store(true, Ordering::Release);
    let result = catch_unwind(AssertUnwindSafe(|| action(&mut self.host)));
    self.log_active.store(false, Ordering::Release);
    self.active.store(false, Ordering::Release);
    match result {
      Ok(Ok(())) => 0,
      Ok(Err(_)) => -1,
      Err(_) => {
        self.failed = true;
        self.runtime.stop();
        -1
      }
    }
  }
}
/// Build an immutable ABI table; exported through `export_native_v1!`.
pub const fn api<N: Node>() -> ApiV1 {
  ApiV1 {
    abi_version: 1,
    struct_size: size_of::<ApiV1>() as u32,
    create: create::<N>,
    start,
    input,
    health,
    stop,
    destroy,
  }
}
/// # Safety
/// The owner supplies valid borrowed C spans, an ABI v1 host table that outlives
/// the returned handle, and an exclusive output pointer. Calls are serialized.
pub unsafe extern "C" fn create<N: Node>(
  config: *const u8,
  length: usize,
  host: *const HostV1,
  out: *mut *mut c_void,
) -> i32 {
  if out.is_null() {
    return -1;
  }
  unsafe {
    *out = ptr::null_mut();
  }
  let result = catch_unwind(AssertUnwindSafe(|| -> crate::Result<*mut c_void> {
    if config.is_null() || length > 65536 || host.is_null() {
      return Err(SdkError("invalid ABI create arguments".into()));
    }
    let host = unsafe { &*host };
    if host.abi_version != 1 || host.struct_size < size_of::<HostV1>() as u32 {
      return Err(SdkError("invalid ABI host table".into()));
    }
    let emit = host
      .emit
      .ok_or_else(|| SdkError("missing ABI emit callback".into()))?;
    let definition = CompiledNode::compile::<N>()?;
    if definition.requires_pools() || definition.metadata()["kind"] != "software" {
      return Err(SdkError(
        "ABI v1 SDK supports control software without owner pool capabilities".into(),
      ));
    }
    let config: Value =
      serde_json::from_slice(unsafe { std::slice::from_raw_parts(config, length) })?;
    if config
      .pointer("/instance/node/node_type")
      .and_then(Value::as_str)
      != Some(definition.id())
    {
      return Err(SdkError(
        "ABI instance node_type does not match compiled declaration".into(),
      ));
    }
    let settings = config
      .pointer("/instance/node/settings")
      .cloned()
      .unwrap_or_else(|| json!({}));
    let owner_thread = thread::current().id();
    let active = Arc::new(AtomicBool::new(false));
    let active_emit = active.clone();
    let starting = Arc::new(AtomicBool::new(false));
    let startup_attempted = Arc::new(AtomicBool::new(false));
    let starting_emit = starting.clone();
    let attempted_emit = startup_attempted.clone();
    let context = host.context as usize;
    let mut runtime = Runtime::new(&definition, Router::new(1), "native")?.with_emitter(Arc::new(
      move |source, payload| {
        if starting_emit.load(Ordering::Acquire) {
          attempted_emit.store(true, Ordering::Release);
          return Err(SdkError("native startup publication is unsupported".into()));
        }
        if thread::current().id() != owner_thread || !active_emit.load(Ordering::Acquire) {
          return Err(SdkError(
            "ABI emissions require a synchronous owner callback".into(),
          ));
        }
        let port = source.rsplit('/').next().expect("output source");
        let bytes = serde_json::to_vec(&json!({"port":port,"payload":payload}))?;
        if unsafe { emit(context as *mut c_void, bytes.as_ptr(), bytes.len()) } != 0 {
          return Err(SdkError("owner rejected ABI emission".into()));
        }
        Ok(())
      },
    ));
    let log_active = Arc::new(AtomicBool::new(true));
    if let Some(log) = host.log {
      let active = log_active.clone();
      let attempted = startup_attempted.clone();
      runtime = runtime.with_logger(Arc::new(move |record| {
        if thread::current().id() != owner_thread
          || !active.load(Ordering::Acquire)
          || (record.event == "node_ready" && attempted.load(Ordering::Acquire))
        {
          return;
        }
        let message = if record.event == "node_message" {
          record.message.to_owned()
        } else {
          format!("{}: {}", record.event, record.message)
        };
        unsafe {
          log(
            context as *mut c_void,
            record.level as u32,
            message.as_ptr(),
            message.len(),
          )
        };
      }));
    }
    let local = catch_unwind(AssertUnwindSafe(|| {
      definition.instantiate(settings, runtime.clone())
    }));
    log_active.store(false, Ordering::Release);
    let local = local.map_err(|_| SdkError("native construction panicked".into()))??;
    Ok(
      Box::into_raw(Box::new(Handle {
        host: local,
        runtime,
        active,
        log_active,
        starting,
        startup_attempted,
        thread: owner_thread,
        failed: false,
      }))
      .cast(),
    )
  }));
  match result {
    Ok(Ok(handle)) => {
      unsafe {
        *out = handle;
      }
      0
    }
    _ => -1,
  }
}
unsafe extern "C" fn start(handle: *mut c_void) -> i32 {
  if handle.is_null() {
    return -1;
  }
  let handle = unsafe { &mut *handle.cast::<Handle>() };
  handle.starting.store(true, Ordering::Release);
  let status = handle.enter(Host::start);
  handle.starting.store(false, Ordering::Release);
  // The owner builds the graph before admitting outputs. Even an author that
  // ignores a rejected startup publication cannot silently become ready.
  if handle.startup_attempted.load(Ordering::Acquire) {
    handle.failed = true;
    handle.runtime.stop();
    -1
  } else {
    status
  }
}
unsafe extern "C" fn input(handle: *mut c_void, bytes: *const u8, length: usize) -> i32 {
  if handle.is_null() || bytes.is_null() || length > 16 * 1024 * 1024 {
    return -1;
  }
  let envelope = catch_unwind(AssertUnwindSafe(|| {
    serde_json::from_slice::<Value>(unsafe { std::slice::from_raw_parts(bytes, length) })
  }));
  let Ok(Ok(envelope)) = envelope else {
    return -1;
  };
  let Some(port) = envelope
    .get("port")
    .or_else(|| envelope.get("target_port"))
    .and_then(Value::as_str)
  else {
    return -1;
  };
  unsafe {
    (&mut *handle.cast::<Handle>()).enter(|host| host.input(port, envelope["payload"].clone()))
  }
}
unsafe extern "C" fn health(handle: *mut c_void) -> i32 {
  if handle.is_null() {
    return -1;
  }
  let handle = unsafe { &*handle.cast::<Handle>() };
  if handle.thread != thread::current().id() || handle.failed {
    -1
  } else {
    i32::from(handle.host.ready())
  }
}
unsafe extern "C" fn stop(handle: *mut c_void) -> i32 {
  if handle.is_null() {
    return -1;
  }
  let handle = unsafe { &mut *handle.cast::<Handle>() };
  if handle.thread != thread::current().id() {
    return -1;
  }
  // Cleanup is retried after a callback panic; readiness is already fenced.
  handle.log_active.store(true, Ordering::Release);
  let result = catch_unwind(AssertUnwindSafe(|| handle.host.stop()));
  handle.log_active.store(false, Ordering::Release);
  match result {
    Ok(Ok(())) => 0,
    _ => -1,
  }
}
unsafe extern "C" fn destroy(handle: *mut c_void) {
  if handle.is_null() {
    return;
  }
  // An unconfirmed cleanup must retain resources; the supervising owner decides
  // how to contain the failed process. Never free a potentially active instance.
  if unsafe { stop(handle) } != 0 {
    return;
  }
  let _ = catch_unwind(AssertUnwindSafe(|| unsafe {
    drop(Box::from_raw(handle.cast::<Handle>()));
  }));
}
/// Export an ordinary software node through the existing verified native ABI.
/// Pool services, binary media and actuator Stop proofs require their owning
/// interfaces and are deliberately rejected by this v1 adapter.
#[macro_export]
macro_rules! export_native_v1 {
  ($node:ty) => {
    #[no_mangle]
    pub extern "C" fn isos_node_v1() -> *const $crate::native::ApiV1 {
      static API: $crate::native::ApiV1 = $crate::native::api::<$node>();
      &API
    }
  };
}
