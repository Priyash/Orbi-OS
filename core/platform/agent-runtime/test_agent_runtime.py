import tempfile, unittest
from pathlib import Path
from orbi_agent_runtime import (AgentJournal, AgentOrchestrator, AgentRuntimeError,
    ToolRegistry, ToolSpec, operation_digest, validate_plan)

class Planner:
    def __init__(self,p): self.p=p
    def propose(self,*_): return self.p
class Authority:
    def __init__(self,allow=True): self.allow=allow; self.calls=[]
    def authorize(self,*args): self.calls.append(args); return self.allow
class Executor:
    def __init__(self, handlers): self.handlers=handlers; self.cancelled=[]
    def execute(self,agent,tool,args,deadline): return self.handlers[tool](args)
    def cancel_plan(self,pid): self.cancelled.append(pid); return True
class Approvals:
    def verify(self,receipt,digest,owner,space,pid,node,now):
        return receipt.get('digest')==digest and receipt.get('owner')==owner and receipt.get('expires',0)>now

def make_plan():
    return {"schema_version":1,"plan_id":"plan-1","owner_id":"owner-1","space_id":"space-1","expires_at":4102444800,
      "agents":[{"agent_id":"root","parent_agent_id":None,"depth":0,"capabilities":[{"tool":"lookup","operation":"read","resource":"doc-1"},{"tool":"send","operation":"external_communication","resource":"recipient-1"}]}],
      "nodes":[
        {"node_id":"read","agent_id":"root","tool":"lookup","operation":"read","resource":"doc-1","arguments":{"id":"doc-1"},"dependencies":[],"approval_required":False,"max_runtime_seconds":30,"idempotent":True},
        {"node_id":"send","agent_id":"root","tool":"send","operation":"external_communication","resource":"recipient-1","arguments":{"to":"recipient-1","body":"hello"},"dependencies":["read"],"approval_required":True,"max_runtime_seconds":30,"idempotent":False}]}

