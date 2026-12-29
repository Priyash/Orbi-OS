"""Bounded, versioned Orbi Fabric peer protocol reference.

This is a transport-independent protocol state machine. Production deployments
must carry frames over mutually authenticated TLS/QUIC and provide a hardware-
backed PeerAuthenticator; this module does not implement cryptography.
"""
from __future__ import annotations

from dataclasses import dataclass
import json
import re
import struct
from typing import Protocol


class ProtocolError(ValueError):
    pass


_ID = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._:-]{0,127}$")


class PeerAuthenticator(Protocol):
    def verify_session(self, peer_id: str, proof: bytes) -> bool: ...


@dataclass(frozen=True)
class PeerFrame:
    version: int
    sender: str
    recipient: str
    sequence: int
    message_id: str
    kind: str
    payload: dict


class FrameCodec:
    VERSION = 1
    MAX_FRAME_BYTES = 1024 * 1024
    MAX_PAYLOAD_BYTES = MAX_FRAME_BYTES - 512
    ALLOWED_KINDS = frozenset({"heartbeat", "capability_query", "placement_offer",
                               "checkpoint_offer", "checkpoint_chunk", "checkpoint_receipt",
                               "space_status", "revoke"})

    @classmethod
    def encode(cls, frame: PeerFrame) -> bytes:
        cls._validate(frame)
        body = json.dumps({"v": frame.version, "from": frame.sender, "to": frame.recipient,
                           "seq": frame.sequence, "id": frame.message_id, "kind": frame.kind,
                           "payload": frame.payload}, sort_keys=True, separators=(",", ":"),
                          ensure_ascii=True, allow_nan=False).encode("utf-8")
        if len(body) > cls.MAX_PAYLOAD_BYTES:
            raise ProtocolError("frame payload exceeds limit")
        return struct.pack("!I", len(body)) + body

    @classmethod
    def decode(cls, wire: bytes) -> PeerFrame:
        if not isinstance(wire, bytes) or len(wire) < 4 or len(wire) > cls.MAX_FRAME_BYTES + 4:
            raise ProtocolError("invalid frame length")
        declared = struct.unpack("!I", wire[:4])[0]
        if declared != len(wire) - 4 or declared > cls.MAX_PAYLOAD_BYTES:
            raise ProtocolError("length prefix mismatch or frame too large")
        def pairs(items):
            result = {}
            for key, value in items:
                if key in result:
                    raise ProtocolError("duplicate JSON key")
                result[key] = value
            return result
        try:
            raw = json.loads(wire[4:].decode("utf-8"), object_pairs_hook=pairs,
                             parse_constant=lambda _: (_ for _ in ()).throw(ProtocolError("non-finite number")))
        except (UnicodeDecodeError, json.JSONDecodeError) as exc:
            raise ProtocolError("malformed frame JSON") from exc
        if not isinstance(raw, dict) or set(raw) != {"v", "from", "to", "seq", "id", "kind", "payload"}:
            raise ProtocolError("unexpected frame fields")
        frame = PeerFrame(raw["v"], raw["from"], raw["to"], raw["seq"], raw["id"], raw["kind"], raw["payload"])
        cls._validate(frame)
        return frame

    @classmethod
    def _validate(cls, f: PeerFrame) -> None:
        if (not isinstance(f.version, int) or isinstance(f.version, bool) or f.version != cls.VERSION
                or not isinstance(f.sequence, int) or isinstance(f.sequence, bool) or f.sequence < 1):
            raise ProtocolError("unsupported version or sequence")
        if not all(isinstance(x, str) and _ID.fullmatch(x) for x in (f.sender, f.recipient, f.message_id)):
            raise ProtocolError("invalid frame identity")
        if f.sender == f.recipient or not isinstance(f.kind, str) or f.kind not in cls.ALLOWED_KINDS:
            raise ProtocolError("invalid peer route or message kind")
        if not isinstance(f.payload, dict):
            raise ProtocolError("payload must be an object")
        try:
            encoded = json.dumps(f.payload, allow_nan=False, separators=(",", ":")).encode()
        except (TypeError, ValueError) as exc:
            raise ProtocolError("payload is not strict JSON") from exc
        if len(encoded) > cls.MAX_PAYLOAD_BYTES:
            raise ProtocolError("payload exceeds limit")


class PeerSession:
    """Authenticated peer session with strict monotonic sequence enforcement."""
    def __init__(self, local_node_id: str, authenticator: PeerAuthenticator):
        if not isinstance(local_node_id, str) or not _ID.fullmatch(local_node_id):
            raise ProtocolError("invalid local node identity")
        self.local_node_id = local_node_id
        self.authenticator = authenticator
        self.peer_id: str | None = None
        self.last_sequence = 0

    def establish(self, peer_id: str, proof: bytes) -> None:
        if not isinstance(peer_id, str) or not _ID.fullmatch(peer_id) or peer_id == self.local_node_id:
            raise ProtocolError("invalid peer identity")
        if not isinstance(proof, bytes) or not proof or len(proof) > 4096:
            raise ProtocolError("invalid session proof")
        if not self.authenticator.verify_session(peer_id, proof):
            raise ProtocolError("peer authentication failed")
        self.peer_id, self.last_sequence = peer_id, 0

    def accept(self, wire: bytes) -> PeerFrame:
        if self.peer_id is None:
            raise ProtocolError("peer session is not established")
        frame = FrameCodec.decode(wire)
        if frame.sender != self.peer_id or frame.recipient != self.local_node_id:
            raise ProtocolError("frame peer binding mismatch")
        if frame.sequence <= self.last_sequence:
            raise ProtocolError("replayed or out-of-order frame")
        self.last_sequence = frame.sequence
        return frame

    def close(self) -> None:
        self.peer_id = None
        self.last_sequence = 0
