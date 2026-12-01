//! TLS switched on inside a database protocol for connector plugins (`SPEC-0314` v3 behaviour
//! 11): the host sends the protocol's request for TLS itself, reads the server's answer and only
//! then makes the TLS. A plugin never writes a byte to the connection before its TLS, so nothing it
//! sends — a password above all — can travel in plain text.

use std::io::{self, Read, Write};
use std::net::TcpStream;

use serde::{Deserialize, Serialize};

/// A protocol whose own request for TLS the host makes (`tls_upgrade` in the manifest).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TlsUpgrade {
    /// PostgreSQL's SSLRequest; code 1.
    Postgresql,
    /// MySQL's SSLRequest after the server's greeting; code 2.
    Mysql,
    /// SQL Server's TDS 7 PRELOGIN with the handshake inside PRELOGIN packets; code 3.
    Tds,
}

impl TlsUpgrade {
    /// The protocol of `net_connect_starttls`'s code.
    pub fn from_code(code: i32) -> Option<Self> {
        match code {
            1 => Some(Self::Postgresql),
            2 => Some(Self::Mysql),
            3 => Some(Self::Tds),
            _ => None,
        }
    }

    /// Its name for people.
    pub fn label(self) -> &'static str {
        match self {
            Self::Postgresql => "PostgreSQL",
            Self::Mysql => "MySQL",
            Self::Tds => "SQL Server (TDS)",
        }
    }
}

/// The protocols of `upgrades` for people: "PostgreSQL or MySQL".
pub fn upgrade_labels(upgrades: &[TlsUpgrade]) -> String {
    upgrades
        .iter()
        .map(|u| u.label())
        .collect::<Vec<_>>()
        .join(" or ")
}

/// Why the server did not agree to TLS, in words.
pub(crate) type Refusal = String;

/// The text of every refusal of TLS by the server.
pub(crate) const REFUSED: &str = "the server refused TLS";

/// PostgreSQL's SSLRequest: length 8, code 80877103.
pub const PG_SSL_REQUEST: [u8; 8] = [0, 0, 0, 8, 0x04, 0xd2, 0x16, 0x2f];

/// MySQL client flags the host may send, masked by the server's.
pub const MYSQL_CLIENT_FLAGS: u32 = 0x0000_0001 // LONG_PASSWORD
    | 0x0000_0004 // LONG_FLAG
    | 0x0000_0008 // CONNECT_WITH_DB
    | MYSQL_PROTOCOL_41
    | MYSQL_SSL
    | 0x0000_2000 // TRANSACTIONS
    | 0x0000_8000 // SECURE_CONNECTION
    | 0x0002_0000 // MULTI_RESULTS
    | 0x0008_0000 // PLUGIN_AUTH
    | 0x0020_0000 // PLUGIN_AUTH_LENENC_CLIENT_DATA
    | 0x0100_0000; // DEPRECATE_EOF
const MYSQL_PROTOCOL_41: u32 = 0x0000_0200;
const MYSQL_SSL: u32 = 0x0000_0800;
/// Largest MySQL packet the host announces.
const MYSQL_MAX_PACKET: u32 = 16 << 20;
/// Longest MySQL greeting the host reads.
const MYSQL_MAX_GREETING: usize = 16 << 10;

/// TDS packet type PRELOGIN, which also carries the TLS handshake.
const TDS_PRELOGIN: u8 = 0x12;
/// TDS packet type of the server's PRELOGIN answer.
const TDS_REPLY: u8 = 0x04;
/// Longest TDS packet the host reads or writes before the login (the default packet size).
const TDS_MAX_PACKET: usize = 4096;

