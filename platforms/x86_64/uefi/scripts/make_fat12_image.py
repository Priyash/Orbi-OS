#!/usr/bin/env python3
"""Create a 1.44 MiB FAT12 removable-media UEFI image with BOOTX64.EFI."""
import math, pathlib, struct, sys
SECTOR=512; TOTAL=2880; RESERVED=1; FATS=2; FAT_SECTORS=9; ROOT_ENTRIES=224; ROOT_SECTORS=14
DATA_START=RESERVED+FATS*FAT_SECTORS+ROOT_SECTORS

def short(name):
    base, dot, ext=name.partition('.')
    return base.upper().ljust(8)[:8].encode('ascii')+ext.upper().ljust(3)[:3].encode('ascii')
def entry(name, attr, cluster=0, size=0):
    e=bytearray(32); e[:11]=short(name); e[11]=attr; struct.pack_into('<H',e,26,cluster); struct.pack_into('<I',e,28,size); return e

def set_fat12(fat, cluster, value):
    off=cluster+cluster//2
    if cluster&1:
        fat[off]=(fat[off]&0x0f)|((value<<4)&0xf0); fat[off+1]=(value>>4)&0xff
    else:
        fat[off]=value&0xff; fat[off+1]=(fat[off+1]&0xf0)|((value>>8)&0x0f)

def main(src,dst,kernel_path=None):
    payload=pathlib.Path(src).read_bytes()
    kernel=pathlib.Path(kernel_path).read_bytes() if kernel_path else b''
    if not payload or len(payload)>1_400_000: raise SystemExit('EFI application size is invalid for FAT12 image')
    if kernel_path and (not kernel or len(kernel)>1_400_000): raise SystemExit('kernel image size is invalid for FAT12')
    image=bytearray(TOTAL*SECTOR)
    b=bytearray(SECTOR); b[0:3]=b'\xeb\x3c\x90'; b[3:11]=b'ORBIUEFI'; struct.pack_into('<HBHBHHBHHHII',b,11,SECTOR,1,RESERVED,FATS,ROOT_ENTRIES,TOTAL,0xf0,FAT_SECTORS,18,2,0,0); b[36]=0; b[38]=0x29; struct.pack_into('<I',b,39,0x4f524249); b[43:54]=b'ORBI UEFI  '; b[54:62]=b'FAT12   '; b[510:512]=b'\x55\xaa'; image[:SECTOR]=b
    fat=bytearray(FAT_SECTORS*SECTOR); fat[:3]=b'\xf0\xff\xff'
    root=bytearray(ROOT_SECTORS*SECTOR); root[0:32]=entry('EFI',0x10,2)
    # EFI directory cluster 2; BOOT directory cluster 3; payload begins cluster 4.
    root_off=(RESERVED+FATS*FAT_SECTORS)*SECTOR
    image[root_off:root_off+len(root)]=root
    data_off=DATA_START*SECTOR
    efi_dir=bytearray(SECTOR); efi_dir[0:32]=entry('.',0x10,2); efi_dir[32:64]=entry('..',0x10,0); efi_dir[64:96]=entry('BOOT',0x10,3)
    boot_dir=bytearray(SECTOR); boot_dir[0:32]=entry('.',0x10,3); boot_dir[32:64]=entry('..',0x10,2)
    kernel_clusters=math.ceil(len(kernel)/SECTOR) if kernel else 0
    kernel_first=4 if kernel else 0
    clusters=math.ceil(len(payload)/SECTOR); first=4+kernel_clusters
    if kernel: root[32:64]=entry('KERNEL.ELF',0x20,kernel_first,len(kernel))
    image[root_off:root_off+len(root)]=root
    if kernel_clusters + clusters + 2 > (TOTAL - DATA_START): raise SystemExit('FAT12 data area capacity exceeded')
    boot_dir[64:96]=entry('BOOTX64.EFI',0x20,first,len(payload))
    image[data_off:data_off+SECTOR]=efi_dir; image[data_off+SECTOR:data_off+2*SECTOR]=boot_dir
    for i in range(kernel_clusters):
        cluster=kernel_first+i; set_fat12(fat,cluster,0xfff if i==kernel_clusters-1 else cluster+1)
        chunk=kernel[i*SECTOR:(i+1)*SECTOR]; off=data_off+(cluster-2)*SECTOR; image[off:off+len(chunk)]=chunk
    for i in range(clusters):
        cluster=first+i; set_fat12(fat,cluster,0xfff if i==clusters-1 else cluster+1)
        chunk=payload[i*SECTOR:(i+1)*SECTOR]; off=data_off+(cluster-2)*SECTOR; image[off:off+len(chunk)]=chunk
    set_fat12(fat,2,0xfff); set_fat12(fat,3,0xfff)
    for n in range(FATS):
        off=(RESERVED+n*FAT_SECTORS)*SECTOR; image[off:off+len(fat)]=fat
    image[data_off:data_off+SECTOR]=efi_dir
    image[data_off+SECTOR:data_off+2*SECTOR]=boot_dir
    pathlib.Path(dst).parent.mkdir(parents=True,exist_ok=True); pathlib.Path(dst).write_bytes(image)
    print(f'created {dst}: {len(image)} bytes, EFI payload {len(payload)} bytes')
if __name__=='__main__':
    if len(sys.argv) not in (3,4): raise SystemExit('usage: make_fat12_image.py BOOTX64.EFI output.img [KERNEL.ELF]')
    main(sys.argv[1],sys.argv[2],sys.argv[3] if len(sys.argv)==4 else None)
