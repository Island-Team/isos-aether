//! Bounded media validation without loading provider libraries.
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::Value;

pub(super) fn decode(value: &Value) -> Result<Vec<u8>, String> {
  STANDARD
    .decode(value.as_str().ok_or("missing media bytes")?)
    .map_err(|_| "invalid base64 media".into())
}
pub(super) fn jpeg(value: &Value) -> Result<(u64, u64), String> {
  let bytes = decode(value)?;
  if !bytes.starts_with(&[0xff, 0xd8]) || !bytes.ends_with(&[0xff, 0xd9]) {
    return Err("invalid JPEG markers".into());
  }
  let mut decoder = jpeg_decoder::Decoder::new(std::io::Cursor::new(&bytes));
  decoder.set_max_decoding_buffer_size(super::MAX_PAYLOAD_BYTES);
  decoder.read_info().map_err(|_| "invalid JPEG metadata")?;
  let info = decoder.info().ok_or("missing JPEG metadata")?;
  let width = info.width as usize;
  let height = info.height as usize;
  let decoded_bytes = width
    .checked_mul(height)
    .and_then(|pixels| pixels.checked_mul(info.pixel_format.pixel_bytes()))
    .ok_or("JPEG dimensions exceed bound")?;
  if width == 0
    || height == 0
    || width > 8192
    || height > 8192
    || decoded_bytes > super::MAX_PAYLOAD_BYTES
  {
    return Err("JPEG dimensions exceed bound".into());
  }
  let pixels = decoder.decode().map_err(|_| "invalid JPEG image")?;
  if pixels.len() != decoded_bytes {
    return Err("invalid JPEG decoded pixels".into());
  }
  Ok((width as u64, height as u64))
}
pub(super) fn wav(value: &Value, fixed_vad: bool) -> Result<(), String> {
  let bytes = decode(value)?;
  if bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
    return Err("invalid WAV container".into());
  }
  let u32_at = |at: usize| {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("checked WAV slice")) as usize
  };
  if u32_at(4).checked_add(8) != Some(bytes.len()) {
    return Err("invalid WAV length".into());
  }
  let mut at = 12;
  let mut format = false;
  let mut data = false;
  let mut alignment = None;
  while at + 8 <= bytes.len() {
    let length = u32_at(at + 4);
    let start = at + 8;
    let end = start
      .checked_add(length)
      .filter(|end| *end <= bytes.len())
      .ok_or("invalid WAV chunk")?;
    if &bytes[at..at + 4] == b"fmt " {
      if format || length < 16 {
        return Err("invalid WAV format".into());
      }
      let u16_at =
        |offset: usize| u16::from_le_bytes([bytes[start + offset], bytes[start + offset + 1]]);
      let code = u16_at(0);
      let channels = u16_at(2);
      let rate = u32_at(start + 4);
      let align = u16_at(12);
      let bits = u16_at(14);
      if code != 1
        || channels == 0
        || rate == 0
        || !matches!(bits, 8 | 16 | 24 | 32)
        || Some(align) != channels.checked_mul(bits / 8)
        || u32_at(start + 8) != rate * align as usize
      {
        return Err("unsupported WAV PCM format".into());
      }
      if fixed_vad && (channels != 1 || rate != 16000 || bits != 16) {
        return Err("VAD requires mono 16 kHz 16-bit PCM WAV".into());
      }
      format = true;
      alignment = Some(align as usize);
    } else if &bytes[at..at + 4] == b"data" {
      if data || length == 0 || alignment.is_none_or(|align| length % align != 0) {
        return Err("invalid WAV audio data".into());
      }
      data = true;
    }
    at = end + (length % 2);
  }
  if !format || !data || at != bytes.len() {
    return Err("incomplete WAV audio".into());
  }
  Ok(())
}
