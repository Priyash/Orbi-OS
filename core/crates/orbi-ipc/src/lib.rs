//! Bounded, versioned wire frames for Orbi's seL4/shared-memory IPC boundary.
//!
//! This crate only encodes and validates frames. It does not map memory, issue
//! capabilities, send notifications or authenticate the caller. Those actions
//! belong to the trusted Microkit service and channel setup.
#![forbid(unsafe_code)]

use orbi_types::DataClass;
use sha2::{Digest, Sha256};

pub const FRAME_VERSION: u16 = 1;
pub const MAILBOX_BYTES: usize = 4096;
pub const HEADER_BYTES: usize = 128;
pub const MAX_PAYLOAD_BYTES: usize = MAILBOX_BYTES - HEADER_BYTES;
const MAGIC: &[u8; 4] = b"ORBI";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum MessageKind {
    SubmitIntent = 1,
    AdmitTask = 2,
    ContextCapsule = 3,
    ExecuteTool = 4,
    ToolResult = 5,
    ArtifactReady = 6,
    ApprovalRequired = 7,
    CancelTask = 8,
    ReconcileTask = 9,
    FaultReport = 10,
    AuthorizeOperation = 11,
    AuthorizationDecision = 12,
    VerifyHarnessProfile = 13,
    HarnessProfileDecision = 14,
}

impl TryFrom<u16> for MessageKind {
    type Error = FrameError;

    fn try_from(value: u16) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::SubmitIntent),
            2 => Ok(Self::AdmitTask),
            3 => Ok(Self::ContextCapsule),
            4 => Ok(Self::ExecuteTool),
            5 => Ok(Self::ToolResult),
            6 => Ok(Self::ArtifactReady),
            7 => Ok(Self::ApprovalRequired),
            8 => Ok(Self::CancelTask),
            9 => Ok(Self::ReconcileTask),
            10 => Ok(Self::FaultReport),
            11 => Ok(Self::AuthorizeOperation),
            12 => Ok(Self::AuthorizationDecision),
            13 => Ok(Self::VerifyHarnessProfile),
            14 => Ok(Self::HarnessProfileDecision),
            _ => Err(FrameError::UnknownMessageKind),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frame<'a> {
    pub kind: MessageKind,
    pub sequence: u64,
    pub task_id: [u8; 16],
    /// A stable digest/reference to the Trust Authority capability. This is
    /// not a bearer token and grants no authority by itself.
    pub capability_ref: [u8; 32],
    /// Fresh boot/channel epoch provisioned by the Trust Authority.
    pub sender_epoch: [u8; 16],
    pub data_class: DataClass,
    pub payload: &'a [u8],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodedFrame<'a> {
    pub kind: MessageKind,
    pub sequence: u64,
    pub task_id: [u8; 16],
    pub capability_ref: [u8; 32],
    /// Fresh boot/channel epoch provisioned by the Trust Authority.
    pub sender_epoch: [u8; 16],
    pub data_class: DataClass,
    pub payload: &'a [u8],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameError {
    DestinationTooSmall,
    FrameTooLarge,
    InvalidLength,
    InvalidMagic,
    UnsupportedVersion,
    InvalidFlags,
    UnknownMessageKind,
    InvalidSequence,
    InvalidTaskId,
    InvalidSenderEpoch,
    InvalidDataClass,
    NonZeroReservedBytes,
    DigestMismatch,
}

