//! The picture of a page, put together from the parts the helper sends (`SPEC-0396` behaviour 11). The sizes are
//! foreign input: a part that does not fit is refused, and with it the helper.

use crate::wire::MAX_BODY;

/// A page's picture: rows of blue, green, red, alpha, without gaps.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Picture {
    /// Pixels a row.
    pub width: u32,
    /// Rows.
    pub height: u32,
    /// `width * height * 4` bytes.
    pub bytes: Vec<u8>,
}

impl Picture {
    /// Puts `body` at `at`; `false` when the numbers do not belong together.
    pub fn put(&mut self, full: (u32, u32), at: (u32, u32), size: (u32, u32), body: &[u8]) -> bool {
        let bytes =
            |(w, h): (u32, u32)| u64::from(w).saturating_mul(u64::from(h)).saturating_mul(4);
        let fits = |at: u32, size: u32, full: u32| at.checked_add(size).is_some_and(|e| e <= full);
        if bytes(full) == 0
            || bytes(full) > u64::from(MAX_BODY)
            || bytes(size) == 0
            || bytes(size) != body.len() as u64
            || !fits(at.0, size.0, full.0)
            || !fits(at.1, size.1, full.1)
        {
            return false;
        }
        if (self.width, self.height) != full {
            if size != full {
                return false;
            }
            (self.width, self.height) = full;
            self.bytes = body.to_vec();
            return true;
        }
        let row = size.0 as usize * 4;
        for (y, line) in body.chunks_exact(row).enumerate() {
            let start = ((at.1 as usize + y) * full.0 as usize + at.0 as usize) * 4;
            self.bytes[start..start + row].copy_from_slice(line);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_are_put_in_place_and_wrong_ones_refused() {
        let mut p = Picture::default();
        assert!(!p.put((3, 2), (0, 0), (1, 1), &[1; 4]), "a part of nothing");
        assert!(p.put((3, 2), (0, 0), (3, 2), &[0; 24]));
        assert!(p.put((3, 2), (1, 1), (2, 1), &[7; 8]));
        assert_eq!(p.bytes[..16], [0; 16]);
        assert_eq!(p.bytes[16..], [7; 8]);
        let before = p.clone();
        for (full, at, size, len) in [
            ((3, 2), (2, 0), (2, 1), 8),
            ((3, 2), (0, 2), (1, 1), 4),
            ((3, 2), (u32::MAX, 0), (2, 1), 8),
            ((3, 2), (0, 0), (1, 1), 5),
            ((3, 2), (0, 0), (0, 0), 0),
            ((0, 0), (0, 0), (0, 0), 0),
            ((4, 2), (0, 0), (1, 1), 4),
            ((u32::MAX, u32::MAX), (0, 0), (1, 1), 4),
        ] {
            assert!(!p.put(full, at, size, &vec![1; len]), "{full:?} {at:?}");
        }
        assert_eq!(p, before);
    }
}
