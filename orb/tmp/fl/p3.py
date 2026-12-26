p='/tmp/wl/crates/og-render/src/systems/water/shore.rs'
s=open(p).read()
def r(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
r("the waterline at z 64 m","the waterline at z 100 m")
r("as f32 * cell - 64.0))","as f32 * cell - 100.0))")
r("for height in [0.0, 0.3] {","for height in [0.0, 0.1] {")
r("share(&left, 64.0 - 12.9)","share(&left, 100.0 - 12.9)")
r("trains(0.0), 0.0), 64.0), 0)","trains(0.0), 0.0), 100.0), 0)")
open(p,'w').write(s)
