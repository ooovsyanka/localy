use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

fn write_varint(buf: &mut Vec<u8>, value: i32) {
    let mut val = value as u32;
    loop {
        let mut byte = (val & 0x7F) as u8;
        val >>= 7;
        if val != 0 {
            byte |= 0x80;
        }
        buf.push(byte);
        if val == 0 {
            break;
        }
    }
}

fn read_varint<R: Read>(reader: &mut R) -> io::Result<i32> {
    let mut result = 0i32;
    let mut byte = [0u8; 1];

    for shift in 0..5 {
        reader.read_exact(&mut byte)?;
        result |= ((byte[0] & 0x7F) as i32) << (7 * shift);
        if (byte[0] & 0x80) == 0 {
            return Ok(result);
        }
    }

    Err(io::Error::new(io::ErrorKind::InvalidData, "varint overflow"))
}

pub fn ping_localhost(port: u16) -> Option<(u32, u32)> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(500)).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(700)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));

    let host = b"127.0.0.1";
    let mut handshake = Vec::with_capacity(24);
    write_varint(&mut handshake, 0x00);
    write_varint(&mut handshake, -1);
    write_varint(&mut handshake, host.len() as i32);
    handshake.extend_from_slice(host);
    handshake.extend_from_slice(&port.to_be_bytes());
    write_varint(&mut handshake, 1);

    let mut packet = Vec::with_capacity(handshake.len() + 8);
    write_varint(&mut packet, handshake.len() as i32);
    packet.extend_from_slice(&handshake);
    packet.extend_from_slice(&[0x01, 0x00]);

    stream.write_all(&packet).ok()?;
    stream.flush().ok()?;

    let _len = read_varint(&mut stream).ok()?;
    if read_varint(&mut stream).ok()? != 0x00 {
        return None;
    }

    let json_len = read_varint(&mut stream).ok()?;
    if json_len <= 0 || json_len > 2 * 1024 * 1024 {
        return None;
    }

    let mut json_buf = vec![0u8; json_len as usize];
    stream.read_exact(&mut json_buf).ok()?;

    let val: serde_json::Value = serde_json::from_slice(&json_buf).ok()?;
    let players = val.get("players")?;
    let online = players.get("online")?.as_u64()? as u32;
    let max = players.get("max")?.as_u64()? as u32;
    Some((online, max))
}
