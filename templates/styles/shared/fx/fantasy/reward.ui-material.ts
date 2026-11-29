import { file } from '@origingame/engine/author';

// Gilded astral seal: eight spearheads and an engraved ring of rune-like ticks.
export default file['ui-material']({
  code: `fn material(m: MaterialInput, p: Params) -> vec4<f32> {
    let q = m.uv*2.0-1.0;
    let r = length(q);
    let a = atan2(q.y,q.x);
    let spears = pow(max(0.0, cos(a*8.0)), 18.0) * (1.0-smoothstep(0.35,0.97,r));
    let ring = 1.0-smoothstep(0.003,0.012,abs(r-0.64));
    let ticks = step(0.83,cos(a*40.0)) * (1.0-smoothstep(0.018,0.023,abs(r-0.6)));
    let glow = exp(-r*r*5.0)*0.4;
    return vec4<f32>(p.ink, clamp(glow + spears*0.8 + ring*0.6 + ticks*0.8,0.0,0.9));
  }`,
  params: [{ name: 'ink', kind: 'vec3', default: [1.0, 0.72, 0.27] }],
});
