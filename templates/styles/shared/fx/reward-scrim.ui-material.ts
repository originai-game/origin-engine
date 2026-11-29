import { file } from '@origingame/engine/author';

export default file['ui-material']({
  code: `fn material(m: MaterialInput, p: Params) -> vec4<f32> {
    let q = m.uv*2.0-1.0;
    let edge = smoothstep(0.25, 1.35, length(q));
    return vec4<f32>(vec3<f32>(0.008, 0.01, 0.025), mix(p.dim, p.dim+0.18, edge));
  }`,
  params: [{ name: 'dim', kind: 'float', default: 0.5 }],
});
