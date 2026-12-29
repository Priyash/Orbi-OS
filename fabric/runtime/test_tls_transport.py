import os, socket, ssl, subprocess, tempfile, threading, unittest
from tls_transport import *

class TlsTransportTests(unittest.TestCase):
 @classmethod
 def setUpClass(cls):
  cls.tmp=tempfile.TemporaryDirectory(); d=cls.tmp.name
  def run(*args): subprocess.run(['openssl',*args],check=True,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
  run('req','-x509','-newkey','rsa:2048','-nodes','-keyout',d+'/ca.key','-out',d+'/ca.crt','-subj','/CN=Orbi Test CA','-days','2','-addext','basicConstraints=critical,CA:TRUE','-addext','keyUsage=critical,keyCertSign,cRLSign')
  for node in ('node-a','node-b'):
   run('req','-newkey','rsa:2048','-nodes','-keyout',d+f'/{node}.key','-out',d+f'/{node}.csr','-subj',f'/CN={node}')
   with open(d+f'/{node}.ext','w') as ext: ext.write(f'subjectAltName=DNS:{node}\nextendedKeyUsage=serverAuth,clientAuth\n')
   run('x509','-req','-in',d+f'/{node}.csr','-CA',d+'/ca.crt','-CAkey',d+'/ca.key','-CAcreateserial','-out',d+f'/{node}.crt','-days','2','-extfile',d+f'/{node}.ext')
  cls.d=d
 @classmethod
 def tearDownClass(cls): cls.tmp.cleanup()
 def test_two_nodes_exchange_authenticated_frames_over_mtls(self):
  server_ctx=make_server_context(self.d+'/ca.crt',self.d+'/node-b.crt',self.d+'/node-b.key')
  client_ctx=make_client_context(self.d+'/ca.crt',self.d+'/node-a.crt',self.d+'/node-a.key')
  listener=socket.socket(); listener.bind(('127.0.0.1',0)); listener.listen(1); address=listener.getsockname(); result={}
  def server():
   conn=accept_peer(listener,server_ctx,'node-b','node-a'); result['frame']=conn.receive(); conn.send('checkpoint_receipt',{'accepted':True},'receipt-1'); conn.close()
  t=threading.Thread(target=server); t.start(); client=connect_peer(address,client_ctx,'node-a','node-b'); client.send('heartbeat',{'space':'space-1'},'heartbeat-1'); receipt=client.receive(); client.close(); t.join(5); listener.close()
  self.assertFalse(t.is_alive()); self.assertEqual(result['frame'].sender,'node-a'); self.assertEqual(receipt.payload,{'accepted':True})
 def test_peer_identity_mismatch_is_rejected(self):
  server_ctx=make_server_context(self.d+'/ca.crt',self.d+'/node-b.crt',self.d+'/node-b.key'); client_ctx=make_client_context(self.d+'/ca.crt',self.d+'/node-a.crt',self.d+'/node-a.key')
  listener=socket.socket(); listener.bind(('127.0.0.1',0)); listener.listen(1); address=listener.getsockname(); errors=[]
  def server():
   try: accept_peer(listener,server_ctx,'node-b','node-c')
   except Exception as e: errors.append(e)
  t=threading.Thread(target=server); t.start()
  with self.assertRaises((TlsTransportError,ssl.SSLCertVerificationError)): connect_peer(address,client_ctx,'node-a','node-c')
  t.join(5); listener.close(); self.assertTrue(errors)
if __name__=='__main__': unittest.main()
