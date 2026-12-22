//! What a contained build left, on its way into the engine (`SPEC-0387` v5.3 behaviour 36b). A build
//! step runs beside the builder and can change its result, so nothing of it is passed on as it is:
//! every entry is checked and written anew, and the list that makes them an image is the server's own
//! and comes last. An engine that never gets the list has no image.

use std::io::{Read, Write};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::context::header;

/// Largest configuration and list of layers read.
const TEXT_LIMIT: u64 = 8 << 20;
/// The list of an image archive.
const LIST: &str = "manifest.json";

/// Why a result did not reach the engine.
#[derive(Debug)]
pub(super) enum Broken {
    /// It is not what the builder writes.
    Wrong(String),
    /// The engine takes no more; its answer says why.
    Engine(std::io::Error),
}

fn wrong<T>(what: impl Into<String>) -> Result<T, Broken> {
    Err(Broken::Wrong(what.into()))
}

fn early(e: std::io::Error) -> Broken {
    Broken::Wrong(format!("it ends early: {e}"))
}

fn is_digest(hex: &str) -> bool {
    hex.len() == 64 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn hex(hash: Sha256) -> String {
    let bytes = hash.finalize();
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Kind, name and size of the next entry; `None` at the archive's end.
fn next(from: &mut impl Read) -> Result<Option<(u8, String, u64)>, Broken> {
    let mut head = [0u8; 512];
    from.read_exact(&mut head).map_err(early)?;
    if head.iter().all(|b| *b == 0) {
        return Ok(None);
    }
    let text = |at: std::ops::Range<usize>| {
        let field = head[at].split(|b| *b == 0).next().unwrap_or_default();
        String::from_utf8_lossy(field).into_owned()
    };
    let (name, size) = (text(0..100), text(124..136));
    let Ok(size) = u64::from_str_radix(size.trim(), 8) else {
        return wrong(format!("the size of {name:?} cannot be read"));
    };
    // A name in two parts is none of the builder's.
    let name = match text(345..500) {
        prefix if prefix.is_empty() => name,
        prefix => format!("{prefix}/{name}"),
    };
    Ok(Some((head[156], name, size)))
}

fn skip(from: &mut impl Read, bytes: u64) -> Result<(), Broken> {
    match std::io::copy(&mut from.take(bytes), &mut std::io::sink()) {
        Ok(n) if n == bytes => Ok(()),
        Ok(_) => wrong("it ends early"),
        Err(e) => Err(early(e)),
    }
}

/// The size of the one file the engine's archive answer holds, read up to its first byte. A build
/// step may have put a link or a folder in its place.
pub(super) fn the_file(from: &mut impl Read) -> Result<u64, Broken> {
    loop {
        let Some((kind, _, size)) = next(from)? else {
            return wrong("it is empty");
        };
        match kind {
            b'0' | 0 => return Ok(size),
            // The engine describes a file further in an entry of its own before it.
            b'x' | b'g' if size <= TEXT_LIMIT => skip(from, size.next_multiple_of(512))?,
            _ => return wrong("it is a link or a folder, not a file"),
        }
    }
}

fn read_text(from: &mut impl Read, name: &str, size: u64) -> Result<Vec<u8>, Broken> {
    if size > TEXT_LIMIT {
        return wrong(format!("{name} is larger than {} MiB", TEXT_LIMIT >> 20));
    }
    let mut data = Vec::new();
    from.take(size).read_to_end(&mut data).map_err(early)?;
    skip(from, size.next_multiple_of(512) - data.len() as u64)?;
    Ok(data)
}

fn write_head(to: &mut impl Write, name: &str, size: u64) -> Result<(), Broken> {
    let mut head = Vec::new();
    header(&mut head, name, b'0', 0o644, size, "").map_err(|e| Broken::Wrong(e.to_string()))?;
    to.write_all(&head).map_err(Broken::Engine)
}

fn write_text(to: &mut impl Write, name: &str, data: &[u8]) -> Result<(), Broken> {
    write_head(to, name, data.len() as u64)?;
    let rest = vec![0u8; data.len().next_multiple_of(512) - data.len()];
    to.write_all(data)
        .and_then(|()| to.write_all(&rest))
        .map_err(Broken::Engine)
}

/// Passes a layer on and answers its digest.
fn pass_layer(from: &mut impl Read, to: &mut impl Write, size: u64) -> Result<String, Broken> {
    let mut hash = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    let mut left = size;
    while left > 0 {
        let want = usize::try_from(left).unwrap_or(buf.len()).min(buf.len());
        from.read_exact(&mut buf[..want]).map_err(early)?;
        hash.update(&buf[..want]);
        to.write_all(&buf[..want]).map_err(Broken::Engine)?;
        left -= want as u64;
    }
    let rest = size.next_multiple_of(512) - size;
    skip(from, rest)?;
    to.write_all(&vec![0u8; usize::try_from(rest).unwrap_or(0)])
        .map_err(Broken::Engine)?;
    Ok(hex(hash))
}

/// The digests of the unpacked layers a configuration names.
fn unpacked(config: &[u8]) -> Option<Vec<String>> {
    let v: Value = serde_json::from_slice(config).ok()?;
    let ids: Vec<String> = serde_json::from_value(v["rootfs"]["diff_ids"].clone()).ok()?;
    let whole = |d: &String| d.strip_prefix("sha256:").is_some_and(is_digest);
    ids.iter().all(whole).then_some(ids)
}

/// Checks the image archive `from` and writes it to `to` as the one image `name`: a configuration and
/// the layers its list names, each by its own digest. Answers the digests of the unpacked layers, which
/// the engine must show for the image. After an error the archive has no list.
pub(super) fn rewrite(
    from: &mut impl Read,
    to: &mut impl Write,
    name: &str,
) -> Result<Vec<String>, Broken> {
    let mut config: Option<(String, Vec<String>)> = None;
    let mut layers: Vec<String> = Vec::new();
    loop {
        let Some((kind, entry, size)) = next(from)? else {
            return wrong("it has no list of its layers");
        };
        if !matches!(kind, b'0' | 0) {
            return wrong(format!("{entry:?} is not a file"));
        }
        if let Some(digest) = entry.strip_prefix("sha256:").filter(|d| is_digest(d)) {
            if config.is_some() {
                return wrong("it has more than one configuration");
            }
            let data = read_text(from, "its configuration", size)?;
            let mut hash = Sha256::new();
            hash.update(&data);
            if hex(hash) != digest {
                return wrong("its configuration was changed: it does not match its digest");
            }
            let Some(ids) = unpacked(&data) else {
                return wrong("its configuration names no layers");
            };
            write_text(to, &entry, &data)?;
            config = Some((entry, ids));
        } else if let Some(digest) = entry.strip_suffix(".tar.gz").filter(|d| is_digest(d)) {
            if layers.contains(&entry) {
                return wrong(format!("it has {entry} twice"));
            }
            write_head(to, &entry, size)?;
            if pass_layer(from, to, size)? != digest {
                return wrong(format!(
                    "layer {entry} was changed: it does not match its digest"
                ));
            }
            layers.push(entry);
        } else if entry == LIST {
            let data = read_text(from, LIST, size)?;
            let Some((config, ids)) = config else {
                return wrong("it has no configuration");
            };
            let list = listed(&data, &config, &layers, ids.len())?;
            if next(from)?.is_some() {
                return wrong("something follows its list");
            }
            let own = json!([{"Config": config, "RepoTags": [name], "Layers": list}]);
            write_text(to, LIST, own.to_string().as_bytes())?;
            to.write_all(&[0u8; 1024]).map_err(Broken::Engine)?;
            return Ok(ids);
        } else {
            return wrong(format!("the builder writes no {entry:?}"));
        }
    }
}

/// The layers the result's own list names, in its order: exactly those that were there.
fn listed(
    data: &[u8],
    config: &str,
    layers: &[String],
    unpacked: usize,
) -> Result<Vec<String>, Broken> {
    let list: Value = serde_json::from_slice(data).unwrap_or_default();
    let one = list.as_array().filter(|l| l.len() == 1).map(|l| &l[0]);
    let Some(one) = one.filter(|o| o["Config"] == config) else {
        return wrong("its list does not name one image with its configuration");
    };
    let named: Vec<String> = serde_json::from_value(one["Layers"].clone()).unwrap_or_default();
    if let Some(l) = named.iter().find(|l| !layers.contains(l)) {
        return wrong(format!("its list names {l:?}, which is not there"));
    }
    if let Some(l) = layers.iter().find(|l| !named.contains(l)) {
        return wrong(format!("its list does not name {l}"));
    }
    if named.len() != unpacked {
        return wrong("its configuration names another number of layers than its list");
    }
    Ok(named)
}
