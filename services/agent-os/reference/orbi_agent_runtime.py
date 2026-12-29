"""Fail-closed, durable host reference for Orbi's AgentOS orchestration."""
from __future__ import annotations
import hashlib, json, sqlite3, threading, time, uuid
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Callable, Protocol

MAX_PLAN_BYTES, MAX_NODES, MAX_EDGES = 256*1024, 128, 512
MAX_ARGS_BYTES, MAX_RESULT_BYTES = 32*1024, 64*1024
ALLOWED = {"read","write","delete","external_communication","purchase","publish","execute","account_security_change"}
APPROVAL = {"delete","external_communication","purchase","publish","account_security_change"}

class AgentRuntimeError(RuntimeError): pass
class Planner(Protocol):
    def propose(self, owner_id:str, space_id:str, objective:str, context:dict[str,Any])->dict[str,Any]: ...
class Authority(Protocol):
    def authorize(self, owner_id:str, space_id:str, agent_id:str, tool:str, operation:str, resource:str)->bool: ...
class ApprovalVerifier(Protocol):
    def verify(self, approval:dict[str,Any], digest:str, owner_id:str, space_id:str, plan_id:str, node_id:str, now:int)->bool: ...
class ArtifactSink(Protocol):
    # Production implementation writes immutable content-addressed artifacts
    # through the Space Store and enforces owner/data-class retention policy.
    def persist(self, owner_id:str, space_id:str, plan_id:str, node_id:str, result:Any)->str: ...
class ToolExecutor(Protocol):
    # Production implementation must cross authenticated supervisor IPC and
    # launch the tool in a bounded worker; it must not execute agent code inline.
    def execute(self, agent_id:str, tool_name:str, arguments:dict[str,Any], deadline_unix:int)->Any: ...
    def cancel_plan(self, plan_id:str)->bool:
        """Terminate all plan workers and confirm cleanup; false means uncertain."""
        ...
@dataclass(frozen=True)
class ToolSpec:
    name:str; operation:str; resource:Callable[[dict[str,Any]],str]
    max_result_bytes:int=MAX_RESULT_BYTES
class ToolRegistry:
    def __init__(self, specs:list[ToolSpec]):
        self.specs={s.name:s for s in specs}
        if len(self.specs)!=len(specs) or any(not s.name or len(s.name)>96 for s in specs): raise ValueError("invalid tool registration")
    def get(self,name:str)->ToolSpec:
        if name not in self.specs: raise AgentRuntimeError("tool is not registered")
        return self.specs[name]
def canonical(value:Any)->bytes: return json.dumps(value,sort_keys=True,separators=(",",":"),ensure_ascii=False,allow_nan=False).encode()
def strict_load(raw:bytes|str)->Any:
    def pairs(items):
        d={}
        for k,v in items:
            if k in d: raise ValueError("duplicate JSON key")
            d[k]=v
        return d
    return json.loads(raw,object_pairs_hook=pairs,parse_constant=lambda _: (_ for _ in ()).throw(ValueError("non-finite JSON")))
def needs_approval(n): return bool(n["approval_required"] or n["operation"] in APPROVAL)
def operation_digest(n): return hashlib.sha256(b"ORBI-AGENT-OP-V1\0"+canonical({k:n[k] for k in ("tool","operation","resource","arguments")})).hexdigest()

