//! Packet IDs: the first byte of every packet, in numeric order.

/// Shows the connection is alive.
pub const KEEP_ALIVE: u8 = 0x00;

/// Login request, and the server's acceptance of it.
pub const LOGIN: u8 = 0x01;

/// The first packet of a join: the username, then the reply.
pub const HANDSHAKE: u8 = 0x02;

/// The only byte a server-list ping sends.
pub const SERVER_LIST_PING: u8 = 0xFE;

/// Disconnects the client, showing the reason.
pub const KICK: u8 = 0xFF;
