import struct, os, sys
from Crypto.Cipher import AES

KEY = bytes.fromhex('3FF229552FE0F0DC46A495F9E94766EB6B5106A136597C60E7132F413B7C016E')
PAKDIR = r'C:\Users\James\Games\Fortnite-10.40\windows-10.40\10.40\FortniteGame\Content\Paks'
MAGIC = 0x5A6F12E1

def read_fstring(buf, pos):
    n, = struct.unpack_from('<i', buf, pos); pos += 4
    if n > 0:
        s = buf[pos:pos+n-1].decode('latin1'); pos += n
    elif n < 0:
        ln = -n*2
        s = buf[pos:pos+ln-2].decode('utf-16le'); pos += ln
    else:
        s = ''
    return s, pos

def parse_pak(path):
    sz = os.path.getsize(path)
    with open(path,'rb') as f:
        f.seek(max(0, sz-1024))
        tail = f.read(len(tail) if False else sz - max(0, sz-1024))
        i = tail.rfind(struct.pack('<I', MAGIC))
        if i < 0: raise Exception('no footer')
        magic, ver, ioff, isize = struct.unpack_from('<IiQQ', tail, i)
        if ver == 8:
            # footer: magic, ver, ioff, isize, hash(20), bEncryptedIndex(1), keyguid(16)
            pass
        f.seek(ioff)
        idx = f.read(isize)
    buf = AES.new(KEY, AES.MODE_ECB).decrypt(idx)
    mp, pos = read_fstring(buf, 0)
    n, = struct.unpack_from('<i', buf, pos); pos += 4
    entries = []
    for _ in range(n):
        name, pos = read_fstring(buf, pos)
        off, size, usize, cmeth = struct.unpack_from('<qqqi', buf, pos); pos += 28
        pos += 20 # hash
        if ver >= 5: pass
        cblocks = []
        if ver >= 7:
            if cmeth != 0:
                nb, = struct.unpack_from('<i', buf, pos); pos += 4
                for _ in range(nb):
                    s,e = struct.unpack_from('<qq', buf, pos); pos += 16
                    cblocks.append((s,e))
            flags, = struct.unpack_from('<B', buf, pos); pos += 1
            bsize, = struct.unpack_from('<I', buf, pos); pos += 4
        else:
            if cmeth != 0:
                nb, = struct.unpack_from('<i', buf, pos); pos += 4
                for _ in range(nb):
                    s,e = struct.unpack_from('<qq', buf, pos); pos += 16
                    cblocks.append((s,e))
            flags = 0
        entries.append((mp + name, off, size, usize, cmeth, flags))
    return entries

if __name__ == '__main__':
    pat = sys.argv[1] if len(sys.argv)>1 else None
    for fn in sorted(os.listdir(PAKDIR)):
        if not fn.endswith('.pak'): continue
        if fn.startswith('pakchunk100') or fn.startswith('pakchunk101'): continue
        p = os.path.join(PAKDIR, fn)
        try:
            ents = parse_pak(p)
        except Exception as e:
            print(fn, 'ERR', e); continue
        print(fn, len(ents))
