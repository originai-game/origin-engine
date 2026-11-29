import { file } from '@origingame/engine/author';

// A fluted gold sun behind the foreground medal, with a soft outer falloff.
export default file['ui-material']({
  code: `fn material(m: MaterialInput, p: Params) -> vec4<f32> {
    let q = m.uv * 2.0 - 1.0;
    let r = length(q);
    let a = atan2(q.y, q.x);
    let rays = pow(max(0.0, cos(a * 18.0)), 7.0);
    let glow = exp(-r*r*5.0) * 0.5;
    let crown = rays * (1.0-smoothstep(0.28, 0.96, r)) * smoothstep(0.22, 0.4, r);
    let rim = (1.0-smoothstep(0.003, 0.015, abs(r-0.57))) * 0.35;
    return vec4<f32>(p.ink, clamp(glow + crown*0.65 + rim, 0.0, 0.85));
  }`,
  params: [{ name: 'ink', kind: 'vec3', default: [1.0, 0.65, 0.16] }],
});
