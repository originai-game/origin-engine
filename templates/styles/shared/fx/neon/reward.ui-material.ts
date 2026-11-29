import { file } from '@origingame/engine/author';

// Holographic hexagonal circuit: segmented traces and a cyan plasma halo.
export default file['ui-material']({
  code: `fn material(m: MaterialInput, p: Params) -> vec4<f32> {
    let q = m.uv*2.0-1.0;
    let r = length(q);
    let a = atan2(q.y,q.x);
    let hex = max(abs(q.x)*0.866+abs(q.y)*0.5,abs(q.y));
    let trace = (1.0-smoothstep(0.003,0.012,abs(hex-0.62)))*step(0.1,cos(a*12.0));
    let spokes = pow(max(0.0,cos(a*12.0)),40.0)*(1.0-smoothstep(0.4,0.94,r));
    let halo = exp(-r*r*5.0)*0.4;
    return vec4<f32>(p.ink,clamp(trace*0.9+spokes*0.65+halo,0.0,0.9));
  }`,
  params: [{ name: 'ink', kind: 'vec3', default: [0.12, 0.9, 1.0] }],
});
