//! LZ77 of `.img`, `.bnk` and `.spr` (0x406070):
//! ```text
//! 0iiiiiii                    literal
//! 1nnnnddd dddddddd (n > 0)   copy n + 2 from d + 1 back
//! 10000ddd dddddddd nnnnnnnn  copy n + 18 from d back; d = 0 ends (no n byte)
//! ```

use std::io;

use crate::bytes::bad;

/// Unpacks a stream that must come out as exactly `len` bytes.
pub fn unpack(src: &[u8], len: usize) -> io::Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut src = src.iter().copied();
    let mut next = || src.next().ok_or_else(|| bad("packed data ends early"));
    loop {
        let c = next()?;
        if c < 0x80 {
            out.push(c);
        } else {
            let d = (c as usize & 7) << 8 | next()? as usize;
            let (dist, count) = match (c >> 3 & 15) as usize {
                0 if d == 0 => break,
                0 => (d, next()? as usize + 18),
                n => (d + 1, n + 2),
            };
            let from = out.len().checked_sub(dist).ok_or_else(|| bad("packed copy from before the start"))?;
            // Overlaps when dist < count.
            for i in from..from + count {
                out.push(out[i]);
            }
        }
        if out.len() > len {
            return Err(bad(format!("unpacks to more than {len} bytes")));
        }
    }
    if out.len() != len {
        return Err(bad(format!("unpacks to {} bytes, not {len}", out.len())));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literals_and_both_copies() {
        // 1 2, short copy (3 from 2 back), long copy (18 from 1 back), end.
        let src = [1, 2, 0x88, 1, 0x80, 1, 0, 0x80, 0];
        let mut want = vec![1, 2, 1, 2, 1];
        want.extend([1; 18]);
        assert_eq!(unpack(&src, 23).unwrap(), want);
        assert!(unpack(&src, 22).is_err());
        assert!(unpack(&src, 24).is_err());
    }

    #[test]
    fn broken_streams_are_errors() {
        assert!(unpack(&[1, 2], 2).is_err());
        assert!(unpack(&[1, 0x88, 5, 0x80, 0], 4).is_err());
    }
}
