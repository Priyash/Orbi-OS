#!/usr/bin/env python3
"""Create a 1.44 MiB FAT12 UEFI image with a development kernel manifest."""
import hashlib, math, pathlib, struct, subprocess, sys
SECTOR=512; TOTAL=2880; RESERVED=1; FATS=2; FAT_SECTORS=9; ROOT_ENTRIES=224; ROOT_SECTORS=14
DATA_START=RESERVED+FATS*FAT_SECTORS+ROOT_SECTORS
MANIFEST_BYTES=168
DEV_KEY_ID=b"ORBI-DEV-MANIFEST-KEY-ID-0000000"

def short(name):
    base, dot, ext=name.partition('.')
    return base.upper().ljust(8)[:8].encode('ascii')+ext.upper().ljust(3)[:3].encode('ascii')
def entry(name, attr, cluster=0, size=0):
    e=bytearray(32); e[:11]=short(name); e[11]=attr; struct.pack_into('<H',e,26,cluster); struct.pack_into('<I',e,28,size); return e
def set_fat12(fat, cluster, value):
    off=cluster+cluster//2
    if cluster&1: fat[off]=(fat[off]&0x0f)|((value<<4)&0xf0); fat[off+1]=(value>>4)&0xff
    else: fat[off]=value&0xff; fat[off+1]=(fat[off+1]&0xf0)|((value>>8)&0x0f)
def make_dev_manifest(kernel):
    if len(kernel)<64 or kernel[:4]!=b'\x7fELF' or kernel[4]!=2 or kernel[5]!=1:
        raise SystemExit('kernel must be little-endian ELF64')
    entry_point=struct.unpack_from('<Q',kernel,24)[0]
    phoff=struct.unpack_from('<Q',kernel,32)[0]
    phentsize,phnum=struct.unpack_from('<HH',kernel,54)
    if phentsize<56 or phnum==0 or phoff+phentsize*phnum>len(kernel):
        raise SystemExit('invalid ELF program-header table')
    loads=[]
    for i in range(phnum):
        p=phoff+i*phentsize
        typ=struct.unpack_from('<I',kernel,p)[0]
        if typ==1:
            loads.append(struct.unpack_from('<Q',kernel,p+24)[0])
    if not loads: raise SystemExit('ELF has no PT_LOAD segments')
    base=min(loads)
    if entry_point<base: raise SystemExit('ELF entry precedes load base')
    record=bytearray(MANIFEST_BYTES)
    record[:8]=b'ORBIKMF1'
    struct.pack_into('<HHIQQQ',record,8,1,MANIFEST_BYTES,0x8664,len(kernel),entry_point-base,0)
    record[40:72]=DEV_KEY_ID
    record[72:104]=hashlib.sha256(kernel).digest()
    canonical = (b"ORBI-KERNEL-V1\\0\\0" +
                 struct.pack('<HIQQQ', 1, 0x8664, len(kernel), entry_point-base, 0) +
                 DEV_KEY_ID + hashlib.sha256(kernel).digest())
    repo_root = pathlib.Path(__file__).resolve().parents[4]
    signed = subprocess.run(
        ["cargo", "run", "--quiet", "--manifest-path", str(repo_root / "core/Cargo.toml"),
         "-p", "orbi-dev-manifest-signer", "--", canonical.hex()],
        cwd=repo_root, check=True, capture_output=True, text=True)
    signature = bytes.fromhex(signed.stdout.strip())
    if len(signature) != 64:
        raise SystemExit('development signer returned an invalid signature length')
    record[104:168] = signature
    return bytes(record)
