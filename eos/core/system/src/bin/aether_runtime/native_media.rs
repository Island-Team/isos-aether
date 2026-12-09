//! One exclusive callback lane per media plugin. Libraries never cross thread ownership.
use super::*;
use crate::media::{ApiV3, HostV3};
pub(super) struct Completion {
  pub result: Result<Vec<(Vec<u8>, Instant)>, String>,
  pub resource: Option<ResourceRead>,
}
struct Job {
  metadata: Vec<u8>,
  resource: Option<ResourceRead>,
}
pub(super) struct Lane {
  sender: Option<mpsc::SyncSender<Job>>,
  receiver: mpsc::Receiver<Completion>,
  thread: Option<std::thread::JoinHandle<bool>>,
  stopped: Arc<AtomicBool>,
  pub busy: bool,
  stop_result: Option<bool>,
}
struct Emissions {
  diagnostics: Option<NodeDiagnostics>,
  packets: Vec<(Vec<u8>, Instant)>,
  bytes: usize,
  limit: usize,
  accepting: bool,
}
unsafe extern "C" fn emit(
  context: *mut c_void,
  metadata: *const u8,
  metadata_len: usize,
  data: *const u8,
  data_len: usize,
) -> i32 {
  if context.is_null() || metadata.is_null() || data.is_null() || metadata_len > 65536 {
    return -1;
  }
  let received = Instant::now();
  let state = unsafe { &mut *context.cast::<Emissions>() };
  if !state.accepting
    || state.packets.len() >= 256
    || data_len
      .checked_add(metadata_len)
      .and_then(|n| n.checked_add(state.bytes))
      .is_none_or(|n| n > state.limit)
  {
    return -1;
  }
  let metadata = unsafe { std::slice::from_raw_parts(metadata, metadata_len) };
  let data = unsafe { std::slice::from_raw_parts(data, data_len) };
  match crate::media::encode(metadata, data, state.limit.saturating_sub(state.bytes)) {
    Ok(packet)
      if packet
        .len()
        .checked_add(state.bytes)
        .is_some_and(|n| n <= state.limit) =>
    {
      state.bytes += packet.len();
      state.packets.push((packet, received));
      0
    }
    _ => -1,
  }
}
unsafe extern "C" fn log(context: *mut c_void, severity: u32, bytes: *const u8, len: usize) {
  if context.is_null() || bytes.is_null() || len > 4096 {
    return;
  }
  let diagnostics = unsafe { &(*context.cast::<Emissions>()).diagnostics };
  if let Some(log) = diagnostics {
    log.native(severity, unsafe { std::slice::from_raw_parts(bytes, len) });
  }
}
impl Lane {
  pub fn open(path: PathBuf, config: Vec<u8>, limit: usize) -> Result<Self, String> {
    if !path.is_absolute()
      || path.extension().is_none_or(|ext| ext != "so")
      || config.len() > 65536
      || limit == 0
      || limit > isize::MAX as usize
    {
      return Err("media_node_bounds_invalid".into());
    }
    let (sender, jobs) = mpsc::sync_channel::<Job>(1);
    let (completed, receiver) = mpsc::sync_channel(1);
    let (ready, started) = mpsc::sync_channel(1);
    let stopped = Arc::new(AtomicBool::new(false));
    let cancelled = stopped.clone();
    let thread = std::thread::Builder::new()
      .name("eos-media".into())
      .stack_size(2 * 1024 * 1024)
      .spawn(move || {
        let result = (|| -> Result<bool, String> {
          let name =
            CString::new(path.as_os_str().as_encoded_bytes()).map_err(|e| e.to_string())?;
          let module = unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
          if module.is_null() {
            return Err("media_library_load_failed".into());
          }
          struct Library(*mut c_void);
          impl Drop for Library {
            fn drop(&mut self) {
              unsafe {
                libc::dlclose(self.0);
              }
            }
          }
          let _library = Library(module);
          let symbol = unsafe { libc::dlsym(module, c"isos_node_v3".as_ptr()) };
          if symbol.is_null() {
            return Err("media_symbol_missing".into());
          }
          let entry: unsafe extern "C" fn() -> *const ApiV3 = unsafe { mem::transmute(symbol) };
          let api = unsafe { entry().as_ref() }.ok_or("media_api_missing")?;
          if api.abi_version != 3
            || api.struct_size < mem::size_of::<ApiV3>() as u32
            || api.create.is_none()
            || api.start.is_none()
            || api.observe.is_none()
            || api.input.is_none()
            || api.health.is_none()
            || api.stop.is_none()
            || api.destroy.is_none()
          {
            return Err("media_api_invalid".into());
          }
          let config_value: Value = serde_json::from_slice(&config).map_err(|e| e.to_string())?;
          let mut state = Box::new(Emissions {
            diagnostics: NodeDiagnostics::from_config(&config_value),
            packets: Vec::new(),
            bytes: 0,
            limit,
            accepting: false,
          });
          let host = Box::new(HostV3 {
            abi_version: 3,
            struct_size: mem::size_of::<HostV3>() as u32,
            context: (&mut *state as *mut Emissions).cast(),
            emit_media: Some(emit),
            log: Some(log),
          });
          let mut handle = ptr::null_mut();
          if unsafe { api.create.unwrap()(config.as_ptr(), config.len(), &*host, &mut handle) } != 0
            || handle.is_null()
          {
            return Err("media_create_failed".into());
          }
          struct Instance<'a> {
            api: &'a ApiV3,
            handle: *mut c_void,
          }
          impl Drop for Instance<'_> {
            fn drop(&mut self) {
              unsafe { self.api.destroy.unwrap()(self.handle) }
            }
          }
          let _instance = Instance { api, handle };
          if unsafe { api.start.unwrap()(handle) } != 0 {
            return Err("media_start_failed".into());
          }
          let _ = ready.send(Ok(()));
          while let Ok(job) = jobs.recv() {
            if cancelled.load(Ordering::Acquire) {
              break;
            }
            state.bytes = 0;
            state.packets.clear();
            state.accepting = true;
            let result = (|| {
              if let Some(read) = job.resource.as_ref() {
                read.validate_input_freshness()?;
                let view = read.media_view()?.ok_or("media_input_requires_binary")?;
                let rc = unsafe {
                  api.input.unwrap()(
                    handle,
                    job.metadata.as_ptr(),
                    job.metadata.len(),
                    view.bytes.as_ptr(),
                    view.bytes.len(),
                  )
                };
                if rc != 0 {
                  return Err("media_input_failed".into());
                }
              } else if unsafe {
                api.observe.unwrap()(handle, job.metadata.as_ptr(), job.metadata.len())
              } != 0
              {
                return Err("media_observe_failed".into());
              }
              if unsafe { api.health.unwrap()(handle) } != 1 {
                return Err("media_health_failed".into());
              }
              Ok(mem::take(&mut state.packets))
            })();
            state.accepting = false;
            if cancelled.load(Ordering::Acquire) {
              break;
            }
            if completed
              .try_send(Completion {
                result,
                resource: job.resource,
              })
              .is_err()
            {
              break;
            }
          }
          state.accepting = false;
          Ok(unsafe { api.stop.unwrap()(handle) } == 0)
        })();
        match result {
          Ok(proven) => proven,
          Err(error) => {
            let _ = ready.try_send(Err(error));
            false
          }
        }
      })
      .map_err(|e| e.to_string())?;
    match started.recv_timeout(Duration::from_secs(2)) {
      Ok(Ok(())) => Ok(Self {
        sender: Some(sender),
        receiver,
        thread: Some(thread),
        stopped,
        busy: false,
        stop_result: None,
      }),
      Ok(Err(e)) => {
        let _ = thread.join();
        Err(e)
      }
      Err(_) => {
        stopped.store(true, Ordering::Release);
        drop(sender);
        Err("media_start_timeout".into())
      }
    }
  }
  pub fn submit(&mut self, metadata: Value, resource: Option<ResourceRead>) -> Result<(), String> {
    if self.busy || self.stopped.load(Ordering::Acquire) {
      return Err("media_busy_or_stopped".into());
    }
    let metadata = serde_json::to_vec(&metadata).map_err(|e| e.to_string())?;
    if metadata.len() > 65536 {
      return Err("media_metadata_too_large".into());
    }
    self
      .sender
      .as_ref()
      .ok_or("media_stopped")?
      .try_send(Job { metadata, resource })
      .map_err(|_| "media_lane_unavailable")?;
    self.busy = true;
    Ok(())
  }
  pub fn poll(&mut self) -> Option<Completion> {
    let result = self.receiver.try_recv().ok()?;
    self.busy = false;
    Some(result)
  }
  pub fn health(&self) -> i32 {
    i32::from(
      !self.stopped.load(Ordering::Acquire)
        && self.thread.as_ref().is_some_and(|t| !t.is_finished()),
    )
  }
  pub fn cancel(&mut self) {
    self.stopped.store(true, Ordering::Release);
    self.sender.take();
  }
  pub fn stop(&mut self) -> bool {
    if let Some(result) = self.stop_result {
      return result;
    }
    self.cancel();
    let deadline = Instant::now() + Duration::from_millis(100);
    while self.thread.as_ref().is_some_and(|t| !t.is_finished()) && Instant::now() < deadline {
      std::thread::sleep(Duration::from_millis(1));
    }
    if self.thread.as_ref().is_some_and(|t| t.is_finished()) {
      let result = self.thread.take().is_none_or(|t| t.join().unwrap_or(false));
      self.stop_result = Some(result);
      result
    } else {
      false
    }
  }
}
impl Drop for Lane {
  fn drop(&mut self) {
    self.stopped.store(true, Ordering::Release);
    self.sender.take();
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  fn metadata() -> Vec<u8> {
    serde_json::to_vec(&json!({"port":"frame","payload":{"sample":{"source_time_ns":1,"clock":"monotonic","sequence":1,"frame_id":"camera"},"width_px":2,"height_px":1,"encoding":"rgb8"}})).unwrap()
  }
  #[test]
  fn emission_rejects_closed_null_malformed_and_exhausted_spans() {
    let mut state = Emissions {
      diagnostics: None,
      packets: Vec::new(),
      bytes: 0,
      limit: 2048,
      accepting: false,
    };
    let context = (&mut state as *mut Emissions).cast();
    let metadata = metadata();
    let data = [1u8; 6];
    unsafe {
      assert_eq!(
        emit(
          context,
          metadata.as_ptr(),
          metadata.len(),
          data.as_ptr(),
          data.len()
        ),
        -1
      );
      assert_eq!(
        emit(
          ptr::null_mut(),
          metadata.as_ptr(),
          metadata.len(),
          data.as_ptr(),
          data.len()
        ),
        -1
      );
    }
    state.accepting = true;
    unsafe {
      assert_eq!(
        emit(
          context,
          metadata.as_ptr(),
          metadata.len(),
          ptr::null(),
          data.len()
        ),
        -1
      );
      assert_eq!(
        emit(context, metadata.as_ptr(), metadata.len(), data.as_ptr(), 5),
        -1
      );
      assert_eq!(emit(context, b"{}".as_ptr(), 2, data.as_ptr(), 6), -1);
      assert_eq!(
        emit(context, metadata.as_ptr(), 65537, data.as_ptr(), 6),
        -1
      );
      assert_eq!(
        emit(context, metadata.as_ptr(), metadata.len(), data.as_ptr(), 6),
        0
      );
    }
    assert_eq!(state.packets.len(), 1);
    assert_eq!(
      crate::media::decode(&state.packets[0].0)
        .unwrap()
        .unwrap()
        .bytes,
      data
    );
    state.limit = state.bytes;
    unsafe {
      assert_eq!(
        emit(context, metadata.as_ptr(), metadata.len(), data.as_ptr(), 6),
        -1
      );
    }
    assert_eq!(state.packets.len(), 1);
  }
  #[test]
  fn active_callback_stop_is_uncertain_until_exclusive_lane_drains() {
    let dir = tempfile::tempdir().unwrap();
    let entered = dir.path().join("entered");
    let source = dir.path().join("slow.c");
    let library = dir.path().join("slow.so");
    fs::write(&source,format!(r#"
#include "isos_node_v3.h"
#include <stdlib.h>
#include <stdio.h>
#include <unistd.h>
struct isos_node_v3_handle {{int ready;}};
static int32_t create(const uint8_t*c,size_t z,const isos_node_host_v3*h,isos_node_v3_handle**out){{(void)c;(void)z;(void)h;*out=calloc(1,sizeof(**out));return *out?0:-1;}}
static int32_t start(isos_node_v3_handle*n){{n->ready=1;return 0;}}
static int32_t observe(isos_node_v3_handle*n,const uint8_t*m,size_t z){{(void)n;(void)m;(void)z;FILE*f=fopen("{}","w");if(f)fclose(f);usleep(300000);return 0;}}
static int32_t input(isos_node_v3_handle*n,const uint8_t*m,size_t z,const uint8_t*b,size_t l){{(void)n;(void)m;(void)z;(void)b;(void)l;return 0;}}
static int32_t health(isos_node_v3_handle*n){{return n->ready;}}
static int32_t stop(isos_node_v3_handle*n){{n->ready=0;return 0;}}
static void destroy(isos_node_v3_handle*n){{free(n);}}
static const isos_node_api_v3 api={{3,sizeof(api),create,start,observe,input,health,stop,destroy}};
const isos_node_api_v3*isos_node_v3(void){{return &api;}}
"#,entered.display())).unwrap();
    let built = std::process::Command::new("cc")
      .args(["-shared", "-fPIC", "-I"])
      .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../contract/node"))
      .arg(&source)
      .arg("-o")
      .arg(&library)
      .output()
      .unwrap();
    assert!(
      built.status.success(),
      "{}",
      String::from_utf8_lossy(&built.stderr)
    );
    let mut lane = Lane::open(library, b"{}".to_vec(), 2048).unwrap();
    lane.submit(json!({"op":"observe"}), None).unwrap();
    assert!(lane.submit(json!({"op":"observe"}), None).is_err());
    let deadline = Instant::now() + Duration::from_secs(2);
    while !entered.exists() {
      assert!(Instant::now() < deadline);
      std::thread::sleep(Duration::from_millis(1));
    }
    let stopping = Instant::now();
    assert!(!lane.stop());
    assert!(stopping.elapsed() < Duration::from_millis(200));
    assert!(lane.submit(json!({}), None).is_err());
    std::thread::sleep(Duration::from_millis(350));
    assert!(lane.poll().is_none());
    assert!(lane.stop());
    assert!(lane.stop());
  }
}
