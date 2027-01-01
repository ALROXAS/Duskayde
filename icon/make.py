"""The program's icon and its name for Windows, as an object file the linker puts into the exe: python icon/make.py (again after every new VERSION)
   logo.png (1024) -> duskayde.ico and duskayde.o"""
import io, os, re, struct
from PIL import Image
H = os.path.dirname(os.path.abspath(__file__)); big = Image.open(os.path.join(H, "logo.png")).convert("RGBA"); pics = []
for s in (256, 128, 64, 48, 40, 32, 24, 20, 16):
    b = io.BytesIO(); im = big.resize((s, s), Image.LANCZOS)
    if s > 64: im.save(b, "PNG"); pics.append((s, b.getvalue())); continue
    px = im.transpose(Image.FLIP_TOP_BOTTOM).tobytes("raw", "BGRA"); mask = b"\0" * (((s + 31) // 32 * 4) * s)
    pics.append((s, struct.pack("<IiiHHIIiiII", 40, s, s * 2, 1, 32, 0, len(px) + len(mask), 0, 0, 0, 0) + px + mask))
o = 6 + 16 * len(pics); d = struct.pack("<HHH", 0, 1, len(pics))
for s, b in pics: d += struct.pack("<BBBBHHII", s % 256, s % 256, 0, 0, 1, 32, len(b), o); o += len(b)
open(os.path.join(H, "duskayde.ico"), "wb").write(d + b"".join(b for _, b in pics))
group = struct.pack("<HHH", 0, 1, len(pics)) + b"".join(struct.pack("<BBBBHHIH", s % 256, s % 256, 0, 0, 1, 32, len(b), i + 1) for i, (s, b) in enumerate(pics))
def pad(b): return b + b"\0" * (-len(b) % 4)
def node(key, val=b"", kids=(), text=0):
    b = struct.pack("<HHH", 0, len(val) // 2 if text else len(val), text) + (key + "\0").encode("utf-16le"); b = pad(b) + val
    for k in kids: b = pad(b) + k
    return struct.pack("<H", len(b)) + b[2:]
S = lambda k, v: node(k, (v + "\0").encode("utf-16le"), text=1)
num = lambda f, n=0: int(re.findall(r"VERSION: u32 = (\d+)", open(os.path.join(H, "..", f), encoding="utf-8").read())[n])
def make(out, V, last=0):
    N = f"{V // 100}.{V % 100}"; Q = V // 100 << 16 | V % 100
    ver = node("VS_VERSION_INFO", struct.pack("<13I", 0xFEEF04BD, 0x10000, Q, last, Q, last, 0x3F, 0, 0x40004, 1, 0, 0, 0), [
        node("StringFileInfo", kids=[node("040904B0", kids=[S("FileDescription", "Duskayde"), S("ProductName", "Duskayde"), S("CompanyName", "Duskayde"), S("OriginalFilename", "Duskayde.exe"), S("FileVersion", N), S("ProductVersion", N)], text=1)], text=1),
        node("VarFileInfo", kids=[node("Translation", struct.pack("<HH", 0x409, 1200))], text=1)])
    # Windows 8 to 11 are known to it: only then may a see-through window lie inside the desktop (PIXEL BACKGROUND)
    note = b'<?xml version="1.0" encoding="UTF-8" standalone="yes"?><assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0"><trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges><requestedExecutionLevel level="asInvoker" uiAccess="false"/></requestedPrivileges></security></trustInfo><compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application><supportedOS Id="{4a2f28e3-53b9-4441-ba9c-d69d4a4a6e38}"/><supportedOS Id="{1f676c76-80e1-4239-95bb-83d0f6d0da78}"/><supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/></application></compatibility></assembly>'
    tree = {3: {i + 1: b for i, (_, b) in enumerate(pics)}, 14: {1: group}, 16: {1: ver}, 24: {1: note}}
    dirs = 16 + 8 * len(tree) + sum(16 + 8 * len(v) for v in tree.values()) + 24 * sum(len(v) for v in tree.values()); n = sum(len(v) for v in tree.values())
    head = lambda k: struct.pack("<IIHHHH", 0, 0, 0, 0, 0, k); top, mid, leaf, ent, data, rel = b"", b"", b"", b"", b"", []
    top = head(len(tree)); at_mid = len(top) + 8 * len(tree); at_leaf = at_mid + sum(16 + 8 * len(v) for v in tree.values()); at_data = dirs + 16 * n; k = 0
    for t, v in tree.items():
        top += struct.pack("<II", t, 1 << 31 | at_mid + len(mid)); mid += head(len(v))
        for i, b in v.items():
            mid += struct.pack("<II", i, 1 << 31 | at_leaf + 24 * k); leaf += head(1) + struct.pack("<II", 0x409, dirs + 16 * k)
            rel.append(dirs + 16 * k); ent += struct.pack("<IIII", at_data + len(data), len(b), 0, 0); data += b + b"\0" * (-len(b) % 8); k += 1
    raw = top + mid + leaf + ent + data; assert len(top + mid + leaf) == dirs
    rels = b"".join(struct.pack("<IIH", a, 0, 3) for a in rel) # 3 = where it lies in the finished program
    coff = struct.pack("<HHIIIHH", 0x8664, 1, 0, 60 + len(raw) + len(rels), 1, 0, 0) + struct.pack("<8sIIIIIIHHI", b".rsrc", 0, 0, len(raw), 60, 60 + len(raw), 0, len(rel), 0, 0x40300040)
    open(out, "wb").write(coff + raw + rels + struct.pack("<8sIhHBB", b".rsrc", 0, 1, 0, 3, 0) + struct.pack("<I", 4))
make(os.path.join(H, "duskayde.o"), num("src/extra.rs"))
if os.path.exists(os.path.join(H, "..", "private")): # other editions, see build.rs
    make(os.path.join(H, "..", "private", "full.o"), num("private/extra.rs")); make(os.path.join(H, "..", "private", "plus.o"), num("private/extra.rs", 1), 1)
