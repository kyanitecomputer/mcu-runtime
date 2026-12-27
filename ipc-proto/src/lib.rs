//! Hand-rolled protobuf codec for the inter-core IPC envelope.
//!
//! This mirrors `schema/v1/ipc.proto` (`IpcEnvelope` and its `oneof`) for cores
//! that cannot run the `buffa` runtime — specifically the AST2700 BootMCU, whose
//! `riscv32imc` core has no atomic compare-exchange (buffa's `bytes`/`once_cell`
//! deps require it). The encoding is standard protobuf proto3 wire format, so it
//! interoperates byte-for-byte with the `buffa` (SSP/TSP) and `protoc-gen-go`
//! (CA35) sides that share the same `.proto`.
//!
//! `no_std`, no allocation: encode/decode operate on caller-provided buffers.
//! Only scalar fields are implemented; unknown fields are skipped on decode so
//! the schema can grow without breaking it. The names and field numbers are
//! those of `ipc.proto`, enums are plain numbers. `testdata/messages.txt` has the
//! encoding of every control message, and Cairn's `pkg/control` tests its Go
//! side against the same file.

#![cfg_attr(not(test), no_std)]

/// Largest encoded envelope that fits one 32-byte mailbox slot after the 1-byte
/// length prefix the transport prepends.
pub const MAX_ENVELOPE_LEN: usize = 31;

/// Largest encoded envelope that fits one slot of the rings in shared memory,
/// which carry the control messages.
pub const MAX_CONTROL_LEN: usize = 124;

/// The body of a message is never longer than this.
const MAX_BODY_LEN: usize = 64;

// Protobuf wire types.
const WT_VARINT: u8 = 0;
const WT_I64: u8 = 1;
const WT_LEN: u8 = 2;
const WT_I32: u8 = 5;

/// A field of a message, in proto3 encoding: the default is left out.
trait Scalar: Sized {
    fn to_wire(&self) -> u64;
    fn from_wire(v: u64) -> Self;
}

/// `uint32` and enums.
impl Scalar for u32 {
    fn to_wire(&self) -> u64 {
        *self as u64
    }
    fn from_wire(v: u64) -> Self {
        v as u32
    }
}

/// `sint32`, in zigzag encoding.
impl Scalar for i32 {
    fn to_wire(&self) -> u64 {
        ((*self << 1) ^ (*self >> 31)) as u32 as u64
    }
    fn from_wire(v: u64) -> Self {
        let v = v as u32;
        ((v >> 1) as i32) ^ -((v & 1) as i32)
    }
}

impl Scalar for bool {
    fn to_wire(&self) -> u64 {
        *self as u64
    }
    fn from_wire(v: u64) -> Self {
        v != 0
    }
}

