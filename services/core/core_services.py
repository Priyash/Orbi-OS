"""Host-reference contracts for user-facing Orbi OS core services."""
from __future__ import annotations
from dataclasses import dataclass, field
from enum import IntEnum
from pathlib import PurePosixPath
import threading
import time
import math
import hashlib
import json

class ServiceError(ValueError): pass
class Priority(IntEnum): LOW=0; NORMAL=1; HIGH=2; CRITICAL=3

@dataclass(frozen=True)
class Notification:
    notification_id: str
    owner: str
    title: str
    body: str
    priority: Priority = Priority.NORMAL
    created_at: float = field(default_factory=time.time)

class NotificationCenter:
    def __init__(self, per_owner_limit: int = 100, max_total: int = 10000,
                 max_quiet_owners: int = 1024):
        if (not isinstance(per_owner_limit, int) or isinstance(per_owner_limit, bool)
                or not 1 <= per_owner_limit <= 10000
                or not isinstance(max_total, int) or isinstance(max_total, bool)
                or not per_owner_limit <= max_total <= 100000
                or not isinstance(max_quiet_owners, int) or isinstance(max_quiet_owners, bool)
                or not 1 <= max_quiet_owners <= 10000):
            raise ServiceError("invalid notification capacity")
        self._limit=per_owner_limit; self._max_total=max_total
        self._max_quiet_owners=max_quiet_owners
        self._items={}; self._quiet_owners=set(); self._lock=threading.RLock()
    def publish(self, item: Notification) -> None:
        if (not isinstance(item.notification_id,str) or not item.notification_id or len(item.notification_id)>128
                or not isinstance(item.owner,str) or not item.owner or len(item.owner)>128
                or not isinstance(item.title,str) or len(item.title)>160
                or not isinstance(item.body,str) or len(item.body)>4096
                or not isinstance(item.priority,Priority) or not isinstance(item.created_at,(int,float))
                or isinstance(item.created_at,bool) or not math.isfinite(item.created_at)): raise ServiceError("invalid notification")
        with self._lock:
            owner_items=[x for x in self._items.values() if x.owner==item.owner]
            if item.notification_id in self._items: raise ServiceError("duplicate notification")
            if len(owner_items)>=self._limit:
                victim=min(owner_items,key=lambda x:(int(x.priority),x.created_at))
                if int(item.priority) < int(victim.priority):
                    raise ServiceError("notification capacity reserved for higher priority")
                del self._items[victim.notification_id]
            elif len(self._items) >= self._max_total:
                raise ServiceError("global notification capacity reached")
            self._items[item.notification_id]=item
    def set_quiet_mode(self, owner: str, enabled: bool, authorized: bool) -> None:
        if authorized is not True:
            raise ServiceError("quiet-mode operation not authorized")
        if not isinstance(owner, str) or not owner or len(owner) > 128 or not isinstance(enabled, bool):
            raise ServiceError("invalid quiet-mode request")
        with self._lock:
            if enabled:
                if owner not in self._quiet_owners and len(self._quiet_owners) >= self._max_quiet_owners:
                    raise ServiceError("quiet-mode owner capacity reached")
                self._quiet_owners.add(owner)
            else:
                self._quiet_owners.discard(owner)
    def quiet_mode_enabled(self, owner: str) -> bool:
        if not isinstance(owner, str) or not owner:
            return False
        with self._lock:
            return owner in self._quiet_owners
    def interruption_allowed(self, owner: str, priority: Priority) -> bool:
        if not isinstance(owner, str) or not owner or not isinstance(priority, Priority):
            return False
        with self._lock:
            return owner not in self._quiet_owners or priority == Priority.CRITICAL
    def list_for(self, owner: str) -> tuple[Notification,...]:
        with self._lock: return tuple(sorted((x for x in self._items.values() if x.owner==owner),key=lambda x:(-int(x.priority),-x.created_at)))
    def dismiss(self, owner: str, notification_id: str) -> bool:
        if (not isinstance(owner, str) or not owner or len(owner) > 128
                or not isinstance(notification_id, str) or not notification_id
                or len(notification_id) > 128):
            return False
        with self._lock:
            item=self._items.get(notification_id)
            if item is None or item.owner!=owner: return False
            del self._items[notification_id]; return True

