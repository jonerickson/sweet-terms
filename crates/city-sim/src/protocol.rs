//! The binary wire format shared by the simulation, the gateway, bots, and the browser.
//!
//! Every frame is little-endian and starts with a 12-byte [`FrameHeader`].

pub const HEADER_LEN: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum FrameKind {
    Welcome = 1,
    Tick = 2,
    Pong = 3,
    Resync = 4,
    GoAway = 5,
    Telemetry = 6,
    Density = 7,
}

impl FrameKind {
    pub const fn from_byte(byte: u8) -> Option<Self> {
        Some(match byte {
            1 => Self::Welcome,
            2 => Self::Tick,
            3 => Self::Pong,
            4 => Self::Resync,
            5 => Self::GoAway,
            6 => Self::Telemetry,
            7 => Self::Density,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameHeader {
    pub kind: FrameKind,
    pub flags: u8,
    /// Bumped each time a new simulation process takes over the world.
    pub epoch: u16,
    pub tick: u32,
    /// Length of the payload that follows the header.
    pub len: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    Truncated,
    UnknownKind(u8),
}

impl FrameHeader {
    pub fn encode(&self) -> [u8; HEADER_LEN] {
        let mut bytes = [0; HEADER_LEN];
        bytes[0] = self.kind as u8;
        bytes[1] = self.flags;
        bytes[2..4].copy_from_slice(&self.epoch.to_le_bytes());
        bytes[4..8].copy_from_slice(&self.tick.to_le_bytes());
        bytes[8..12].copy_from_slice(&self.len.to_le_bytes());
        bytes
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let header: &[u8; HEADER_LEN] = bytes
            .get(..HEADER_LEN)
            .and_then(|header| header.try_into().ok())
            .ok_or(DecodeError::Truncated)?;

        Ok(Self {
            kind: FrameKind::from_byte(header[0]).ok_or(DecodeError::UnknownKind(header[0]))?,
            flags: header[1],
            epoch: u16::from_le_bytes([header[2], header[3]]),
            tick: u32::from_le_bytes([header[4], header[5], header[6], header[7]]),
            len: u32::from_le_bytes([header[8], header[9], header[10], header[11]]),
        })
    }
}

/// A complete frame: the header followed by its payload.
pub fn frame(kind: FrameKind, epoch: u16, tick: u32, payload: &[u8]) -> Vec<u8> {
    let header = FrameHeader {
        kind,
        flags: 0,
        epoch,
        tick,
        len: u32::try_from(payload.len()).expect("a frame payload fits in u32"),
    };

    let mut bytes = Vec::with_capacity(HEADER_LEN + payload.len());
    bytes.extend_from_slice(&header.encode());
    bytes.extend_from_slice(payload);
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_header_round_trips() {
        let header = FrameHeader {
            kind: FrameKind::Tick,
            flags: 0b1000_0001,
            epoch: 0xBEEF,
            tick: 0xDEAD_BEEF,
            len: 2048,
        };

        assert_eq!(FrameHeader::decode(&header.encode()), Ok(header));
    }

    #[test]
    fn the_layout_is_little_endian_and_stable() {
        let bytes = frame(FrameKind::Tick, 0x0102, 0x0304_0506, &[0xAA, 0xBB]);

        assert_eq!(
            bytes,
            [2, 0, 0x02, 0x01, 0x06, 0x05, 0x04, 0x03, 2, 0, 0, 0, 0xAA, 0xBB]
        );
    }

    #[test]
    fn short_or_unknown_frames_are_rejected() {
        assert_eq!(FrameHeader::decode(&[2; 11]), Err(DecodeError::Truncated));
        assert_eq!(
            FrameHeader::decode(&[99; HEADER_LEN]),
            Err(DecodeError::UnknownKind(99))
        );
    }
}
