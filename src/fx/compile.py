"""fx.hlsl -> one .cso for every background, with the compiler that is part of Windows. Run after a change of fx.hlsl."""
import ctypes as c, os, re, sys
H = os.path.dirname(os.path.abspath(__file__)); src = open(os.path.join(H, "fx.hlsl"), "rb").read()
d = c.WinDLL("d3dcompiler_47"); d.D3DCompile.argtypes = [c.c_char_p, c.c_size_t, c.c_char_p, c.c_void_p, c.c_void_p, c.c_char_p, c.c_char_p, c.c_uint, c.c_uint, c.c_void_p, c.c_void_p]
def blob(p):
    v = c.cast(c.cast(p, c.POINTER(c.c_void_p))[0], c.POINTER(c.c_void_p)); f = lambda i, r: c.WINFUNCTYPE(r, c.c_void_p)(v[i])(p); return c.string_at(f(3, c.c_void_p), f(4, c.c_size_t))
def make(name, kind):
    o, e = c.c_void_p(), c.c_void_p(); r = d.D3DCompile(src, len(src), b"fx.hlsl", None, None, name.encode(), kind, 1 << 15, 0, c.byref(o), c.byref(e))
    if e.value: t = [x for x in blob(e).decode(errors="replace").splitlines() if "error" in x or r]; print("\n".join(t)) if t else None
    if r: sys.exit(1)
    b = blob(o); open(os.path.join(H, name + ".cso"), "wb").write(b); print(name, len(b))
make("vs", b"vs_4_0")
for n in re.findall(r"float4 (\w+)\(float4 pos : SV_Position\) : SV_Target", src.decode()): make(n, b"ps_4_0")
