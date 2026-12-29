"""Durable Orbi Fabric host reference: leases and resumable encrypted checkpoints.

Cryptography and peer authentication are injected production boundaries. This
module deliberately ships no home-grown encryption or network authentication.
"""
from __future__ import annotations

from dataclasses import dataclass
import hashlib
import sqlite3
import threading
from pathlib import Path
from typing import Protocol


class DurableFabricError(RuntimeError):
    pass


class PeerAuthenticator(Protocol):
    def verify_peer(self, peer_id: str, session_proof: bytes) -> bool: ...


class CheckpointCipher(Protocol):
    def decrypt_chunk(self, ciphertext: bytes, associated_data: bytes) -> bytes: ...


@dataclass(frozen=True)
class TransferManifest:
    transfer_id: str
    space_id: str
    source_node_id: str
    destination_node_id: str
    generation: int
    chunk_count: int
    plaintext_sha256: str

    def validate(self) -> None:
        values = (self.transfer_id, self.space_id, self.source_node_id, self.destination_node_id)
        # Newline-delimited canonical encoding below requires a restricted ID alphabet.
        if any(not isinstance(value, str) or not value or len(value) > 128
               or any(ch not in "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789._:-" for ch in value)
               for value in values):
            raise DurableFabricError("invalid transfer identity")
        if (not isinstance(self.generation, int) or isinstance(self.generation, bool) or self.generation < 1
                or not isinstance(self.chunk_count, int) or isinstance(self.chunk_count, bool)
                or not 1 <= self.chunk_count <= 4096):
            raise DurableFabricError("invalid transfer generation or chunk count")
        if (not isinstance(self.plaintext_sha256, str) or len(self.plaintext_sha256) != 64
                or any(c not in "0123456789abcdef" for c in self.plaintext_sha256)):
            raise DurableFabricError("invalid checkpoint digest")


class SQLiteLeaseAuthority:
    """Crash-durable generation fencing; a crash can reduce availability, never create two owners."""
    def __init__(self, database: str | Path):
        self._db = sqlite3.connect(str(database), isolation_level=None, check_same_thread=False)
        self._db.execute("PRAGMA journal_mode=WAL")
        self._db.execute("PRAGMA synchronous=FULL")
        self._db.execute("PRAGMA foreign_keys=ON")
        self._db.execute("""CREATE TABLE IF NOT EXISTS fabric_spaces(
            space_id TEXT PRIMARY KEY, active_node TEXT NOT NULL, generation INTEGER NOT NULL,
            trust_epoch INTEGER NOT NULL, authority_state TEXT NOT NULL CHECK(authority_state IN ('active','fenced'))
        )""")
        self._db.execute("""CREATE TABLE IF NOT EXISTS fabric_handoffs(
            space_id TEXT NOT NULL, source_node TEXT NOT NULL, expected_generation INTEGER NOT NULL,
            destination_node TEXT NOT NULL, next_generation INTEGER NOT NULL,
            status TEXT NOT NULL CHECK(status IN ('fenced','active')),
            PRIMARY KEY(space_id,next_generation), FOREIGN KEY(space_id) REFERENCES fabric_spaces(space_id)
        )""")
        self._lock = threading.RLock()

    def register_space(self, space_id: str, node_id: str, generation: int, trust_epoch: int) -> None:
        if not space_id or not node_id or generation < 1 or trust_epoch < 0:
            raise DurableFabricError("invalid initial lease")
        with self._lock:
            try:
                self._db.execute("INSERT INTO fabric_spaces VALUES(?,?,?,?, 'active')",
                                 (space_id, node_id, generation, trust_epoch))
            except sqlite3.IntegrityError as exc:
                raise DurableFabricError("Space already registered") from exc

    def fence_source_and_advance(self, space_id: str, source_node_id: str,
                                 expected_generation: int, destination_node_id: str,
                                 next_generation: int) -> bool:
        if next_generation != expected_generation + 1 or not destination_node_id:
            return False
        with self._lock:
            self._db.execute("BEGIN IMMEDIATE")
            try:
                row = self._db.execute("SELECT active_node,generation,authority_state FROM fabric_spaces WHERE space_id=?",
                                       (space_id,)).fetchone()
                if row == (destination_node_id, next_generation, "fenced"):
                    self._db.execute("COMMIT"); return True  # idempotent retry after crash
                if row != (source_node_id, expected_generation, "active"):
                    self._db.execute("ROLLBACK"); return False
                self._db.execute("UPDATE fabric_spaces SET active_node=?,generation=?,authority_state='fenced' WHERE space_id=?",
                                 (destination_node_id, next_generation, space_id))
                self._db.execute("INSERT INTO fabric_handoffs VALUES(?,?,?,?,?,'fenced')",
                                 (space_id, source_node_id, expected_generation, destination_node_id, next_generation))
                self._db.execute("COMMIT"); return True
            except Exception:
                if self._db.in_transaction: self._db.execute("ROLLBACK")
                raise

    def issue_fresh_destination_authority(self, space_id: str, destination_node_id: str,
                                          generation: int, trust_epoch: int) -> None:
        if trust_epoch < 0: raise DurableFabricError("invalid trust epoch")
        with self._lock:
            self._db.execute("BEGIN IMMEDIATE")
            try:
                row = self._db.execute("SELECT active_node,generation,authority_state FROM fabric_spaces WHERE space_id=?",
                                       (space_id,)).fetchone()
                if row != (destination_node_id, generation, "fenced"):
                    raise DurableFabricError("destination is not the fenced generation")
                self._db.execute("UPDATE fabric_spaces SET trust_epoch=?,authority_state='active' WHERE space_id=?",
                                 (trust_epoch, space_id))
                self._db.execute("UPDATE fabric_handoffs SET status='active' WHERE space_id=? AND next_generation=?",
                                 (space_id, generation))
                self._db.execute("COMMIT")
            except Exception:
                if self._db.in_transaction: self._db.execute("ROLLBACK")
                raise

    def lease(self, space_id: str) -> tuple[str, int, int, str] | None:
        with self._lock:
            row = self._db.execute("SELECT active_node,generation,trust_epoch,authority_state FROM fabric_spaces WHERE space_id=?",
                                   (space_id,)).fetchone()
            return tuple(row) if row else None

    def pending_authority(self) -> tuple[tuple[str, str, int], ...]:
        with self._lock:
            rows = self._db.execute("SELECT space_id,active_node,generation FROM fabric_spaces WHERE authority_state='fenced' ORDER BY space_id").fetchall()
            return tuple(tuple(row) for row in rows)

    def close(self) -> None: self._db.close()