/// The PRELOGIN packet the host sends: VERSION zero, ENCRYPTION `ENCRYPT_ON`, empty instance
/// name, thread id zero, MARS off.
pub fn tds_prelogin() -> Vec<u8> {
    // Option table: token, offset and length (big-endian), then the terminator.
    let options: [(u8, u16); 5] = [(0x00, 6), (0x01, 1), (0x02, 1), (0x03, 4), (0x04, 1)];
    let table = options.len() * 5 + 1;
    let mut payload = Vec::new();
    let mut offset = table;
    for (token, len) in options {
        payload.push(token);
        payload.extend_from_slice(&u16::try_from(offset).unwrap_or(0).to_be_bytes());
        payload.extend_from_slice(&len.to_be_bytes());
        offset += usize::from(len);
    }
    payload.push(0xff);
    payload.extend_from_slice(&[0; 6]); // VERSION
    payload.push(0x01); // ENCRYPT_ON
    payload.push(0x00); // no instance name
    payload.extend_from_slice(&[0; 4]); // THREADID
    payload.push(0x00); // MARS off
    tds_packet(TDS_PRELOGIN, true, 1, &payload)
}

fn tds_packet(kind: u8, last: bool, id: u8, payload: &[u8]) -> Vec<u8> {
    let len = u16::try_from(payload.len() + 8).unwrap_or(u16::MAX);
    let mut packet = vec![kind, u8::from(last), 0, 0, 0, 0, id, 0];
    packet[2..4].copy_from_slice(&len.to_be_bytes());
    packet.extend_from_slice(payload);
    packet
}

/// Sends `protocol`'s request for TLS on `tcp` and reads the server's answer: what the server said
/// before TLS that the plugin gets first from `net_recv`, or why the server did not agree.
pub(crate) fn negotiate(
    protocol: TlsUpgrade,
    tcp: &mut TcpStream,
) -> io::Result<Result<Vec<u8>, Refusal>> {
    match protocol {
        TlsUpgrade::Postgresql => postgresql(tcp),
        TlsUpgrade::Mysql => mysql(tcp),
        TlsUpgrade::Tds => tds(tcp),
    }
}

fn postgresql(tcp: &mut TcpStream) -> io::Result<Result<Vec<u8>, Refusal>> {
    tcp.write_all(&PG_SSL_REQUEST)?;
    tcp.flush()?;
    // Exactly one byte: what follows belongs to the handshake, never to the plugin.
    let mut answer = [0; 1];
    tcp.read_exact(&mut answer)?;
    Ok(match answer[0] {
        b'S' => Ok(Vec::new()),
        b'N' => Err(REFUSED.into()),
        b'E' => Err(format!("{REFUSED}: it answered with an error")),
        other => Err(format!(
            "{REFUSED}: it answered the request with byte {other:#04x}"
        )),
    })
}

fn mysql(tcp: &mut TcpStream) -> io::Result<Result<Vec<u8>, Refusal>> {
    let mut header = [0; 4];
    tcp.read_exact(&mut header)?;
    let len = usize::from(header[0]) | usize::from(header[1]) << 8 | usize::from(header[2]) << 16;
    if len == 0 || len > MYSQL_MAX_GREETING {
        return Ok(Err(format!(
            "{REFUSED}: its greeting is not a MySQL greeting ({len} bytes)"
        )));
    }
    let mut payload = vec![0; len];
    tcp.read_exact(&mut payload)?;
    if payload[0] == 0xff {
        let text = String::from_utf8_lossy(payload.get(3..).unwrap_or_default());
        let text: String = text.chars().filter(|c| !c.is_control()).take(200).collect();
        return Ok(Err(format!(
            "the server sent an error instead of its greeting: {text}"
        )));
    }
    if payload[0] != 10 {
        return Ok(Err(format!(
            "{REFUSED}: its greeting is not MySQL protocol 10 (protocol {})",
            payload[0]
        )));
    }
    let Some(caps) = mysql_greeting(&payload) else {
        return Ok(Err(format!("{REFUSED}: its greeting is cut short")));
    };
    if caps.flags & MYSQL_SSL == 0 {
        return Ok(Err(format!("{REFUSED}: its greeting has no CLIENT_SSL")));
    }
    if caps.flags & MYSQL_PROTOCOL_41 == 0 {
        return Ok(Err(format!(
            "{REFUSED}: its greeting has no CLIENT_PROTOCOL_41"
        )));
    }
    tcp.write_all(&mysql_ssl_request(&caps, header[3].wrapping_add(1)))?;
    tcp.flush()?;
    let mut greeting = header.to_vec();
    greeting.extend_from_slice(&payload);
    Ok(Ok(greeting))
}

