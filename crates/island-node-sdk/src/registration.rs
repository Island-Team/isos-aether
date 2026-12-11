//! Versioned, caller-buffer validation for the EI declaration and catalog reader.
use crate::{DataTypeDescriptor, DataTypeOrigin, DataTypeRegistry, Result, SdkError};
use serde::Deserialize;
use serde_json::json;
use std::{panic::catch_unwind, slice};

const VERSION: u32 = 1;
const REQUEST_LIMIT: usize = 8 * 1024 * 1024;
const ENTRY_LIMIT: usize = 4096;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
  schema_version: u32,
  canonical: Vec<DataTypeDescriptor>,
  contributions: Vec<DataTypeDescriptor>,
  references: Vec<DataTypeDescriptor>,
}

fn validate(bytes: &[u8]) -> Result<()> {
  let request: Request = serde_json::from_slice(bytes)?;
  if request.schema_version != VERSION {
    return Err(SdkError("unsupported datatype registration version".into()));
  }
  if request.canonical.len() + request.contributions.len() + request.references.len() > ENTRY_LIMIT
  {
    return Err(SdkError(
      "datatype registration entry limit exceeded".into(),
    ));
  }
  let mut registry = DataTypeRegistry::new();
  for descriptor in request.canonical {
    registry.insert(descriptor, DataTypeOrigin::Canonical)?;
  }
  for descriptor in request.contributions {
    if registry.origin(&descriptor.id) == Some(DataTypeOrigin::Canonical) {
      return Err(SdkError(format!(
        "canonical datatype requires a reference: {}",
        descriptor.id
      )));
    }
    registry.insert(descriptor, DataTypeOrigin::Contributed)?;
  }
  for descriptor in request.references {
    if registry.origin(&descriptor.id) != Some(DataTypeOrigin::Canonical)
      || registry.get(&descriptor.id) != Some(&descriptor)
    {
      return Err(SdkError(format!(
        "conflicting canonical datatype reference: {}",
        descriptor.id
      )));
    }
  }
  Ok(())
}

/// Validate a registry snapshot. A return value of zero indicates a JSON reply.
///
/// # Safety
/// The caller provides readable request bytes and separate writable reply storage.
/// The length pointer must be writable and aligned. The buffers must not overlap.
#[no_mangle]
pub unsafe extern "C" fn island_node_sdk_registration_v1(
  request: *const u8,
  length: usize,
  reply: *mut u8,
  capacity: usize,
  written: *mut usize,
) -> i32 {
  if request.is_null() || reply.is_null() || written.is_null() || length > REQUEST_LIMIT {
    return 1;
  }
  let result = catch_unwind(|| validate(unsafe { slice::from_raw_parts(request, length) }));
  let value = match result {
    Ok(Ok(())) => json!({"ok":true}),
    Ok(Err(error)) => {
      let error: String = error.to_string().chars().take(512).collect();
      json!({"ok":false,"code":"invalid_registration","message":error})
    }
    Err(_) => {
      json!({"ok":false,"code":"registration_failed","message":"registry validation failed"})
    }
  };
  let Ok(encoded) = serde_json::to_vec(&value) else {
    return 1;
  };
  if encoded.len() > capacity {
    return 1;
  }
  unsafe {
    std::ptr::copy_nonoverlapping(encoded.as_ptr(), reply, encoded.len());
    written.write(encoded.len());
  }
  0
}