@dataclass(frozen=True)
class PermissionGrant:
    subject: str
    capability: str
    purpose: str
    expires_at: float
    one_shot: bool = False

class QuickControlService:
    ALLOWED=frozenset({"wifi","bluetooth","do_not_disturb","battery_saver","airplane_mode"})
    def __init__(self):
        self._states={}; self._revision={}; self._lock=threading.RLock()
    def set_control(self, owner: str, control: str, enabled: bool, authorized: bool) -> int:
        if authorized is not True: raise ServiceError("quick-control operation not authorized")
        if not isinstance(owner,str) or not owner or len(owner)>128 or not isinstance(control,str) or control not in self.ALLOWED or not isinstance(enabled,bool):
            raise ServiceError("invalid quick-control request")
        with self._lock:
            state=self._states.setdefault(owner,{name:False for name in self.ALLOWED})
            if control in ("wifi","bluetooth") and enabled and state["airplane_mode"]:
                raise ServiceError("radio cannot be enabled while airplane mode is active")
            if control=="airplane_mode" and enabled:
                state["wifi"]=False; state["bluetooth"]=False
            state[control]=enabled
            revision=self._revision.get(owner,0)+1; self._revision[owner]=revision
            return revision
    def snapshot(self, owner: str) -> tuple[int,dict[str,bool]]:
        if not isinstance(owner, str) or not owner or len(owner) > 128:
            raise ServiceError("invalid owner")
        with self._lock:
            return self._revision.get(owner,0),dict(self._states.get(owner,{name:False for name in self.ALLOWED}))


@dataclass(frozen=True)
class PermissionAuditEvent:
    sequence: int
    subject: str
    capability: str
    action: str
    allowed: bool
    occurred_at: float
    purpose_sha256: str
    previous_hash: str
    event_hash: str


