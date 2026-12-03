//! The binary wire format shared by the simulation, the gateway, bots, and the browser.
//!
//! Every frame is little-endian and starts with a 12-byte [`FrameHeader`].

use crate::world::Depart;

pub const HEADER_LEN: usize = 12;
const SECTION_HEADER_LEN: usize = 4;
const MAX_SECTION_LEN: usize = 0x00FF_FFFF;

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

/// The parts of a [`FrameKind::Tick`] frame. Each is prefixed by its kind and a 24-bit length,
/// so a reader skips kinds it does not know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum SectionKind {
    Departs = 1,
    /// One byte for each departure in the section before it: what the citizen is going out to
    /// buy, as `Depart::errand`. Left out of a tick in which nobody set off for a shop.
    Errands = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    Truncated,
    UnknownKind(u8),
    Malformed,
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

/// A tick frame carrying the citizens who set off this tick.
///
/// Each departure is the agent as a LEB128 delta from the previous one (so `departs` must be
/// ordered by agent), the destination as `u16`, and the speed as `u8`.
///
/// # Panics
///
/// Panics when the departures exceed a section's 24-bit length, about three million citizens
/// setting off in a single tick.
pub fn tick_frame(epoch: u16, tick: u32, departs: &[Depart]) -> Vec<u8> {
    let mut payload = Vec::with_capacity(SECTION_HEADER_LEN + departs.len() * 5);
    payload.extend_from_slice(&[SectionKind::Departs as u8, 0, 0, 0]);

    let mut previous = 0;
    for depart in departs {
        write_varint(&mut payload, depart.agent - previous);
        payload.extend_from_slice(&depart.dest.to_le_bytes());
        payload.push(depart.speed);
        previous = depart.agent;
    }

    let len = payload.len() - SECTION_HEADER_LEN;
    assert!(len <= MAX_SECTION_LEN, "a section's length fits in 24 bits");
    payload[1..SECTION_HEADER_LEN].copy_from_slice(&(len as u32).to_le_bytes()[..3]);

    if departs.iter().any(|depart| depart.errand != 0) {
        payload.push(SectionKind::Errands as u8);
        payload.extend_from_slice(&(departs.len() as u32).to_le_bytes()[..3]);
        payload.extend(departs.iter().map(|depart| depart.errand));
    }

    frame(FrameKind::Tick, epoch, tick, &payload)
}

pub fn decode_tick(bytes: &[u8]) -> Result<(FrameHeader, Vec<Depart>), DecodeError> {
    let header = FrameHeader::decode(bytes)?;
    let mut payload = bytes
        .get(HEADER_LEN..HEADER_LEN + header.len as usize)
        .ok_or(DecodeError::Truncated)?;
    let mut departs = Vec::new();

    while !payload.is_empty() {
        let section = payload.get(..SECTION_HEADER_LEN).ok_or(DecodeError::Truncated)?;
        let len = u32::from_le_bytes([section[1], section[2], section[3], 0]) as usize;
        let body = payload
            .get(SECTION_HEADER_LEN..SECTION_HEADER_LEN + len)
            .ok_or(DecodeError::Truncated)?;

        if section[0] == SectionKind::Departs as u8 {
            read_departs(body, &mut departs)?;
        } else if section[0] == SectionKind::Errands as u8 {
            if body.len() != departs.len() {
                return Err(DecodeError::Malformed);
            }
            for (depart, &errand) in departs.iter_mut().zip(body) {
                depart.errand = errand;
            }
        }
        payload = &payload[SECTION_HEADER_LEN + len..];
    }

    Ok((header, departs))
}

fn read_departs(mut body: &[u8], departs: &mut Vec<Depart>) -> Result<(), DecodeError> {
    let mut agent = 0u32;
    while !body.is_empty() {
        let delta = read_varint(&mut body)?;
        let [low, high, speed] = *body.first_chunk::<3>().ok_or(DecodeError::Truncated)?;
        body = &body[3..];

        agent = agent.checked_add(delta).ok_or(DecodeError::Malformed)?;
        departs.push(Depart {
            agent,
            dest: u16::from_le_bytes([low, high]),
            speed,
            errand: 0,
        });
    }
    Ok(())
}

fn write_varint(bytes: &mut Vec<u8>, mut value: u32) {
    while value >= 0x80 {
        bytes.push(value as u8 | 0x80);
        value >>= 7;
    }
    bytes.push(value as u8);
}

fn read_varint(bytes: &mut &[u8]) -> Result<u32, DecodeError> {
    let mut value = 0u32;
    for shift in (0..35).step_by(7) {
        let (&byte, rest) = bytes.split_first().ok_or(DecodeError::Truncated)?;
        *bytes = rest;
        value |= u32::from(byte & 0x7F)
            .checked_shl(shift)
            .ok_or(DecodeError::Malformed)?;
        if byte & 0x80 == 0 {
            return Ok(value);
        }
    }
    Err(DecodeError::Malformed)
}

