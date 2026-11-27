//! Minimal MJPEG framing: split a byte stream of concatenated JPEGs.
//!
//! `libcamera-vid --codec mjpeg -o -` emits exactly this: back-to-back JPEG
//! images with no framing. A naive search for the next `FFD9` is wrong because
//! EXIF thumbnails embed a complete JPEG inside APP1, so the marker walk below
//! follows segment lengths instead.

/// Result of parsing one image at the start of `buf`.
pub enum Frame {
    /// A complete JPEG of `len` bytes starting at 0.
    Complete(usize),
    /// Not enough bytes yet to decide; caller should read more.
    Incomplete,
    /// The bytes do not start with JPEG SOI; caller should resynchronise.
    NotJpeg,
}

pub fn split(buf: &[u8]) -> Frame {
    if buf.len() < 2 {
        return Frame::Incomplete;
    }
    if buf[0] != 0xFF || buf[1] != 0xD8 {
        return Frame::NotJpeg;
    }
    let mut pos = 2usize;
    let mut in_scan = false;

    loop {
        if pos >= buf.len() {
            return Frame::Incomplete;
        }

        if in_scan {
            // Entropy-coded data: skip stuffed bytes and restart markers until a
            // real marker appears.
            while pos + 1 < buf.len() {
                if buf[pos] == 0xFF {
                    let next = buf[pos + 1];
                    if next == 0x00 || (0xD0..=0xD7).contains(&next) {
                        pos += 2;
                        continue;
                    }
                    break; // a structural marker ends the scan
                }
                pos += 1;
            }
            if pos + 1 >= buf.len() {
                return Frame::Incomplete;
            }
            in_scan = false;
        }

        if buf[pos] != 0xFF {
            // Corrupt: resynchronise by scanning forward.
            return Frame::NotJpeg;
        }
        // Skip fill bytes.
        while pos < buf.len() && buf[pos] == 0xFF {
            pos += 1;
        }
        if pos >= buf.len() {
            return Frame::Incomplete;
        }
        let marker = buf[pos];
        pos += 1;

        match marker {
            0xD9 => return Frame::Complete(pos), // EOI
            0xD8 => return Frame::NotJpeg,       // nested SOI at top level
            0x01 | 0xD0..=0xD7 => continue,      // standalone, no payload
            _ => {}
        }

        if pos + 2 > buf.len() {
            return Frame::Incomplete;
        }
        let len = u16::from_be_bytes([buf[pos], buf[pos + 1]]) as usize;
        if len < 2 {
            return Frame::NotJpeg;
        }
        pos += len;
        if pos > buf.len() {
            return Frame::Incomplete;
        }
        if marker == 0xDA {
            in_scan = true; // start of scan: entropy data follows
        }
    }
}

/// Drop bytes until the next SOI. Returns the number of bytes skipped.
pub fn resync(buf: &[u8]) -> usize {
    buf.windows(2)
        .position(|w| w == [0xFF, 0xD8])
        .unwrap_or(buf.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_two_concatenated_jpegs() {
        let a = std::fs::read("samples/obama_a.jpg").unwrap();
        let b = std::fs::read("samples/obama_b.jpg").unwrap();
        let mut stream = a.clone();
        stream.extend_from_slice(&b);

        match split(&stream) {
            Frame::Complete(n) => {
                assert_eq!(n, a.len(), "first frame length");
                match split(&stream[n..]) {
                    Frame::Complete(m) => assert_eq!(m, b.len(), "second frame length"),
                    _ => panic!("second frame not parsed"),
                }
            }
            _ => panic!("first frame not parsed"),
        }
    }

    #[test]
    fn incomplete_input_is_reported() {
        let a = std::fs::read("samples/obama_a.jpg").unwrap();
        assert!(matches!(split(&a[..100]), Frame::Incomplete));
        assert!(matches!(split(&[0, 1, 2, 3]), Frame::NotJpeg));
    }

    #[test]
    fn resync_finds_soi() {
        let a = std::fs::read("samples/obama_a.jpg").unwrap();
        let junk = [0x00u8, 0x11, 0x22];
        let mut buf = junk.to_vec();
        buf.extend_from_slice(&a);
        let skip = resync(&buf);
        assert_eq!(skip, junk.len());
        assert!(matches!(split(&buf[skip..]), Frame::Complete(_)));
    }
}