class PrivacyCenter:
    SENSITIVE=frozenset({"camera","microphone","location","contacts","files.read","files.write","network.local","network.internet"})
    GENESIS_HASH = "0" * 64

    def __init__(self, max_audit_events: int = 4096):
        if (not isinstance(max_audit_events, int) or isinstance(max_audit_events, bool)
                or not 1 <= max_audit_events <= 100000):
            raise ServiceError("invalid privacy audit capacity")
        self._grants = {}
        self._lock = threading.RLock()
        self._max_audit_events = max_audit_events
        self._events: list[PermissionAuditEvent] = []
        self._audit_sequence = 0
        self._audit_anchor_sequence = 0
        self._audit_anchor_hash = self.GENESIS_HASH

    @staticmethod
    def _valid_clock(value: object) -> bool:
        return (isinstance(value, (int, float)) and not isinstance(value, bool)
                and math.isfinite(value))

    @staticmethod
    def _event_digest(sequence: int, subject: str, capability: str, action: str,
                      allowed: bool, occurred_at: float, purpose_sha256: str,
                      previous_hash: str) -> str:
        canonical = json.dumps({
            "sequence": sequence, "subject": subject, "capability": capability,
            "action": action, "allowed": allowed, "occurred_at": occurred_at,
            "purpose_sha256": purpose_sha256, "previous_hash": previous_hash,
        }, sort_keys=True, separators=(",", ":"), allow_nan=False).encode("utf-8")
        return hashlib.sha256(canonical).hexdigest()

    def _record(self, subject: str, capability: str, action: str, allowed: bool,
                occurred_at: float, purpose: str = "") -> None:
        purpose_digest = hashlib.sha256(purpose.encode("utf-8")).hexdigest() if purpose else ""
        previous = self._events[-1].event_hash if self._events else self._audit_anchor_hash
        sequence = self._audit_sequence + 1
        digest = self._event_digest(sequence, subject, capability, action, allowed,
                                    occurred_at, purpose_digest, previous)
        event = PermissionAuditEvent(sequence, subject, capability, action, allowed,
                                     occurred_at, purpose_digest, previous, digest)
        self._events.append(event)
        self._audit_sequence = sequence
        if len(self._events) > self._max_audit_events:
            evicted = self._events.pop(0)
            self._audit_anchor_sequence = evicted.sequence
            self._audit_anchor_hash = evicted.event_hash

    def grant(self, grant: PermissionGrant, now: float | None=None) -> None:
        now=time.time() if now is None else now
        if (not isinstance(grant, PermissionGrant)
                or not isinstance(grant.subject,str) or not grant.subject or len(grant.subject)>128
                or not isinstance(grant.capability,str) or grant.capability not in self.SENSITIVE
                or not isinstance(grant.purpose,str) or not grant.purpose or len(grant.purpose)>240
                or not isinstance(grant.expires_at,(int,float)) or isinstance(grant.expires_at,bool)
                or not math.isfinite(grant.expires_at) or not isinstance(grant.one_shot, bool)
                or not self._valid_clock(now)
                or grant.expires_at<=now or grant.expires_at>now+30*86400):
            raise ServiceError("invalid or over-broad permission grant")
        with self._lock:
            self._grants[(grant.subject, grant.capability, grant.purpose)] = grant
            self._record(grant.subject, grant.capability, "grant", True, float(now), grant.purpose)

    def authorize(self, subject: str, capability: str, purpose: str, now: float | None=None) -> bool:
        now=time.time() if now is None else now
        if not self._valid_clock(now):
            return False
        if (not isinstance(subject, str) or not subject or len(subject) > 128
                or not isinstance(capability, str) or capability not in self.SENSITIVE
                or not isinstance(purpose, str) or not purpose or len(purpose) > 240):
            return False
        with self._lock:
            key = (subject, capability, purpose)
            grant = self._grants.get(key)
            if grant is None:
                same_capability = any(
                    existing_subject == subject and existing_capability == capability
                    for existing_subject, existing_capability, _ in self._grants
                )
                action = "deny_purpose" if same_capability else "deny_missing"
                self._record(subject, capability, action, False, float(now), purpose)
                return False
            if grant.expires_at<=now:
                del self._grants[key]
                self._record(subject, capability, "expire", False, float(now), grant.purpose)
                return False
            if grant.purpose != purpose:
                self._record(subject, capability, "deny_purpose", False, float(now), purpose)
                return False
            if grant.one_shot:
                del self._grants[key]
            self._record(subject, capability, "allow_one_shot" if grant.one_shot else "allow",
                         True, float(now), purpose)
            return True

    def revoke(self, subject: str, capability: str) -> bool:
        if (not isinstance(subject, str) or not subject or len(subject) > 128
                or not isinstance(capability, str) or capability not in self.SENSITIVE):
            return False
        with self._lock:
            matching = [
                key for key in self._grants
                if key[0] == subject and key[1] == capability
            ]
            for key in matching:
                del self._grants[key]
            removed = bool(matching)
            self._record(
                subject,
                capability,
                "revoke" if removed else "revoke_missing",
                removed,
                time.time(),
            )
            return removed

    def audit(self, now: float | None=None) -> tuple[PermissionGrant,...]:
        now=time.time() if now is None else now
        if not self._valid_clock(now):
            raise ServiceError("invalid audit time")
        with self._lock:
            for key, grant in list(self._grants.items()):
                if grant.expires_at<=now:
                    del self._grants[key]
                    self._record(grant.subject, grant.capability, "expire", False,
                                 float(now), grant.purpose)
            return tuple(self._grants.values())

    def audit_events(self, subject: str | None = None,
                     after_sequence: int = 0) -> tuple[PermissionAuditEvent, ...]:
        if (subject is not None and
                (not isinstance(subject, str) or not subject or len(subject) > 128)):
            raise ServiceError("invalid audit subject")
        if (not isinstance(after_sequence, int) or isinstance(after_sequence, bool)
                or after_sequence < 0):
            raise ServiceError("invalid audit sequence")
        with self._lock:
            return tuple(event for event in self._events
                         if event.sequence > after_sequence
                         and (subject is None or event.subject == subject))

    def audit_checkpoint(self) -> tuple[int, str]:
        """Returns the sequence/hash anchor preceding the retained bounded event window."""
        with self._lock:
            return self._audit_anchor_sequence, self._audit_anchor_hash

    def verify_audit_chain(self, events: tuple[PermissionAuditEvent, ...] | None = None) -> bool:
        with self._lock:
            selected = tuple(self._events) if events is None else events
            if not isinstance(selected, tuple):
                return False
            previous = self._audit_anchor_hash
            expected_sequence = self._audit_anchor_sequence + 1
            for event in selected:
                if (not isinstance(event, PermissionAuditEvent)
                        or event.sequence != expected_sequence
                        or event.previous_hash != previous
                        or not isinstance(event.allowed, bool)
                        or not self._valid_clock(event.occurred_at)
                        or len(event.purpose_sha256) not in (0, 64)
                        or (event.purpose_sha256 and any(c not in "0123456789abcdef" for c in event.purpose_sha256))):
                    return False
                digest = self._event_digest(event.sequence, event.subject, event.capability,
                                            event.action, event.allowed, event.occurred_at,
                                            event.purpose_sha256, event.previous_hash)
                if digest != event.event_hash:
                    return False
                previous = event.event_hash
                expected_sequence += 1
            return True

