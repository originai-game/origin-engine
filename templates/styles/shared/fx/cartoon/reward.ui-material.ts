import { file } from '@origingame/engine/author';

// A chunky comic-book starburst: alternating long and short wedges.
export default file['ui-material']({
  code: `fn material(m: MaterialInput, p: Params) -> vec4<f32> {
    let q = m.uv*2.0-1.0;
    let r = length(q);
    let a = atan2(q.y,q.x);
    let edge = 0.62 + pow(max(0.0,cos(a*12.0)),2.0)*0.3;
    let star = 1.0-smoothstep(edge-0.015,edge,r);
    let outline = 1.0-smoothstep(0.01,0.03,abs(r-edge));
    let band = step(0.0,cos(a*12.0));
    let ink = mix(p.ink,vec3<f32>(1.0,0.83,0.3),band*0.7);
    return vec4<f32>(mix(ink,vec3<f32>(0.12,0.06,0.17),outline),star*0.7);
  }`,
  params: [{ name: 'ink', kind: 'vec3', default: [1.0, 0.43, 0.06] }],
});
