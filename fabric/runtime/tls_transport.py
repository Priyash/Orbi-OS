"""Mutually-authenticated TLS transport adapter for Orbi Fabric peer frames."""
from __future__ import annotations
import socket, ssl, struct, threading
from node_protocol import FrameCodec, PeerFrame, PeerSession, ProtocolError

class TlsTransportError(ConnectionError): pass
class _TlsCertificateAuthenticator:
    def verify_session(self, peer_id: str, proof: bytes) -> bool: return bool(proof)

def _peer_identity(tls: ssl.SSLSocket) -> str:
    cert=tls.getpeercert()
    names=[value for kind,value in cert.get("subjectAltName",()) if kind=="DNS"]
    if len(names)!=1: raise TlsTransportError("peer certificate must contain exactly one DNS identity")
    return names[0]

def _read_exact(sock: ssl.SSLSocket, size: int) -> bytes:
    chunks=[]; remaining=size
    while remaining:
        part=sock.recv(remaining)
        if not part: raise TlsTransportError("peer closed connection mid-frame")
        chunks.append(part); remaining-=len(part)
    return b"".join(chunks)

class TlsPeerConnection:
    def __init__(self, tls: ssl.SSLSocket, local_node_id: str, expected_peer_id: str):
        if tls.context.verify_mode != ssl.CERT_REQUIRED: raise TlsTransportError("mutual TLS is mandatory")
        actual=_peer_identity(tls)
        if actual!=expected_peer_id: raise TlsTransportError("certificate identity does not match expected peer")
        self.tls=tls; self.local_node_id=local_node_id; self.peer_id=actual; self.tx_sequence=0
        self.session=PeerSession(local_node_id,_TlsCertificateAuthenticator())
        self.session.establish(actual,b"tls-verified-peer-certificate")
        self._send_lock=threading.Lock(); self._receive_lock=threading.Lock()
    def send(self, kind: str, payload: dict, message_id: str) -> None:
        with self._send_lock:
            next_sequence=self.tx_sequence+1
            frame=PeerFrame(FrameCodec.VERSION,self.local_node_id,self.peer_id,next_sequence,message_id,kind,payload)
            wire=FrameCodec.encode(frame)
            self.tls.sendall(wire)
            self.tx_sequence=next_sequence
    def receive(self) -> PeerFrame:
        with self._receive_lock:
            prefix=_read_exact(self.tls,4); size=struct.unpack("!I",prefix)[0]
            if not 1<=size<=FrameCodec.MAX_PAYLOAD_BYTES: raise TlsTransportError("frame length outside policy")
            return self.session.accept(prefix+_read_exact(self.tls,size))
    def close(self) -> None:
        self.session.close()
        try: self.tls.shutdown(socket.SHUT_RDWR)
        except OSError: pass
        self.tls.close()

def make_client_context(ca_file: str, cert_file: str, key_file: str) -> ssl.SSLContext:
    ctx=ssl.create_default_context(ssl.Purpose.SERVER_AUTH,cafile=ca_file)
    ctx.minimum_version=ssl.TLSVersion.TLSv1_2; ctx.verify_mode=ssl.CERT_REQUIRED; ctx.check_hostname=True
    ctx.load_cert_chain(certfile=cert_file,keyfile=key_file)
    return ctx

def make_server_context(ca_file: str, cert_file: str, key_file: str) -> ssl.SSLContext:
    ctx=ssl.create_default_context(ssl.Purpose.CLIENT_AUTH)
    ctx.minimum_version=ssl.TLSVersion.TLSv1_2; ctx.load_verify_locations(cafile=ca_file); ctx.verify_mode=ssl.CERT_REQUIRED
    ctx.load_cert_chain(certfile=cert_file,keyfile=key_file)
    return ctx

def accept_peer(listener: socket.socket, context: ssl.SSLContext, local_node_id: str, expected_peer_id: str) -> TlsPeerConnection:
    raw,_=listener.accept()
    try: return TlsPeerConnection(context.wrap_socket(raw,server_side=True),local_node_id,expected_peer_id)
    except Exception:
        raw.close(); raise

def connect_peer(address: tuple[str,int], context: ssl.SSLContext, local_node_id: str, expected_peer_id: str, timeout: float=5.0) -> TlsPeerConnection:
    raw=socket.create_connection(address,timeout=timeout)
    try: return TlsPeerConnection(context.wrap_socket(raw,server_hostname=expected_peer_id),local_node_id,expected_peer_id)
    except Exception:
        raw.close(); raise
