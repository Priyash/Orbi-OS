import hashlib
import tempfile
import unittest
from pathlib import Path

from durable_fabric import (CheckpointCipher, DurableFabricError, ResumableCheckpointReceiver,
                            SQLiteLeaseAuthority, TransferManifest)

class Auth:
    def verify_peer(self, peer_id, proof): return peer_id == "desktop" and proof == b"session-ok"

class Cipher:
    def decrypt_chunk(self, ciphertext, associated_data):
        prefix = associated_data + b"\0"
        if not ciphertext.startswith(prefix): raise ValueError("bad AEAD tag or AAD")
        return ciphertext[len(prefix):]

def encrypt_for_test(data, aad): return aad + b"\0" + data

class DurableFabricTests(unittest.TestCase):
    def test_lease_fencing_and_authority_issue(self):
        with tempfile.TemporaryDirectory() as td:
            a = SQLiteLeaseAuthority(Path(td)/"leases.db")
            a.register_space("space", "desktop", 4, 2)
            self.assertTrue(a.fence_source_and_advance("space", "desktop", 4, "edge", 5))
            self.assertEqual(a.lease("space"), ("edge",5,2,"fenced"))
            self.assertEqual(a.pending_authority(), (("space","edge",5),))
            a.issue_fresh_destination_authority("space", "edge", 5, 3)
            self.assertEqual(a.lease("space"), ("edge",5,3,"active"))
            a.close()

    def test_old_generation_cannot_fence_twice_to_other_destination(self):
        with tempfile.TemporaryDirectory() as td:
            a=SQLiteLeaseAuthority(Path(td)/"l.db"); a.register_space("s","d",1,0)
            self.assertTrue(a.fence_source_and_advance("s","d",1,"e",2))
            self.assertFalse(a.fence_source_and_advance("s","d",1,"f",2)); a.close()

    def test_fencing_is_idempotent_after_crash_before_authority_issue(self):
        with tempfile.TemporaryDirectory() as td:
            path=Path(td)/"l.db"; a=SQLiteLeaseAuthority(path); a.register_space("s","d",1,0)
            self.assertTrue(a.fence_source_and_advance("s","d",1,"e",2)); a.close()
            b=SQLiteLeaseAuthority(path)
            self.assertTrue(b.fence_source_and_advance("s","d",1,"e",2))
            b.issue_fresh_destination_authority("s","e",2,1)
            self.assertEqual(b.lease("s"),("e",2,1,"active")); b.close()

    def test_cannot_issue_authority_without_fencing(self):
        with tempfile.TemporaryDirectory() as td:
            a=SQLiteLeaseAuthority(Path(td)/"l.db"); a.register_space("s","d",1,0)
            with self.assertRaises(DurableFabricError): a.issue_fresh_destination_authority("s","e",2,0)
            a.close()

    def test_transfer_is_bound_to_receiving_node(self):
        with tempfile.TemporaryDirectory() as td:
            r=ResumableCheckpointReceiver(Path(td)/"t.db",Auth(),Cipher(),"edge")
            m=TransferManifest("t","s","desktop","other-node",2,1,hashlib.sha256(b"x").hexdigest())
            with self.assertRaises(DurableFabricError): r.begin(m,b"session-ok")
            r.close()

    def test_transfer_requires_authenticated_peer(self):
        with tempfile.TemporaryDirectory() as td:
            r=ResumableCheckpointReceiver(Path(td)/"t.db",Auth(),Cipher(),"edge")
            m=TransferManifest("t","s","desktop","edge",2,1,hashlib.sha256(b"state").hexdigest())
            with self.assertRaises(DurableFabricError): r.begin(m,b"bad")
            r.close()

    def test_resumable_encrypted_checkpoint_round_trip(self):
        with tempfile.TemporaryDirectory() as td:
            r=ResumableCheckpointReceiver(Path(td)/"t.db",Auth(),Cipher(),"edge")
            data=b"space checkpoint state"; m=TransferManifest("t","s","desktop","edge",2,2,hashlib.sha256(data).hexdigest())
            self.assertEqual(r.begin(m,b"session-ok"),0)
            pieces=(data[:8],data[8:])
            for i,p in enumerate(pieces):
                aad=f"ORBI-FABRIC-CHECKPOINT-V1\nt\ns\n2\n{i}".encode()
                r.put_chunk(m,b"session-ok",i,encrypt_for_test(p,aad))
            r.close()
            r=ResumableCheckpointReceiver(Path(td)/"t.db",Auth(),Cipher(),"edge")
            self.assertEqual(r.begin(m,b"session-ok"),2)
            self.assertEqual(r.finalize(m,b"session-ok"),data); r.close()

    def test_missing_chunk_prevents_finalize(self):
        with tempfile.TemporaryDirectory() as td:
            r=ResumableCheckpointReceiver(Path(td)/"t.db",Auth(),Cipher(),"edge")
            m=TransferManifest("t","s","desktop","edge",2,2,hashlib.sha256(b"x").hexdigest())
            r.begin(m,b"session-ok")
            with self.assertRaises(DurableFabricError): r.finalize(m,b"session-ok")
            r.close()

    def test_chunk_retry_is_idempotent_but_conflict_rejected(self):
        with tempfile.TemporaryDirectory() as td:
            r=ResumableCheckpointReceiver(Path(td)/"t.db",Auth(),Cipher(),"edge")
            data=b"x"; m=TransferManifest("t","s","desktop","edge",2,1,hashlib.sha256(data).hexdigest())
            r.begin(m,b"session-ok"); aad=b"ORBI-FABRIC-CHECKPOINT-V1\nt\ns\n2\n0"; c=encrypt_for_test(data,aad)
            r.put_chunk(m,b"session-ok",0,c); r.put_chunk(m,b"session-ok",0,c)
            with self.assertRaises(DurableFabricError): r.put_chunk(m,b"session-ok",0,b"different")
            r.close()

    def test_bad_digest_never_completes_transfer(self):
        with tempfile.TemporaryDirectory() as td:
            r=ResumableCheckpointReceiver(Path(td)/"t.db",Auth(),Cipher(),"edge")
            m=TransferManifest("t","s","desktop","edge",2,1,"0"*64)
            r.begin(m,b"session-ok"); aad=b"ORBI-FABRIC-CHECKPOINT-V1\nt\ns\n2\n0"
            r.put_chunk(m,b"session-ok",0,encrypt_for_test(b"state",aad))
            with self.assertRaises(DurableFabricError): r.finalize(m,b"session-ok")
            r.close()

    def test_manifest_conflict_and_size_bounds(self):
        with tempfile.TemporaryDirectory() as td:
            r=ResumableCheckpointReceiver(Path(td)/"t.db",Auth(),Cipher(),"edge")
            m=TransferManifest("t","s","desktop","edge",2,1,hashlib.sha256(b"x").hexdigest())
            r.begin(m,b"session-ok")
            other=TransferManifest("t","other","desktop","edge",2,1,m.plaintext_sha256)
            with self.assertRaises(DurableFabricError): r.begin(other,b"session-ok")
            with self.assertRaises(DurableFabricError): r.put_chunk(m,b"session-ok",0,b"x"*(r.MAX_CHUNK_BYTES+1))
            r.close()

    def test_manifest_rejects_delimiter_injection(self):
        with self.assertRaises(DurableFabricError):
            TransferManifest("transfer\nforged", "s", "desktop", "edge", 1, 1, "0"*64).validate()

    def test_decrypt_provider_cannot_expand_chunk_past_bound(self):
        class ExpandingCipher:
            def decrypt_chunk(self, ciphertext, associated_data): return b"x" * (ResumableCheckpointReceiver.MAX_CHUNK_BYTES + 1)
        with tempfile.TemporaryDirectory() as td:
            r=ResumableCheckpointReceiver(Path(td)/"t.db",Auth(),ExpandingCipher(),"edge")
            data=b"x"; m=TransferManifest("t","s","desktop","edge",2,1,hashlib.sha256(data).hexdigest())
            r.begin(m,b"session-ok"); r.put_chunk(m,b"session-ok",0,b"ciphertext")
            with self.assertRaises(DurableFabricError): r.finalize(m,b"session-ok")
            r.close()

    def test_receiver_enables_foreign_key_enforcement(self):
        with tempfile.TemporaryDirectory() as td:
            r=ResumableCheckpointReceiver(Path(td)/"t.db",Auth(),Cipher(),"edge")
            self.assertEqual(r._db.execute("PRAGMA foreign_keys").fetchone()[0], 1)
            r.close()

if __name__ == "__main__": unittest.main()