def validate_plan(p,owner,space,now):
    if not isinstance(owner,str) or not owner or len(owner)>128 or not isinstance(space,str) or not space or len(space)>128:
        raise AgentRuntimeError("invalid owner or Space identity")
    if not isinstance(p,dict) or p.get("schema_version")!=1 or p.get("owner_id")!=owner or p.get("space_id")!=space: raise AgentRuntimeError("plan schema or identity mismatch")
    if not isinstance(p.get("plan_id"),str) or not p["plan_id"] or len(p["plan_id"])>128: raise AgentRuntimeError("invalid plan id")
    if p.get("expires_at") is not None and (not isinstance(p["expires_at"],int) or p["expires_at"]<=now): raise AgentRuntimeError("plan expired")
    agents=p.get("agents")
    if not isinstance(agents,list) or not 1<=len(agents)<=16: raise AgentRuntimeError("invalid agent roster")
    agent_ids=set(); agent_map={}
    for a in agents:
        if not isinstance(a,dict) or not {"agent_id","parent_agent_id","depth","capabilities"}.issubset(a): raise AgentRuntimeError("malformed agent identity")
        aid=a["agent_id"]
        if not isinstance(aid,str) or not aid or len(aid)>128 or aid in agent_ids: raise AgentRuntimeError("invalid/duplicate agent identity")
        if not isinstance(a["depth"],int) or not 0<=a["depth"]<=3 or not isinstance(a["capabilities"],list): raise AgentRuntimeError("invalid agent limits")
        agent_ids.add(aid); agent_map[aid]=a
    roots=[a for a in agents if a["parent_agent_id"] is None and a["depth"]==0]
    if len(roots)!=1: raise AgentRuntimeError("exactly one root agent required")
    fanout={}
    for a in agents:
        parent=a["parent_agent_id"]
        if parent is not None:
            if parent not in agent_map or agent_map[parent]["depth"]+1!=a["depth"]: raise AgentRuntimeError("invalid delegation ancestry")
            fanout[parent]=fanout.get(parent,0)+1
            if fanout[parent]>4: raise AgentRuntimeError("agent fan-out limit exceeded")
    nodes=p.get("nodes")
    if not isinstance(nodes,list) or not 1<=len(nodes)<=MAX_NODES: raise AgentRuntimeError("invalid node count")
    ids=set(); edges=0
    required={"node_id","agent_id","tool","operation","resource","arguments","dependencies","approval_required","max_runtime_seconds","idempotent"}
    for n in nodes:
        if not isinstance(n,dict) or not required.issubset(n): raise AgentRuntimeError("malformed node")
        if any(not isinstance(n[k],str) or not n[k] or len(n[k])>128 for k in ("node_id","agent_id","tool","resource")): raise AgentRuntimeError("invalid node identity")
        if n["node_id"] in ids: raise AgentRuntimeError("duplicate node id")
        ids.add(n["node_id"])
        if n["operation"] not in ALLOWED: raise AgentRuntimeError("operation denied")
        if n["agent_id"] not in agent_ids: raise AgentRuntimeError("node references unknown agent")
        scoped=agent_map[n["agent_id"]]["capabilities"]
        if not any(isinstance(c,dict) and c.get("tool")==n["tool"] and c.get("operation")==n["operation"] and c.get("resource")==n["resource"] for c in scoped):
            raise AgentRuntimeError("agent capability scope does not cover node")
        if not isinstance(n["arguments"],dict) or len(canonical(n["arguments"]))>MAX_ARGS_BYTES: raise AgentRuntimeError("invalid tool arguments")
        if not isinstance(n["dependencies"],list) or not all(isinstance(x,str) for x in n["dependencies"]): raise AgentRuntimeError("invalid dependencies")
        if len(set(n["dependencies"]))!=len(n["dependencies"]) or n["node_id"] in n["dependencies"]: raise AgentRuntimeError("duplicate/self dependency")
        edges+=len(n["dependencies"])
        if not isinstance(n["max_runtime_seconds"],int) or not 1<=n["max_runtime_seconds"]<=3600: raise AgentRuntimeError("invalid runtime")
        if not isinstance(n["approval_required"],bool) or not isinstance(n["idempotent"],bool): raise AgentRuntimeError("invalid policy flags")
    if edges>MAX_EDGES: raise AgentRuntimeError("graph too large")
    if any(d not in ids for n in nodes for d in n["dependencies"]): raise AgentRuntimeError("unknown dependency")
    deps={n["node_id"]:set(n["dependencies"]) for n in nodes}; ready=[k for k,v in deps.items() if not v]; seen=0
    while ready:
        x=ready.pop(); seen+=1
        for k,v in deps.items():
            if x in v:
                v.remove(x)
                if not v: ready.append(k)
    if seen!=len(nodes): raise AgentRuntimeError("cyclic graph")

