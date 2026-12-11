//! Versioned caller-buffer C ABI. No allocation or component authority crosses it.
use crate::{
  logging, identity,
  time::{self, Clock},
};
use serde_json::{Value, json};
use std::{path::Path, slice};
pub const ABI_VERSION: u32 = 1;
pub const BUFFER_BYTES: usize = 65_536;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct IsosClockSnapshot {
  pub monotonic_ns: u64,
  pub unix_timestamp_ns: i64,
  pub unix_available: u32,
  pub reserved: u32,
}
#[no_mangle]
pub extern "C" fn isos_foundation_abi_version() -> u32 {
  ABI_VERSION
}
/// # Safety
/// out must be null or point to writable, aligned snapshot storage.
#[no_mangle]
pub unsafe extern "C" fn isos_foundation_clock_read(out: *mut IsosClockSnapshot) -> i32 {
  if out.is_null() {
    return 1;
  }
  let clock = time::SystemClock;
  let unix = clock.unix_timestamp_ns();
  let Ok(monotonic_ns) = time::monotonic_now_ns() else {
    return 1;
  };
  unsafe {
    out.write(IsosClockSnapshot {
      monotonic_ns,
      unix_timestamp_ns: unix.unwrap_or_default(),
      unix_available: u32::from(unix.is_some()),
      reserved: 0,
    });
  }
  0
}
fn field<'a>(request: &'a Value, key: &str) -> Result<&'a Value, String> {
  request.get(key).ok_or_else(|| format!("missing {key}"))
}
fn dispatch(request: &Value) -> Result<Value, String> {
  let op = field(request, "op")?
    .as_str()
    .ok_or("op must be a string")?;
  match op {
    "limits" => Ok(
      json!({"abi_version":1,"buffer_bytes":65536,"value_chars":1024,"collection_items":32,"value_depth":6,"record_bytes":65536}),
    ),
    "id_new" | "id_parse" | "id_child" | "id_parent" | "id_root" | "id_is_ancestor" => {
      let allowed: &[&str] = match op {
        "id_new" => &["op"],
        "id_child" => &["op", "id", "index"],
        "id_is_ancestor" => &["op", "id", "other"],
        _ => &["op", "id"],
      };
      if request
        .as_object()
        .ok_or("identity request must be an object")?
        .keys()
        .any(|key| !allowed.contains(&key.as_str()))
      {
        return Err("unknown identity operation field".into());
      }
      if op == "id_new" {
        return Ok(json!(identity::Id::random()?.as_str()));
      }
      let value = field(request, "id")?
        .as_str()
        .ok_or("id must be a string")?;
      let id = identity::Id::parse(value)?;
      match op {
        "id_parse" => Ok(
          json!({"id":id.as_str(),"root":id.root().as_str(),"indices":id.indices(),"parent":id.parent().map(String::from)}),
        ),
        "id_child" => {
          let index = field(request, "index")?
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .ok_or("index must be an unsigned u32 integer")?;
          Ok(json!(id.child(index)?.as_str()))
        }
        "id_parent" => Ok(json!(id.parent().map(String::from))),
        "id_root" => Ok(json!(id.root().as_str())),
        _ => {
          let other = field(request, "other")?
            .as_str()
            .ok_or("other must be a string")?;
          Ok(json!(id.is_ancestor_of(&identity::Id::parse(other)?)))
        }
      }
    }
    "clock_info" => Ok(
      json!({"clock_id":time::clock_id(),"domain":if time::clock_id().starts_with("steady_boot:"){"steady_boot"}else{"process"},"monotonic_ns":time::monotonic_now_ns()?,"unix_timestamp_ns":time::SystemClock.unix_timestamp_ns()}),
    ),
    "sanitize_value" => Ok(logging::sanitize_value(
      field(request, "value")?,
      request["key"].as_str().unwrap_or(""),
      request["depth"].as_u64().unwrap_or(0) as usize,
    )),
    "sanitize_text" => Ok(json!(logging::sanitize_text(
      field(request, "text")?
        .as_str()
        .ok_or("text must be a string")?,
      request["max_bytes"]
        .as_u64()
        .unwrap_or(4096)
        .min(BUFFER_BYTES as u64) as usize
    ))),
    "normalize_event" => logging::normalize_event(field(request, "event")?),
    "render_event" => Ok(json!(logging::render_readable(&logging::normalize_event(
      field(request, "event")?
    )?)?)),
    "render_record" => Ok(json!(logging::render_readable(field(request, "event")?)?)),
    "append_event" | "append_record" => {
      let directory = field(request, "directory")?
        .as_str()
        .ok_or("directory must be a string")?;
      let stem = field(request, "stem")?
        .as_str()
        .ok_or("stem must be a string")?;
      let max_bytes = field(request, "max_bytes")?
        .as_u64()
        .ok_or("max_bytes must be unsigned integer")?;
      let backups = field(request, "backups")?
        .as_u64()
        .and_then(|v| u8::try_from(v).ok())
        .ok_or("backups must be an unsigned byte")?;
      let event = if op == "append_event" {
        logging::normalize_event(field(request, "event")?)?
      } else {
        field(request, "event")?.clone()
      };
      let policy = serde_json::from_value::<logging::LogPolicy>(field(request, "policy")?.clone())
        .map_err(|error| error.to_string())?;
      logging::append_record(
        Path::new(directory),
        stem,
        &event,
        logging::WriteConfig { max_bytes, backups },
        &policy,
      )
      .map_err(|e| e.to_string())?;
      Ok(Value::Null)
    }
    "align_clock" => {
      let samples: Vec<time::SimulationSample> =
        serde_json::from_value(field(request, "samples")?.clone()).map_err(|e| e.to_string())?;
      let config: time::AlignmentConfig =
        serde_json::from_value(field(request, "config")?.clone()).map_err(|e| e.to_string())?;
      let now = field(request, "now_ns")?
        .as_u64()
        .ok_or("now_ns must be unsigned integer")?;
      serde_json::to_value(time::align_clock(&samples, &config, now)?).map_err(|e| e.to_string())
    }
    _ => Err("unknown foundation operation".into()),
  }
}
/// # Safety
/// Nonnull pointers must be valid for their indicated lengths. Output storage
/// and out_len must be writable and must not alias request storage. No returned
/// value owns Rust memory. Capacity checks happen before any mutating operation.
#[no_mangle]
pub unsafe extern "C" fn isos_foundation_call(
  request: *const u8,
  request_len: usize,
  out: *mut u8,
  out_capacity: usize,
  out_len: *mut usize,
) -> i32 {
  if out_len.is_null() {
    return 1;
  }
  unsafe {
    out_len.write(BUFFER_BYTES);
  }
  if out_capacity < BUFFER_BYTES {
    return 2;
  }
  if request.is_null() || out.is_null() || request_len == 0 || request_len > BUFFER_BYTES {
    return 1;
  }
  let operation = std::panic::catch_unwind(|| {
    let bytes = unsafe { slice::from_raw_parts(request, request_len) };
    let result = serde_json::from_slice::<Value>(bytes)
      .map_err(|e| e.to_string())
      .and_then(|request| dispatch(&request));
    let response = match result {
      Ok(value) => json!({"ok":true,"value":value}),
      Err(error) => {
        json!({"ok":false,"error":"operation_failed","message":logging::sanitize_text(&error,512)})
      }
    };
    serde_json::to_vec(&response).unwrap_or_else(|_| {
      br#"{"ok":false,"error":"response_invalid","message":"cannot encode response"}"#.to_vec()
    })
  });
  match operation {
    Ok(mut response) => {
      if response.len() > BUFFER_BYTES {
        response=br#"{"ok":false,"error":"response_too_large","message":"foundation response exceeds 64 KiB"}"#.to_vec();
      }
      unsafe {
        std::ptr::copy_nonoverlapping(response.as_ptr(), out, response.len());
        out_len.write(response.len());
      }
      0
    }
    Err(_) => {
      unsafe {
        out_len.write(0);
      }
      3
    }
  }
}
#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn caller_owns_clock_and_json_buffers() {
    let mut clock = IsosClockSnapshot::default();
    assert_eq!(unsafe { isos_foundation_clock_read(&mut clock) }, 0);
    assert_eq!(clock.reserved, 0);
    let request = br#"{"op":"clock_info"}"#;
    let mut output = vec![0; BUFFER_BYTES];
    let mut length = 0;
    assert_eq!(
      unsafe {
        isos_foundation_call(
          request.as_ptr(),
          request.len(),
          output.as_mut_ptr(),
          1,
          &mut length,
        )
      },
      2
    );
    assert_eq!(length, BUFFER_BYTES);
    assert_eq!(
      unsafe {
        isos_foundation_call(
          request.as_ptr(),
          request.len(),
          output.as_mut_ptr(),
          output.len(),
          &mut length,
        )
      },
      0
    );
    let reply: Value = serde_json::from_slice(&output[..length]).unwrap();
    assert_eq!(reply["ok"], true);
    assert!(reply["value"]["clock_id"].is_string());
  }
  #[test]
  fn shared_language_conformance_fixtures() {
    let fixture: Value = serde_json::from_str(include_str!(
      "../../../contract/fixtures/foundation/conformance.json"
    ))
    .unwrap();
    assert_eq!(fixture["contract"], "isos.foundation@v1");
    for case in fixture["cases"].as_array().unwrap() {
      let result = dispatch(&case["request"]);
      if let Some(error) = case["error_contains"].as_str() {
        assert!(result.unwrap_err().contains(error), "{}", case["name"]);
      } else {
        assert_eq!(result.unwrap(), case["value"], "{}", case["name"]);
      }
    }
  }
  #[test]
  fn record_writes_require_explicit_policy_before_side_effects() {
    let temp = tempfile::tempdir().unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(temp.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let request = json!({"op":"append_record","directory":temp.path(),"stem":"test",
      "event":{"timestamp":"2026-11-27T00:00:00Z","level":"info","source":"test","event_code":"test","message":"ready"},
      "max_bytes":4096,"backups":1});
    assert!(dispatch(&request).unwrap_err().contains("policy"));
    assert!(!temp.path().join("test.jsonl").exists());
    let mut explicit = request;
    explicit["policy"] = json!({});
    dispatch(&explicit).unwrap();
    assert!(temp.path().join("test.jsonl").exists());
  }

  #[test]
  fn undersized_native_output_never_executes_a_write() {
    let temp = tempfile::tempdir().unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(temp.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let event = json!({"timestamp":"2026-11-27T00:00:00Z","level":"info","source":"test","event_code":"test","message":"one"});
    let request=serde_json::to_vec(&json!({"op":"append_record","directory":temp.path(),"stem":"test","event":event,"max_bytes":4096,"backups":1,"policy":{}})).unwrap();
    let mut output = vec![0; BUFFER_BYTES];
    let mut length = 0;
    assert_eq!(
      unsafe {
        isos_foundation_call(
          request.as_ptr(),
          request.len(),
          output.as_mut_ptr(),
          1,
          &mut length,
        )
      },
      2
    );
    assert!(!temp.path().join("test.jsonl").exists());
    assert_eq!(
      unsafe {
        isos_foundation_call(
          request.as_ptr(),
          request.len(),
          output.as_mut_ptr(),
          output.len(),
          &mut length,
        )
      },
      0
    );
    assert_eq!(
      std::fs::read_to_string(temp.path().join("test.jsonl"))
        .unwrap()
        .lines()
        .count(),
      1
    );
    assert_eq!(
      unsafe {
        isos_foundation_call(
          request.as_ptr(),
          request.len(),
          output.as_mut_ptr(),
          0,
          &mut length,
        )
      },
      2
    );
    assert_eq!(
      std::fs::read_to_string(temp.path().join("test.jsonl"))
        .unwrap()
        .lines()
        .count(),
      1
    );
  }
}
