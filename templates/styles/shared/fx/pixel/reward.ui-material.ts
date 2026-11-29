import { file } from '@origingame/engine/author';

// An eight-way, deliberately grid-stepped arcade reward flash.
export default file['ui-material']({
  code: `fn material(m: MaterialInput, p: Params) -> vec4<f32> {
    let q = floor((m.uv*2.0-1.0)*32.0+0.5)/32.0;
    let r = length(q);
    let a = atan2(q.y,q.x);
    let star = step(0.85,cos(a*8.0))*step(r,0.86);
    let diamond = abs(q.x)+abs(q.y);
    let rim = step(abs(diamond-0.8),0.025);
    let glow = floor(max(0.0,1.0-r)*5.0)/5.0;
    return vec4<f32>(p.ink,clamp(star*0.6+rim*0.8+glow*0.35,0.0,0.9));
  }`,
  params: [{ name: 'ink', kind: 'vec3', default: [1.0, 0.78, 0.15] }],
});
