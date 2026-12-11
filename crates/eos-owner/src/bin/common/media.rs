//! Private immutable media packets. Public domain payload remains image_frame@v0.2.
use base64::Engine;
use serde_json::Value;
use std::ffi::c_void;

pub(crate) const METADATA_MAX: usize = 65_536;
const MAGIC: &[u8; 8] = b"ISOSMED3";
const HEADER: usize = 20;

#[repr(C)]
pub(crate) struct HostV3 {
  pub abi_version: u32,
  pub struct_size: u32,
  pub context: *mut c_void,
  pub emit_media:
    Option<unsafe extern "C" fn(*mut c_void, *const u8, usize, *const u8, usize) -> i32>,
  pub log: Option<unsafe extern "C" fn(*mut c_void, u32, *const u8, usize)>,
}
#[repr(C)]
pub(crate) struct ApiV3 {
  pub abi_version: u32,
  pub struct_size: u32,
  pub create:
    Option<unsafe extern "C" fn(*const u8, usize, *const HostV3, *mut *mut c_void) -> i32>,
  pub start: Option<unsafe extern "C" fn(*mut c_void) -> i32>,
  pub observe: Option<unsafe extern "C" fn(*mut c_void, *const u8, usize) -> i32>,
  pub input: Option<unsafe extern "C" fn(*mut c_void, *const u8, usize, *const u8, usize) -> i32>,
  pub health: Option<unsafe extern "C" fn(*mut c_void) -> i32>,
  pub stop: Option<unsafe extern "C" fn(*mut c_void) -> i32>,
  pub destroy: Option<unsafe extern "C" fn(*mut c_void)>,
}

pub(crate) struct MediaView<'a> {
  pub metadata: Value,
  pub metadata_bytes: &'a [u8],
  pub bytes: &'a [u8],
}

fn object_fields(value: &Value, fields: &[&str]) -> bool {
  value.as_object().is_some_and(|object| {
    object.len() == fields.len() && fields.iter().all(|field| object.contains_key(*field))
  })
}

/// Validate small metadata and raw length without constructing base64 or an image DOM.
pub(crate) fn validate(metadata: &[u8], bytes: &[u8], limit: usize) -> Result<Value, String> {
  if metadata.is_empty()
    || metadata.len() > METADATA_MAX
    || bytes.is_empty()
    || limit > isize::MAX as usize
  {
    return Err("invalid media span bound".into());
  }
  let size = HEADER
    .checked_add(metadata.len())
    .and_then(|n| n.checked_add(bytes.len()))
    .ok_or("media size overflow")?;
  if size > limit {
    return Err("media exceeds admitted output bound".into());
  }
  let metadata: Value =
    serde_json::from_slice(metadata).map_err(|_| "invalid media metadata JSON")?;
  if !object_fields(&metadata, &["port", "payload"])
    || !metadata["port"]
      .as_str()
      .is_some_and(|port| !port.is_empty() && port.len() <= 128)
  {
    return Err("invalid media envelope".into());
  }
  let payload = &metadata["payload"];
  if !object_fields(payload, &["sample", "width_px", "height_px", "encoding"]) {
    return Err("invalid media payload fields".into());
  }
  let sample = &payload["sample"];
  if !object_fields(sample, &["source_time_ns", "clock", "sequence", "frame_id"])
    || sample["source_time_ns"].as_u64().is_none()
    || sample["sequence"].as_u64().is_none()
    || !matches!(
      sample["clock"].as_str(),
      Some("system" | "simulation" | "monotonic")
    )
    || !sample["frame_id"]
      .as_str()
      .is_some_and(|s| !s.is_empty() && s.chars().count() <= 128)
  {
    return Err("invalid media sample".into());
  }
  let width = payload["width_px"]
    .as_u64()
    .filter(|n| *n > 0)
    .ok_or("invalid media width")?;
  let height = payload["height_px"]
    .as_u64()
    .filter(|n| *n > 0)
    .ok_or("invalid media height")?;
  match payload["encoding"].as_str() {
    Some("rgb8")
      if width.checked_mul(height).and_then(|n| n.checked_mul(3)) == Some(bytes.len() as u64) => {}
    Some("jpeg")
      if bytes.starts_with(&[0xff, 0xd8])
        && bytes.ends_with(&[0xff, 0xd9])
        && jpeg_dimensions(bytes) == Some((width, height)) => {}
    _ => return Err("media encoding or dimensions mismatch".into()),
  }
  Ok(metadata)
}

