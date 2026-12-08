//! Ranks of work items (`SPEC-0352` v7 behaviours 94–96): a planning field that orders items by
//! hand. A rank is a string of base-36 digits read as a fraction, so another rank always fits
//! between two and reordering changes only the moved item (deviation D6).

use std::cmp::Ordering;

use super::Ticket;

/// The longest rank (behaviour 94).
pub const RANK_MAX: usize = 32;
const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
const BASE: u8 = 36;

/// Checks a rank: 1 to [`RANK_MAX`] characters of `0`–`9` and `a`–`z`, not ending in `0`.
pub fn check(rank: &str) -> Result<(), String> {
    if rank.is_empty() || rank.len() > RANK_MAX {
        return Err(format!("`rank` has 1 to {RANK_MAX} characters"));
    }
    if !rank
        .bytes()
        .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
    {
        return Err("`rank` holds only 0-9 and a-z".into());
    }
    if rank.ends_with('0') {
        return Err("`rank` does not end in 0".into());
    }
    Ok(())
}

fn digits(s: &str) -> Vec<u8> {
    s.bytes()
        .map(|b| {
            if b.is_ascii_digit() {
                b - b'0'
            } else {
                b - b'a' + 10
            }
        })
        .collect()
}

fn text(d: &[u8]) -> String {
    d.iter().map(|&x| DIGITS[x as usize] as char).collect()
}

/// Digits strictly between `a` and `b` (`b` absent: above every rank); `a < b`, neither ends in 0.
fn mid(a: &[u8], b: Option<&[u8]>) -> Vec<u8> {
    if let Some(b) = b {
        let mut n = 0;
        while n < b.len() && a.get(n).copied().unwrap_or(0) == b[n] {
            n += 1;
        }
        if n > 0 {
            let mut out = b[..n].to_vec();
            out.extend(mid(a.get(n..).unwrap_or(&[]), Some(&b[n..])));
            return out;
        }
    }
    let da = a.first().copied().unwrap_or(0);
    let db = b.map_or(BASE, |b| b[0]);
    if db - da > 1 {
        return vec![da.midpoint(db)];
    }
    match b {
        Some(b) if b.len() > 1 => vec![b[0]],
        _ => {
            let mut out = vec![da];
            out.extend(mid(a.get(1..).unwrap_or(&[]), None));
            out
        }
    }
}

/// A rank between `lo` (absent: below every rank) and `hi` (absent: above every rank), or `None`
/// when none of at most [`RANK_MAX`] characters fits or `lo` is not below `hi`.
pub fn between(lo: Option<&str>, hi: Option<&str>) -> Option<String> {
    if let (Some(l), Some(h)) = (lo, hi)
        && l >= h
    {
        return None;
    }
    let r = mid(&digits(lo.unwrap_or("")), hi.map(digits).as_deref());
    (r.len() <= RANK_MAX).then(|| text(&r))
}

/// `n` evenly spaced ranks in ascending order (behaviour 96).
pub fn spaced(n: usize) -> Vec<String> {
    let mut width = 1;
    while 36u128.pow(width) <= n as u128 + 1 {
        width += 1;
    }
    let span = 36u128.pow(width);
    (1..=n as u128)
        .map(|i| {
            let mut v = i * span / (n as u128 + 1);
            let mut d = vec![0u8; width as usize];
            for slot in d.iter_mut().rev() {
                *slot = (v % 36) as u8;
                v /= 36;
            }
            while d.last() == Some(&0) {
                d.pop();
            }
            text(&d)
        })
        .collect()
}

/// Rank order (behaviour 95): ranked items first by rank, then `Equal`, so a stable sort keeps
/// the previous order of the unranked ones and of equal ranks.
pub fn order(a: &Ticket, b: &Ticket) -> Ordering {
    match (&a.item.planning.rank, &b.item.planning.rank) {
        (Some(x), Some(y)) => x.as_bytes().cmp(y.as_bytes()),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

/// The ranks that put `moved` at `index` of `shown` (a column or list in its shown order, `moved`
/// left out when counting `index`), as `(id, rank)` of each item whose rank changes (behaviour
/// 96): the unranked items above the place get ranks first in their shown order; when no rank
/// fits between the neighbours, the ranked items get evenly spaced ones.
pub fn place(shown: &[&Ticket], moved: &Ticket, index: usize) -> Vec<(String, String)> {
    let mut list: Vec<&Ticket> = shown
        .iter()
        .copied()
        .filter(|t| t.item.id != moved.item.id)
        .collect();
    let p = index.min(list.len());
    list.insert(p, moved);
    let mut ranks: Vec<Option<String>> =
        list.iter().map(|t| t.item.planning.rank.clone()).collect();
    ranks[p] = None;
    let first_unranked = ranks[..p].iter().position(Option::is_none);
    let fresh = |ranks: &mut Vec<Option<String>>| -> bool {
        let from = first_unranked.unwrap_or(p);
        let mut lo = from.checked_sub(1).and_then(|i| ranks[i].clone());
        let hi = if first_unranked.is_some() {
            None
        } else {
            ranks.get(p + 1).cloned().flatten()
        };
        for slot in ranks.iter_mut().take(p + 1).skip(from) {
            let Some(r) = between(lo.as_deref(), hi.as_deref()) else {
                return false;
            };
            *slot = Some(r.clone());
            lo = Some(r);
        }
        true
    };
    if !fresh(&mut ranks) {
        // Re-rank every item that has or gets a rank, in the new order.
        let keep: Vec<usize> = (0..list.len())
            .filter(|&i| i <= p || ranks[i].is_some())
            .collect();
        for (i, r) in keep.iter().zip(spaced(keep.len())) {
            ranks[*i] = Some(r);
        }
    }
    list.iter()
        .zip(ranks)
        .filter_map(|(t, r)| {
            let r = r?;
            (t.item.planning.rank.as_deref() != Some(r.as_str())).then(|| (t.item.id.clone(), r))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rank_fits_between_any_two() {
        assert_eq!(between(None, None).as_deref(), Some("i"));
        let mut lo = None::<String>;
        let hi = Some("1".to_owned());
        for _ in 0..20 {
            let r = between(lo.as_deref(), hi.as_deref()).unwrap();
            check(&r).unwrap();
            assert!(lo.as_deref().is_none_or(|l| l < r.as_str()) && r.as_str() < "1");
            lo = Some(r);
        }
        for (a, b) in [("a", "b"), ("a", "a1"), ("az", "b"), ("zz", "zzz")] {
            let r = between(Some(a), Some(b)).unwrap();
            assert!(a < r.as_str() && r.as_str() < b, "{a} < {r} < {b}");
            check(&r).unwrap();
        }
        assert!(between(Some("b"), Some("a")).is_none());
        let s = spaced(100);
        assert!(s.windows(2).all(|w| w[0] < w[1]));
        s.iter().for_each(|r| check(r).unwrap());
        assert!(check("a0").is_err() && check("A").is_err() && check("").is_err());
    }
}
