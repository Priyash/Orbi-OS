import hashlib, unittest
from update_manager import *
class Verifier(SignatureVerifier):
 def __init__(self,ok=True): self.ok=ok
 def verify(self,payload,signature): return self.ok and signature==b"valid"
class Slots(SlotBackend):
 def __init__(self): self.image=None; self.pending=None; self.good=None; self.rolled=False
 def stage_inactive(self,image): self.image=image; return "B"
 def mark_boot_pending(self,slot,version): self.pending=(slot,version)
 def mark_good(self,slot,version): self.good=(slot,version)
 def rollback(self): self.rolled=True
class UpdateTests(unittest.TestCase):
 def setup_update(self,verifier=None):
  image=b"orbi system image"; m=UpdateManifest(2,hashlib.sha256(image).hexdigest(),len(image),"x86_64",b"valid"); slots=Slots(); u=UpdateManager(verifier or Verifier(),slots,1,"x86_64"); return u,slots,m,image
 def test_verified_update_commits_only_after_healthy_boot(self):
  u,s,m,i=self.setup_update(); u.stage(m,i); u.verify_staged(); u.activate_on_reboot(); self.assertEqual(s.pending,("B",2)); u.confirm_boot(True); self.assertEqual(u.current_version,2); self.assertEqual(s.good,("B",2))
 def test_failed_health_check_rolls_back_without_advancing_version(self):
  u,s,m,i=self.setup_update(); u.stage(m,i); u.verify_staged(); u.activate_on_reboot(); u.confirm_boot(False); self.assertTrue(s.rolled); self.assertEqual(u.current_version,1); self.assertEqual(u.state,UpdateState.ROLLED_BACK)
 def test_signature_digest_hardware_and_rollback_are_enforced(self):
  u,s,m,i=self.setup_update(Verifier(False))
  with self.assertRaises(UpdateError): u.stage(m,i)
  u,s,m,i=self.setup_update()
  with self.assertRaises(UpdateError): u.stage(UpdateManifest(1,m.image_sha256,m.image_size,m.hardware_family,b"valid"),i)
  with self.assertRaises(UpdateError): u.stage(UpdateManifest(2,m.image_sha256,m.image_size,"arm64",b"valid"),i)
  with self.assertRaises(UpdateError): u.stage(m,i+b"tamper")
 def test_update_state_machine_rejects_out_of_order_calls(self):
  u,s,m,i=self.setup_update()
  with self.assertRaises(UpdateError): u.activate_on_reboot()
  u.stage(m,i)
  with self.assertRaises(UpdateError): u.confirm_boot(True)
if __name__=='__main__': unittest.main()