/// What the host takes from a MySQL greeting.
pub(crate) struct MysqlGreeting {
    flags: u32,
    charset: u8,
}

/// Capability flags and character set of a protocol 10 greeting's `payload`.
pub(crate) fn mysql_greeting(payload: &[u8]) -> Option<MysqlGreeting> {
    let version_end = payload.iter().skip(1).position(|b| *b == 0)? + 1;
    // Connection id 4, scramble 8, filler 1.
    let at = version_end + 1 + 4 + 8 + 1;
    let lower = u32::from(u16::from_le_bytes([
        *payload.get(at)?,
        *payload.get(at + 1)?,
    ]));
    let (charset, upper) = match payload.get(at + 2..at + 7) {
        Some(rest) => (rest[0], u32::from(u16::from_le_bytes([rest[3], rest[4]]))),
        None => (0x21, 0),
    };
    Some(MysqlGreeting {
        flags: lower | upper << 16,
        charset,
    })
}

/// The 36-byte SSLRequest packet with sequence `seq` for `greeting`.
pub(crate) fn mysql_ssl_request(greeting: &MysqlGreeting, seq: u8) -> Vec<u8> {
    let mut packet = vec![32, 0, 0, seq];
    packet.extend_from_slice(&(greeting.flags & MYSQL_CLIENT_FLAGS).to_le_bytes());
    packet.extend_from_slice(&MYSQL_MAX_PACKET.to_le_bytes());
    packet.push(greeting.charset);
    packet.extend_from_slice(&[0; 23]);
    packet
}

fn tds(tcp: &mut TcpStream) -> io::Result<Result<Vec<u8>, Refusal>> {
    tcp.write_all(&tds_prelogin())?;
    tcp.flush()?;
    let mut header = [0; 8];
    tcp.read_exact(&mut header)?;
    let len = usize::from(u16::from_be_bytes([header[2], header[3]]));
    if header[0] != TDS_REPLY || !(8..=TDS_MAX_PACKET).contains(&len) {
        return Ok(Err(format!(
            "{REFUSED}: its answer is not a TDS PRELOGIN answer"
        )));
    }
    if header[1] & 0x01 == 0 {
        return Ok(Err(format!(
            "{REFUSED}: its PRELOGIN answer spans more than one packet"
        )));
    }
    let mut payload = vec![0; len - 8];
    tcp.read_exact(&mut payload)?;
    let refusal = match tds_encryption(&payload) {
        Some(0x01 | 0x03) => None,
        Some(0x00) => Some(format!(
            "{REFUSED}: ENCRYPT_OFF would encrypt the login only"
        )),
        Some(0x02) => Some(format!("{REFUSED}: ENCRYPT_NOT_SUP")),
        Some(other) => Some(format!("{REFUSED}: unknown encryption {other:#04x}")),
        None => Some(format!(
            "{REFUSED}: its PRELOGIN answer has no encryption option"
        )),
    };
    if let Some(refusal) = refusal {
        return Ok(Err(refusal));
    }
    let mut answer = header.to_vec();
    answer.extend_from_slice(&payload);
    Ok(Ok(answer))
}

/// The ENCRYPTION option of a PRELOGIN `payload`.
fn tds_encryption(payload: &[u8]) -> Option<u8> {
    let mut i = 0;
    while let Some(&token) = payload.get(i) {
        if token == 0xff {
            return None;
        }
        let entry = payload.get(i + 1..i + 5)?;
        let offset = usize::from(u16::from_be_bytes([entry[0], entry[1]]));
        let len = u16::from_be_bytes([entry[2], entry[3]]);
        if token == 0x01 && len >= 1 {
            return payload.get(offset).copied();
        }
        i += 5;
    }
    None
}

/// The bytes under a plugin's TLS: TCP as it is, or for TDS the handshake inside PRELOGIN packets
/// until [`Wire::handshake_done`].
pub(crate) struct Wire {
    tcp: TcpStream,
    tds: Option<TdsFrames>,
}

