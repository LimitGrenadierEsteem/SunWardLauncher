//! Incremental reader for the runtime's append-only frames.csv.
use super::{append_frames, Frame, HEADER};
use std::{fs::File, io::{self, Read, Seek, SeekFrom}, path::{Path, PathBuf}, time::SystemTime};

#[derive(Default)]
pub struct FrameCache {
    path: Option<PathBuf>,
    created: Option<SystemTime>,
    modified: Option<SystemTime>,
    length: u64,
    offset: u64,
    boundary: Vec<u8>,
    frames: Vec<Frame>,
}
impl FrameCache {
    pub fn clear(&mut self) { *self = Self::default(); }
    pub fn refresh(&mut self, path: &Path) -> io::Result<&[Frame]> {
        let mut file = File::open(path)?;
        let metadata = file.metadata()?;
        let length = metadata.len();
        let created = metadata.created().ok();
        let modified = metadata.modified().ok();
        let mut restart = self.path.as_deref() != Some(path) || self.created != created
            || length < self.length || (length == self.length && self.modified != modified);
        // Verify the previous append boundary. Final reports still read the entire file.
        if !restart && !self.boundary.is_empty() {
            file.seek(SeekFrom::Start(self.offset - self.boundary.len() as u64))?;
            let mut probe = [0u8; 64];
            let probe = &mut probe[..self.boundary.len()];
            file.read_exact(probe)?;
            restart = probe != self.boundary.as_slice();
        }
        if restart {
            self.clear();
            self.path = Some(path.to_path_buf());
            self.created = created;
        }
        if self.offset > 0 && length == self.length && self.modified == modified {
            return Ok(&self.frames);
        }
        file.seek(SeekFrom::Start(self.offset))?;
        let mut bytes = Vec::new();
        (&mut file).take(length - self.offset).read_to_end(&mut bytes)?;
        if bytes.len() as u64 != length - self.offset {
            self.clear();
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "Frame log changed during read"));
        }
        let Some(last) = bytes.iter().rposition(|b| *b == b'\n') else {
            if self.offset == 0 {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "Waiting for complete frame log header"));
            }
            self.length = length;
            self.modified = modified;
            return Ok(&self.frames);
        };
        let complete = std::str::from_utf8(&bytes[..=last])
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let mut lines = complete.lines();
        if self.offset == 0 && lines.next() != Some(HEADER) {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "Unsupported runtime frame log schema"));
        }
        append_frames(&mut self.frames, lines);
        let end = last + 1;
        if end >= 64 {
            self.boundary.clear();
            self.boundary.extend_from_slice(&bytes[end-64..end]);
        } else {
            let excess = (self.boundary.len() + end).saturating_sub(64);
            self.boundary.drain(..excess);
            self.boundary.extend_from_slice(&bytes[..end]);
        }
        self.offset += end as u64;
        self.length = length;
        self.modified = modified;
        Ok(&self.frames)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, io::Write};
    #[test]
    fn incremental_rows_match_full_reader_and_reset_after_truncation() {
        let path = std::env::temp_dir().join(format!("sunward-frame-cache-{}-{}.csv",
            std::process::id(), SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_nanos()));
        fs::write(&path, format!("{HEADER}\n1,,0,,,100,0,,\n2,,20,,")).unwrap();
        let mut cache = FrameCache::default();
        assert_eq!(cache.refresh(&path).unwrap().len(), 1);
        assert_eq!(cache.refresh(&path).unwrap().len(), 1);
        let mut f = fs::OpenOptions::new().append(true).open(&path).unwrap();
        writeln!(f, "20,100,0,,\n2,,30,,10,100,0,,\n3,,40,,20,100,0,,").unwrap();
        drop(f);
        let full = super::super::read_frames(&path).unwrap();
        let incremental = cache.refresh(&path).unwrap();
        assert_eq!(incremental.len(), 3);
        for (a,b) in incremental.iter().zip(full.iter()) {
            assert_eq!((a.id,a.wall_ms,a.frame_ms,a.draws),(b.id,b.wall_ms,b.frame_ms,b.draws));
        }
        fs::write(&path, format!("{HEADER}\n7,,0,,,100,0,,\n")).unwrap();
        assert_eq!(cache.refresh(&path).unwrap()[0].id,7);
        assert_eq!(cache.refresh(&path).unwrap().len(),1);
        fs::remove_file(path).unwrap();
    }
}
