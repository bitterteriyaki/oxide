//! Packet IDs: the first byte of every packet, in numeric order.

/// Client → server: login request, sent after the handshake.
pub const LOGIN: u8 = 0x01;

/// Both directions: the first packet of a join (username, then the reply).
pub const HANDSHAKE: u8 = 0x02;

/// Client → server: the only byte a server-list ping sends.
pub const SERVER_LIST_PING: u8 = 0xFE;

/// Server → client: disconnects the client, showing the reason.
pub const KICK: u8 = 0xFF;