/// One owned copy at the plugin callback boundary. Never retains foreign pointers.
pub(crate) fn encode(metadata: &[u8], bytes: &[u8], limit: usize) -> Result<Vec<u8>, String> {
  validate(metadata, bytes, limit)?;
  let mut packet = Vec::with_capacity(HEADER + metadata.len() + bytes.len());
  packet.extend_from_slice(MAGIC);
  packet.extend_from_slice(&(metadata.len() as u32).to_le_bytes());
  packet.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
  packet.extend_from_slice(metadata);
  packet.extend_from_slice(bytes);
  Ok(packet)
}

/// Decode trusted broker storage; raw bytes are borrowed and never cloned.
pub(crate) fn decode(packet: &[u8]) -> Result<Option<MediaView<'_>>, String> {
  if !packet.starts_with(MAGIC) {
    return Ok(None);
  }
  if packet.len() < HEADER {
    return Err("truncated media header".into());
  }
  let metadata_len = u32::from_le_bytes(packet[8..12].try_into().unwrap()) as usize;
  let bytes_len = usize::try_from(u64::from_le_bytes(packet[12..20].try_into().unwrap()))
    .map_err(|_| "media length overflow")?;
  let split = HEADER
    .checked_add(metadata_len)
    .ok_or("media length overflow")?;
  if metadata_len == 0
    || metadata_len > METADATA_MAX
    || split.checked_add(bytes_len) != Some(packet.len())
  {
    return Err("invalid media packet length".into());
  }
  let metadata: Value =
    serde_json::from_slice(&packet[HEADER..split]).map_err(|_| "invalid stored media metadata")?;
  if !object_fields(&metadata, &["port", "payload"]) || !metadata["payload"].is_object() {
    return Err("invalid stored media metadata shape".into());
  }
  Ok(Some(MediaView {
    metadata,
    metadata_bytes: &packet[HEADER..split],
    bytes: &packet[split..],
  }))
}

/// Compatibility-only materialization: callers must reserve their JSON workspace first.
pub(crate) fn to_json(packet: &[u8]) -> Result<Option<Value>, String> {
  let Some(mut frame) = decode(packet)? else {
    return Ok(None);
  };
  frame.metadata["payload"]["data"] = base64::engine::general_purpose::STANDARD
    .encode(frame.bytes)
    .into();
  Ok(Some(frame.metadata["payload"].take()))
}

fn jpeg_dimensions(bytes: &[u8]) -> Option<(u64, u64)> {
  let mut at: usize = 2;
  while at.checked_add(4)? <= bytes.len() {
    if bytes[at] != 0xff {
      return None;
    }
    while bytes.get(at) == Some(&0xff) {
      at += 1;
    }
    let marker = *bytes.get(at)?;
    at += 1;
    if matches!(marker, 0xd9 | 0xda) {
      return None;
    }
    if matches!(marker, 0x01 | 0xd0..=0xd7) {
      continue;
    }
    let length = u16::from_be_bytes([*bytes.get(at)?, *bytes.get(at + 1)?]) as usize;
    if length < 2 || at.checked_add(length)? > bytes.len() {
      return None;
    }
    if matches!(marker,0xc0..=0xc3|0xc5..=0xc7|0xc9..=0xcb|0xcd..=0xcf) {
      if length < 7 {
        return None;
      }
      return Some((
        u16::from_be_bytes([bytes[at + 5], bytes[at + 6]]) as u64,
        u16::from_be_bytes([bytes[at + 3], bytes[at + 4]]) as u64,
      ));
    }
    at += length;
  }
  None
}