@dataclass(frozen=True)
class Surface:
    surface_id: str
    owner: str
    app_id: str
    x: int; y: int; width: int; height: int
    z: int = 0

class SurfaceManager:
    def __init__(self, max_surfaces: int=64):
        if not 1 <= max_surfaces <= 1024: raise ServiceError("invalid surface capacity")
        self._max=max_surfaces; self._surfaces={}; self._focus=None; self._lock=threading.RLock()
    def create(self, surface: Surface) -> None:
        if (not isinstance(surface.surface_id,str) or not surface.surface_id or len(surface.surface_id)>128
                or not isinstance(surface.owner,str) or not surface.owner or len(surface.owner)>128
                or not isinstance(surface.app_id,str) or not surface.app_id or len(surface.app_id)>128
                or any(not isinstance(v,int) or isinstance(v,bool) for v in (surface.x,surface.y,surface.width,surface.height,surface.z))
                or not (-32768<=surface.x<=32767 and -32768<=surface.y<=32767)
                or not (1<=surface.width<=16384 and 1<=surface.height<=16384)
                or not (-1024<=surface.z<=1024)): raise ServiceError("invalid surface")
        with self._lock:
            if surface.surface_id in self._surfaces: raise ServiceError("duplicate surface")
            if len(self._surfaces)>=self._max: raise ServiceError("surface capacity reached")
            self._surfaces[surface.surface_id]=surface
    def focus(self, owner: str, surface_id: str) -> bool:
        if not isinstance(owner,str) or not isinstance(surface_id,str): return False
        with self._lock:
            s=self._surfaces.get(surface_id)
            if s is None or s.owner!=owner: return False
            self._focus=surface_id; return True
    def close(self, owner: str, surface_id: str) -> bool:
        if not isinstance(owner,str) or not isinstance(surface_id,str): return False
        with self._lock:
            s=self._surfaces.get(surface_id)
            if s is None or s.owner!=owner: return False
            del self._surfaces[surface_id]
            if self._focus==surface_id: self._focus=None
            return True
    def focused(self) -> Surface | None:
        with self._lock: return self._surfaces.get(self._focus)

@dataclass(frozen=True)
class AppManifest:
    app_id: str
    executable_digest: str
    requested_capabilities: tuple[str,...]