def main(src,dst,kernel_path=None):
    payload=pathlib.Path(src).read_bytes()
    kernel=pathlib.Path(kernel_path).read_bytes() if kernel_path else b''
    manifest=make_dev_manifest(kernel) if kernel else b''
    if not payload or len(payload)>1_400_000: raise SystemExit('EFI application size is invalid for FAT12 image')
    if kernel_path and (not kernel or len(kernel)>1_400_000): raise SystemExit('kernel image size is invalid for FAT12')
    image=bytearray(TOTAL*SECTOR)
    b=bytearray(SECTOR); b[0:3]=b'\xeb\x3c\x90'; b[3:11]=b'ORBIUEFI'; struct.pack_into('<HBHBHHBHHHII',b,11,SECTOR,1,RESERVED,FATS,ROOT_ENTRIES,TOTAL,0xf0,FAT_SECTORS,18,2,0,0); b[36]=0; b[38]=0x29; struct.pack_into('<I',b,39,0x4f524249); b[43:54]=b'ORBI UEFI  '; b[54:62]=b'FAT12   '; b[510:512]=b'\x55\xaa'; image[:SECTOR]=b
    fat=bytearray(FAT_SECTORS*SECTOR); fat[:3]=b'\xf0\xff\xff'
    root=bytearray(ROOT_SECTORS*SECTOR); root[0:32]=entry('EFI',0x10,2)
    root_off=(RESERVED+FATS*FAT_SECTORS)*SECTOR
    data_off=DATA_START*SECTOR
    efi_dir=bytearray(SECTOR); efi_dir[0:32]=entry('.',0x10,2); efi_dir[32:64]=entry('..',0x10,0); efi_dir[64:96]=entry('BOOT',0x10,3)
    boot_dir=bytearray(SECTOR); boot_dir[0:32]=entry('.',0x10,3); boot_dir[32:64]=entry('..',0x10,2)
    kernel_clusters=math.ceil(len(kernel)/SECTOR) if kernel else 0
    manifest_clusters=math.ceil(len(manifest)/SECTOR) if manifest else 0
    kernel_first=4 if kernel else 0
    manifest_first=kernel_first+kernel_clusters if manifest else 0
    clusters=math.ceil(len(payload)/SECTOR); first=4+kernel_clusters+manifest_clusters
    if kernel: root[32:64]=entry('KERNEL.ELF',0x20,kernel_first,len(kernel))
    if manifest: root[64:96]=entry('KERNEL.MANIFEST',0x20,manifest_first,len(manifest))
    image[root_off:root_off+len(root)]=root
    if kernel_clusters+manifest_clusters+clusters+2>(TOTAL-DATA_START): raise SystemExit('FAT12 data area capacity exceeded')
    boot_dir[64:96]=entry('BOOTX64.EFI',0x20,first,len(payload))
    image[data_off:data_off+SECTOR]=efi_dir; image[data_off+SECTOR:data_off+2*SECTOR]=boot_dir
    def write_chain(data,first_cluster):
        count=math.ceil(len(data)/SECTOR)
        for i in range(count):
            cluster=first_cluster+i; set_fat12(fat,cluster,0xfff if i==count-1 else cluster+1)
            chunk=data[i*SECTOR:(i+1)*SECTOR]; off=data_off+(cluster-2)*SECTOR; image[off:off+len(chunk)]=chunk
    if kernel: write_chain(kernel,kernel_first)
    if manifest: write_chain(manifest,manifest_first)
    write_chain(payload,first)
    set_fat12(fat,2,0xfff); set_fat12(fat,3,0xfff)
    for n in range(FATS):
        off=(RESERVED+n*FAT_SECTORS)*SECTOR; image[off:off+len(fat)]=fat
    image[data_off:data_off+SECTOR]=efi_dir; image[data_off+SECTOR:data_off+2*SECTOR]=boot_dir
    pathlib.Path(dst).parent.mkdir(parents=True,exist_ok=True); pathlib.Path(dst).write_bytes(image)
    print(f'created {dst}: {len(image)} bytes, EFI {len(payload)} bytes, kernel {len(kernel)} bytes, manifest {len(manifest)} bytes')
if __name__=='__main__':
    if len(sys.argv) not in (3,4): raise SystemExit('usage: make_fat12_image.py BOOTX64.EFI output.img [KERNEL.ELF]')
    main(sys.argv[1],sys.argv[2],sys.argv[3] if len(sys.argv)==4 else None)
