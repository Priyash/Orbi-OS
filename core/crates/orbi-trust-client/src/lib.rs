//! Worker-side Trust Authority RPC client over the bounded Orbi IPC frame.
//!
//! This crate is transport-agnostic. A Microkit backend must implement the
//! mailbox mapping/notification exchange; a host test backend can simulate it.
//! The client never treats a capability reference as a bearer token.
#![forbid(unsafe_code)]

use orbi_ipc::{
    decode, encode, DecodedFrame, Frame, MessageKind, SequenceError, SequenceGuard,
    VerifiedSenderEpoch, MAILBOX_BYTES,
};
use orbi_types::DataClass;

const WIRE_VERSION: u8 = 1;
const MAX_FIELD: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum OperationCode {
    Read = 1,
    Search = 2,
    Write = 3,
    Execute = 4,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthorizationRpc {
    pub grant_id: String,
    pub principal_id: String,
    pub object_type: String,
    pub object_id: String,
    pub operation: OperationCode,
    pub purpose: String,
    pub audience: String,
    pub now_unix: u64,
    pub bytes: u64,
    pub data_class_ceiling: DataClass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Allow {
        remaining_calls: u64,
        remaining_bytes: u64,
    },
    Deny {
        reason: u16,
    },
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RpcError {
    InvalidIdentity,
    InvalidField,
    PayloadTooLarge,
    EncodeFailure,
    TransportUnavailable,
    InvalidResponse,
    WrongCorrelation,
    WrongTask,
    WrongCapability,
    WrongMessageKind,
    WrongDataClass,
    Sequence(SequenceError),
}

pub trait TrustTransport {
    /// One bounded request/response exchange over the pre-provisioned channel.
    /// Implementations must not route through an untrusted host service.
    fn exchange(&mut self, request_frame: &[u8]) -> Result<Vec<u8>, RpcError>;
}

pub struct TrustAuthorityClient<T> {
    task_id: [u8; 16],
    capability_ref: [u8; 32],
    data_class: DataClass,
    outbound_epoch: VerifiedSenderEpoch,
    outbound_sequence: u64,
    inbound_sequence: SequenceGuard,
    transport: T,
}

impl<T: TrustTransport> TrustAuthorityClient<T> {
    pub fn new(
        task_id: [u8; 16],
        capability_ref: [u8; 32],
        data_class: DataClass,
        outbound_epoch: VerifiedSenderEpoch,
        inbound_sequence: SequenceGuard,
        transport: T,
    ) -> Result<Self, RpcError> {
        if task_id.iter().all(|b| *b == 0) || capability_ref.iter().all(|b| *b == 0) {
            return Err(RpcError::InvalidIdentity);
        }
        Ok(Self {
            task_id,
            capability_ref,
            data_class,
            outbound_epoch,
            outbound_sequence: 0,
            inbound_sequence,
            transport,
        })
    }

    pub fn authorize(&mut self, request: &AuthorizationRpc) -> Result<Decision, RpcError> {
        validate_request(request)?;
        if class_rank(request.data_class_ceiling) > class_rank(self.data_class) {
            return Err(RpcError::WrongDataClass);
        }
        let next = self
            .outbound_sequence
            .checked_add(1)
            .ok_or(RpcError::InvalidIdentity)?;
        let payload = encode_request(next, request)?;
        let mut frame_bytes = [0u8; MAILBOX_BYTES];
        let frame = Frame {
            kind: MessageKind::AuthorizeOperation,
            sequence: next,
            task_id: self.task_id,
            capability_ref: self.capability_ref,
            sender_epoch: *epoch_bytes(&self.outbound_epoch),
            data_class: request.data_class_ceiling,
            payload: &payload,
        };
        let frame_len = encode(&frame, &mut frame_bytes).map_err(|_| RpcError::EncodeFailure)?;
        // Consume the outbound sequence before crossing the transport boundary.
        // A timeout/error may mean the Authority received the request; reusing
        // this sequence could turn a retry into a replay.
        self.outbound_sequence = next;
        let response_bytes = self.transport.exchange(&frame_bytes[..frame_len])?;
        if response_bytes.len() > MAILBOX_BYTES {
            return Err(RpcError::InvalidResponse);
        }
        let decoded = decode(&response_bytes).map_err(|_| RpcError::InvalidResponse)?;
        self.validate_response(&decoded, next, request.data_class_ceiling)?;
        self.inbound_sequence
            .accept(&decoded)
            .map_err(RpcError::Sequence)?;
        decode_decision(decoded.payload)
    }

    fn validate_response(
        &self,
        response: &DecodedFrame<'_>,
        correlation: u64,
        expected_class: DataClass,
    ) -> Result<(), RpcError> {
        if response.kind != MessageKind::AuthorizationDecision {
            return Err(RpcError::WrongMessageKind);
        }
        if response.task_id != self.task_id {
            return Err(RpcError::WrongTask);
        }
        if response.capability_ref != self.capability_ref {
            return Err(RpcError::WrongCapability);
        }
        if response.data_class != expected_class
            || class_rank(response.data_class) > class_rank(self.data_class)
        {
            return Err(RpcError::WrongDataClass);
        }
        if response.payload.len() < 10 {
            return Err(RpcError::InvalidResponse);
        }
        let echoed = u64::from_le_bytes(
            response.payload[1..9]
                .try_into()
                .map_err(|_| RpcError::InvalidResponse)?,
        );
        if echoed != correlation {
            return Err(RpcError::WrongCorrelation);
        }
        Ok(())
    }

    pub fn into_transport(self) -> T {
        self.transport
    }
}

fn epoch_bytes(epoch: &VerifiedSenderEpoch) -> &[u8; 16] {
    // VerifiedSenderEpoch intentionally hides its fields. The IPC crate exposes
    // a stable opaque accessor so callers cannot forge an epoch receipt.
    epoch.epoch()
}

fn validate_request(request: &AuthorizationRpc) -> Result<(), RpcError> {
    for value in [
        &request.grant_id,
        &request.principal_id,
        &request.object_type,
        &request.object_id,
        &request.purpose,
        &request.audience,
    ] {
        if value.is_empty() || value.len() > MAX_FIELD || value.chars().any(char::is_control) {
            return Err(RpcError::InvalidField);
        }
    }
    Ok(())
}

fn encode_request(correlation: u64, request: &AuthorizationRpc) -> Result<Vec<u8>, RpcError> {
    let mut out = Vec::with_capacity(128);
    out.push(WIRE_VERSION);
    out.extend_from_slice(&correlation.to_le_bytes());
    out.push(request.operation as u8);
    out.push(class_code(request.data_class_ceiling));
    out.extend_from_slice(&request.now_unix.to_le_bytes());
    out.extend_from_slice(&request.bytes.to_le_bytes());
    for value in [
        &request.grant_id,
        &request.principal_id,
        &request.object_type,
        &request.object_id,
        &request.purpose,
        &request.audience,
    ] {
        if value.len() > u16::MAX as usize {
            return Err(RpcError::PayloadTooLarge);
        }
        out.extend_from_slice(&(value.len() as u16).to_le_bytes());
        out.extend_from_slice(value.as_bytes());
    }
    if out.len() > MAILBOX_BYTES - 128 {
        return Err(RpcError::PayloadTooLarge);
    }
    Ok(out)
}

fn decode_decision(payload: &[u8]) -> Result<Decision, RpcError> {
    if payload.len() < 10 || payload[0] != WIRE_VERSION {
        return Err(RpcError::InvalidResponse);
    }
    let code = payload[9];
    match code {
        0 if payload.len() == 26 => {
            let calls = u64::from_le_bytes(
                payload[10..18]
                    .try_into()
                    .map_err(|_| RpcError::InvalidResponse)?,
            );
            let bytes = u64::from_le_bytes(
                payload[18..26]
                    .try_into()
                    .map_err(|_| RpcError::InvalidResponse)?,
            );
            Ok(Decision::Allow {
                remaining_calls: calls,
                remaining_bytes: bytes,
            })
        }
        1 if payload.len() == 12 => {
            let reason = u16::from_le_bytes(
                payload[10..12]
                    .try_into()
                    .map_err(|_| RpcError::InvalidResponse)?,
            );
            Ok(Decision::Deny { reason })
        }
        2 if payload.len() == 10 => Ok(Decision::Unavailable),
        _ => Err(RpcError::InvalidResponse),
    }
}

fn class_code(class: DataClass) -> u8 {
    match class {
        DataClass::Public => 0,
        DataClass::Personal => 1,
        DataClass::Sensitive => 2,
        DataClass::Restricted => 3,
    }
}
fn class_rank(class: DataClass) -> u8 {
    class_code(class)
}

#[cfg(test)]
mod tests {
    use super::*;
    use orbi_ipc::{Frame, SenderEpochVerifier, VerifiedSenderEpoch};

    struct Epochs;
    impl SenderEpochVerifier for Epochs {
        fn verify(&self, sender: &str, channel: u8, epoch: &[u8; 16], receipt: &str) -> bool {
            (sender == "worker-1" && channel == 1 && *epoch == [1; 16] && receipt == "worker-ok")
                || (sender == "trust_authority"
                    && channel == 1
                    && *epoch == [2; 16]
                    && receipt == "trust-ok")
        }
    }

    struct FakeTransport {
        calls: usize,
    }
    impl TrustTransport for FakeTransport {
        fn exchange(&mut self, request_frame: &[u8]) -> Result<Vec<u8>, RpcError> {
            self.calls += 1;
            let req = decode(request_frame).map_err(|_| RpcError::InvalidResponse)?;
            let correlation = u64::from_le_bytes(req.payload[1..9].try_into().unwrap());
            let mut payload = vec![WIRE_VERSION];
            payload.extend_from_slice(&correlation.to_le_bytes());
            payload.push(0);
            payload.extend_from_slice(&9u64.to_le_bytes());
            payload.extend_from_slice(&4096u64.to_le_bytes());
            let mut out = [0u8; MAILBOX_BYTES];
            let frame = Frame {
                kind: MessageKind::AuthorizationDecision,
                sequence: self.calls as u64,
                task_id: req.task_id,
                capability_ref: req.capability_ref,
                sender_epoch: [2; 16],
                data_class: req.data_class,
                payload: &payload,
            };
            let len = encode(&frame, &mut out).map_err(|_| RpcError::EncodeFailure)?;
            Ok(out[..len].to_vec())
        }
    }

    fn client() -> TrustAuthorityClient<FakeTransport> {
        let worker =
            VerifiedSenderEpoch::verify("worker-1".into(), 1, [1; 16], "worker-ok", &Epochs)
                .unwrap();
        let trust =
            VerifiedSenderEpoch::verify("trust_authority".into(), 1, [2; 16], "trust-ok", &Epochs)
                .unwrap();
        TrustAuthorityClient::new(
            [3; 16],
            [4; 32],
            DataClass::Personal,
            worker,
            SequenceGuard::new(trust),
            FakeTransport { calls: 0 },
        )
        .unwrap()
    }

    fn request() -> AuthorizationRpc {
        AuthorizationRpc {
            grant_id: "g1".into(),
            principal_id: "agent1".into(),
            object_type: "workspace".into(),
            object_id: "space/file".into(),
            operation: OperationCode::Read,
            purpose: "task".into(),
            audience: "worker-1".into(),
            now_unix: 100,
            bytes: 10,
            data_class_ceiling: DataClass::Personal,
        }
    }

    #[test]
    fn rpc_round_trip_accepts_correlated_authority_decision() {
        let mut client = client();
        assert_eq!(
            client.authorize(&request()).unwrap(),
            Decision::Allow {
                remaining_calls: 9,
                remaining_bytes: 4096
            }
        );
    }

    #[test]
    fn rpc_rejects_classification_escalation() {
        let mut client = client();
        let mut req = request();
        req.data_class_ceiling = DataClass::Restricted;
        assert_eq!(client.authorize(&req), Err(RpcError::WrongDataClass));
    }

    #[test]
    fn request_validation_rejects_control_characters() {
        let mut req = request();
        req.purpose = "task\nforged".into();
        assert_eq!(validate_request(&req), Err(RpcError::InvalidField));
    }
}

/// Host-development transport over a pre-created Unix stream. Production
/// deployments must use a channel whose peer identity is established by the
/// platform Trust domain; a Unix socket alone is not an authorization boundary.
#[cfg(unix)]
pub mod unix_transport {
    use super::{RpcError, TrustTransport};
    use orbi_ipc::MAILBOX_BYTES;
    use std::io::{Read, Write};
    use std::os::unix::net::UnixStream;
    use std::time::Duration;

    pub struct UnixStreamTransport {
        stream: UnixStream,
    }

    impl UnixStreamTransport {
        pub fn new(stream: UnixStream, timeout: Duration) -> Result<Self, RpcError> {
            stream
                .set_read_timeout(Some(timeout))
                .map_err(|_| RpcError::TransportUnavailable)?;
            stream
                .set_write_timeout(Some(timeout))
                .map_err(|_| RpcError::TransportUnavailable)?;
            Ok(Self { stream })
        }
    }

    impl TrustTransport for UnixStreamTransport {
        fn exchange(&mut self, request_frame: &[u8]) -> Result<Vec<u8>, RpcError> {
            if request_frame.is_empty() || request_frame.len() > MAILBOX_BYTES {
                return Err(RpcError::PayloadTooLarge);
            }
            let length =
                u32::try_from(request_frame.len()).map_err(|_| RpcError::PayloadTooLarge)?;
            self.stream
                .write_all(&length.to_le_bytes())
                .map_err(|_| RpcError::TransportUnavailable)?;
            self.stream
                .write_all(request_frame)
                .map_err(|_| RpcError::TransportUnavailable)?;
            self.stream
                .flush()
                .map_err(|_| RpcError::TransportUnavailable)?;

            let mut prefix = [0_u8; 4];
            self.stream
                .read_exact(&mut prefix)
                .map_err(|_| RpcError::TransportUnavailable)?;
            let response_length = u32::from_le_bytes(prefix) as usize;
            if response_length == 0 || response_length > MAILBOX_BYTES {
                return Err(RpcError::InvalidResponse);
            }
            let mut response = vec![0_u8; response_length];
            self.stream
                .read_exact(&mut response)
                .map_err(|_| RpcError::TransportUnavailable)?;
            Ok(response)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::thread;

        #[test]
        fn unix_transport_round_trips_one_bounded_frame() {
            let (client, mut server) = UnixStream::pair().unwrap();
            let worker = thread::spawn(move || {
                let mut prefix = [0_u8; 4];
                server.read_exact(&mut prefix).unwrap();
                let length = u32::from_le_bytes(prefix) as usize;
                assert_eq!(length, 3);
                let mut request = vec![0_u8; length];
                server.read_exact(&mut request).unwrap();
                assert_eq!(request, b"req");
                server.write_all(&3_u32.to_le_bytes()).unwrap();
                server.write_all(b"ack").unwrap();
            });
            let mut transport = UnixStreamTransport::new(client, Duration::from_secs(2)).unwrap();
            assert_eq!(transport.exchange(b"req").unwrap(), b"ack");
            worker.join().unwrap();
        }

        #[test]
        fn unix_transport_rejects_empty_and_oversized_frames() {
            let (client, _server) = UnixStream::pair().unwrap();
            let mut transport =
                UnixStreamTransport::new(client, Duration::from_millis(10)).unwrap();
            assert_eq!(transport.exchange(&[]), Err(RpcError::PayloadTooLarge));
            assert_eq!(
                transport.exchange(&vec![0; MAILBOX_BYTES + 1]),
                Err(RpcError::PayloadTooLarge)
            );
        }
    }
}
