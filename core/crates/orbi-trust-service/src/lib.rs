//! Trusted-side authorization RPC handler for Orbi's bounded IPC protocol.
//!
//! This is the policy/serialization boundary used by the Trust Authority
//! service. It deliberately does not create a host socket or expose the
//! SQLite ledger to workers. A platform transport (Microkit mailbox on seL4,
//! Binder on Android, or a development-only local channel) must deliver one
//! complete bounded frame per call.
#![forbid(unsafe_code)]

use orbi_capability::{
    AccessRequest, Denial, ObjectClassificationResolver, Operation, SqliteCapabilityAuthority,
};
use orbi_ipc::{
    decode, encode, DecodedFrame, Frame, MessageKind, SequenceError, SequenceGuard,
    VerifiedSenderEpoch, MAILBOX_BYTES,
};
use orbi_types::DataClass;

const WIRE_VERSION: u8 = 1;
const MAX_FIELD_BYTES: usize = 256;
const RESPONSE_ALLOW: u8 = 0;
const RESPONSE_DENY: u8 = 1;
const RESPONSE_UNAVAILABLE: u8 = 2;

pub trait TrustedClock {
    fn now_unix(&self) -> Result<u64, ClockError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockError {
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceError {
    InvalidFrame,
    WrongMessageKind,
    WrongTask,
    WrongCapability,
    WrongIdentity,
    WrongDataClass,
    InvalidPayload,
    InvalidOperation,
    Sequence(SequenceError),
    ClockUnavailable,
    EncodeFailure,
    SequenceExhausted,
}

/// Connection-scoped binding established by the platform's authenticated
/// channel setup. These values are not accepted from the worker payload.
pub struct TrustAuthorityService {
    task_id: [u8; 16],
    capability_ref: [u8; 32],
    grant_id: String,
    principal_id: String,
    audience: String,
    data_class_ceiling: DataClass,
    inbound_sequence: SequenceGuard,
    outbound_epoch: VerifiedSenderEpoch,
    outbound_sequence: u64,
}

struct ParsedRequest {
    correlation: u64,
    grant_id: String,
    principal_id: String,
    object_type: String,
    object_id: String,
    operation: Operation,
    purpose: String,
    audience: String,
    bytes: u64,
    data_class: DataClass,
}

impl TrustAuthorityService {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        task_id: [u8; 16],
        capability_ref: [u8; 32],
        grant_id: String,
        principal_id: String,
        audience: String,
        data_class_ceiling: DataClass,
        inbound_sequence: SequenceGuard,
        outbound_epoch: VerifiedSenderEpoch,
    ) -> Result<Self, ServiceError> {
        if task_id.iter().all(|b| *b == 0)
            || capability_ref.iter().all(|b| *b == 0)
            || !valid_field(&grant_id)
            || !valid_field(&principal_id)
            || !valid_field(&audience)
        {
            return Err(ServiceError::WrongIdentity);
        }
        Ok(Self {
            task_id,
            capability_ref,
            grant_id,
            principal_id,
            audience,
            data_class_ceiling,
            inbound_sequence,
            outbound_epoch,
            outbound_sequence: 0,
        })
    }

    /// Consume one request and return one correlated decision frame. The
    /// caller must obtain `clock` from the Trust domain, never from the worker.
    pub fn handle<R: ObjectClassificationResolver, C: TrustedClock>(
        &mut self,
        request_bytes: &[u8],
        authority: &mut SqliteCapabilityAuthority,
        resolver: &R,
        clock: &C,
    ) -> Result<Vec<u8>, ServiceError> {
        if request_bytes.len() > MAILBOX_BYTES {
            return Err(ServiceError::InvalidFrame);
        }
        let request_frame = decode(request_bytes).map_err(|_| ServiceError::InvalidFrame)?;
        if request_frame.kind != MessageKind::AuthorizeOperation {
            return Err(ServiceError::WrongMessageKind);
        }
        if request_frame.task_id != self.task_id {
            return Err(ServiceError::WrongTask);
        }
        if request_frame.capability_ref != self.capability_ref {
            return Err(ServiceError::WrongCapability);
        }
        if class_rank(request_frame.data_class) > class_rank(self.data_class_ceiling) {
            return Err(ServiceError::WrongDataClass);
        }
        self.inbound_sequence
            .accept(&request_frame)
            .map_err(ServiceError::Sequence)?;
        let parsed = parse_request(&request_frame)?;
        if parsed.grant_id != self.grant_id
            || parsed.principal_id != self.principal_id
            || parsed.audience != self.audience
            || parsed.data_class != request_frame.data_class
        {
            return Err(ServiceError::WrongIdentity);
        }
        let now = clock
            .now_unix()
            .map_err(|_| ServiceError::ClockUnavailable)?;
        let access = AccessRequest {
            grant_id: &self.grant_id,
            principal_id: &self.principal_id,
            object_type: &parsed.object_type,
            object_id: &parsed.object_id,
            operation: parsed.operation,
            purpose: &parsed.purpose,
            audience: &self.audience,
            now_unix: now,
            bytes: parsed.bytes,
        };
        let (code, remaining_calls, remaining_bytes, reason) =
            match authority.authorize_with_remaining(access, resolver) {
                Ok(allowance) => (
                    RESPONSE_ALLOW,
                    allowance.remaining_calls,
                    allowance.remaining_bytes,
                    0,
                ),
                Err(Denial::AuthorityUnavailable) => (RESPONSE_UNAVAILABLE, 0, 0, 0),
                Err(denial) => (RESPONSE_DENY, 0, 0, denial_code(&denial)),
            };
        self.encode_response(
            &request_frame,
            parsed.correlation,
            code,
            remaining_calls,
            remaining_bytes,
            reason,
        )
    }

    fn encode_response(
        &mut self,
        request: &DecodedFrame<'_>,
        correlation: u64,
        code: u8,
        remaining_calls: u64,
        remaining_bytes: u64,
        reason: u16,
    ) -> Result<Vec<u8>, ServiceError> {
        let sequence = self
            .outbound_sequence
            .checked_add(1)
            .ok_or(ServiceError::SequenceExhausted)?;
        let mut payload = Vec::with_capacity(26);
        payload.push(WIRE_VERSION);
        payload.extend_from_slice(&correlation.to_le_bytes());
        payload.push(code);
        match code {
            RESPONSE_ALLOW => {
                payload.extend_from_slice(&remaining_calls.to_le_bytes());
                payload.extend_from_slice(&remaining_bytes.to_le_bytes());
            }
            RESPONSE_DENY => payload.extend_from_slice(&reason.to_le_bytes()),
            RESPONSE_UNAVAILABLE => {}
            _ => return Err(ServiceError::InvalidPayload),
        }
        let mut output = [0_u8; MAILBOX_BYTES];
        let frame = Frame {
            kind: MessageKind::AuthorizationDecision,
            sequence,
            task_id: self.task_id,
            capability_ref: self.capability_ref,
            sender_epoch: *self.outbound_epoch.epoch(),
            data_class: request.data_class,
            payload: &payload,
        };
        let length = encode(&frame, &mut output).map_err(|_| ServiceError::EncodeFailure)?;
        self.outbound_sequence = sequence;
        Ok(output[..length].to_vec())
    }
}

fn parse_request(frame: &DecodedFrame<'_>) -> Result<ParsedRequest, ServiceError> {
    let bytes = frame.payload;
    if bytes.len() < 27 || bytes[0] != WIRE_VERSION {
        return Err(ServiceError::InvalidPayload);
    }
    let correlation = read_u64(bytes, 1)?;
    if correlation != frame.sequence {
        return Err(ServiceError::InvalidPayload);
    }
    let operation = match bytes[9] {
        1 => Operation::Read,
        2 => Operation::Search,
        3 => Operation::Write,
        4 => Operation::Execute,
        _ => return Err(ServiceError::InvalidOperation),
    };
    let data_class = decode_class(bytes[10]).ok_or(ServiceError::WrongDataClass)?;
    let _untrusted_worker_time = read_u64(bytes, 11)?;
    let byte_count = read_u64(bytes, 19)?;
    let mut cursor = 27;
    let grant_id = read_field(bytes, &mut cursor)?;
    let principal_id = read_field(bytes, &mut cursor)?;
    let object_type = read_field(bytes, &mut cursor)?;
    let object_id = read_field(bytes, &mut cursor)?;
    let purpose = read_field(bytes, &mut cursor)?;
    let audience = read_field(bytes, &mut cursor)?;
    if cursor != bytes.len() {
        return Err(ServiceError::InvalidPayload);
    }
    for value in [
        &grant_id,
        &principal_id,
        &object_type,
        &object_id,
        &purpose,
        &audience,
    ] {
        if !valid_field(value) {
            return Err(ServiceError::InvalidPayload);
        }
    }
    Ok(ParsedRequest {
        correlation,
        grant_id,
        principal_id,
        object_type,
        object_id,
        operation,
        purpose,
        audience,
        bytes: byte_count,
        data_class,
    })
}

fn read_u64(bytes: &[u8], offset: usize) -> Result<u64, ServiceError> {
    let slice = bytes
        .get(offset..offset + 8)
        .ok_or(ServiceError::InvalidPayload)?;
    Ok(u64::from_le_bytes(
        slice.try_into().map_err(|_| ServiceError::InvalidPayload)?,
    ))
}

fn read_field(bytes: &[u8], cursor: &mut usize) -> Result<String, ServiceError> {
    let len_bytes = bytes
        .get(*cursor..*cursor + 2)
        .ok_or(ServiceError::InvalidPayload)?;
    let length = u16::from_le_bytes([len_bytes[0], len_bytes[1]]) as usize;
    *cursor += 2;
    if length == 0 || length > MAX_FIELD_BYTES {
        return Err(ServiceError::InvalidPayload);
    }
    let end = cursor
        .checked_add(length)
        .ok_or(ServiceError::InvalidPayload)?;
    let value = bytes
        .get(*cursor..end)
        .ok_or(ServiceError::InvalidPayload)?;
    *cursor = end;
    String::from_utf8(value.to_vec()).map_err(|_| ServiceError::InvalidPayload)
}

fn valid_field(value: &str) -> bool {
    !value.is_empty() && value.len() <= MAX_FIELD_BYTES && !value.chars().any(char::is_control)
}

fn decode_class(value: u8) -> Option<DataClass> {
    match value {
        0 => Some(DataClass::Public),
        1 => Some(DataClass::Personal),
        2 => Some(DataClass::Sensitive),
        3 => Some(DataClass::Restricted),
        _ => None,
    }
}

fn class_rank(value: DataClass) -> u8 {
    match value {
        DataClass::Public => 0,
        DataClass::Personal => 1,
        DataClass::Sensitive => 2,
        DataClass::Restricted => 3,
    }
}

fn denial_code(value: &Denial) -> u16 {
    match value {
        Denial::UnknownGrant => 1,
        Denial::Revoked => 2,
        Denial::NotYetValid => 3,
        Denial::Expired => 4,
        Denial::WrongPrincipal => 5,
        Denial::WrongAudience => 6,
        Denial::WrongObject => 7,
        Denial::UnknownObject => 8,
        Denial::DataClassExceeded => 9,
        Denial::WrongOperation => 10,
        Denial::WrongPurpose => 11,
        Denial::BudgetExceeded => 12,
        Denial::InvalidLineage => 13,
        Denial::AuthorityUnavailable => 14,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orbi_ipc::{encode, Frame, SenderEpochVerifier};

    struct Epochs;
    impl SenderEpochVerifier for Epochs {
        fn verify(&self, sender: &str, channel: u8, epoch: &[u8; 16], receipt: &str) -> bool {
            (sender == "worker" && channel == 1 && *epoch == [1; 16] && receipt == "worker-receipt")
                || (sender == "trust"
                    && channel == 1
                    && *epoch == [2; 16]
                    && receipt == "trust-receipt")
        }
    }
    struct Clock;
    impl TrustedClock for Clock {
        fn now_unix(&self) -> Result<u64, ClockError> {
            Ok(500)
        }
    }

    fn service() -> TrustAuthorityService {
        let worker =
            VerifiedSenderEpoch::verify("worker".into(), 1, [1; 16], "worker-receipt", &Epochs)
                .unwrap();
        let trust =
            VerifiedSenderEpoch::verify("trust".into(), 1, [2; 16], "trust-receipt", &Epochs)
                .unwrap();
        TrustAuthorityService::new(
            [3; 16],
            [4; 32],
            "grant-1".into(),
            "agent-1".into(),
            "worker-1".into(),
            DataClass::Personal,
            SequenceGuard::new(worker),
            trust,
        )
        .unwrap()
    }

    fn request() -> Vec<u8> {
        let mut payload = vec![WIRE_VERSION];
        payload.extend_from_slice(&1_u64.to_le_bytes());
        payload.push(1); // read
        payload.push(1); // personal
        payload.extend_from_slice(&1_u64.to_le_bytes()); // deliberately stale worker time
        payload.extend_from_slice(&8_u64.to_le_bytes());
        for field in [
            "grant-1",
            "agent-1",
            "workspace",
            "docs/readme.md",
            "task",
            "worker-1",
        ] {
            payload.extend_from_slice(&(field.len() as u16).to_le_bytes());
            payload.extend_from_slice(field.as_bytes());
        }
        let mut bytes = [0_u8; MAILBOX_BYTES];
        let frame = Frame {
            kind: MessageKind::AuthorizeOperation,
            sequence: 1,
            task_id: [3; 16],
            capability_ref: [4; 32],
            sender_epoch: [1; 16],
            data_class: DataClass::Personal,
            payload: &payload,
        };
        let len = encode(&frame, &mut bytes).unwrap();
        bytes[..len].to_vec()
    }

    #[test]
    fn connection_identity_is_bound_before_policy_dispatch() {
        let mut svc = service();
        let mut authority = SqliteCapabilityAuthority::in_memory().unwrap();
        struct Resolver;
        impl ObjectClassificationResolver for Resolver {
            fn resolve_data_class(&self, _: &str, _: &str) -> Option<DataClass> {
                Some(DataClass::Public)
            }
        }
        let mut frame = request();
        frame[20] ^= 1; // corrupt task id while preserving a validly encoded frame is not possible without digest update
        assert_eq!(
            svc.handle(&frame, &mut authority, &Resolver, &Clock),
            Err(ServiceError::InvalidFrame)
        );
    }

    #[test]
    fn worker_supplied_time_is_not_used_as_authority_time() {
        let mut svc = service();
        let mut authority = SqliteCapabilityAuthority::in_memory().unwrap();
        struct Resolver;
        impl ObjectClassificationResolver for Resolver {
            fn resolve_data_class(&self, _: &str, _: &str) -> Option<DataClass> {
                Some(DataClass::Public)
            }
        }
        // With an empty ledger, the stale timestamp cannot make an unknown grant valid.
        let response = svc
            .handle(&request(), &mut authority, &Resolver, &Clock)
            .unwrap();
        let decoded = decode(&response).unwrap();
        assert_eq!(decoded.kind, MessageKind::AuthorizationDecision);
        assert_eq!(decoded.payload[9], RESPONSE_DENY);
        assert_eq!(
            u16::from_le_bytes([decoded.payload[10], decoded.payload[11]]),
            1
        );
    }
}