class AgentJournal:
    """SQLite WAL state + hash-chained append-only audit events. Encrypt at deployment."""
    def __init__(self,path:str|Path):
        self.path=Path(path)
        if self.path.is_symlink(): raise AgentRuntimeError("journal symlink refused")
        self.path.parent.mkdir(parents=True,exist_ok=True,mode=0o700)
        if self.path.parent.stat().st_mode&0o022: raise AgentRuntimeError("unsafe journal directory permissions")
        self.db=sqlite3.connect(self.path,isolation_level=None,check_same_thread=False); self.db.row_factory=sqlite3.Row
        self.db.execute("PRAGMA journal_mode=WAL"); self.db.execute("PRAGMA synchronous=FULL"); self.db.execute("PRAGMA foreign_keys=ON")
        self.db.executescript("""
        CREATE TABLE IF NOT EXISTS plans(plan_id TEXT PRIMARY KEY,owner_id TEXT NOT NULL,space_id TEXT NOT NULL,objective TEXT NOT NULL,status TEXT NOT NULL,created_at INTEGER NOT NULL,expires_at INTEGER,plan_json BLOB NOT NULL);
        CREATE TABLE IF NOT EXISTS nodes(plan_id TEXT NOT NULL REFERENCES plans(plan_id),node_id TEXT NOT NULL,agent_id TEXT NOT NULL,state TEXT NOT NULL,generation INTEGER NOT NULL,attempt INTEGER NOT NULL,lease_deadline INTEGER,approval_json BLOB,result_digest TEXT,artifact_ref TEXT,error TEXT NOT NULL DEFAULT '',PRIMARY KEY(plan_id,node_id));
        CREATE TABLE IF NOT EXISTS events(seq INTEGER PRIMARY KEY AUTOINCREMENT,plan_id TEXT NOT NULL,at INTEGER NOT NULL,event TEXT NOT NULL,payload BLOB NOT NULL,previous_hash TEXT NOT NULL,event_hash TEXT NOT NULL UNIQUE);
        CREATE TABLE IF NOT EXISTS triggers(trigger_id TEXT PRIMARY KEY,plan_id TEXT NOT NULL REFERENCES plans(plan_id),kind TEXT NOT NULL,next_run_at INTEGER NOT NULL,interval_seconds INTEGER,enabled INTEGER NOT NULL DEFAULT 1,last_run_at INTEGER);
        """)
        columns={r[1] for r in self.db.execute("PRAGMA table_info(nodes)")}
        if "artifact_ref" not in columns: self.db.execute("ALTER TABLE nodes ADD COLUMN artifact_ref TEXT")
        self.lock=threading.RLock()
        self.db.execute("BEGIN IMMEDIATE")
        try:
            rows=self.db.execute("SELECT plan_id,node_id FROM nodes WHERE state='running'").fetchall()
            for r in rows:
                self.db.execute("UPDATE nodes SET state='quarantined',error='restart during execution; outcome uncertain' WHERE plan_id=? AND node_id=?",(r[0],r[1]))
                self.event(r[0],"node_quarantined_after_restart",{"node_id":r[1]})
            self.db.execute("UPDATE plans SET status='interrupted' WHERE status='running'"); self.db.execute("COMMIT")
        except Exception: self.db.execute("ROLLBACK"); raise
    def event(self,pid,event,payload):
        row=self.db.execute("SELECT event_hash FROM events ORDER BY seq DESC LIMIT 1").fetchone(); prev=row[0] if row else "0"*64
        at=int(time.time()); body=canonical(payload)
        digest=hashlib.sha256(b"ORBI-AGENT-EVENT-V1\0"+prev.encode()+str(at).encode()+event.encode()+body).hexdigest()
        self.db.execute("INSERT INTO events(plan_id,at,event,payload,previous_hash,event_hash) VALUES(?,?,?,?,?,?)",(pid,at,event,body,prev,digest))
    def submit(self,p,owner,space,objective,now=None):
        now=int(time.time()) if now is None else now; validate_plan(p,owner,space,now); raw=canonical(p)
        if len(raw)>MAX_PLAN_BYTES: raise AgentRuntimeError("plan too large")
        pid=p["plan_id"]
        with self.lock:
            self.db.execute("BEGIN IMMEDIATE")
            try:
                self.db.execute("INSERT INTO plans VALUES(?,?,?,?,?,?,?,?)",(pid,owner,space,objective[:4096],"ready",now,p.get("expires_at"),raw))
                for n in p["nodes"]:
                    state="blocked" if n["dependencies"] else ("awaiting_approval" if needs_approval(n) else "ready")
                    self.db.execute("INSERT INTO nodes(plan_id,node_id,agent_id,state,generation,attempt) VALUES(?,?,?,?,0,0)",(pid,n["node_id"],n["agent_id"],state))
                self.event(pid,"plan_admitted",{"owner":owner,"space":space,"nodes":len(p["nodes"]),"digest":hashlib.sha256(raw).hexdigest()}); self.db.execute("COMMIT")
            except Exception: self.db.execute("ROLLBACK"); raise
        return pid
    def plan(self,pid):
        r=self.db.execute("SELECT plan_json FROM plans WHERE plan_id=?",(pid,)).fetchone()
        if not r: raise AgentRuntimeError("unknown plan")
        return strict_load(r[0])
    def snapshot(self,pid): return {r[0]:r[1] for r in self.db.execute("SELECT node_id,state FROM nodes WHERE plan_id=?",(pid,))}
    def ready(self,pid):
        p=self.plan(pid); states=self.snapshot(pid)
        return [n for n in p["nodes"] if states[n["node_id"]]=="ready" and all(states.get(d)=="completed" for d in n["dependencies"])]
    def approve(self,pid,node_id,receipt,verifier,now=None):
        now=int(time.time()) if now is None else now; p=self.plan(pid); n=next((x for x in p["nodes"] if x["node_id"]==node_id),None)
        if n is None or not needs_approval(n): raise AgentRuntimeError("approval not applicable")
        digest=operation_digest(n)
        if not verifier.verify(receipt,digest,p["owner_id"],p["space_id"],pid,node_id,now): raise AgentRuntimeError("approval verification failed")
        with self.lock:
            self.db.execute("BEGIN IMMEDIATE")
            try:
                cur=self.db.execute("UPDATE nodes SET state='ready',approval_json=? WHERE plan_id=? AND node_id=? AND state='awaiting_approval'",(canonical(receipt),pid,node_id))
                if cur.rowcount!=1: raise AgentRuntimeError("node not awaiting approval")
                self.event(pid,"exact_approval_recorded",{"node_id":node_id,"operation_digest":digest}); self.db.execute("COMMIT")
            except Exception: self.db.execute("ROLLBACK"); raise
    def claim(self,pid,n,now):
        with self.lock:
            self.db.execute("BEGIN IMMEDIATE")
            try:
                r=self.db.execute("SELECT state,generation,attempt FROM nodes WHERE plan_id=? AND node_id=?",(pid,n["node_id"])).fetchone()
                if not r or r[0]!="ready": raise AgentRuntimeError("node not ready")
                g,a=r[1]+1,r[2]+1; deadline=now+n["max_runtime_seconds"]
                cur=self.db.execute("UPDATE nodes SET state='running',generation=?,attempt=?,lease_deadline=? WHERE plan_id=? AND node_id=? AND state='ready'",(g,a,deadline,pid,n["node_id"]))
                if cur.rowcount!=1: raise AgentRuntimeError("claim race")
                self.db.execute("UPDATE plans SET status='running' WHERE plan_id=?",(pid,)); self.event(pid,"node_claimed",{"node_id":n["node_id"],"agent_id":n["agent_id"],"generation":g,"attempt":a,"deadline":deadline}); self.db.execute("COMMIT"); return g,a
            except Exception: self.db.execute("ROLLBACK"); raise
    def finish(self,pid,n,g,a,state,result_digest=None,artifact_ref=None,error=""):

        if state not in {"completed","failed","quarantined"}: raise AgentRuntimeError("invalid terminal state")
        with self.lock:
            self.db.execute("BEGIN IMMEDIATE")
            try:
                cur=self.db.execute("UPDATE nodes SET state=?,result_digest=?,artifact_ref=?,error=? WHERE plan_id=? AND node_id=? AND state='running' AND generation=? AND attempt=?",(state,result_digest,artifact_ref,error[:512],pid,n["node_id"],g,a))
                if cur.rowcount!=1: raise AgentRuntimeError("stale lease")
                if state=="completed":
                    p=self.plan(pid); states=self.snapshot(pid)
                    for candidate in p["nodes"]:
                        if states[candidate["node_id"]]=="blocked" and all(states.get(d)=="completed" for d in candidate["dependencies"]):
                            nxt="awaiting_approval" if needs_approval(candidate) else "ready"
                            self.db.execute("UPDATE nodes SET state=? WHERE plan_id=? AND node_id=? AND state='blocked'",(nxt,pid,candidate["node_id"]))
                self.event(pid,"node_"+state,{"node_id":n["node_id"],"generation":g,"attempt":a,"result_digest":result_digest,"artifact_ref":artifact_ref,"error":error[:256]})
                if state in {"failed","quarantined"}:
                    # Propagate dependency failure so downstream work cannot
                    # remain deceptively runnable or block the plan forever.
                    plan=self.plan(pid); blocked={n["node_id"]}
                    changed=True
                    while changed:
                        changed=False
                        for candidate in plan["nodes"]:
                            if candidate["node_id"] not in blocked and any(d in blocked for d in candidate["dependencies"]):
                                blocked.add(candidate["node_id"]); changed=True
                    for dependent in blocked-{n["node_id"]}:
                        self.db.execute("UPDATE nodes SET state='blocked_failed',error='dependency failed or quarantined' WHERE plan_id=? AND node_id=? AND state IN ('blocked','ready','awaiting_approval')",(pid,dependent))
                left=self.db.execute("SELECT COUNT(*) FROM nodes WHERE plan_id=? AND state NOT IN ('completed','failed','quarantined','revoked','blocked_failed')",(pid,)).fetchone()[0]
                if not left:
                    failed=self.db.execute("SELECT COUNT(*) FROM nodes WHERE plan_id=? AND state!='completed'",(pid,)).fetchone()[0]
                    self.db.execute("UPDATE plans SET status=? WHERE plan_id=?",("needs_attention" if failed else "completed",pid))
                self.db.execute("COMMIT")
            except Exception: self.db.execute("ROLLBACK"); raise
    def revoke(self,pid,cleanup_confirmed=False):
        with self.lock:
            self.db.execute("BEGIN IMMEDIATE")
            try:
                self.db.execute("UPDATE nodes SET state=CASE WHEN state='running' AND ?=0 THEN 'quarantined' ELSE 'revoked' END WHERE plan_id=? AND state NOT IN ('completed','failed','quarantined','revoked','blocked_failed')",(1 if cleanup_confirmed else 0,pid))
                self.db.execute("UPDATE plans SET status='revoked' WHERE plan_id=?",(pid,))
                self.db.execute("UPDATE triggers SET enabled=0 WHERE plan_id=?",(pid,))
                self.event(pid,"plan_revoked",{}); self.db.execute("COMMIT")
            except Exception: self.db.execute("ROLLBACK"); raise
    def schedule(self,pid,*,at_unix,interval_seconds=None,trigger_id=None,now=None):
        now=int(time.time()) if now is None else now
        if not isinstance(at_unix,int) or at_unix<=now: raise AgentRuntimeError("scheduled time must be in the future")
        if interval_seconds is not None and (not isinstance(interval_seconds,int) or not 60<=interval_seconds<=31_536_000):
            raise AgentRuntimeError("recurrence interval outside policy")
        trigger_id=trigger_id or uuid.uuid4().hex
        with self.lock:
            self.db.execute("BEGIN IMMEDIATE")
            try:
                if not self.db.execute("SELECT 1 FROM plans WHERE plan_id=?",(pid,)).fetchone(): raise AgentRuntimeError("unknown plan")
                self.db.execute("INSERT INTO triggers(trigger_id,plan_id,kind,next_run_at,interval_seconds) VALUES(?,?,?,?,?)",
                    (trigger_id,pid,"recurring" if interval_seconds else "once",at_unix,interval_seconds))
                self.event(pid,"trigger_scheduled",{"trigger_id":trigger_id,"at":at_unix,"interval_seconds":interval_seconds})
                self.db.execute("COMMIT")
            except Exception: self.db.execute("ROLLBACK"); raise
        return trigger_id
    def due_triggers(self,now=None,limit=32):
        now=int(time.time()) if now is None else now
        if not 1<=limit<=128: raise AgentRuntimeError("invalid trigger batch limit")
        return [dict(r) for r in self.db.execute("SELECT trigger_id,plan_id,kind,next_run_at,interval_seconds FROM triggers WHERE enabled=1 AND next_run_at<=? ORDER BY next_run_at LIMIT ?",(now,limit))]
    def acknowledge_trigger(self,trigger_id,now=None):
        now=int(time.time()) if now is None else now
        with self.lock:
            self.db.execute("BEGIN IMMEDIATE")
            try:
                r=self.db.execute("SELECT plan_id,kind,interval_seconds,enabled FROM triggers WHERE trigger_id=?",(trigger_id,)).fetchone()
                if not r or not r[3]: raise AgentRuntimeError("trigger unavailable")
                if r[1]=="once": self.db.execute("UPDATE triggers SET enabled=0,last_run_at=? WHERE trigger_id=?",(now,trigger_id))
                else: self.db.execute("UPDATE triggers SET next_run_at=?,last_run_at=? WHERE trigger_id=?",(now+r[2],now,trigger_id))
                self.event(r[0],"trigger_fired",{"trigger_id":trigger_id,"at":now}); self.db.execute("COMMIT")
            except Exception: self.db.execute("ROLLBACK"); raise
    def verify_chain(self):
        prev="0"*64
        for r in self.db.execute("SELECT at,event,payload,previous_hash,event_hash FROM events ORDER BY seq"):
            if r["previous_hash"]!=prev:return False
            digest=hashlib.sha256(b"ORBI-AGENT-EVENT-V1\0"+prev.encode()+str(r["at"]).encode()+r["event"].encode()+bytes(r["payload"])).hexdigest()
            if digest!=r["event_hash"]:return False
            prev=digest
        return True
    def close(self): self.db.close()