class ApplicationLifecycle:
    STATES=frozenset({"installed","starting","running","suspended","stopped","quarantined"})
    def __init__(self): self._apps={}; self._lock=threading.RLock()
    def install(self, manifest: AppManifest, signature_verified: bool) -> None:
        if (signature_verified is not True or not isinstance(manifest.app_id,str) or not manifest.app_id
                or len(manifest.app_id)>128 or not isinstance(manifest.executable_digest,str)
                or len(manifest.executable_digest)!=64
                or any(c not in "0123456789abcdef" for c in manifest.executable_digest)):
            raise ServiceError("untrusted application manifest")
        if (not isinstance(manifest.requested_capabilities,tuple)
                or any(not isinstance(cap,str) or not cap or len(cap)>128 for cap in manifest.requested_capabilities)):
            raise ServiceError("invalid requested capabilities")
        if len(set(manifest.requested_capabilities))!=len(manifest.requested_capabilities): raise ServiceError("duplicate capability")
        with self._lock:
            if manifest.app_id in self._apps: raise ServiceError("application already installed")
            self._apps[manifest.app_id]="installed"
    def transition(self, app_id: str, state: str) -> None:
        allowed={"installed":{"starting","stopped"},"starting":{"running","quarantined","stopped"},"running":{"suspended","stopped","quarantined"},"suspended":{"running","stopped","quarantined"},"stopped":{"starting"},"quarantined":set()}
        with self._lock:
            if not isinstance(app_id,str) or not isinstance(state,str): raise ServiceError("invalid application lifecycle request")
            current=self._apps.get(app_id)
            if current is None or state not in allowed[current]: raise ServiceError("invalid application lifecycle transition")
            self._apps[app_id]=state
    def state(self, app_id: str) -> str | None:
        if not isinstance(app_id,str): return None
        with self._lock: return self._apps.get(app_id)

class AccessibilityInput:
    ALLOWED=frozenset({"pointer","keyboard","touch","switch","voice","screen_reader"})
    def __init__(self, max_event_bytes: int=4096):
        if not 1 <= max_event_bytes <= 65536: raise ServiceError("invalid input event limit")
        self._max=max_event_bytes
    def validate_event(self, source: str, payload: bytes) -> bytes:
        if not isinstance(source,str) or source not in self.ALLOWED or not isinstance(payload,bytes) or not 1<=len(payload)<=self._max: raise ServiceError("invalid input event")
        return payload

@dataclass(frozen=True)
class PowerBudget:
    cpu_millis: int
    memory_bytes: int
    background_allowed: bool

class PowerManager:
    def __init__(self, thermal_limit_c: float=85.0):
        if (not isinstance(thermal_limit_c, (int, float)) or isinstance(thermal_limit_c, bool)
                or not math.isfinite(thermal_limit_c) or not -20 <= thermal_limit_c <= 150):
            raise ServiceError("invalid thermal limit")
        self._limit=thermal_limit_c; self._thermal=25.0; self._battery=100
    def update_telemetry(self, thermal_c: float, battery_percent: int) -> None:
        if (not isinstance(thermal_c,(int,float)) or isinstance(thermal_c,bool)
                or not isinstance(battery_percent,int) or isinstance(battery_percent,bool)
                or not -20<=thermal_c<=150 or not 0<=battery_percent<=100): raise ServiceError("invalid power telemetry")
        self._thermal=thermal_c; self._battery=battery_percent
    def budget(self, foreground: bool) -> PowerBudget:
        if not isinstance(foreground, bool):
            raise ServiceError("invalid workload priority")
        if self._thermal>=self._limit: return PowerBudget(100,64*1024*1024,False)
        if self._battery<=10: return PowerBudget(250 if foreground else 0,128*1024*1024,False)
        return PowerBudget(2000 if foreground else 250,1024*1024*1024,foreground or self._battery>25)

class ScopedFileService:
    def __init__(self): self._objects={}; self._lock=threading.RLock()
    @staticmethod
    def _safe_path(path: str) -> str:
        if not isinstance(path,str) or len(path)>1024: raise ServiceError("invalid path")
        p=PurePosixPath(path)
        if not path or p.is_absolute() or any(part in ("..","") for part in p.parts) or "\\" in path: raise ServiceError("unsafe path")
        return str(p)
    def write(self, owner: str, path: str, data: bytes, authorized: bool) -> None:
        path=self._safe_path(path)
        if authorized is not True: raise ServiceError("file write not authorized")
        if not isinstance(owner,str) or not owner or len(owner)>128 or not isinstance(data,bytes) or len(data)>16*1024*1024: raise ServiceError("invalid file write")
        with self._lock: self._objects[(owner,path)]=bytes(data)
    def read(self, owner: str, path: str, authorized: bool) -> bytes:
        path=self._safe_path(path)
        if not isinstance(owner,str) or not owner or len(owner)>128: raise ServiceError("invalid owner")
        if authorized is not True: raise ServiceError("file read not authorized")
        with self._lock:
            try: return self._objects[(owner,path)]
            except KeyError as exc: raise ServiceError("file not found") from exc
