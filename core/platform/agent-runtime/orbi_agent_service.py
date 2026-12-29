"""Authenticated host-service facade for the AgentOS runtime.

The production deployment must host this facade behind the Rust Trust IPC /
platform transport. This module is a bounded reference API, not that transport.
"""
from __future__ import annotations
from dataclasses import dataclass
from typing import Any, Protocol
from orbi_agent_runtime import AgentRuntimeError, canonical, strict_load

MAX_REQUEST_BYTES = 64 * 1024

@dataclass(frozen=True)
class AuthenticatedPrincipal:
    owner_id: str
    session_id: str
    authenticated: bool
    permissions: frozenset[str]

class PrincipalVerifier(Protocol):
    """Must validate a transport-issued principal receipt against Trust Authority."""
    def verify(self, principal: AuthenticatedPrincipal) -> bool: ...

class AgentOSService:
    def __init__(self, orchestrator, journal, principal_verifier: PrincipalVerifier):
        self.orchestrator=orchestrator; self.journal=journal; self.principal_verifier=principal_verifier

    def _principal(self, p: AuthenticatedPrincipal, permission: str) -> None:
        # The dataclass is context, not a bearer credential. A production IPC
        # server must construct it only after verifying the Trust Authority receipt.
        if not isinstance(p,AuthenticatedPrincipal) or not p.authenticated or not p.owner_id or not p.session_id:
            raise AgentRuntimeError("authenticated principal required")
        if not self.principal_verifier.verify(p):
            raise AgentRuntimeError("principal receipt verification failed")
        if permission not in p.permissions:
            raise AgentRuntimeError("principal lacks service permission")

    @staticmethod
    def _request(request: dict[str,Any]) -> dict[str,Any]:
        if not isinstance(request,dict) or len(canonical(request))>MAX_REQUEST_BYTES:
            raise AgentRuntimeError("invalid or oversized service request")
        return strict_load(canonical(request))

    def submit_intent(self, principal: AuthenticatedPrincipal, request: dict[str,Any]) -> dict[str,str]:
        self._principal(principal,"agent.intent.create"); r=self._request(request)
        if set(r)-{"space_id","objective","context"}: raise AgentRuntimeError("unknown request fields")
        space=r.get("space_id"); objective=r.get("objective"); context=r.get("context",{})
        if not isinstance(space,str) or not space or not isinstance(objective,str) or not isinstance(context,dict):
            raise AgentRuntimeError("invalid intent request")
        plan_id=self.orchestrator.create_from_intent(principal.owner_id,space,objective,context)
        return {"plan_id":plan_id,"status":"admitted"}

    def run(self, principal: AuthenticatedPrincipal, plan_id: str, now: int | None = None) -> dict[str,str]:
        self._principal(principal,"agent.execute")
        plan=self.journal.plan(plan_id)
        if plan["owner_id"]!=principal.owner_id: raise AgentRuntimeError("plan owner mismatch")
        return self.orchestrator.run_ready(plan_id,now)

    def approve(self, principal: AuthenticatedPrincipal, plan_id: str, node_id: str,
                receipt: dict[str,Any], verifier, now: int | None = None) -> None:
        self._principal(principal,"agent.approve")
        plan=self.journal.plan(plan_id)
        if plan["owner_id"]!=principal.owner_id: raise AgentRuntimeError("plan owner mismatch")
        self.journal.approve(plan_id,node_id,receipt,verifier,now)

    def cancel(self, principal: AuthenticatedPrincipal, plan_id: str) -> bool:
        self._principal(principal,"agent.cancel")
        plan=self.journal.plan(plan_id)
        if plan["owner_id"]!=principal.owner_id: raise AgentRuntimeError("plan owner mismatch")
        return self.orchestrator.revoke(plan_id)

    def schedule(self, principal: AuthenticatedPrincipal, plan_id: str, at_unix: int,
                 interval_seconds: int | None = None, now: int | None = None) -> str:
        self._principal(principal,"agent.schedule")
        plan=self.journal.plan(plan_id)
        if plan["owner_id"]!=principal.owner_id: raise AgentRuntimeError("plan owner mismatch")
        return self.journal.schedule(plan_id,at_unix=at_unix,interval_seconds=interval_seconds,now=now)

    def status(self, principal: AuthenticatedPrincipal, plan_id: str) -> dict[str,Any]:
        self._principal(principal,"agent.read")
        plan=self.journal.plan(plan_id)
        if plan["owner_id"]!=principal.owner_id: raise AgentRuntimeError("plan owner mismatch")
        row=self.journal.db.execute("SELECT status FROM plans WHERE plan_id=?",(plan_id,)).fetchone()
        return {"plan_id":plan_id,"status":row[0],"nodes":self.journal.snapshot(plan_id)}