macro_rules! message {
    ($(#[$doc:meta])* $name:ident { $($(#[$fdoc:meta])* $field:ident: $type:ty = $number:literal,)* }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
        pub struct $name {
            $($(#[$fdoc])* pub $field: $type,)*
        }

        impl $name {
            /// Encodes the message without its envelope, which is what
            /// `ControlStart::checksum` is computed over.
            pub fn encode(&self, buf: &mut [u8]) -> Option<usize> {
                let mut pos = 0;
                let ok = true $(&& put_scalar(buf, &mut pos, $number, &self.$field))*;
                ok.then_some(pos)
            }

            fn decode(buf: &[u8]) -> Option<Self> {
                let mut m = Self::default();
                let mut pos = 0;
                while pos < buf.len() {
                    let tag = get_tag(buf, &mut pos)?;
                    match (tag >> 3, (tag & 0x7) as u8) {
                        $(($number, WT_VARINT) => m.$field = Scalar::from_wire(get_varint(buf, &mut pos)?),)*
                        (_, wire) => skip_field(buf, &mut pos, wire)?,
                    }
                }
                Some(m)
            }
        }
    };
}

message! {
    /// Body of `Ping` and `Pong`.
    Nonce {
        nonce: u32 = 1,
    }
}

message! {
    RotStatus {
        silicon_rev: u32 = 1,
        caliptra_flow_status: u32 = 2,
        caliptra_boot_status: u32 = 3,
        secure_boot_enabled: bool = 4,
        caliptra_rt_ready: bool = 5,
    }
}

message! {
    ControlHello {
        version: u32 = 1,
        chip: u32 = 2,
        build: u32 = 3,
        /// Bit n is sensor kind n.
        sensor_kinds: u32 = 4,
        max_sensors: u32 = 5,
        max_fans: u32 = 6,
        checksum: u32 = 7,
    }
}

message! {
    ControlHeartbeat {
        count: u32 = 1,
        uptime_seconds: u32 = 2,
        /// `ControlLoopState`
        loop_state: u32 = 3,
        host_on: bool = 4,
    }
}

message! {
    ControlSensor {
        index: u32 = 1,
        /// `ControlSensorKind`
        kind: u32 = 2,
        bus: u32 = 3,
        address: u32 = 4,
        channel: u32 = 5,
        multiplier: i32 = 6,
        divisor: u32 = 7,
        offset: i32 = 8,
        interval_ms: u32 = 9,
        host_only: bool = 10,
    }
}

message! {
    ControlFan {
        index: u32 = 1,
        pwm: u32 = 2,
        tach: u32 = 3,
        input: u32 = 4,
        min_duty_percent: u32 = 5,
        critical: i32 = 6,
        points: u32 = 7,
    }
}

message! {
    ControlCurvePoint {
        fan: u32 = 1,
        index: u32 = 2,
        input: i32 = 3,
        duty_percent: u32 = 4,
    }
}

message! {
    ControlStart {
        sensors: u32 = 1,
        fans: u32 = 2,
        checksum: u32 = 3,
    }
}

message! {
    ControlReading {
        index: u32 = 1,
        value: i32 = 2,
        age_ms: u32 = 3,
        valid: bool = 4,
    }
}

message! {
    ControlFanStatus {
        index: u32 = 1,
        duty_percent: u32 = 2,
        rpm: u32 = 3,
        released: bool = 4,
        /// `ControlReleaseReason`
        reason: u32 = 5,
    }
}

/// The `IpcEnvelope.payload` oneof.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Payload {
    /// No oneof case set.
    None,
    Ping(u32),
    Pong(u32),
    GetRotStatus,
    RotStatus(RotStatus),
    ControlHello(ControlHello),
    ControlHeartbeat(ControlHeartbeat),
    ControlSensor(ControlSensor),
    ControlFan(ControlFan),
    ControlCurvePoint(ControlCurvePoint),
    ControlStart(ControlStart),
    ControlReading(ControlReading),
    ControlFanStatus(ControlFanStatus),
}

/// A decoded/encodable `IpcEnvelope`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Envelope {
    pub seq: u32,
    pub payload: Payload,
}

impl Envelope {
    pub const fn new(seq: u32, payload: Payload) -> Self {
        Self { seq, payload }
    }
}

// ── varint ──────────────────────────────────────────────────────────────────

/// Append a base-128 varint. Returns false if `buf` is too small.
fn put_varint(buf: &mut [u8], pos: &mut usize, mut v: u64) -> bool {
    loop {
        if *pos >= buf.len() {
            return false;
        }
        let mut byte = (v & 0x7f) as u8;
        v >>= 7;
        if v != 0 {
            byte |= 0x80;
        }
        buf[*pos] = byte;
        *pos += 1;
        if v == 0 {
            return true;
        }
    }
}

/// Read a base-128 varint. Returns None on truncation or overlong (>10 byte) input.
fn get_varint(buf: &[u8], pos: &mut usize) -> Option<u64> {
    let mut value = 0u64;
    let mut shift = 0u32;
    loop {
        if *pos >= buf.len() || shift >= 64 {
            return None;
        }
        let byte = buf[*pos];
        *pos += 1;
        if shift == 63 && byte > 1 {
            return None; // more than 64 bits
        }
        value |= ((byte & 0x7f) as u64) << shift;
        if byte & 0x80 == 0 {
            return Some(value);
        }
        shift += 7;
    }
}

/// Read a tag. Field number 0 does not exist.
fn get_tag(buf: &[u8], pos: &mut usize) -> Option<u64> {
    get_varint(buf, pos).filter(|tag| tag >> 3 != 0)
}

fn put_tag(buf: &mut [u8], pos: &mut usize, field: u8, wire: u8) -> bool {
    put_varint(buf, pos, ((field as u64) << 3) | wire as u64)
}

/// Encode a scalar field, omitting it when it has the proto3 default.
fn put_scalar(buf: &mut [u8], pos: &mut usize, field: u8, v: &impl Scalar) -> bool {
    let v = v.to_wire();
    v == 0 || (put_tag(buf, pos, field, WT_VARINT) && put_varint(buf, pos, v))
}

/// Advance `pos` past a field of the given wire type. None on truncation or an
/// unsupported/invalid wire type.
fn skip_field(buf: &[u8], pos: &mut usize, wire: u8) -> Option<()> {
    match wire {
        WT_VARINT => {
            get_varint(buf, pos)?;
        }
        WT_I64 => *pos = pos.checked_add(8).filter(|p| *p <= buf.len())?,
        WT_LEN => {
            let len = get_varint(buf, pos)? as usize;
            *pos = pos.checked_add(len).filter(|p| *p <= buf.len())?;
        }
        WT_I32 => *pos = pos.checked_add(4).filter(|p| *p <= buf.len())?,
        _ => return None,
    }
    Some(())
}

/// Write a length-delimited (wire type 2) sub-message: tag, length, body.
fn put_submessage(buf: &mut [u8], pos: &mut usize, field: u8, body: &[u8]) -> bool {
    if !put_tag(buf, pos, field, WT_LEN) || !put_varint(buf, pos, body.len() as u64) {
        return false;
    }
    if *pos + body.len() > buf.len() {
        return false;
    }
    buf[*pos..*pos + body.len()].copy_from_slice(body);
    *pos += body.len();
    true
}

// ── Envelope ──────────────────────────────────────────────────────────────────

/// Encode `env` into `out`, returning the number of bytes written.
///
/// Returns `None` if `out` is too small. A scratch buffer sized for the largest
/// sub-message is used internally (no allocation).
pub fn encode(env: &Envelope, out: &mut [u8]) -> Option<usize> {
    let mut pos = 0;
    if !put_scalar(out, &mut pos, 1, &env.seq) {
        return None;
    }
    let mut body = [0u8; MAX_BODY_LEN];
    let (field, len) = match &env.payload {
        Payload::None => return Some(pos),
        Payload::Ping(nonce) => (2, Nonce { nonce: *nonce }.encode(&mut body)?),
        Payload::Pong(nonce) => (3, Nonce { nonce: *nonce }.encode(&mut body)?),
        Payload::GetRotStatus => (4, 0),
        Payload::RotStatus(m) => (5, m.encode(&mut body)?),
        Payload::ControlHello(m) => (6, m.encode(&mut body)?),
        Payload::ControlHeartbeat(m) => (7, m.encode(&mut body)?),
        Payload::ControlSensor(m) => (8, m.encode(&mut body)?),
        Payload::ControlFan(m) => (9, m.encode(&mut body)?),
        Payload::ControlCurvePoint(m) => (10, m.encode(&mut body)?),
        Payload::ControlStart(m) => (11, m.encode(&mut body)?),
        Payload::ControlReading(m) => (12, m.encode(&mut body)?),
        Payload::ControlFanStatus(m) => (13, m.encode(&mut body)?),
    };
    put_submessage(out, &mut pos, field, &body[..len]).then_some(pos)
}

/// Decode an `IpcEnvelope` from `buf`. Unknown fields are skipped; the last
/// oneof case present wins. A message that is there twice is not merged, as no
/// encoder of ours writes one twice. Returns `None` on malformed input.
pub fn decode(buf: &[u8]) -> Option<Envelope> {
    let mut env = Envelope::new(0, Payload::None);
    let mut pos = 0;
    while pos < buf.len() {
        let tag = get_tag(buf, &mut pos)?;
        let (field, wire) = (tag >> 3, (tag & 0x7) as u8);
        if (field, wire) == (1, WT_VARINT) {
            env.seq = Scalar::from_wire(get_varint(buf, &mut pos)?);
            continue;
        }
        if wire != WT_LEN {
            skip_field(buf, &mut pos, wire)?;
            continue;
        }
        let body = read_len_slice(buf, &mut pos)?;
        env.payload = match field {
            2 => Payload::Ping(Nonce::decode(body)?.nonce),
            3 => Payload::Pong(Nonce::decode(body)?.nonce),
            4 => Payload::GetRotStatus,
            5 => Payload::RotStatus(RotStatus::decode(body)?),
            6 => Payload::ControlHello(ControlHello::decode(body)?),
            7 => Payload::ControlHeartbeat(ControlHeartbeat::decode(body)?),
            8 => Payload::ControlSensor(ControlSensor::decode(body)?),
            9 => Payload::ControlFan(ControlFan::decode(body)?),
            10 => Payload::ControlCurvePoint(ControlCurvePoint::decode(body)?),
            11 => Payload::ControlStart(ControlStart::decode(body)?),
            12 => Payload::ControlReading(ControlReading::decode(body)?),
            13 => Payload::ControlFanStatus(ControlFanStatus::decode(body)?),
            _ => continue,
        };
    }
    Some(env)
}

/// Read a length-delimited slice, advancing `pos` past it.
fn read_len_slice<'a>(buf: &'a [u8], pos: &mut usize) -> Option<&'a [u8]> {
    let len = get_varint(buf, pos)? as usize;
    let end = pos.checked_add(len).filter(|p| *p <= buf.len())?;
    let body = &buf[*pos..end];
    *pos = end;
    Some(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roundtrip(env: Envelope) {
        let mut buf = [0u8; 64];
        let n = encode(&env, &mut buf).expect("encode");
        let got = decode(&buf[..n]).expect("decode");
        assert_eq!(env, got);
    }

    #[test]
    fn golden_ping() {
        // Envelope{ seq: 7, ping: Ping{ nonce: 0x1234 } }
        // seq f1 varint: 08 07
        // ping f2 LEN: 12 03  { nonce f1 varint: 08 B4 24 }  (0x1234 = varint B4 24)
        let env = Envelope::new(7, Payload::Ping(0x1234));
        let mut buf = [0u8; 64];
        let n = encode(&env, &mut buf).unwrap();
        assert_eq!(&buf[..n], &[0x08, 0x07, 0x12, 0x03, 0x08, 0xB4, 0x24]);
    }

    #[test]
    fn golden_get_rot_status() {
        // Envelope{ seq: 0, get_rot_status: {} } -> f4 LEN, len 0: 22 00
        let env = Envelope::new(0, Payload::GetRotStatus);
        let mut buf = [0u8; 64];
        let n = encode(&env, &mut buf).unwrap();
        assert_eq!(&buf[..n], &[0x22, 0x00]);
    }

    #[test]
    fn rot_status_defaults_omitted() {
        // All-default RotStatus encodes to an empty body: envelope is f5 LEN 00.
        let env = Envelope::new(1, Payload::RotStatus(RotStatus::default()));
        let mut buf = [0u8; 64];
        let n = encode(&env, &mut buf).unwrap();
        assert_eq!(&buf[..n], &[0x08, 0x01, 0x2A, 0x00]);
    }

    #[test]
    fn roundtrips() {
        roundtrip(Envelope::new(0, Payload::Ping(0)));
        roundtrip(Envelope::new(42, Payload::Pong(0xDEAD_BEEF)));
        roundtrip(Envelope::new(0, Payload::GetRotStatus));
        roundtrip(Envelope::new(
            0xFFFF_FFFF,
            Payload::RotStatus(RotStatus {
                silicon_rev: 0x2750_00A2,
                caliptra_flow_status: 0x0000_080A,
                caliptra_boot_status: 0x1234,
                secure_boot_enabled: false,
                caliptra_rt_ready: true,
            }),
        ));
    }

    #[test]
    fn unknown_fields_skipped() {
        // seq=5, then an unknown field 9 varint, then get_rot_status.
        // 08 05 | 48 63 (f9 varint 0x63) | 22 00
        let buf = [0x08, 0x05, 0x48, 0x63, 0x22, 0x00];
        let env = decode(&buf).unwrap();
        assert_eq!(env.seq, 5);
        assert_eq!(env.payload, Payload::GetRotStatus);
    }

    #[test]
    fn truncated_is_none() {
        assert!(decode(&[0x08]).is_none()); // varint tag with no value
        assert!(decode(&[0x12, 0x05, 0x00]).is_none()); // len says 5, only 1 byte
    }

    #[test]
    fn invalid_is_none() {
        let mut long = [0x80; 11];
        long[0] = 0x08; // seq
        long[10] = 0x02; // the 65th bit
        assert!(decode(&long).is_none());
        long[10] = 0x01;
        assert!(decode(&long).is_some());
        assert!(decode(&[0x00, 0x05]).is_none()); // field number 0
        assert!(decode(&[0x42, 0x02, 0x00, 0x05]).is_none()); // in a ControlSensor
    }

    /// The messages of `testdata/messages.txt`, in its order.
    fn golden() -> [Envelope; 10] {
        let m = |payload| Envelope::new(0, payload);
        [
            Envelope::new(
                7,
                Payload::ControlHello(ControlHello {
                    version: 1,
                    chip: 2600,
                    build: u32::MAX,
                    sensor_kinds: 62,
                    max_sensors: 64,
                    max_fans: 16,
                    checksum: 0xDEAD_BEEF,
                }),
            ),
            m(Payload::ControlHeartbeat(ControlHeartbeat {
                count: u32::MAX,
                uptime_seconds: 86400,
                loop_state: 2,
                host_on: true,
            })),
            m(Payload::ControlHeartbeat(ControlHeartbeat::default())),
            m(Payload::ControlSensor(ControlSensor {
                index: 63,
                kind: 5,
                bus: u32::MAX,
                address: u32::MAX,
                channel: u32::MAX,
                multiplier: i32::MIN,
                divisor: u32::MAX,
                offset: i32::MAX,
                interval_ms: 60_000,
                host_only: true,
            })),
            m(Payload::ControlSensor(ControlSensor {
                kind: 1,
                multiplier: 65,
                divisor: 4,
                interval_ms: 1000,
                ..Default::default()
            })),
            m(Payload::ControlFan(ControlFan {
                index: 1,
                pwm: 2,
                tach: 3,
                input: 4,
                min_duty_percent: 30,
                critical: 93_000,
                points: 2,
            })),
            m(Payload::ControlCurvePoint(ControlCurvePoint {
                fan: 1,
                index: 1,
                input: -40_000,
                duty_percent: 100,
            })),
            m(Payload::ControlStart(ControlStart {
                sensors: 3,
                fans: 1,
                checksum: 0x1234_5678,
            })),
            m(Payload::ControlReading(ControlReading {
                index: 2,
                value: -1500,
                age_ms: 20,
                valid: true,
            })),
            m(Payload::ControlFanStatus(ControlFanStatus {
                index: 1,
                duty_percent: 100,
                rpm: 5000,
                released: true,
                reason: 4,
            })),
        ]
    }

    #[test]
    fn golden_control_messages() {
        let lines: Vec<&str> = include_str!("../testdata/messages.txt")
            .lines()
            .filter(|l| !l.starts_with('#'))
            .collect();
        assert_eq!(lines.len(), golden().len());
        for (line, env) in lines.iter().zip(golden()) {
            let mut buf = [0u8; MAX_CONTROL_LEN];
            let n = encode(&env, &mut buf).expect("encode");
            let hex: String = buf[..n].iter().map(|b| format!("{b:02x}")).collect();
            assert_eq!(hex, line.split(' ').next().unwrap(), "{line}");
            assert_eq!(decode(&buf[..n]), Some(env));
            for short in 0..n {
                assert_eq!(encode(&env, &mut buf[..short]), None);
            }
        }
    }
}
