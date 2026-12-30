#!/usr/bin/env python3
"""Recover complete MOV members from a ZIP whose central directory is missing.

Usage: python tools/zip_mov_recovery.py Archive1.zip recovered/
Supports stored/deflate ZIP entries with data descriptors; verifies size and CRC.
"""
import argparse
import binascii
import struct
import zlib
from pathlib import Path

LOCAL=b"PK\x03\x04"
DESCRIPTOR=b"PK\x07\x08"

def headers(path):
    offsets=[]
    with path.open("rb") as source:
        pos=0; overlap=b""
        while chunk:=source.read(4*1024*1024):
            data=overlap+chunk; base=pos-len(overlap); cursor=0
            while True:
                found=data.find(LOCAL,cursor)
                if found<0: break
                offsets.append(base+found); cursor=found+1
            overlap=data[-3:]; pos+=len(chunk)
    result=[]
    with path.open("rb") as source:
        for offset in offsets:
            source.seek(offset); h=source.read(30)
            if len(h)!=30: continue
            v=struct.unpack("<IHHHHHIIIHH",h)
            name_len,extra_len=v[9],v[10]
            name=source.read(name_len).decode("utf-8","replace")
            result.append({"offset":offset,"flags":v[2],"method":v[3],"crc":v[6],
                           "compressed":v[7],"uncompressed":v[8],"name":name,
                           "data":offset+30+name_len+extra_len})
    return result

def recover(archive,destination):
    entries=headers(archive); destination.mkdir(parents=True,exist_ok=True)
    recovered=skipped=0
    with archive.open("rb") as source:
        for i,entry in enumerate(entries):
            name=Path(entry["name"]).name
            if not entry["name"].lower().endswith(".mov") or entry["name"].startswith("__MACOSX/") or name.startswith("._"):
                continue
            if i+1>=len(entries): skipped+=1; continue
            next_offset=entries[i+1]["offset"]
            if entry["flags"]&8:
                source.seek(next_offset-16); tail=source.read(16)
                if len(tail)==16 and tail[:4]==DESCRIPTOR:
                    crc,compressed,uncompressed=struct.unpack("<III",tail[4:]); end=next_offset-16
                else:
                    source.seek(next_offset-12); tail=source.read(12)
                    if len(tail)!=12: skipped+=1; continue
                    crc,compressed,uncompressed=struct.unpack("<III",tail); end=next_offset-12
            else:
                crc,compressed,uncompressed=entry["crc"],entry["compressed"],entry["uncompressed"]
                end=entry["data"]+compressed
            if entry["data"]+compressed!=end: skipped+=1; continue
            source.seek(entry["data"]); payload=source.read(compressed)
            try:
                data=zlib.decompress(payload,-15) if entry["method"]==8 else payload
                if entry["method"] not in (0,8): raise ValueError("unsupported compression")
                if len(data)!=uncompressed or (binascii.crc32(data)&0xffffffff)!=crc: raise ValueError("CRC/size mismatch")
                (destination/name).write_bytes(data); recovered+=1
                print("OK",name,len(data))
            except Exception as error:
                skipped+=1; print("SKIP",name,error)
    print(f"Recovered {recovered}; skipped {skipped}")
    return recovered

if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("archive",type=Path)
    parser.add_argument("destination",type=Path)
    args=parser.parse_args()
    recover(args.archive,args.destination)
