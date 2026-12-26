p='crates/og-render-data/shaders/fluid3d.wgsl'
s=open(p).read()
s=s.replace('''struct FullOut { @builtin(position)''','''// The face the pixel `px` shows: none where loose drops, which have no face, stand nearer than the white water's own
// (its mean depth is before the face). They hide it, and a pixel drawn as the thread behind them was a dark hole.
fn face_at(px: vec2<i32>) -> f32 {
  let face = front_at(px);
  return select(face, NONE, white_at(vec2<f32>(px) + 0.5, NONE).y < face);
}

struct FullOut { @builtin(position)''',1)
s=s.replace("let face = front_at(px);\n  let faced","let face = face_at(px);\n  let faced")
a=s.index("  let beside = "); b=s.index(";",a)
s=s[:a]+s[a:b].replace("front_at","face_at")+s[b:]
open(p,'w').write(s)
