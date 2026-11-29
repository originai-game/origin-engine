import { file } from '@origingame/engine/author';

// A scalloped candy rosette with a soft sugar glow, not hard radial beams.
export default file['ui-material']({
  code: `fn material(m: MaterialInput, p: Params) -> vec4<f32> {
    let q = m.uv*2.0-1.0;
    let r = length(q);
    let a = atan2(q.y,q.x);
    let edge = 0.68 + cos(a*10.0)*0.065;
    let rosette = (1.0-smoothstep(edge-0.015,edge,r))*smoothstep(0.35,0.48,r);
    let lip = 1.0-smoothstep(0.005,0.02,abs(r-edge));
    let glow = exp(-r*r*4.0)*0.35;
    return vec4<f32>(mix(p.ink,vec3<f32>(1.0,0.8,0.96),lip),clamp(glow+rosette*0.38+lip*0.65,0.0,0.8));
  }`,
  params: [{ name: 'ink', kind: 'vec3', default: [1.0, 0.3, 0.65] }],
});
