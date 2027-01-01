//! Read display dimensions from MP4 track headers without decoding video.
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

fn boxes(file: &mut std::fs::File, mut at: u64, end: u64) -> Option<Vec<([u8; 4], u64, u64)>> {
    let mut result = Vec::new();
    while at.checked_add(8)? <= end && result.len() < 4096 {
        file.seek(SeekFrom::Start(at)).ok()?;
        let mut header = [0; 8];
        file.read_exact(&mut header).ok()?;
        let size = u32::from_be_bytes(header[..4].try_into().ok()?);
        let kind = header[4..].try_into().ok()?;
        let (size, header_size) = match size {
            0 => (end - at, 8),
            1 => {
                let mut extended = [0; 8];
                file.read_exact(&mut extended).ok()?;
                (u64::from_be_bytes(extended), 16)
            }
            n => (u64::from(n), 8),
        };
        let next = at.checked_add(size)?;
        if size < header_size || next > end {
            return None;
        }
        result.push((kind, at + header_size, next));
        at = next;
    }
    Some(result)
}

pub fn dimensions(path: &Path) -> Option<(u32, u32)> {
    let mut file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let moov = boxes(&mut file, 0, len)?
        .into_iter()
        .find(|b| b.0 == *b"moov")?;
    for (_, start, end) in boxes(&mut file, moov.1, moov.2)?
        .into_iter()
        .filter(|b| b.0 == *b"trak")
    {
        let Some(track) = boxes(&mut file, start, end) else {
            continue;
        };
        let Some((_, start, end)) = track.into_iter().find(|b| b.0 == *b"tkhd") else {
            continue;
        };
        if end.saturating_sub(start) < 8 {
            continue;
        }
        file.seek(SeekFrom::Start(end - 8)).ok()?;
        let mut size = [0; 8];
        file.read_exact(&mut size).ok()?;
        let w = u32::from_be_bytes(size[..4].try_into().ok()?) >> 16;
        let h = u32::from_be_bytes(size[4..].try_into().ok()?) >> 16;
        if w > 0 && h > 0 && w <= 32768 && h <= 32768 {
            return Some((w, h));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_track_dimensions_and_rejects_invalid_boxes() {
        fn atom(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
            let mut out = ((data.len() + 8) as u32).to_be_bytes().to_vec();
            out.extend_from_slice(kind);
            out.extend_from_slice(data);
            out
        }
        let mut header = vec![0; 76];
        header.extend_from_slice(&(1280u32 << 16).to_be_bytes());
        header.extend_from_slice(&(720u32 << 16).to_be_bytes());
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(
            file.path(),
            atom(b"moov", &atom(b"trak", &atom(b"tkhd", &header))),
        )
        .unwrap();
        assert_eq!(dimensions(file.path()), Some((1280, 720)));
        std::fs::write(file.path(), [0, 0, 0, 4, b'm', b'o', b'o', b'v']).unwrap();
        assert_eq!(dimensions(file.path()), None);
    }
}
