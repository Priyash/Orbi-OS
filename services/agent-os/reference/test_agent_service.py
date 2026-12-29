import tempfile, unittest
from pathlib import Path
from orbi_agent_runtime import AgentJournal, AgentOrchestrator, ToolRegistry, ToolSpec, AgentRuntimeError
from orbi_agent_service import AgentOSService, AuthenticatedPrincipal
from test_agent_runtime import make_plan, Planner, Authority, Executor, Approvals

class PrincipalVerifier:
    def verify(self, principal): return principal.session_id == "session-1"

class AgentServiceTests(unittest.TestCase):
    def setUp(self):
        self.tmp=tempfile.TemporaryDirectory(); self.j=AgentJournal(Path(self.tmp.name)/"agent.db")
        p=make_plan(); p["nodes"]=p["nodes"][:1]
        self.orch=AgentOrchestrator(self.j,Planner(p),ToolRegistry([ToolSpec("lookup","read",lambda a:a["id"])]),Authority(),Approvals(),Executor({"lookup":lambda a:{"ok":True}}))
        self.s=AgentOSService(self.orch,self.j,PrincipalVerifier())
        self.user=AuthenticatedPrincipal("owner-1","session-1",True,frozenset({"agent.intent.create","agent.execute","agent.read","agent.cancel","agent.schedule","agent.approve"}))
    def tearDown(self): self.j.close(); self.tmp.cleanup()
    def test_intent_to_execution_to_status(self):
        r=self.s.submit_intent(self.user,{"space_id":"space-1","objective":"find a document","context":{}})
        self.assertEqual(self.s.run(self.user,r["plan_id"],now=100)["read"],"completed")
        self.assertEqual(self.s.status(self.user,r["plan_id"])["status"],"completed")
    def test_unauthenticated_rejected(self):
        bad=AuthenticatedPrincipal("owner-1","s",False,frozenset({"agent.intent.create"}))
        with self.assertRaises(AgentRuntimeError): self.s.submit_intent(bad,{"space_id":"s","objective":"x"})
    def test_forged_principal_receipt_rejected(self):
        forged=AuthenticatedPrincipal("owner-1","forged-session",True,frozenset({"agent.intent.create"}))
        with self.assertRaises(AgentRuntimeError): self.s.submit_intent(forged,{"space_id":"s","objective":"x"})
    def test_permission_required(self):
        p=AuthenticatedPrincipal("owner-1","s",True,frozenset())
        with self.assertRaises(AgentRuntimeError): self.s.submit_intent(p,{"space_id":"s","objective":"x"})
    def test_unknown_request_fields_rejected(self):
        with self.assertRaises(AgentRuntimeError): self.s.submit_intent(self.user,{"space_id":"s","objective":"x","shell":"rm -rf"})
    def test_owner_is_bound_to_authenticated_principal(self):
        r=self.s.submit_intent(self.user,{"space_id":"space-1","objective":"x"})
        intruder=AuthenticatedPrincipal("other-owner","s",True,frozenset({"agent.read"}))
        with self.assertRaises(AgentRuntimeError): self.s.status(intruder,r["plan_id"])
    def test_cancel_routes_through_executor_cleanup(self):
        r=self.s.submit_intent(self.user,{"space_id":"space-1","objective":"x"})
        self.assertTrue(self.s.cancel(self.user,r["plan_id"]))
        self.assertEqual(self.s.status(self.user,r["plan_id"])["status"],"revoked")
    def test_oversized_request_rejected(self):
        with self.assertRaises(AgentRuntimeError): self.s.submit_intent(self.user,{"space_id":"s","objective":"x","context":{"blob":"x"*70000}})

if __name__=="__main__": unittest.main()