class AgentOrchestrator:
    def __init__(self,journal,planner,tools,authority,approval_verifier,executor,artifact_sink=None):
        self.journal,self.planner,self.tools,self.authority,self.approval_verifier,self.executor=journal,planner,tools,authority,approval_verifier,executor
        self.artifact_sink=artifact_sink
    def create_from_intent(self,owner,space,objective,context=None):
        if not objective.strip() or len(objective)>4096: raise AgentRuntimeError("invalid objective")
        context=context or {}
        if len(canonical(context))>MAX_ARGS_BYTES: raise AgentRuntimeError("context capsule too large")
        proposal=self.planner.propose(owner,space,objective,context)
        proposal=strict_load(canonical(proposal))
        return self.journal.submit(proposal,owner,space,objective)
    def revoke(self,pid):
        # A failed/uncertain worker termination is not treated as clean success;
        # the journal will quarantine in-flight nodes and block future claims.
        confirmed=bool(self.executor.cancel_plan(pid))
        self.journal.revoke(pid,cleanup_confirmed=confirmed)
        return confirmed
    def run_due_triggers(self,now=None):
        now=int(time.time()) if now is None else now
        outcomes={}
        for trigger in self.journal.due_triggers(now):
            target=trigger["plan_id"]
            if trigger["kind"]=="recurring":
                template=self.journal.plan(target)
                instance=dict(template)
                instance["plan_id"]=f"{target}:{now}:{uuid.uuid4().hex[:8]}"
                self.journal.submit(instance,template["owner_id"],template["space_id"],template.get("objective","scheduled objective"),now=now)
                target=instance["plan_id"]
            outcomes[trigger["trigger_id"]]=self.run_ready(target,now)
            self.journal.acknowledge_trigger(trigger["trigger_id"],now)
        return outcomes
    def run_ready(self,pid,now=None):
        now=int(time.time()) if now is None else now
        p=self.journal.plan(pid)
        if p.get("expires_at") is not None and now>=p["expires_at"]:
            self.journal.revoke(pid); raise AgentRuntimeError("expired plan revoked")
        # Continue making deterministic progress until every runnable node has
        # been dispatched or the graph reaches an approval/failure boundary.
        for _ in range(len(p["nodes"])):
            ready=self.journal.ready(pid)
            if not ready: break
            progressed=False
            for n in ready:
                if p.get("expires_at") is not None and now+n["max_runtime_seconds"]>p["expires_at"]:
                    raise AgentRuntimeError("execution deadline exceeds plan expiry")
                spec=self.tools.get(n["tool"])
                if spec.operation!=n["operation"] or spec.resource(n["arguments"])!=n["resource"]:
                    raise AgentRuntimeError("tool contract/resource mismatch")
                if needs_approval(n):
                    row=self.journal.db.execute("SELECT approval_json FROM nodes WHERE plan_id=? AND node_id=?",(pid,n["node_id"])).fetchone()
                    if not row or row[0] is None: continue
                    receipt=strict_load(row[0])
                    if not self.approval_verifier.verify(receipt,operation_digest(n),p["owner_id"],p["space_id"],pid,n["node_id"],now):
                        raise AgentRuntimeError("approval expired or revoked before execution")
                # Authorize once before claiming and again immediately before
                # crossing the tool boundary. Production IPC should return a
                # short-lived authorization lease, not a cached boolean.
                if not self.authority.authorize(p["owner_id"],p["space_id"],n["agent_id"],spec.name,spec.operation,n["resource"]):
                    raise AgentRuntimeError("live Trust Authority denied execution")
                g,a=self.journal.claim(pid,n,now)
                try:
                    if not self.authority.authorize(p["owner_id"],p["space_id"],n["agent_id"],spec.name,spec.operation,n["resource"]):
                        raise AgentRuntimeError("Trust Authority revoked permission at dispatch")
                    result=self.executor.execute(n["agent_id"],spec.name,dict(n["arguments"]),now+n["max_runtime_seconds"])
                    raw=canonical(result)
                    if len(raw)>spec.max_result_bytes: raise AgentRuntimeError("tool output budget exceeded")
                    digest=hashlib.sha256(b"ORBI-AGENT-RESULT-V1\0"+raw).hexdigest()
                    artifact_ref=None
                    if self.artifact_sink is not None:
                        artifact_ref=self.artifact_sink.persist(p["owner_id"],p["space_id"],pid,n["node_id"],result)
                        if not isinstance(artifact_ref,str) or not artifact_ref.startswith("cas://sha256/"):
                            raise AgentRuntimeError("artifact sink returned an invalid content address")
                    self.journal.finish(pid,n,g,a,"completed",digest,artifact_ref)
                    progressed=True
                except Exception as exc:
                    state="failed" if n["idempotent"] else "quarantined"
                    self.journal.finish(pid,n,g,a,state,error=type(exc).__name__+": "+str(exc))
                    progressed=True
                    if state=="quarantined": raise AgentRuntimeError("non-idempotent outcome uncertain; quarantined") from exc
            if not progressed: break
        return self.journal.snapshot(pid)
