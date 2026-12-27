//! The program's icon as a compiled Windows resource (`.res`), for `build.rs`. The format is short
//! enough to write here, so the icon needs neither a resource compiler nor another crate.

/// The number of the icon group. GPUI gives its windows icon 1, and Explorer shows the first group.
const GROUP: u16 = 1;
const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;

/// The `.res` file that holds the pictures of `ico`, or `None` when `ico` is not a whole icon file.
pub fn from_ico(ico: &[u8]) -> Option<Vec<u8>> {
    let head = ico.get(..6)?;
    let count = u16::from_le_bytes([head[4], head[5]]);
    if head[..4] != [0, 0, 1, 0] || count == 0 {
        return None;
    }
    // Every .res file starts with an empty resource.
    let mut res = resource(0, 0, &[]);
    let mut group = head.to_vec();
    for id in 1..=count {
        let at = 6 + 16 * (usize::from(id) - 1);
        let entry = ico.get(at..at + 16)?;
        let number = |i: usize| {
            let bytes = [entry[i], entry[i + 1], entry[i + 2], entry[i + 3]];
            usize::try_from(u32::from_le_bytes(bytes)).ok()
        };
        let (size, start) = (number(8)?, number(12)?);
        let picture = ico.get(start..start.checked_add(size)?)?;
        res.extend(resource(RT_ICON, id, picture));
        // The group names a picture by its number where the file has its place.
        group.extend(&entry[..12]);
        group.extend(id.to_le_bytes());
    }
    res.extend(resource(RT_GROUP_ICON, GROUP, &group));
    Some(res)
}

/// One resource: its header of 32 bytes, then `data` filled up to a multiple of four.
fn resource(kind: u16, name: u16, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(32 + data.len() + 3);
    out.extend(u32::try_from(data.len()).unwrap_or(0).to_le_bytes());
    out.extend(32u32.to_le_bytes());
    for number in [0xffff, kind, 0xffff, name] {
        out.extend(u16::to_le_bytes(number));
    }
    // Data version, memory flags, language (neutral), version, characteristics.
    out.extend([0; 16]);
    out.extend(data);
    out.resize(out.len().next_multiple_of(4), 0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const ICO: &[u8] = include_bytes!("../../packaging/icons/windows/ferris-idea.ico");

    /// Reads the resources back: (type, number, data).
    fn read(res: &[u8]) -> Vec<(u16, u16, Vec<u8>)> {
        let mut found = Vec::new();
        let mut at = 0;
        while at < res.len() {
            let size = u32::from_le_bytes(res[at..at + 4].try_into().unwrap()) as usize;
            let number = |i: usize| u16::from_le_bytes([res[at + i], res[at + i + 1]]);
            assert_eq!((number(8), number(12)), (0xffff, 0xffff));
            let data = res[at + 32..at + 32 + size].to_vec();
            found.push((number(10), number(14), data));
            at = (at + 32 + size).next_multiple_of(4);
        }
        assert_eq!(at, res.len());
        found
    }

    #[test]
    fn every_picture_of_the_icon_is_in_the_resource_and_in_its_group() {
        let found = read(&from_ico(ICO).unwrap());
        assert_eq!(found[0], (0, 0, Vec::new()));
        let (group, pictures) = found[1..].split_last().unwrap();
        assert_eq!((group.0, group.1), (RT_GROUP_ICON, GROUP));
        assert_eq!(usize::from(ICO[4]), pictures.len());
        assert_eq!(group.2.len(), 6 + 14 * pictures.len());
        for (i, (kind, number, data)) in pictures.iter().enumerate() {
            assert_eq!((*kind, usize::from(*number)), (RT_ICON, i + 1));
            let row = &group.2[6 + 14 * i..][..14];
            let size = u32::from_le_bytes(row[8..12].try_into().unwrap()) as usize;
            assert_eq!((size, row[12]), (data.len(), i as u8 + 1));
            assert!(data.starts_with(b"\x89PNG"), "picture {i}");
        }
    }

    #[test]
    fn a_file_that_is_no_whole_icon_gives_nothing() {
        assert_eq!(from_ico(b""), None);
        assert_eq!(from_ico(b"\x89PNG\r\n\x1a\n"), None);
        assert_eq!(from_ico(&ICO[..ICO.len() - 1]), None);
    }
}
