//! The world: chunk columns kept in memory, starting as a flat stone platform.

use std::collections::HashMap;

pub const CHUNK_WIDTH: usize = 16;
pub const CHUNK_HEIGHT: usize = 128;

const BLOCK_COUNT: usize = CHUNK_WIDTH * CHUNK_WIDTH * CHUNK_HEIGHT;
const NIBBLE_COUNT: usize = BLOCK_COUNT / 2;

pub const AIR: u8 = 0;
pub const STONE: u8 = 1;
pub const BEDROCK: u8 = 7;

/// Highest stone layer; players stand on top of it.
pub const FLOOR_Y: usize = 63;

/// Index of a block inside a column, in the order the 1.0 protocol expects.
pub fn block_index(x: usize, y: usize, z: usize) -> usize {
    y + z * CHUNK_HEIGHT + x * CHUNK_HEIGHT * CHUNK_WIDTH
}

/// One 16×128×16 column, stored in the uncompressed layout of 0x33 Map Chunk:
/// block IDs, then metadata, block light and sky light (one nibble per block each).
pub struct Column {
    data: Vec<u8>,
}

impl Column {
    pub fn flat() -> Self {
        let mut data = vec![AIR; BLOCK_COUNT + 3 * NIBBLE_COUNT];

        for x in 0..CHUNK_WIDTH {
            for z in 0..CHUNK_WIDTH {
                data[block_index(x, 0, z)] = BEDROCK;

                for y in 1..=FLOOR_Y {
                    data[block_index(x, y, z)] = STONE;
                }
            }
        }

        // Metadata and block light stay 0; full sky light so the world isn't dark.
        let sky_light = BLOCK_COUNT + 2 * NIBBLE_COUNT;
        data[sky_light..].fill(0xFF);

        Self { data }
    }

    /// The raw layout, ready to be compressed into a 0x33 packet.
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    pub fn block(&self, x: usize, y: usize, z: usize) -> u8 {
        self.data[block_index(x, y, z)]
    }

    pub fn metadata(&self, x: usize, y: usize, z: usize) -> u8 {
        let i = block_index(x, y, z);
        let byte = self.data[BLOCK_COUNT + i / 2];

        if i.is_multiple_of(2) {
            byte & 0x0F
        } else {
            byte >> 4
        }
    }

    pub fn set_block(&mut self, x: usize, y: usize, z: usize, id: u8, metadata: u8) {
        let i = block_index(x, y, z);
        self.data[i] = id;

        // Even indices use the low nibble, odd indices the high one.
        let byte = &mut self.data[BLOCK_COUNT + i / 2];
        let metadata = metadata & 0x0F;
        *byte = if i.is_multiple_of(2) {
            (*byte & 0xF0) | metadata
        } else {
            (*byte & 0x0F) | (metadata << 4)
        };
    }
}

/// Splits a world coordinate into (chunk, position inside the chunk).
fn split(coord: i32) -> (i32, usize) {
    let width = CHUNK_WIDTH as i32;

    (coord.div_euclid(width), coord.rem_euclid(width) as usize)
}

/// Every loaded column, by chunk coordinates.
pub struct World {
    columns: HashMap<(i32, i32), Column>,
}

impl World {
    /// A flat world of `(2 * radius + 1)²` columns centred on chunk (0, 0).
    pub fn flat(radius: i32) -> Self {
        let mut columns = HashMap::new();

        for chunk_x in -radius..=radius {
            for chunk_z in -radius..=radius {
                columns.insert((chunk_x, chunk_z), Column::flat());
            }
        }

        Self { columns }
    }

    pub fn column(&self, chunk_x: i32, chunk_z: i32) -> Option<&Column> {
        self.columns.get(&(chunk_x, chunk_z))
    }

    /// Resolves a world position to its column and local coordinates, if loaded.
    fn locate(&self, x: i32, y: i32, z: i32) -> Option<((i32, i32), usize, usize, usize)> {
        if !(0..CHUNK_HEIGHT as i32).contains(&y) {
            return None;
        }

        let (chunk_x, local_x) = split(x);
        let (chunk_z, local_z) = split(z);
        let key = (chunk_x, chunk_z);

        self.columns
            .contains_key(&key)
            .then_some((key, local_x, y as usize, local_z))
    }

    /// Block ID and metadata at a world position, or `None` outside the loaded world.
    pub fn block(&self, x: i32, y: i32, z: i32) -> Option<(u8, u8)> {
        let (key, x, y, z) = self.locate(x, y, z)?;
        let column = &self.columns[&key];

        Some((column.block(x, y, z), column.metadata(x, y, z)))
    }

    /// Returns `false` (changing nothing) outside the loaded world.
    pub fn set_block(&mut self, x: i32, y: i32, z: i32, id: u8, metadata: u8) -> bool {
        let Some((key, x, y, z)) = self.locate(x, y, z) else {
            return false;
        };
        self.columns
            .get_mut(&key)
            .expect("locate only returns loaded columns")
            .set_block(x, y, z, id, metadata);

        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn column_size() {
        assert_eq!(Column::flat().data().len(), 81_920);
    }

    #[test]
    fn column_layers() {
        let column = Column::flat();

        assert_eq!(column.block(0, 0, 0), BEDROCK);
        assert_eq!(column.block(5, 1, 9), STONE);
        assert_eq!(column.block(5, FLOOR_Y, 9), STONE);
        assert_eq!(column.block(5, FLOOR_Y + 1, 9), AIR);
        assert_eq!(column.block(15, CHUNK_HEIGHT - 1, 15), AIR);
    }

    #[test]
    fn column_full_sky_light() {
        let column = Column::flat();
        let data = column.data();

        assert_eq!(data[BLOCK_COUNT + 2 * NIBBLE_COUNT], 0xFF);
        assert_eq!(*data.last().unwrap(), 0xFF);
    }

    #[test]
    fn metadata_nibbles_are_independent() {
        let mut column = Column::flat();
        // y = 10 and y = 11 share a metadata byte (indices 2k and 2k + 1).
        column.set_block(3, 10, 4, 35, 0xE);
        column.set_block(3, 11, 4, 35, 0x5);

        assert_eq!(column.metadata(3, 10, 4), 0xE);
        assert_eq!(column.metadata(3, 11, 4), 0x5);
    }

    #[test]
    fn world_negative_coordinates() {
        let mut world = World::flat(1);

        assert!(world.set_block(-1, 64, -16, STONE, 0));
        assert_eq!(world.block(-1, 64, -16), Some((STONE, 0)));
        // x = -1 is local x 15 of chunk -1; z = -16 is local z 0 of chunk -1.
        assert_eq!(world.column(-1, -1).unwrap().block(15, 64, 0), STONE);
    }

    #[test]
    fn world_rejects_outside() {
        let mut world = World::flat(1);

        assert_eq!(world.block(0, -1, 0), None);
        assert_eq!(world.block(0, 128, 0), None);
        assert_eq!(world.block(48, 64, 0), None); // chunk 3 isn't loaded
        assert!(!world.set_block(0, 128, 0, STONE, 0));
    }
}
