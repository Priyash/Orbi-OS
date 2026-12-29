"""Signed-update and A/B recovery state machine; cryptography/storage are injected."""
from dataclasses import dataclass
from enum import Enum
import hashlib

class UpdateError(ValueError): pass
class UpdateState(str,Enum): IDLE="idle"; STAGED="staged"; VERIFIED="verified"; PENDING_BOOT="pending_boot"; COMMITTED="committed"; ROLLED_BACK="rolled_back"
@dataclass(frozen=True)
class UpdateManifest:
    version: int
    image_sha256: str
    image_size: int
    hardware_family: str
    signature: bytes
    def signed_payload(self) -> bytes:
        return f"ORBI-UPDATE-V1\n{self.version}\n{self.image_sha256}\n{self.image_size}\n{self.hardware_family}".encode("utf-8")
class SignatureVerifier:
    def verify(self, payload: bytes, signature: bytes) -> bool: raise NotImplementedError
class SlotBackend:
    def stage_inactive(self, image: bytes) -> str: raise NotImplementedError
    def mark_boot_pending(self, slot: str, version: int) -> None: raise NotImplementedError
    def mark_good(self, slot: str, version: int) -> None: raise NotImplementedError
    def rollback(self) -> None: raise NotImplementedError
class UpdateManager:
    def __init__(self, verifier: SignatureVerifier, slots: SlotBackend, current_version: int, hardware_family: str, max_image_size: int=512*1024*1024):
        self.verifier=verifier; self.slots=slots; self.current_version=current_version; self.hardware_family=hardware_family; self.max_image_size=max_image_size; self.state=UpdateState.IDLE; self._manifest=None; self._slot=None
    def stage(self, manifest: UpdateManifest, image: bytes) -> None:
        if self.state not in (UpdateState.IDLE,UpdateState.COMMITTED,UpdateState.ROLLED_BACK): raise UpdateError("update already in progress")
        if (not isinstance(manifest.version,int) or isinstance(manifest.version,bool)
                or manifest.version<=self.current_version): raise UpdateError("anti-rollback rejected version")
        if not isinstance(manifest.hardware_family,str) or manifest.hardware_family!=self.hardware_family: raise UpdateError("hardware family mismatch")
        if not isinstance(image,bytes) or not isinstance(manifest.image_size,int) or isinstance(manifest.image_size,bool): raise UpdateError("image type or size invalid")
        if not 0<len(image)<=self.max_image_size or manifest.image_size!=len(image): raise UpdateError("image size invalid")
        if not isinstance(manifest.signature,bytes): raise UpdateError("signature encoding invalid")
        if len(manifest.image_sha256)!=64 or any(c not in "0123456789abcdef" for c in manifest.image_sha256): raise UpdateError("digest encoding invalid")
        if hashlib.sha256(image).hexdigest()!=manifest.image_sha256: raise UpdateError("image digest mismatch")
        if not self.verifier.verify(manifest.signed_payload(),manifest.signature): raise UpdateError("signature verification failed")
        slot=self.slots.stage_inactive(bytes(image))
        if not slot or slot=="active": raise UpdateError("backend returned invalid inactive slot")
        self._manifest=manifest; self._slot=slot; self.state=UpdateState.STAGED
    def verify_staged(self) -> None:
        if self.state!=UpdateState.STAGED or self._manifest is None or self._slot is None: raise UpdateError("no staged update")
        self.state=UpdateState.VERIFIED
    def activate_on_reboot(self) -> None:
        if self.state!=UpdateState.VERIFIED or self._manifest is None or self._slot is None: raise UpdateError("update not verified")
        self.slots.mark_boot_pending(self._slot,self._manifest.version); self.state=UpdateState.PENDING_BOOT
    def confirm_boot(self, health_checks_passed: bool) -> None:
        if self.state!=UpdateState.PENDING_BOOT or self._manifest is None or self._slot is None: raise UpdateError("no pending boot")
        if not isinstance(health_checks_passed,bool): raise UpdateError("health result must be boolean")
        if not health_checks_passed:
            self.slots.rollback(); self.state=UpdateState.ROLLED_BACK; self._manifest=None; self._slot=None; return
        self.slots.mark_good(self._slot,self._manifest.version); self.current_version=self._manifest.version; self.state=UpdateState.COMMITTED
