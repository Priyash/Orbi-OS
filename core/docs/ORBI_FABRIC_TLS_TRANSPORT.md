# Orbi Fabric — mutually authenticated node transport

`platform/orbi-fabric/tls_transport.py` adapts the versioned `FrameCodec` to TLS sockets. Client and server contexts require certificate-chain validation and mutual authentication; TLS 1.2 is the minimum. The peer's single DNS SAN is bound to the expected Orbi node identity before a `PeerSession` is established. Frames remain bounded, versioned, route-bound and sequence-checked. Concurrent sends/receives are serialized independently.

The local integration test creates a short-lived test CA and two node certificates, then exchanges a heartbeat and checkpoint receipt between two local nodes. This proves the host transport path only. Production must replace test issuance with Trust Authority enrollment, hardware-backed private keys, certificate rotation/revocation, QUIC, reconnect/resume and a network-partition-safe lease authority.