class AgentRuntimeTests(unittest.TestCase):
    def setUp(self):
        self.tmp=tempfile.TemporaryDirectory(); self.path=Path(self.tmp.name)/"agent.db"
        self.j=AgentJournal(self.path); self.plan=make_plan()
    def tearDown(self):
        try:self.j.close()
        except Exception:pass
        self.tmp.cleanup()
    def test_dag_runs_and_exact_approval_required(self):
        sent=[]
        tools=ToolRegistry([ToolSpec("lookup","read",lambda a:a["id"]),ToolSpec("send","external_communication",lambda a:a["to"])])
        auth=Authority(); orch=AgentOrchestrator(self.j,Planner(self.plan),tools,auth,Approvals(),Executor({"lookup":lambda a:{"title":"doc"},"send":lambda a:sent.append(a) or {"sent":True}}))
        pid=orch.create_from_intent("owner-1","space-1","send summary",{})
        self.assertEqual(orch.run_ready(pid,now=100)["read"],"completed")
        self.assertEqual(self.j.snapshot(pid)["send"],"awaiting_approval")
        n=self.plan["nodes"][1]; receipt={"digest":operation_digest(n),"owner":"owner-1","expires":300}
        self.j.approve(pid,"send",receipt,Approvals(),now=101)
        self.assertEqual(orch.run_ready(pid,now=102)["send"],"completed")
        self.assertEqual(len(sent),1); self.assertTrue(self.j.verify_chain())
    def test_cycle_rejected(self):
        p=make_plan(); p["nodes"][0]["dependencies"]=["send"]
        with self.assertRaises(AgentRuntimeError): validate_plan(p,"owner-1","space-1",1)
    def test_agent_scope_mismatch_rejected(self):
        p=make_plan(); p["agents"][0]["capabilities"]=[]
        with self.assertRaises(AgentRuntimeError): validate_plan(p,"owner-1","space-1",1)
    def test_unknown_agent_rejected(self):
        p=make_plan(); p["nodes"][0]["agent_id"]="intruder"
        with self.assertRaises(AgentRuntimeError): validate_plan(p,"owner-1","space-1",1)
    def test_duplicate_json_keys_rejected(self):
        from orbi_agent_runtime import strict_load
        with self.assertRaises(ValueError): strict_load('{"a":1,"a":2}')
    def test_tool_allowlist_and_live_authority(self):
        tools=ToolRegistry([ToolSpec("lookup","read",lambda a:a["id"])]); auth=Authority(False)
        orch=AgentOrchestrator(self.j,Planner(self.plan),tools,auth,Approvals(),Executor({"lookup":lambda a:{}}))
        pid=orch.create_from_intent("owner-1","space-1","read",{})
        with self.assertRaises(AgentRuntimeError): orch.run_ready(pid,now=10)
        self.assertEqual(self.j.snapshot(pid)["read"],"ready")
    def test_non_idempotent_unknown_result_quarantined(self):
        p=make_plan(); p["nodes"]=p["nodes"][1:]; p["nodes"][0]["dependencies"]=[]
        tools=ToolRegistry([ToolSpec("send","external_communication",lambda a:a["to"])])
        auth=Authority(); orch=AgentOrchestrator(self.j,Planner(p),tools,auth,Approvals(),Executor({"send":lambda a:(_ for _ in ()).throw(TimeoutError())})); pid=orch.create_from_intent("owner-1","space-1","send",{})
        n=p["nodes"][0]; receipt={"digest":operation_digest(n),"owner":"owner-1","expires":300}; self.j.approve(pid,"send",receipt,Approvals(),now=10)
        with self.assertRaises(AgentRuntimeError): orch.run_ready(pid,now=11)
        self.assertEqual(self.j.snapshot(pid)["send"],"quarantined")
    def test_restart_quarantines_running_node(self):
        pid=self.j.submit(self.plan,"owner-1","space-1","test",now=1); n=self.plan["nodes"][0]; self.j.claim(pid,n,2)
        self.j.close(); self.j=AgentJournal(self.path)
        self.assertEqual(self.j.snapshot(pid)["read"],"quarantined")
    def test_approval_is_bound_to_exact_action(self):
        pid=self.j.submit(self.plan,"owner-1","space-1","test",now=1)
        n=self.plan["nodes"][1]; bad={"digest":"wrong","owner":"owner-1","expires":200}
        with self.assertRaises(AgentRuntimeError): self.j.approve(pid,"send",bad,Approvals(),now=10)
    def test_revocation_blocks_unstarted_nodes(self):
        pid=self.j.submit(self.plan,"owner-1","space-1","test",now=1)
        self.j.schedule(pid,at_unix=10,trigger_id="pending",now=1)
        self.j.revoke(pid)
        self.assertEqual(self.j.snapshot(pid),{"read":"revoked","send":"revoked"})
        self.assertEqual(self.j.due_triggers(now=20),[])
    def test_recurring_trigger_creates_fresh_plan_instance(self):
        p=make_plan(); p["nodes"]=p["nodes"][:1]
        tools=ToolRegistry([ToolSpec("lookup","read",lambda a:a["id"])])
        orch=AgentOrchestrator(self.j,Planner(p),tools,Authority(),Approvals(),Executor({"lookup":lambda a:{"ok":True}}))
        pid=self.j.submit(p,"owner-1","space-1","scheduled",now=1)
        self.j.schedule(pid,at_unix=10,interval_seconds=60,trigger_id="daily",now=1)
        first=orch.run_due_triggers(now=10)
        self.assertEqual(first["daily"]["read"],"completed")
        self.assertEqual(self.j.due_triggers(now=69),[])
        second=orch.run_due_triggers(now=70)
        self.assertEqual(second["daily"]["read"],"completed")
        self.assertTrue(self.j.verify_chain())

    def test_ready_loop_executes_multiple_dependency_layers(self):
        p=make_plan(); p["nodes"]=p["nodes"][:1]
        second=dict(p["nodes"][0]); second["node_id"]="second"; second["arguments"]={"id":"doc-2"}; second["resource"]="doc-2"; second["dependencies"]=["read"]
        p["nodes"].append(second); p["agents"][0]["capabilities"].append({"tool":"lookup","operation":"read","resource":"doc-2"})
        tools=ToolRegistry([ToolSpec("lookup","read",lambda a:a["id"])])
        orch=AgentOrchestrator(self.j,Planner(p),tools,Authority(),Approvals(),Executor({"lookup":lambda a:{"id":a["id"]}}))
        pid=orch.create_from_intent("owner-1","space-1","two reads",{})
        self.assertEqual(orch.run_ready(pid,now=100),{"read":"completed","second":"completed"})
    def test_artifact_sink_persists_content_addressed_result(self):
        class Sink:
            def persist(self,owner,space,pid,node,result): return "cas://sha256/"+"a"*64
        p=make_plan(); p["nodes"]=p["nodes"][:1]
        tools=ToolRegistry([ToolSpec("lookup","read",lambda a:a["id"])])
        orch=AgentOrchestrator(self.j,Planner(p),tools,Authority(),Approvals(),Executor({"lookup":lambda a:{"answer":42}}),Sink())
        pid=orch.create_from_intent("owner-1","space-1","save result",{})
        orch.run_ready(pid,now=100)
        row=self.j.db.execute("SELECT artifact_ref,result_digest FROM nodes WHERE plan_id=? AND node_id='read'",(pid,)).fetchone()
        self.assertTrue(row[0].startswith("cas://sha256/")); self.assertEqual(len(row[1]),64)
    def test_one_shot_trigger_disables_after_ack(self):
        p=make_plan(); p["nodes"]=p["nodes"][:1]
        pid=self.j.submit(p,"owner-1","space-1","once",now=1)
        self.j.schedule(pid,at_unix=10,trigger_id="once",now=1)
        self.assertEqual(len(self.j.due_triggers(now=10)),1)
        self.j.acknowledge_trigger("once",now=10)
        self.assertEqual(self.j.due_triggers(now=100),[])

    def test_dispatch_rechecks_live_authority(self):
        class FlippingAuthority:
            def __init__(self): self.calls=0
            def authorize(self,*args): self.calls+=1; return self.calls==1
        p=make_plan(); p["nodes"]=p["nodes"][:1]
        tools=ToolRegistry([ToolSpec("lookup","read",lambda a:a["id"])])
        orch=AgentOrchestrator(self.j,Planner(p),tools,FlippingAuthority(),Approvals(),Executor({"lookup":lambda a:{"ok":True}}))
        pid=orch.create_from_intent("owner-1","space-1","read",{})
        self.assertEqual(orch.run_ready(pid,now=100)["read"],"failed")
    def test_dependency_failure_marks_downstream_blocked_failed(self):
        p=make_plan(); p["nodes"][0]["idempotent"]=True
        tools=ToolRegistry([ToolSpec("lookup","read",lambda a:a["id"]),ToolSpec("send","external_communication",lambda a:a["to"])])
        orch=AgentOrchestrator(self.j,Planner(p),tools,Authority(),Approvals(),Executor({"lookup":lambda a:(_ for _ in ()).throw(ValueError("bad")),"send":lambda a:{}}))
        pid=orch.create_from_intent("owner-1","space-1","fail dependency",{})
        states=orch.run_ready(pid,now=100)
        self.assertEqual(states["read"],"failed"); self.assertEqual(states["send"],"blocked_failed")
    def test_orchestrator_revocation_calls_worker_executor(self):
        p=make_plan(); tools=ToolRegistry([ToolSpec("lookup","read",lambda a:a["id"]),ToolSpec("send","external_communication",lambda a:a["to"])])
        executor=Executor({"lookup":lambda a:{},"send":lambda a:{}})
        orch=AgentOrchestrator(self.j,Planner(p),tools,Authority(),Approvals(),executor)
        pid=self.j.submit(p,"owner-1","space-1","revoke",now=1)
        self.assertTrue(orch.revoke(pid)); self.assertEqual(executor.cancelled,[pid])
        self.assertEqual(self.j.snapshot(pid)["read"],"revoked")

    def test_delegation_fanout_is_bounded(self):
        p=make_plan()
        for i in range(5):
            p["agents"].append({"agent_id":f"child-{i}","parent_agent_id":"root","depth":1,"capabilities":[]})
        with self.assertRaises(AgentRuntimeError): validate_plan(p,"owner-1","space-1",1)
    def test_approval_expiry_is_rechecked_at_dispatch(self):
        p=make_plan(); p["nodes"]=p["nodes"][1:]; p["nodes"][0]["dependencies"]=[]
        tools=ToolRegistry([ToolSpec("send","external_communication",lambda a:a["to"])])
        orch=AgentOrchestrator(self.j,Planner(p),tools,Authority(),Approvals(),Executor({"send":lambda a:{"sent":True}}))
        pid=orch.create_from_intent("owner-1","space-1","send",{})
        n=p["nodes"][0]; receipt={"digest":operation_digest(n),"owner":"owner-1","expires":200}
        self.j.approve(pid,"send",receipt,Approvals(),now=100)
        with self.assertRaises(AgentRuntimeError): orch.run_ready(pid,now=201)
        self.assertEqual(self.j.snapshot(pid)["send"],"ready")
    def test_plan_identity_mismatch_rejected(self):
        with self.assertRaises(AgentRuntimeError): self.j.submit(self.plan,"other-owner","space-1","bad",now=1)

    def test_event_chain_detects_tampering(self):
        pid=self.j.submit(self.plan,"owner-1","space-1","test",now=1)
        self.j.db.execute("UPDATE events SET payload=? WHERE plan_id=?",(b'{"tampered":true}',pid))
        self.assertFalse(self.j.verify_chain())

if __name__=='__main__': unittest.main()