pub fn encode(frame: &Frame<'_>, output: &mut [u8]) -> Result<usize, FrameError> {
    if frame.sequence == 0 {
        return Err(FrameError::InvalidSequence);
    }
    if frame.task_id.iter().all(|byte| *byte == 0) {
        return Err(FrameError::InvalidTaskId);
    }
    if frame.sender_epoch.iter().all(|byte| *byte == 0) {
        return Err(FrameError::InvalidSenderEpoch);
    }
    if frame.payload.len() > MAX_PAYLOAD_BYTES {
        return Err(FrameError::FrameTooLarge);
    }
    let total = HEADER_BYTES
        .checked_add(frame.payload.len())
        .ok_or(FrameError::FrameTooLarge)?;
    if total > MAILBOX_BYTES {
        return Err(FrameError::FrameTooLarge);
    }
    if output.len() < total {
        return Err(FrameError::DestinationTooSmall);
    }

    output[..total].fill(0);
    output[0..4].copy_from_slice(MAGIC);
    output[4..6].copy_from_slice(&FRAME_VERSION.to_le_bytes());
    output[6..8].copy_from_slice(&(frame.kind as u16).to_le_bytes());
    // 8..12: flags reserved; v1 requires zero.
    output[12..20].copy_from_slice(&frame.sequence.to_le_bytes());
    output[20..36].copy_from_slice(&frame.task_id);
    output[36..68].copy_from_slice(&frame.capability_ref);
    output[68..72].copy_from_slice(&(frame.payload.len() as u32).to_le_bytes());
    output[72] = encode_data_class(frame.data_class);
    // 73..80: seven reserved bytes, kept zero for forward compatibility.
    output[80..96].copy_from_slice(&frame.sender_epoch);
    let mut hasher = Sha256::new();
    hasher.update(&output[..96]);
    hasher.update(frame.payload);
    let digest = hasher.finalize();
    output[96..128].copy_from_slice(&digest[..]);
    output[HEADER_BYTES..total].copy_from_slice(frame.payload);
    Ok(total)
}

pub fn decode(input: &[u8]) -> Result<DecodedFrame<'_>, FrameError> {
    if input.len() < HEADER_BYTES {
        return Err(FrameError::InvalidLength);
    }
    if input.len() > MAILBOX_BYTES {
        return Err(FrameError::FrameTooLarge);
    }
    if &input[0..4] != MAGIC {
        return Err(FrameError::InvalidMagic);
    }
    let version = u16::from_le_bytes([input[4], input[5]]);
    if version != FRAME_VERSION {
        return Err(FrameError::UnsupportedVersion);
    }
    if input[8..12] != [0, 0, 0, 0] {
        return Err(FrameError::InvalidFlags);
    }

    let sequence = u64::from_le_bytes(
        input[12..20]
            .try_into()
            .map_err(|_| FrameError::InvalidLength)?,
    );
    if sequence == 0 {
        return Err(FrameError::InvalidSequence);
    }
    let mut task_id = [0_u8; 16];
    task_id.copy_from_slice(&input[20..36]);
    if task_id.iter().all(|byte| *byte == 0) {
        return Err(FrameError::InvalidTaskId);
    }
    let mut capability_ref = [0_u8; 32];
    capability_ref.copy_from_slice(&input[36..68]);
    let mut sender_epoch = [0_u8; 16];
    sender_epoch.copy_from_slice(&input[80..96]);
    if sender_epoch.iter().all(|byte| *byte == 0) {
        return Err(FrameError::InvalidSenderEpoch);
    }
    let payload_len = u32::from_le_bytes(
        input[68..72]
            .try_into()
            .map_err(|_| FrameError::InvalidLength)?,
    ) as usize;
    if payload_len > MAX_PAYLOAD_BYTES {
        return Err(FrameError::FrameTooLarge);
    }
    if input.len() != HEADER_BYTES + payload_len {
        return Err(FrameError::InvalidLength);
    }
    if input[73..80].iter().any(|byte| *byte != 0) {
        return Err(FrameError::NonZeroReservedBytes);
    }
    let data_class = decode_data_class(input[72])?;
    let kind = MessageKind::try_from(u16::from_le_bytes([input[6], input[7]]))?;
    let payload = &input[HEADER_BYTES..];
    let mut hasher = Sha256::new();
    hasher.update(&input[..96]);
    hasher.update(payload);
    let digest = hasher.finalize();
    if digest[..] != input[96..128] {
        return Err(FrameError::DigestMismatch);
    }

    Ok(DecodedFrame {
        kind,
        sequence,
        task_id,
        capability_ref,
        sender_epoch,
        data_class,
        payload,
    })
}

