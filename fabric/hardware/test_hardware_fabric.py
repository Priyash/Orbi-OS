import unittest
from hardware_fabric import *

class Verifier:
    def __init__(self,ok=True): self.ok=ok
    def verify(self,m): return self.ok

def profile(**kw):
    base=dict(profile_id="generic-aarch64",architecture=Architecture.AARCH64,role=NodeRole.FULL,
      support_tier=SupportTier.TIER_1,boot_chain="uefi",bsp_id="generic-bsp",kernel_abi="linux-6",
      required_subsystems=("storage","network"),available_subsystems=("storage","network","display"),
      secure_boot=True,verified_boot_measurements=True,memory_mb=8192,storage_mb=65536,
      accelerator_apis=("vulkan","opencl"))
    base.update(kw); return HardwareProfile(**base)

def driver(**kw):
    base=dict(package_id="orbi-net",version="1.0.0",architecture=Architecture.AARCH64,kernel_abi="linux-6",
      subsystem="network",privilege=DriverPrivilege.DEVICE_SERVICE,signed_payload_sha256="a"*64,
      publisher_key_id="publisher-1",permissions=("device.network.read",))
    base.update(kw); return DriverManifest(**base)

class HardwareFabricTests(unittest.TestCase):
    def test_tier1_requires_secure_and_measured_boot(self):
        with self.assertRaises(HardwareError): profile(secure_boot=False).validate()
    def test_full_node_resource_floor(self):
        with self.assertRaises(HardwareError): profile(memory_mb=1024).validate()
    def test_required_subsystem_must_exist(self):
        with self.assertRaises(HardwareError): profile(available_subsystems=("network",)).validate()
    def test_valid_profile(self): profile().validate()
    def test_driver_signature_required(self):
        with self.assertRaises(HardwareError): DriverAdmission(profile(),Verifier(False)).admit(driver())
    def test_driver_architecture_must_match(self):
        with self.assertRaises(HardwareError): DriverAdmission(profile(),Verifier()).admit(driver(architecture=Architecture.X86_64))
    def test_driver_kernel_abi_must_match(self):
        with self.assertRaises(HardwareError): DriverAdmission(profile(),Verifier()).admit(driver(kernel_abi="linux-5"))
    def test_driver_subsystem_must_exist(self):
        with self.assertRaises(HardwareError): DriverAdmission(profile(),Verifier()).admit(driver(subsystem="camera"))
    def test_driver_digest_format(self):
        with self.assertRaises(HardwareError): DriverAdmission(profile(),Verifier()).admit(driver(signed_payload_sha256="bad"))
    def test_unreviewed_kernel_driver_rejected(self):
        with self.assertRaises(HardwareError): DriverAdmission(profile(),Verifier()).admit(driver(privilege=DriverPrivilege.KERNEL,subsystem="camera"))
    def test_valid_driver_isolated_as_device_service(self):
        admitted=DriverAdmission(profile(),Verifier()).admit(driver())
        self.assertEqual(admitted.isolation_domain,"device-service:orbi-net")
    def test_placement_requires_enrolled_online_node(self):
        p=profile(); req=ComputeRequest(1024)
        self.assertFalse(NodePlacement.eligible(NodeOffer("n1",p,True,False,4096),req))
        self.assertFalse(NodePlacement.eligible(NodeOffer("n1",p,False,True,4096),req))
    def test_placement_checks_accelerator(self):
        p=profile(); self.assertFalse(NodePlacement.eligible(NodeOffer("n1",p,True,True,4096),ComputeRequest(1024,"cuda")))
    def test_placement_prefers_full_node(self):
        full=NodeOffer("full",profile(),True,True,4096)
        edge=NodeOffer("edge",profile(profile_id="edge",role=NodeRole.EDGE,memory_mb=1024,storage_mb=4096),True,True,4096)
        self.assertEqual(NodePlacement.choose([edge,full],ComputeRequest(512)).node_id,"full")
    def test_local_data_not_placed_on_peripheral(self):
        peripheral=NodeOffer("periph",profile(profile_id="periph",role=NodeRole.PERIPHERAL,memory_mb=512,storage_mb=512),True,True,4096)
        self.assertFalse(NodePlacement.eligible(peripheral,ComputeRequest(128,requires_local_data=True)))
    def test_no_eligible_node_returns_none(self):
        self.assertIsNone(NodePlacement.choose([],ComputeRequest(100)))

if __name__ == "__main__": unittest.main()
