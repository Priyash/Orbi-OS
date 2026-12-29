import pathlib, struct, unittest
ROOT=pathlib.Path(__file__).resolve().parents[1]
class UefiImageTests(unittest.TestCase):
 @classmethod
 def setUpClass(cls): cls.efi=(ROOT/'build/BOOTX64.EFI').read_bytes(); cls.img=(ROOT/'build/orbi-uefi-x86_64.img').read_bytes()
 def test_efi_is_pe32_plus_x64_application(self):
  self.assertEqual(self.efi[:2],b'MZ'); off=struct.unpack_from('<I',self.efi,0x3c)[0]; self.assertEqual(self.efi[off:off+4],b'PE\0\0'); self.assertEqual(struct.unpack_from('<H',self.efi,off+4)[0],0x8664); self.assertEqual(struct.unpack_from('<H',self.efi,off+24)[0],0x20b); self.assertEqual(struct.unpack_from('<H',self.efi,off+24+68)[0],10)
 def test_image_is_fat12_removable_media(self):
  self.assertEqual(len(self.img),1474560); self.assertEqual(self.img[510:512],b'\x55\xaa'); self.assertEqual(self.img[54:62],b'FAT12   '); self.assertEqual(struct.unpack_from('<H',self.img,11)[0],512)
 def test_boot_path_directories_and_efi_payload_are_present(self):
  root=19*512; data=33*512; efi=data; boot=data+512
  self.assertEqual(self.img[root:root+11],b'EFI        '); self.assertEqual(self.img[efi+64:efi+75],b'BOOT       '); self.assertEqual(self.img[boot+64:boot+75],b'BOOTX64 EFI')
  size=struct.unpack_from('<I',self.img,boot+64+28)[0]; self.assertEqual(size,len(self.efi)); self.assertEqual(self.img[data+2*512:data+2*512+size],self.efi)
if __name__=='__main__': unittest.main()