pub(crate) fn put_u16s(bytes: &mut Vec<u8>, values: &[u16]) {
    bytes.reserve(values.len() * 2);
    for value in values {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
}

pub(crate) fn put_u32s(bytes: &mut Vec<u8>, values: &[u32]) {
    bytes.reserve(values.len() * 4);
    for value in values {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
}

pub(crate) fn put_f32s(bytes: &mut Vec<u8>, values: &[f32]) {
    bytes.reserve(values.len() * 4);
    for value in values {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
}

/// Little-endian values taken off the front of a buffer; running out is `Truncated`.
pub(crate) struct Reader<'a>(pub(crate) &'a [u8]);

impl<'a> Reader<'a> {
    pub(crate) fn take(&mut self, len: usize) -> Result<&'a [u8], DecodeError> {
        let (taken, rest) = self.0.split_at_checked(len).ok_or(DecodeError::Truncated)?;
        self.0 = rest;
        Ok(taken)
    }

    pub(crate) fn u16(&mut self) -> Result<u16, DecodeError> {
        Ok(u16::from_le_bytes(
            self.take(2)?.try_into().expect("two bytes were taken"),
        ))
    }

    pub(crate) fn u32(&mut self) -> Result<u32, DecodeError> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().expect("four bytes were taken"),
        ))
    }

    pub(crate) fn u64(&mut self) -> Result<u64, DecodeError> {
        Ok(u64::from_le_bytes(
            self.take(8)?.try_into().expect("eight bytes were taken"),
        ))
    }

    pub(crate) fn u16s(&mut self, count: usize) -> Result<Vec<u16>, DecodeError> {
        let bytes = self.take(count.checked_mul(2).ok_or(DecodeError::Truncated)?)?;
        Ok(bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect())
    }

    pub(crate) fn u32s(&mut self, count: usize) -> Result<Vec<u32>, DecodeError> {
        let bytes = self.take(count.checked_mul(4).ok_or(DecodeError::Truncated)?)?;
        Ok(bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|quad| u32::from_le_bytes(*quad))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn departures_round_trip() {
        let departs = [
            Depart {
                agent: 0,
                dest: 7,
                speed: 96,
                errand: 0,
            },
            Depart {
                agent: 1,
                dest: 4_095,
                speed: 159,
                errand: 0,
            },
            Depart {
                agent: 300,
                dest: 0,
                speed: 100,
                errand: 0,
            },
            Depart {
                agent: 999_999,
                dest: 65_534,
                speed: 255,
                errand: 0,
            },
            Depart {
                agent: u32::MAX,
                dest: 1,
                speed: 1,
                errand: 0,
            },
        ];

        let frame = tick_frame(3, 77, &departs);
        let (header, decoded) = decode_tick(&frame).unwrap();

        assert_eq!((header.kind, header.epoch, header.tick), (FrameKind::Tick, 3, 77));
        assert_eq!(decoded, departs);
    }

    /// The same bytes are asserted by the browser decoder's tests in `resources/js/net`.
    #[test]
    fn the_departure_layout_is_stable() {
        let departs = [
            Depart {
                agent: 5,
                dest: 0x0102,
                speed: 96,
                errand: 0,
            },
            Depart {
                agent: 305,
                dest: 0x0A0B,
                speed: 159,
                errand: 0,
            },
        ];

        assert_eq!(
            tick_frame(2, 9, &departs),
            [
                2, 0, 2, 0, 9, 0, 0, 0, 13, 0, 0, 0, // frame header
                1, 9, 0, 0, // departures section, nine bytes
                5, 0x02, 0x01, 96, // agent 5
                0xAC, 0x02, 0x0B, 0x0A, 159, // agent 5 + 300
            ]
        );
    }

    /// The same bytes are asserted by the browser decoder's tests in `resources/js/net`.
    #[test]
    fn errands_ride_in_a_section_of_their_own() {
        let departs = [
            Depart {
                agent: 5,
                dest: 0x0102,
                speed: 96,
                errand: 0,
            },
            Depart {
                agent: 305,
                dest: 0x0A0B,
                speed: 159,
                errand: 4,
            },
        ];

        let frame = tick_frame(2, 9, &departs);
        assert_eq!(
            frame,
            [
                2, 0, 2, 0, 9, 0, 0, 0, 19, 0, 0, 0, // frame header
                1, 9, 0, 0, // departures section, nine bytes
                5, 0x02, 0x01, 96, // agent 5
                0xAC, 0x02, 0x0B, 0x0A, 159, // agent 5 + 300
                2, 2, 0, 0, // errands section, a byte for each departure
                0, 4, // nobody's business, and a night spot
            ]
        );
        assert_eq!(decode_tick(&frame).unwrap().1, departs);
    }

    #[test]
    fn a_typical_departure_costs_about_five_bytes() {
        let departs: Vec<_> = (0..1_000)
            .map(|index| Depart {
                agent: index * 700,
                dest: 12,
                speed: 100,
                errand: 0,
            })
            .collect();

        let frame = tick_frame(0, 1, &departs);

        assert_eq!(frame.len(), HEADER_LEN + SECTION_HEADER_LEN + 4 + 999 * 5);
    }

    #[test]
    fn unknown_sections_are_skipped_and_cut_off_frames_rejected() {
        let mut bytes = tick_frame(
            0,
            1,
            &[Depart {
                agent: 5,
                dest: 6,
                speed: 7,
                errand: 0,
            }],
        );
        bytes.extend_from_slice(&[200, 2, 0, 0, 0xAA, 0xBB]);
        let len = (bytes.len() - HEADER_LEN) as u32;
        bytes[8..12].copy_from_slice(&len.to_le_bytes());

        assert_eq!(decode_tick(&bytes).unwrap().1.len(), 1);
        assert_eq!(decode_tick(&bytes[..bytes.len() - 1]), Err(DecodeError::Truncated));
    }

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
