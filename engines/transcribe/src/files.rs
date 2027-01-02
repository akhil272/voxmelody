//! Model files are stored as they are downloaded, gzipped.

use std::io::Read;
use std::path::Path;

use flate2::read::GzDecoder;

use crate::protocol::Code;

/// Far above any model file, so a damaged one never fills the memory.
const MAX_BYTES: u64 = 512 * 1024 * 1024;
const GZIP: [u8; 2] = [0x1f, 0x8b];

/// A model file's contents, unpacked when it is gzipped.
pub fn read(path: &Path) -> Result<Vec<u8>, Code> {
  let data = std::fs::read(path).map_err(|_| Code::Model)?;
  if !data.starts_with(&GZIP) {
    return Ok(data);
  }
  let mut unpacked = Vec::with_capacity(data.len() * 2);
  GzDecoder::new(data.as_slice()).take(MAX_BYTES).read_to_end(&mut unpacked).map_err(|_| Code::Model)?;
  Ok(unpacked)
}

#[cfg(test)]
mod tests {
  use std::io::Write;

  use super::*;

  #[test]
  fn unpacks_and_refuses_damage() {
    let dir = std::env::temp_dir().join(format!("voxmelody-files-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("model.gz");
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(b"weights").unwrap();
    let mut packed = encoder.finish().unwrap();
    std::fs::write(&path, &packed).unwrap();
    assert_eq!(read(&path).unwrap(), b"weights");
    packed.truncate(packed.len() / 2);
    std::fs::write(&path, &packed).unwrap();
    assert_eq!(read(&path), Err(Code::Model));
    std::fs::write(&path, b"plain").unwrap();
    assert_eq!(read(&path).unwrap(), b"plain");
    assert_eq!(read(&dir.join("gone")), Err(Code::Model));
    std::fs::remove_dir_all(dir).unwrap();
  }
}