class ResumableCheckpointReceiver:
    """Persists ciphertext only; verifies peer before accepting each bounded chunk."""
    MAX_CHUNK_BYTES = 256 * 1024
    MAX_TOTAL_BYTES = 64 * 1024 * 1024

    def __init__(self, database: str | Path, authenticator: PeerAuthenticator,
                 cipher: CheckpointCipher, local_node_id: str):
        if not local_node_id or len(local_node_id) > 128:
            raise DurableFabricError("invalid local node identity")
        self._local_node_id = local_node_id
        self._db = sqlite3.connect(str(database), isolation_level=None, check_same_thread=False)
        self._db.execute("PRAGMA journal_mode=WAL")
        self._db.execute("PRAGMA synchronous=FULL")
        self._db.execute("PRAGMA foreign_keys=ON")
        self._db.execute("""CREATE TABLE IF NOT EXISTS transfers(
            transfer_id TEXT PRIMARY KEY, manifest BLOB NOT NULL, status TEXT NOT NULL CHECK(status IN ('receiving','complete'))
        )""")
        self._db.execute("""CREATE TABLE IF NOT EXISTS transfer_chunks(
            transfer_id TEXT NOT NULL, chunk_index INTEGER NOT NULL, ciphertext BLOB NOT NULL,
            PRIMARY KEY(transfer_id,chunk_index), FOREIGN KEY(transfer_id) REFERENCES transfers(transfer_id)
        )""")
        self._auth, self._cipher = authenticator, cipher
        self._lock = threading.RLock()

    @staticmethod
    def _manifest_bytes(m: TransferManifest) -> bytes:
        return "\n".join((m.transfer_id,m.space_id,m.source_node_id,m.destination_node_id,
                          str(m.generation),str(m.chunk_count),m.plaintext_sha256)).encode()

    def begin(self, manifest: TransferManifest, peer_proof: bytes) -> int:
        manifest.validate()
        if manifest.destination_node_id != self._local_node_id:
            raise DurableFabricError("checkpoint is addressed to a different node")
        if not self._auth.verify_peer(manifest.source_node_id, peer_proof):
            raise DurableFabricError("unauthenticated checkpoint peer")
        encoded = self._manifest_bytes(manifest)
        with self._lock:
            row = self._db.execute("SELECT manifest,status FROM transfers WHERE transfer_id=?",
                                   (manifest.transfer_id,)).fetchone()
            if row:
                if row[0] != encoded: raise DurableFabricError("transfer ID manifest conflict")
                if row[1] == "complete": raise DurableFabricError("transfer already complete")
            else:
                self._db.execute("INSERT INTO transfers VALUES(?,?,'receiving')", (manifest.transfer_id, encoded))
            count = self._db.execute("SELECT COUNT(*) FROM transfer_chunks WHERE transfer_id=?",
                                     (manifest.transfer_id,)).fetchone()[0]
            return count

    def put_chunk(self, manifest: TransferManifest, peer_proof: bytes, index: int, ciphertext: bytes) -> None:
        manifest.validate()
        if manifest.destination_node_id != self._local_node_id:
            raise DurableFabricError("checkpoint is addressed to a different node")
        if not self._auth.verify_peer(manifest.source_node_id, peer_proof):
            raise DurableFabricError("unauthenticated checkpoint peer")
        if not 0 <= index < manifest.chunk_count or not ciphertext or len(ciphertext) > self.MAX_CHUNK_BYTES:
            raise DurableFabricError("invalid checkpoint chunk")
        encoded = self._manifest_bytes(manifest)
        with self._lock:
            row = self._db.execute("SELECT manifest,status FROM transfers WHERE transfer_id=?",
                                   (manifest.transfer_id,)).fetchone()
            if not row or row != (encoded, "receiving"):
                raise DurableFabricError("transfer is not receiving this manifest")
            total = self._db.execute("SELECT COALESCE(SUM(length(ciphertext)),0) FROM transfer_chunks WHERE transfer_id=?",
                                     (manifest.transfer_id,)).fetchone()[0]
            existing = self._db.execute("SELECT ciphertext FROM transfer_chunks WHERE transfer_id=? AND chunk_index=?",
                                        (manifest.transfer_id,index)).fetchone()
            if existing:
                if existing[0] != ciphertext: raise DurableFabricError("conflicting retry for chunk")
                return
            if total + len(ciphertext) > self.MAX_TOTAL_BYTES:
                raise DurableFabricError("checkpoint transfer exceeds size limit")
            self._db.execute("INSERT INTO transfer_chunks VALUES(?,?,?)", (manifest.transfer_id,index,ciphertext))

    def finalize(self, manifest: TransferManifest, peer_proof: bytes) -> bytes:
        manifest.validate()
        if manifest.destination_node_id != self._local_node_id:
            raise DurableFabricError("checkpoint is addressed to a different node")
        if not self._auth.verify_peer(manifest.source_node_id, peer_proof):
            raise DurableFabricError("unauthenticated checkpoint peer")
        encoded = self._manifest_bytes(manifest)
        with self._lock:
            row = self._db.execute("SELECT manifest,status FROM transfers WHERE transfer_id=?",
                                   (manifest.transfer_id,)).fetchone()
            if not row or row[0] != encoded: raise DurableFabricError("unknown transfer")
            if row[1] == "complete": raise DurableFabricError("transfer already finalized")
            chunks = self._db.execute("SELECT chunk_index,ciphertext FROM transfer_chunks WHERE transfer_id=? ORDER BY chunk_index",
                                      (manifest.transfer_id,)).fetchall()
            if len(chunks) != manifest.chunk_count or [x[0] for x in chunks] != list(range(manifest.chunk_count)):
                raise DurableFabricError("checkpoint transfer is incomplete")
            plaintext = bytearray()
            for index, ciphertext in chunks:
                aad = f"ORBI-FABRIC-CHECKPOINT-V1\n{manifest.transfer_id}\n{manifest.space_id}\n{manifest.generation}\n{index}".encode()
                try:
                    clear_chunk = self._cipher.decrypt_chunk(ciphertext, aad)
                except Exception as exc:
                    raise DurableFabricError("checkpoint authentication/decryption failed") from exc
                if not isinstance(clear_chunk, bytes) or len(clear_chunk) > self.MAX_CHUNK_BYTES:
                    raise DurableFabricError("decrypted checkpoint chunk exceeds size limit")
                if len(plaintext) + len(clear_chunk) > self.MAX_TOTAL_BYTES:
                    raise DurableFabricError("decrypted checkpoint exceeds size limit")
                plaintext.extend(clear_chunk)
            if hashlib.sha256(plaintext).hexdigest() != manifest.plaintext_sha256:
                raise DurableFabricError("checkpoint plaintext digest mismatch")
            self._db.execute("UPDATE transfers SET status='complete' WHERE transfer_id=?", (manifest.transfer_id,))
            return bytes(plaintext)

    def close(self) -> None: self._db.close()
