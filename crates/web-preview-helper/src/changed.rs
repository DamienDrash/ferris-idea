//! Which part of a picture changed (`SPEC-0396` behaviour 11).

/// A picture's rows of four bytes a pixel, without gaps.
pub struct Pixels {
    /// Pixels a row.
    pub width: usize,
    /// Rows.
    pub height: usize,
    /// `width * height * 4` bytes.
    pub bytes: Vec<u8>,
}

/// A part of a picture: left, top, width, height.
pub type Part = (usize, usize, usize, usize);

/// The smallest rectangle that holds every changed pixel; all of it when the size changed, `None` when nothing did.
pub fn part(old: Option<&Pixels>, new: &Pixels) -> Option<Part> {
    let all = (0, 0, new.width, new.height);
    let Some(old) = old.filter(|o| (o.width, o.height) == (new.width, new.height)) else {
        return Some(all);
    };
    let row = new.width * 4;
    let rows = || {
        old.bytes
            .chunks_exact(row)
            .zip(new.bytes.chunks_exact(row))
            .enumerate()
    };
    let top = rows().find(|(_, (a, b))| a != b)?.0;
    let (mut bottom, mut left, mut right) = (top, new.width, 0);
    for (y, (a, b)) in rows().skip(top).filter(|(_, (a, b))| a != b) {
        bottom = y;
        let mut pixels = a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0);
        if let Some(x) = pixels.position(|(a, b)| a != b) {
            left = left.min(x);
        }
        let mut pixels = a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0);
        if let Some(x) = pixels.rposition(|(a, b)| a != b) {
            right = right.max(x);
        }
    }
    Some((left, top, right + 1 - left, bottom + 1 - top))
}

/// The bytes of one part.
pub fn cut(of: &Pixels, (x, y, w, h): Part) -> Vec<u8> {
    let row = of.width * 4;
    of.bytes
        .chunks_exact(row)
        .skip(y)
        .take(h)
        .flat_map(|r| &r[x * 4..(x + w) * 4])
        .copied()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_part_holds_every_change_and_no_more() {
        let blank = |w, h| Pixels {
            width: w,
            height: h,
            bytes: vec![0; w * h * 4],
        };
        let (old, mut new) = (blank(5, 4), blank(5, 4));
        assert_eq!(part(None, &new), Some((0, 0, 5, 4)));
        assert_eq!(part(Some(&old), &new), None);
        assert_eq!(part(Some(&blank(4, 5)), &new), Some((0, 0, 5, 4)));
        new.bytes[(5 + 3) * 4 + 1] = 9; // row 1, column 3
        new.bytes[(3 * 5 + 1) * 4] = 7; // row 3, column 1
        assert_eq!(part(Some(&old), &new), Some((1, 1, 3, 3)));
        let bytes = cut(&new, (1, 1, 3, 3));
        assert_eq!(bytes.len(), 3 * 3 * 4);
        assert_eq!((bytes[2 * 4 + 1], bytes[2 * 3 * 4]), (9, 7));
    }
}
