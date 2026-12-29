import unittest
from orbi_shell import *
class ShellTests(unittest.TestCase):
 def test_horizon_is_policy_gated(self): self.assertIn('no action is taken',OrbiShell().execute('horizon',ShellContext('node-1')))
 def test_shell_is_allowlisted_and_never_executes_arbitrary_commands(self): self.assertIn('Unknown',OrbiShell().execute('rm -rf /',ShellContext('n')))
 def test_status_views(self):
  s=OrbiShell(); c=ShellContext('node-a',3,2,80); self.assertIn('3',s.execute('spaces',c)); self.assertIn('80%',s.execute('power',c))
 def test_input_bounded(self): self.assertIn('rejected',OrbiShell().execute('x'*300,ShellContext('n')))
if __name__=='__main__': unittest.main()