struct TdsFrames {
    /// Handshake bytes written and not yet sent.
    out: Vec<u8>,
    /// Payload bytes of the server's current packet not yet read.
    left: usize,
    /// Number of the next packet.
    id: u8,
    done: bool,
}

impl Wire {
    /// `tcp` as it is.
    pub(crate) fn plain(tcp: TcpStream) -> Self {
        Self { tcp, tds: None }
    }

    /// `tcp` with `protocol`'s framing of the handshake.
    pub(crate) fn for_upgrade(tcp: TcpStream, protocol: TlsUpgrade) -> Self {
        let tds = (protocol == TlsUpgrade::Tds).then_some(TdsFrames {
            out: Vec::new(),
            left: 0,
            id: 2,
            done: false,
        });
        Self { tcp, tds }
    }

    /// The TCP connection.
    pub(crate) fn tcp(&self) -> &TcpStream {
        &self.tcp
    }

    /// After the handshake: sends what is left of it, then TLS records go straight over TCP.
    pub(crate) fn handshake_done(&mut self) -> io::Result<()> {
        self.send_frames()?;
        if let Some(f) = &mut self.tds {
            f.done = true;
        }
        Ok(())
    }

    fn send_frames(&mut self) -> io::Result<()> {
        let Some(f) = &mut self.tds else {
            return Ok(());
        };
        if f.done || f.out.is_empty() {
            return Ok(());
        }
        let out = std::mem::take(&mut f.out);
        let chunks: Vec<&[u8]> = out.chunks(TDS_MAX_PACKET - 8).collect();
        for (i, chunk) in chunks.iter().enumerate() {
            let packet = tds_packet(TDS_PRELOGIN, i + 1 == chunks.len(), f.id, chunk);
            f.id = f.id.wrapping_add(1);
            self.tcp.write_all(&packet)?;
        }
        self.tcp.flush()
    }
}

impl Read for Wire {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.tds.as_ref().is_none_or(|f| f.done) {
            return self.tcp.read(buf);
        }
        // The handshake answers what was written: send it first.
        self.send_frames()?;
        let Some(f) = &mut self.tds else {
            return self.tcp.read(buf);
        };
        while f.left == 0 {
            let mut header = [0; 8];
            self.tcp.read_exact(&mut header)?;
            let len = usize::from(u16::from_be_bytes([header[2], header[3]]));
            if !matches!(header[0], TDS_PRELOGIN | TDS_REPLY)
                || !(8..=TDS_MAX_PACKET).contains(&len)
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "the server's TLS handshake is not inside TDS PRELOGIN packets",
                ));
            }
            f.left = len - 8;
        }
        let want = buf.len().min(f.left);
        let n = self.tcp.read(&mut buf[..want])?;
        f.left -= n;
        Ok(n)
    }
}

impl Write for Wire {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match &mut self.tds {
            Some(f) if !f.done => {
                f.out.extend_from_slice(buf);
                Ok(buf.len())
            }
            _ => self.tcp.write(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        self.send_frames()?;
        self.tcp.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_are_the_protocols_own() {
        assert_eq!(TlsUpgrade::from_code(1), Some(TlsUpgrade::Postgresql));
        assert_eq!(TlsUpgrade::from_code(3), Some(TlsUpgrade::Tds));
        assert_eq!(TlsUpgrade::from_code(0), None);
        assert_eq!(TlsUpgrade::from_code(4), None);
        // 80877103 = 1234 << 16 | 5679.
        assert_eq!(
            u32::from_be_bytes(PG_SSL_REQUEST[4..].try_into().unwrap()),
            80_877_103
        );
        let pre = tds_prelogin();
        assert_eq!(pre.len(), 8 + 26 + 13);
        assert_eq!(&pre[..4], &[0x12, 0x01, 0, 47]);
        assert_eq!(tds_encryption(&pre[8..]), Some(0x01));
        assert_eq!(tds_encryption(&[0xff]), None);
        assert_eq!(tds_encryption(&[0x01, 0, 9]), None);
        assert_eq!(
            upgrade_labels(&[TlsUpgrade::Postgresql, TlsUpgrade::Tds]),
            "PostgreSQL or SQL Server (TDS)"
        );
    }
}