#[cfg(test)]
mod tests {
  use super::*;
  fn metadata() -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({"port":"frame","payload":{"sample":{"source_time_ns":1,"clock":"monotonic","sequence":1,"frame_id":"front"},"width_px":2,"height_px":1,"encoding":"rgb8"}})).unwrap()
  }
  #[test]
  fn abi_layout_matches_authored_c_header() {
    let pointer = std::mem::size_of::<*mut c_void>();
    assert_eq!(std::mem::size_of::<HostV3>(), 8 + 3 * pointer);
    assert_eq!(std::mem::size_of::<ApiV3>(), 8 + 7 * pointer);
    assert_eq!(std::mem::offset_of!(HostV3, context), 8);
    assert_eq!(std::mem::offset_of!(ApiV3, create), 8);
  }

  #[test]
  fn packet_round_trip_is_owned_and_raw_view_borrowed() {
    let mut raw = vec![1, 2, 3, 4, 5, 6];
    let packet = encode(&metadata(), &raw, 1024).unwrap();
    raw.fill(0);
    let view = decode(&packet).unwrap().unwrap();
    assert_eq!(view.bytes, &[1, 2, 3, 4, 5, 6]);
    assert_eq!(view.bytes.as_ptr(), packet[packet.len() - 6..].as_ptr());
    let legacy = to_json(&packet).unwrap().unwrap();
    assert_eq!(legacy["data"], "AQIDBAUG");
  }
  #[test]
  fn rejects_bounds_schema_dimensions_and_corrupt_headers() {
    assert!(encode(&metadata(), &[0; 6], 100).is_err());
    assert!(encode(&metadata(), &[0; 5], 1024).is_err());
    let mut value: Value = serde_json::from_slice(&metadata()).unwrap();
    value["payload"]["data"] = "".into();
    assert!(encode(&serde_json::to_vec(&value).unwrap(), &[0; 6], 1024).is_err());
    let mut packet = encode(&metadata(), &[0; 6], 1024).unwrap();
    packet[12..20].copy_from_slice(&u64::MAX.to_le_bytes());
    assert!(decode(&packet).is_err());
    assert!(decode(MAGIC).is_err());
    assert!(decode(b"{}").unwrap().is_none());
  }
  #[test]
  fn rejects_metadata_overflow_wrong_sample_and_invalid_jpeg() {
    assert!(encode(&vec![b' '; METADATA_MAX + 1], &[0; 6], usize::MAX).is_err());
    let mut value: Value = serde_json::from_slice(&metadata()).unwrap();
    value["payload"]["sample"]["sequence"] = (-1).into();
    assert!(encode(&serde_json::to_vec(&value).unwrap(), &[0; 6], 1024).is_err());
    value["payload"]["sample"]["sequence"] = 1.into();
    value["payload"]["sample"]["extra"] = true.into();
    assert!(encode(&serde_json::to_vec(&value).unwrap(), &[0; 6], 1024).is_err());
    value["payload"]["sample"]
      .as_object_mut()
      .unwrap()
      .remove("extra");
    value["payload"]["encoding"] = "jpeg".into();
    let jpeg = [
      0xff, 0xd8, 0xff, 0xc0, 0x00, 0x07, 0x08, 0x00, 0x01, 0x00, 0x02, 0xff, 0xd9,
    ];
    assert!(encode(&serde_json::to_vec(&value).unwrap(), &jpeg, 1024).is_ok());
    value["payload"]["width_px"] = 3.into();
    assert!(encode(&serde_json::to_vec(&value).unwrap(), &jpeg, 1024).is_err());
    value["payload"]["width_px"] = 2.into();
    assert!(encode(
      &serde_json::to_vec(&value).unwrap(),
      &[0xff, 0xd8, 0xff, 0xd9],
      1024
    )
    .is_err());
  }
}
