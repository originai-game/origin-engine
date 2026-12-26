def sub(p,pairs):
    s=open(p).read()
    for a,b in pairs:
        assert s.count(a)==1,(p,s.count(a),a[:70])
        s=s.replace(a,b)
    open(p,'w').write(s)
sub('crates/og-render-data/shaders/fluid3d.wgsl',[
('const NONE: f32 = 1.0e8;','''// How far before and behind their mean depth the drops along a pixel stand, at most (m).
const WHITE_DEEP: f32 = 0.3;

const NONE: f32 = 1.0e8;'''),
('if (kind.secondary) { o.sheet = vec3f(0.0, 1.0, flow.w); }','if (kind.secondary) { o.sheet = vec3f(1.0, 1.0, flow.w); }'),
('''    if (in_front) {
      color = veil + color * (1.0 - veil.a);
      nearest = d_w;
    } else {
      // The aerated layer of water not yet torn is on its faces, over its clear core, whatever depth its drops
      // were added up at; the rest is behind the surface.
      let over = veil * white_sheet_at(in.pos.xy).y;
      color = over + color * (1.0 - over.a) + (veil - over) * (1.0 - edge);
    }
''','''    // Loose drops stand about their mean depth: the surface hides those behind it, and a clear bead among them no
    // more than that. A thread's face is before it or behind.
    var ahead = 1.0;
    if (surfaced) { ahead = select(saturate(0.5 + 0.5 * (d - d_w) / WHITE_DEEP), f32(in_front), faced); }
    // The aerated layer of water not yet torn is on its faces, over its clear core, whatever depth its drops
    // were added up at.
    let over = veil * max(ahead, white_sheet_at(in.pos.xy).y);
    color = over + color * (1.0 - over.a) + (veil - over) * (1.0 - edge);
    if (in_front) { nearest = d_w; }
'''),
('''  let rel_w = from_eye(in.pos.xy, d_w);
  let p_w = frame.view_pos.xyz + rel_w;
''',''),
('''  let stand = 2.0 * fluid.look.w;
''','''  // Loose drops are lit where they stand on the whole about the pixel: each pixel's own mean depth jumps with the
  // few drops it holds, and a shadow's edge across them broke into splinters.
  let around = vec4<f32>(wx0.x, wx1.x, wy0.x, wy1.x);
  let mean = (white.x * d_w + dot(around, vec4<f32>(wx0.y, wx1.y, wy0.y, wy1.y))) / max(white.x + dot(around, vec4<f32>(1.0)), 1e-6);
  let p_w = frame.view_pos.xyz + from_eye(in.pos.xy, select(mean, d_w, faced));
  let stand = 2.0 * fluid.look.w;
'''),
('let radius = falling * min(0.3, 2.0','let radius = falling * min(WHITE_DEEP, 2.0'),
])
sub('crates/og-env/src/river/channel.rs',[
('''        let share = 1.0 / 1.0_f32.max(wet);
        Cell {''','''        if wet == 0.0 {
            return cell;
        }
        let share = 1.0 / wet;
        Cell {'''),
('''        let mut total = 0.0;
''','''        let mut total = 0.0;
        let mut ground = 0.0;
'''),
('''                total += w;
''','''                total += w;
                ground += w * cell.bed;
'''),
('''            water.depth = 0.0;
            water.velocity = Vec2::ZERO;
        }
''','''            water.depth = 0.0;
            water.velocity = Vec2::ZERO;
            if total > 0.0 {
                water.level = datum + ground / total;
            }
        }
'''),
])
sub('crates/og-env/src/river.rs',[
('''    /// Whether there is water: not where the bed stands out of it, where
    /// `level` is only the course's.
''','''    /// Whether there is water. Where there is none `level` is the ground's.
'''),
])
