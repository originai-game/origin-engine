# A live CUDA context with a small write now and then keeps the memory clock up.
import ctypes as C, time, signal, sys
l=C.CDLL("libcuda.so.1"); signal.signal(signal.SIGTERM, lambda *a: sys.exit(0))
assert l.cuInit(0)==0
d=C.c_int(); l.cuDeviceGet(C.byref(d),0)
c=C.c_void_p(); assert l.cuCtxCreate_v2(C.byref(c),0,d)==0
p=C.c_uint64(); assert l.cuMemAlloc_v2(C.byref(p),C.c_size_t(65536))==0
while True:
    l.cuMemsetD8_v2(p,C.c_ubyte(1),C.c_size_t(65536)); l.cuCtxSynchronize(); time.sleep(0.02)
