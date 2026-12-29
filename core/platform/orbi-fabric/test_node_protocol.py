import sys
import unittest
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
from node_protocol import FrameCodec, PeerFrame, PeerSession, ProtocolError

class Auth:
    def verify_session(self, peer_id, proof): return peer_id == "node-a" and proof == b"valid"

class NodeProtocolTests(unittest.TestCase):
    def setUp(self):
        self.session = PeerSession("node-b", Auth()); self.session.establish("node-a", b"valid")
    def frame(self, seq=1, **kw):
        return PeerFrame(1, "node-a", "node-b", seq, f"msg-{seq}", "heartbeat", {})
    def test_round_trip(self):
        frame = self.frame(); self.assertEqual(FrameCodec.decode(FrameCodec.encode(frame)), frame)
    def test_replay_rejected(self):
        wire = FrameCodec.encode(self.frame()); self.session.accept(wire)
        with self.assertRaises(ProtocolError): self.session.accept(wire)
    def test_wrong_peer_rejected(self):
        with self.assertRaises(ProtocolError): self.session.accept(FrameCodec.encode(PeerFrame(1,"node-c","node-b",1,"m","heartbeat",{})))
    def test_bad_auth_rejected(self):
        s = PeerSession("node-b", Auth())
        with self.assertRaises(ProtocolError): s.establish("node-a", b"bad")
    def test_length_prefix_rejected(self):
        with self.assertRaises(ProtocolError): FrameCodec.decode(b"\x00\x00\x00\x09{}")
    def test_duplicate_keys_rejected(self):
        body=b'{"v":1,"v":1,"from":"node-a","to":"node-b","seq":1,"id":"m","kind":"heartbeat","payload":{}}'
        with self.assertRaises(ProtocolError): FrameCodec.decode(len(body).to_bytes(4,"big")+body)
    def test_unknown_kind_rejected(self):
        with self.assertRaises(ProtocolError): FrameCodec.encode(PeerFrame(1,"node-a","node-b",1,"m","shell",{}))
    def test_close_resets_session(self):
        self.session.close()
        with self.assertRaises(ProtocolError): self.session.accept(FrameCodec.encode(self.frame()))

    def test_boolean_version_rejected(self):
        with self.assertRaises(ProtocolError): FrameCodec.encode(PeerFrame(True,"node-a","node-b",1,"m","heartbeat",{}))
    def test_unhashable_kind_rejected_cleanly(self):
        with self.assertRaises(ProtocolError): FrameCodec.encode(PeerFrame(1,"node-a","node-b",1,"m",[],{}))
    def test_boolean_sequence_rejected(self):
        with self.assertRaises(ProtocolError): FrameCodec.encode(PeerFrame(1,"node-a","node-b",True,"m","heartbeat",{}))

if __name__ == "__main__": unittest.main()
