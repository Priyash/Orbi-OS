import unittest
from core_services import *
class CoreServiceTests(unittest.TestCase):
 def test_notifications_are_owner_scoped_and_bounded(self):
  c=NotificationCenter(1); c.publish(Notification('a','u','t','b',Priority.CRITICAL))
  with self.assertRaises(ServiceError): c.publish(Notification('b','u','t','b',Priority.LOW))
  c.publish(Notification('c','u','t','b',Priority.CRITICAL)); self.assertEqual([x.notification_id for x in c.list_for('u')],['c']); self.assertFalse(c.dismiss('other','c'))
 def test_quick_controls_require_authority_and_enforce_radio_policy(self):
  q=QuickControlService()
  with self.assertRaises(ServiceError): q.set_control('u','wifi',True,False)
  q.set_control('u','wifi',True,True); q.set_control('u','airplane_mode',True,True)
  revision,state=q.snapshot('u'); self.assertEqual(revision,2); self.assertFalse(state['wifi'])
  with self.assertRaises(ServiceError): q.set_control('u','bluetooth',True,True)
  q.set_control('u','airplane_mode',False,True); q.set_control('u','bluetooth',True,True)
 def test_privacy_grants_expire_revoke_and_one_shot(self):
  p=PrivacyCenter(); p.grant(PermissionGrant('app','camera','video call',20,True),now=10); self.assertTrue(p.authorize('app','camera','video call',now=11)); self.assertFalse(p.authorize('app','camera','video call',now=11)); p.grant(PermissionGrant('app','location','navigation',20),now=10); self.assertTrue(p.revoke('app','location')); self.assertFalse(p.authorize('app','location','navigation',now=11))
 def test_permission_rejects_long_lived_or_unknown_capability(self):
  p=PrivacyCenter()
  with self.assertRaises(ServiceError): p.grant(PermissionGrant('a','root','x',20),now=1)
  with self.assertRaises(ServiceError): p.grant(PermissionGrant('a','camera','x',31*86400),now=1)
 def test_surface_focus_is_owner_scoped_and_close_clears_focus(self):
  m=SurfaceManager(1); m.create(Surface('s','u','app',0,0,640,480)); self.assertFalse(m.focus('other','s')); self.assertTrue(m.focus('u','s')); self.assertTrue(m.close('u','s')); self.assertIsNone(m.focused())
 def test_surface_bounds_and_capacity(self):
  m=SurfaceManager(1); m.create(Surface('s','u','app',0,0,640,480))
  with self.assertRaises(ServiceError): m.create(Surface('x','u','app',0,0,0,1))
  with self.assertRaises(ServiceError): m.create(Surface('x','u','app',0,0,1,1))
  with self.assertRaises(ServiceError): SurfaceManager(0)
  with self.assertRaises(ServiceError): m.create(Surface('y','u','app',99999,0,1,1))
 def test_app_lifecycle_requires_signature_and_valid_transitions(self):
  a=ApplicationLifecycle(); manifest=AppManifest('app','a'*64,('camera',))
  with self.assertRaises(ServiceError): a.install(manifest,False)
  a.install(manifest,True); a.transition('app','starting'); a.transition('app','running'); a.transition('app','suspended'); a.transition('app','stopped')
  with self.assertRaises(ServiceError): a.transition('app','running')
 def test_quarantine_is_terminal(self):
  a=ApplicationLifecycle(); a.install(AppManifest('app','b'*64,()),True); a.transition('app','starting'); a.transition('app','quarantined')
  with self.assertRaises(ServiceError): a.transition('app','running')
 def test_accessibility_input_is_bounded(self):
  a=AccessibilityInput(4); self.assertEqual(a.validate_event('switch',b'go'),b'go')
  with self.assertRaises(ServiceError): a.validate_event('unknown',b'x')
  with self.assertRaises(ServiceError): a.validate_event('voice',b'12345')
 def test_power_thermal_and_battery_degrade_background(self):
  p=PowerManager(); p.update_telemetry(90,80); self.assertFalse(p.budget(False).background_allowed); p.update_telemetry(30,5); self.assertFalse(p.budget(False).background_allowed); self.assertEqual(p.budget(False).cpu_millis,0)
 def test_scoped_files_reject_traversal_and_require_authority(self):
  f=ScopedFileService(); f.write('u','docs/a.txt',b'hello',True); self.assertEqual(f.read('u','docs/a.txt',True),b'hello')
  with self.assertRaises(ServiceError): f.write('u','../escape',b'x',True)
  with self.assertRaises(ServiceError): f.read('u','docs/a.txt',False)

 def test_privacy_authority_rejects_invalid_clock_and_one_shot_types(self):
  p=PrivacyCenter()
  with self.assertRaises(ServiceError):
   p.grant(PermissionGrant('app','camera','capture',20,1),now=10)
  with self.assertRaises(ServiceError):
   p.grant(PermissionGrant('app','camera','capture',20),now=float('nan'))
  p.grant(PermissionGrant('app','camera','capture',20),now=10)
  self.assertFalse(p.authorize('app','camera','capture',now=float('nan')))
  with self.assertRaises(ServiceError):
   p.audit(now=float('inf'))

 def test_power_manager_rejects_invalid_thermal_threshold(self):
  for threshold in (float('nan'), float('inf'), -21, 151, True):
   with self.assertRaises(ServiceError):
    PowerManager(threshold)


 def test_notification_quiet_mode_is_owner_scoped_and_preserves_critical(self):
  center=NotificationCenter()
  with self.assertRaises(ServiceError):
   center.set_quiet_mode('u',True,False)
  center.set_quiet_mode('u',True,True)
  self.assertTrue(center.quiet_mode_enabled('u'))
  self.assertFalse(center.interruption_allowed('u',Priority.NORMAL))
  self.assertTrue(center.interruption_allowed('u',Priority.CRITICAL))
  self.assertTrue(center.interruption_allowed('other',Priority.NORMAL))
  center.set_quiet_mode('u',False,True)
  self.assertTrue(center.interruption_allowed('u',Priority.NORMAL))


 def test_notification_center_enforces_global_and_quiet_owner_bounds(self):
  center=NotificationCenter(per_owner_limit=1,max_total=2,max_quiet_owners=1)
  center.publish(Notification('a','u1','t','b'))
  center.publish(Notification('b','u2','t','b'))
  with self.assertRaises(ServiceError):
   center.publish(Notification('c','u3','t','b'))
  center.publish(Notification('d','u1','t','b',Priority.HIGH))
  self.assertEqual(len(center.list_for('u1')),1)
  center.set_quiet_mode('u1',True,True)
  with self.assertRaises(ServiceError):
   center.set_quiet_mode('u2',True,True)
  center.set_quiet_mode('u1',False,True)
  center.set_quiet_mode('u2',True,True)


 def test_core_services_reject_untrusted_owner_and_workload_shapes(self):
  center=NotificationCenter()
  self.assertFalse(center.dismiss('u',[]))
  privacy=PrivacyCenter()
  self.assertFalse(privacy.authorize([], 'camera', 'capture', now=1))
  self.assertFalse(privacy.revoke('app','root'))
  power=PowerManager()
  with self.assertRaises(ServiceError):
   power.budget('foreground')

 def test_privacy_audit_records_grants_denials_and_revocations_with_hash_chain(self):
  p=PrivacyCenter()
  p.grant(PermissionGrant('app','camera','video call',100,False),now=10)
  self.assertFalse(p.authorize('app','camera','photo capture',now=11))
  self.assertTrue(p.authorize('app','camera','video call',now=12))
  self.assertTrue(p.revoke('app','camera'))
  events=p.audit_events(subject='app')
  self.assertEqual([e.action for e in events],['grant','deny_purpose','allow','revoke'])
  self.assertTrue(p.verify_audit_chain())
  self.assertEqual(len(events[0].purpose_sha256),64)
  self.assertNotEqual(events[0].purpose_sha256,'video call')

 def test_privacy_audit_is_bounded_and_exposes_checkpoint(self):
  p=PrivacyCenter(max_audit_events=2)
  p.grant(PermissionGrant('app','camera','capture',100),now=1)
  p.authorize('app','camera','capture',now=2)
  p.revoke('app','camera')
  events=p.audit_events()
  self.assertEqual(len(events),2)
  sequence, anchor=p.audit_checkpoint()
  self.assertEqual(sequence,1)
  self.assertEqual(anchor,events[0].previous_hash)
  self.assertTrue(p.verify_audit_chain())

 def test_privacy_audit_chain_detects_tampering_and_rejects_bad_queries(self):
  from dataclasses import replace
  p=PrivacyCenter()
  p.grant(PermissionGrant('app','microphone','meeting',100),now=1)
  events=p.audit_events()
  altered=(replace(events[0], action='unlogged_access'),)
  self.assertFalse(p.verify_audit_chain(altered))
  with self.assertRaises(ServiceError):
   p.audit_events(subject=[],after_sequence=0)
  with self.assertRaises(ServiceError):
   p.audit_events(after_sequence=True)

 def test_privacy_audit_logs_expiration_without_retaining_expired_grant(self):
  p=PrivacyCenter()
  p.grant(PermissionGrant('app','location','navigation',5),now=1)
  self.assertEqual(p.audit(now=6),())
  self.assertEqual(p.audit_events()[-1].action,'expire')
  self.assertTrue(p.verify_audit_chain())

 def test_multiple_purpose_grants_for_one_capability_coexist_and_revoke_together(self):
  p=PrivacyCenter()
  p.grant(PermissionGrant('app','camera','video call',100,False),now=1)
  p.grant(PermissionGrant('app','camera','photo capture',100,False),now=1)
  self.assertEqual(len(p.audit(now=2)),2)
  self.assertTrue(p.authorize('app','camera','video call',now=3))
  self.assertTrue(p.authorize('app','camera','photo capture',now=4))
  self.assertTrue(p.revoke('app','camera'))
  self.assertEqual(p.audit(now=5),())
  self.assertFalse(p.authorize('app','camera','video call',now=6))
  self.assertTrue(p.verify_audit_chain())

if __name__=='__main__': unittest.main()
