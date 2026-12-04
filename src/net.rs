use std::io;

use tokio::io::{AsyncRead, AsyncReadExt};

/// Writes a protocol string: a big-endian `u16` count of UTF-16 code units,
/// followed by the text encoded as UTF-16BE.
pub fn write_string16(buf: &mut Vec<u8>, s: &str) {
    let units: Vec<u16> = s.encode_utf16().collect();
    buf.extend_from_slice(&(units.len() as u16).to_be_bytes());

    for unit in units {
        buf.extend_from_slice(&unit.to_be_bytes());
    }
}

/// Reads a protocol string, rejecting any longer than `max_len` UTF-16 code
/// units before allocating for it.
pub async fn read_string16<R: AsyncRead + Unpin>(
    reader: &mut R,
    max_len: u16,
) -> io::Result<String> {
    let len = reader.read_u16().await?;
    if len > max_len {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("string of {len} units exceeds limit of {max_len}"),
        ));
    }

    let mut units = Vec::with_capacity(len as usize);

    for _ in 0..len {
        units.push(reader.read_u16().await?);
    }

    String::from_utf16(&units).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

/// Reads and discards `n` bytes: fields this server does not use yet.
pub async fn skip<R: AsyncRead + Unpin>(reader: &mut R, n: u64) -> io::Result<()> {
    let copied = tokio::io::copy(&mut reader.take(n), &mut tokio::io::sink()).await?;
    if copied < n {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }

    Ok(())
}

/// An item stack as carried in slot data.
#[derive(Debug, PartialEq, Eq)]
pub struct Slot {
    pub id: i16,
    pub count: i8,
    pub damage: i16,
}

/// Items whose slot data carries an extra NBT blob (tools, weapons, armour):
/// the ones that can be damaged, and so enchanted.
fn has_nbt(id: i16) -> bool {
    matches!(
        id,
        256..=259   // iron shovel, pickaxe, axe; flint and steel
        | 261       // bow
        | 267..=279 // swords, shovels, pickaxes, axes (wood, stone, iron, diamond)
        | 283..=286 // gold sword, shovel, pickaxe, axe
        | 290..=294 // hoes
        | 298..=317 // armour
        | 346       // fishing rod
        | 359 // shears
    )
}

/// Reads slot data: `None` for an empty slot. The NBT that enchantable items
/// carry is read and discarded, so the stream stays in sync.
pub async fn read_slot<R: AsyncRead + Unpin>(reader: &mut R) -> io::Result<Option<Slot>> {
    let id = reader.read_i16().await?;
    if id == -1 {
        return Ok(None);
    }

    let count = reader.read_i8().await?;
    let damage = reader.read_i16().await?;

    if has_nbt(id) {
        // Gzipped NBT; -1 means none.
        let len = reader.read_i16().await?;
        if len > 0 {
            skip(reader, len as u64).await?;
        }
    }

    Ok(Some(Slot { id, count, damage }))
}

pub fn write_i8(buf: &mut Vec<u8>, v: i8) {
    buf.extend_from_slice(&v.to_be_bytes());
}

pub fn write_u8(buf: &mut Vec<u8>, v: u8) {
    buf.push(v);
}

pub fn write_bool(buf: &mut Vec<u8>, v: bool) {
    buf.push(v as u8);
}

pub fn write_i16(buf: &mut Vec<u8>, v: i16) {
    buf.extend_from_slice(&v.to_be_bytes());
}

pub fn write_i32(buf: &mut Vec<u8>, v: i32) {
    buf.extend_from_slice(&v.to_be_bytes());
}

pub fn write_i64(buf: &mut Vec<u8>, v: i64) {
    buf.extend_from_slice(&v.to_be_bytes());
}

pub fn write_f32(buf: &mut Vec<u8>, v: f32) {
    buf.extend_from_slice(&v.to_be_bytes());
}

pub fn write_f64(buf: &mut Vec<u8>, v: f64) {
    buf.extend_from_slice(&v.to_be_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn string16_ascii() {
        let mut buf = Vec::new();
        write_string16(&mut buf, "Hi");

        assert_eq!(buf, [0x00, 0x02, 0x00, b'H', 0x00, b'i']);
    }

    #[test]
    fn string16_section_sign() {
        let mut buf = Vec::new();
        write_string16(&mut buf, "§");

        assert_eq!(buf, [0x00, 0x01, 0x00, 0xA7]);
    }

    #[tokio::test]
    async fn string16_round_trip() {
        let mut buf = Vec::new();
        write_string16(&mut buf, "kyomi§");

        let s = read_string16(&mut buf.as_slice(), 16).await.unwrap();

        assert_eq!(s, "kyomi§");
    }

    #[tokio::test]
    async fn slot_empty() {
        let mut input: &[u8] = &[0xFF, 0xFF, 0xAB];

        assert_eq!(read_slot(&mut input).await.unwrap(), None);
        assert_eq!(input, [0xAB]);
    }

    #[tokio::test]
    async fn slot_block() {
        // 35 (wool) ×64, damage 14 (red); no NBT for blocks.
        let mut input: &[u8] = &[0x00, 0x23, 0x40, 0x00, 0x0E, 0xAB];
        let slot = read_slot(&mut input).await.unwrap();

        assert_eq!(
            slot,
            Some(Slot {
                id: 35,
                count: 64,
                damage: 14
            })
        );
        assert_eq!(input, [0xAB]);
    }

    #[tokio::test]
    async fn slot_tool_without_nbt() {
        // 278 (diamond pickaxe) ×1, damage 0, NBT length -1.
        let mut input: &[u8] = &[0x01, 0x16, 0x01, 0x00, 0x00, 0xFF, 0xFF, 0xAB];
        let slot = read_slot(&mut input).await.unwrap();

        assert_eq!(
            slot,
            Some(Slot {
                id: 278,
                count: 1,
                damage: 0
            })
        );
        assert_eq!(input, [0xAB]);
    }

    #[tokio::test]
    async fn slot_tool_skips_nbt() {
        // 276 (diamond sword) with a 3-byte NBT blob.
        let mut input: &[u8] = &[0x01, 0x14, 0x01, 0x00, 0x00, 0x00, 0x03, 1, 2, 3, 0xAB];
        let slot = read_slot(&mut input).await.unwrap();

        assert_eq!(
            slot,
            Some(Slot {
                id: 276,
                count: 1,
                damage: 0
            })
        );
        assert_eq!(input, [0xAB]);
    }

    #[tokio::test]
    async fn skip_consumes_exactly_n() {
        let mut input: &[u8] = &[1, 2, 3, 4];
        skip(&mut input, 3).await.unwrap();

        assert_eq!(input, [4]);
    }

    #[tokio::test]
    async fn skip_short_input_is_eof() {
        let mut input: &[u8] = &[1, 2];
        let err = skip(&mut input, 3).await.unwrap_err();

        assert_eq!(err.kind(), io::ErrorKind::UnexpectedEof);
    }

    #[tokio::test]
    async fn string16_rejects_over_limit() {
        let mut buf = Vec::new();
        write_string16(&mut buf, "a name that is far too long");

        let err = read_string16(&mut buf.as_slice(), 16).await.unwrap_err();

        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    }
}
