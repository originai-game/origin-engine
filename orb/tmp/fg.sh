cd /home/user/workspace/repo; . .agents/environment
bash /tmp/both.sh f1 > /tmp/f1.out 2>&1
cp crates/og-render-data/shaders/fluid3d.wgsl /tmp/f3.good
python3 -I - <<'P'
p='crates/og-render-data/shaders/fluid3d.wgsl'
s=open(p).read()
a='    color = vec4f(clear_color(in, d, here, slope, filled), 1.0) * edge;'
assert s.count(a)==1
s=s.replace(a,'    color = vec4f(clear_color(in, d, here, slope, filled) * 0.3 + unexposed(vec3f(0.6, 0.0, 0.6)), 1.0) * edge;')
open(p,'w').write(s)
P
bash /tmp/both.sh g3 > /tmp/g3.out 2>&1
cp /tmp/f3.good crates/og-render-data/shaders/fluid3d.wgsl
git status --short
