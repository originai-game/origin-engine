import { file } from '@origingame/engine/author';

// Crystal wing flare: long diamond blades, no crosshair through the number.
export default file['ui-material']({
  code: `fn material(m: MaterialInput, p: Params) -> vec4<f32> {
    let q = m.uv*2.0-1.0;
    let r = length(q);
    let a = atan2(q.y,q.x)+0.22;
    let blade = pow(max(0.0,cos(a*6.0)),24.0)*(1.0-smoothstep(0.3,1.0,r));
    let diamond = abs(q.x)*0.65+abs(q.y);
    let rim = 1.0-smoothstep(0.003,0.012,abs(diamond-0.6));
    let haze = exp(-r*r*5.0)*0.45;
    return vec4<f32>(mix(p.ink, vec3<f32>(1.0,0.86,0.95),blade),clamp(haze+blade*0.8+rim*0.5,0.0,0.88));
  }`,
  params: [{ name: 'ink', kind: 'vec3', default: [0.78, 0.38, 1.0] }],
});