/// Verifier boundary for a sender epoch provisioned by the Trust Authority.
/// A production implementation validates a signed, channel-bound epoch receipt
/// and rejects epochs that have been revoked or superseded.
pub trait SenderEpochVerifier {
    fn verify(
        &self,
        sender_id: &str,
        channel_id: u8,
        sender_epoch: &[u8; 16],
        authorization_receipt: &str,
    ) -> bool;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedSenderEpoch {
    sender_id: String,
    channel_id: u8,
    sender_epoch: [u8; 16],
}

impl VerifiedSenderEpoch {
    pub fn verify<V: SenderEpochVerifier>(
        sender_id: String,
        channel_id: u8,
        sender_epoch: [u8; 16],
        authorization_receipt: &str,
        verifier: &V,
    ) -> Result<Self, SequenceError> {
        if sender_id.trim().is_empty()
            || sender_id.len() > 128
            || channel_id >= 63
            || sender_epoch.iter().all(|byte| *byte == 0)
            || authorization_receipt.trim().is_empty()
            || !verifier.verify(&sender_id, channel_id, &sender_epoch, authorization_receipt)
        {
            return Err(SequenceError::UnverifiedSenderEpoch);
        }
        Ok(Self {
            sender_id,
            channel_id,
            sender_epoch,
        })
    }

    /// Opaque verified epoch for outbound frame construction.
    pub fn epoch(&self) -> &[u8; 16] {
        &self.sender_epoch
    }
}

/// A single-producer/single-consumer mailbox must not overwrite an unacknowledged
/// frame. This guard enforces monotonic, gap-free sequence numbers for one
/// Trust-Authority-verified sender/channel boot epoch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SequenceGuard {
    sender_id: String,
    channel_id: u8,
    sender_epoch: [u8; 16],
    last_sequence: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SequenceError {
    UnverifiedSenderEpoch,
    WrongSenderEpoch,
    ReplayOrOutOfOrder,
    SequenceGap,
    Exhausted,
}

impl SequenceGuard {
    pub fn new(epoch: VerifiedSenderEpoch) -> Self {
        Self {
            sender_id: epoch.sender_id,
            channel_id: epoch.channel_id,
            sender_epoch: epoch.sender_epoch,
            last_sequence: 0,
        }
    }

    pub fn sender_id(&self) -> &str {
        &self.sender_id
    }

    pub fn channel_id(&self) -> u8 {
        self.channel_id
    }

    /// Opaque verified sender epoch for frame construction.
    pub fn epoch(&self) -> &[u8; 16] {
        &self.sender_epoch
    }

    /// The channel's peer identity is fixed at setup. The frame epoch must match
    /// that verified peer epoch and the sequence must be exactly next.
    pub fn accept(&mut self, frame: &DecodedFrame<'_>) -> Result<(), SequenceError> {
        if frame.sender_epoch != self.sender_epoch {
            return Err(SequenceError::WrongSenderEpoch);
        }
        if frame.sequence <= self.last_sequence {
            return Err(SequenceError::ReplayOrOutOfOrder);
        }
        let expected = self
            .last_sequence
            .checked_add(1)
            .ok_or(SequenceError::Exhausted)?;
        if frame.sequence != expected {
            return Err(SequenceError::SequenceGap);
        }
        self.last_sequence = frame.sequence;
        Ok(())
    }
}

fn encode_data_class(value: DataClass) -> u8 {
    match value {
        DataClass::Public => 0,
        DataClass::Personal => 1,
        DataClass::Sensitive => 2,
        DataClass::Restricted => 3,
    }
}

fn decode_data_class(value: u8) -> Result<DataClass, FrameError> {
    match value {
        0 => Ok(DataClass::Public),
        1 => Ok(DataClass::Personal),
        2 => Ok(DataClass::Sensitive),
        3 => Ok(DataClass::Restricted),
        _ => Err(FrameError::InvalidDataClass),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_frame<'a>(payload: &'a [u8]) -> Frame<'a> {
        Frame {
            kind: MessageKind::ContextCapsule,
            sequence: 1,
            task_id: [7; 16],
            capability_ref: [9; 32],
            sender_epoch: [4; 16],
            data_class: DataClass::Sensitive,
            payload,
        }
    }

    #[test]
    fn frame_round_trip_preserves_binding_metadata_and_payload() {
        let payload = b"bounded context capsule";
        let mut bytes = [0_u8; MAILBOX_BYTES];
        let written = encode(&sample_frame(payload), &mut bytes).expect("encode");
        let decoded = decode(&bytes[..written]).expect("decode");
        assert_eq!(decoded.kind, MessageKind::ContextCapsule);
        assert_eq!(decoded.sequence, 1);
        assert_eq!(decoded.task_id, [7; 16]);
        assert_eq!(decoded.capability_ref, [9; 32]);
        assert_eq!(decoded.sender_epoch, [4; 16]);
        assert_eq!(decoded.data_class, DataClass::Sensitive);
        assert_eq!(decoded.payload, payload);
    }

    #[test]
    fn payload_tampering_is_detected() {
        let mut bytes = [0_u8; MAILBOX_BYTES];
        let written = encode(&sample_frame(b"original"), &mut bytes).expect("encode");
        bytes[HEADER_BYTES] ^= 1;
        assert_eq!(decode(&bytes[..written]), Err(FrameError::DigestMismatch));
    }

    #[test]
    fn exact_frame_length_is_required() {
        let mut bytes = [0_u8; MAILBOX_BYTES];
        let written = encode(&sample_frame(b"payload"), &mut bytes).expect("encode");
        bytes[written] = 1;
        assert_eq!(
            decode(&bytes[..written + 1]),
            Err(FrameError::InvalidLength)
        );
    }

    #[test]
    fn oversized_payload_and_zero_task_id_are_rejected() {
        let payload = vec![0_u8; MAX_PAYLOAD_BYTES + 1];
        let mut bytes = [0_u8; MAILBOX_BYTES];
        assert_eq!(
            encode(&sample_frame(&payload), &mut bytes),
            Err(FrameError::FrameTooLarge)
        );
        let mut invalid = sample_frame(b"x");
        invalid.task_id = [0; 16];
        assert_eq!(encode(&invalid, &mut bytes), Err(FrameError::InvalidTaskId));
        let mut invalid = sample_frame(b"x");
        invalid.sender_epoch = [0; 16];
        assert_eq!(
            encode(&invalid, &mut bytes),
            Err(FrameError::InvalidSenderEpoch)
        );
    }

    struct TestEpochVerifier;
    impl SenderEpochVerifier for TestEpochVerifier {
        fn verify(&self, sender_id: &str, channel_id: u8, epoch: &[u8; 16], receipt: &str) -> bool {
            sender_id == "agent_supervisor"
                && channel_id == 3
                && *epoch == [4; 16]
                && receipt == "trusted-test-epoch"
        }
    }

    #[test]
    fn sequence_guard_requires_verified_epoch_and_blocks_replay_and_gaps() {
        assert_eq!(
            VerifiedSenderEpoch::verify(
                "agent_supervisor".into(),
                3,
                [4; 16],
                "spoofed",
                &TestEpochVerifier
            )
            .err(),
            Some(SequenceError::UnverifiedSenderEpoch)
        );
        let epoch = VerifiedSenderEpoch::verify(
            "agent_supervisor".into(),
            3,
            [4; 16],
            "trusted-test-epoch",
            &TestEpochVerifier,
        )
        .expect("verified epoch");
        let mut guard = SequenceGuard::new(epoch);
        let mut bytes = [0_u8; MAILBOX_BYTES];
        let written = encode(&sample_frame(b"one"), &mut bytes).expect("encode");
        let first = decode(&bytes[..written]).expect("decode");
        assert_eq!(guard.accept(&first), Ok(()));
        assert_eq!(guard.accept(&first), Err(SequenceError::ReplayOrOutOfOrder));

        let mut second_frame = sample_frame(b"two");
        second_frame.sequence = 3;
        let written = encode(&second_frame, &mut bytes).expect("encode");
        let gap = decode(&bytes[..written]).expect("decode");
        assert_eq!(guard.accept(&gap), Err(SequenceError::SequenceGap));

        let mut wrong_epoch = sample_frame(b"wrong epoch");
        wrong_epoch.sequence = 2;
        wrong_epoch.sender_epoch = [5; 16];
        let written = encode(&wrong_epoch, &mut bytes).expect("encode");
        let wrong = decode(&bytes[..written]).expect("decode");
        assert_eq!(guard.accept(&wrong), Err(SequenceError::WrongSenderEpoch));

        let mut second_frame = sample_frame(b"two");
        second_frame.sequence = 2;
        let written = encode(&second_frame, &mut bytes).expect("encode");
        let second = decode(&bytes[..written]).expect("decode");
        assert_eq!(guard.accept(&second), Ok(()));
    }
}
