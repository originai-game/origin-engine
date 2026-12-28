// Draw-only linear-blend skinning, target offsets and welded normal gather.
// Independent implementation of the existing CPU garment draw algorithm.
@group(0) @binding(0) var<storage, read> input: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read> topology: array<u32>;
@group(0) @binding(2) var<storage, read_write> points: array<vec4<f32>>;
// The joint palette (skin.rs), a data texture: vec4 `i` at texel
// (i % 1024, i / 1024) (common.wgsl data_at).
@group(0) @binding(3) var output: texture_storage_2d<rgba32float, write>;
fn put(i: u32, v: vec4<f32>) { textureStore(output, vec2<u32>(i % 1024u, i / 1024u), v); }

fn matrix(at: u32) -> mat4x4<f32> { return mat4x4<f32>(input[at],input[at+1u],input[at+2u],input[at+3u]); }
fn index(id: vec3<u32>) -> u32 { return id.x + id.y*65535u*64u; }
fn rest(i: u32) -> vec3<f32> { return input[11u+i*4u].xyz; }
fn draw_point(i: u32) -> vec4<f32> { return points[u32(input[10].x)+i]; }
fn displacement(base: u32, i: u32) -> vec3<f32> {
    if input[10].y<0.0 { return vec3<f32>(0); }
    if input[10].y>0.0 {
        return points[i].xyz;
    }
    let anchor=input[base+u32(input[10].x)+i].xyz;
    return (matrix(6u)*vec4<f32>(input[base+i].xyz-anchor,0)).xyz;
}

fn skin(i: u32, value: vec4<f32>) -> vec4<f32> {
    let at=11u+i*4u;
    let joints=vec4<u32>(input[at+2u]);
    let weights=input[at+3u];
    let total=dot(weights,vec4<f32>(1));
    let palette_count=u32(input[0].z);
    let palette=11u+u32(input[0].x)*4u;
    if total>=1e-6 && palette_count>0u {
        var m=mat4x4<f32>();
        for(var k=0u;k<4u;k++) { m += matrix(palette+min(joints[k],palette_count-1u)*4u)*(weights[k]/total); }
        return m*value;
    }
    return value;
}

@compute @workgroup_size(64)
fn pose(@builtin(global_invocation_id) id: vec3<u32>) {
    let i=index(id);
    let count=u32(input[0].x);
    if i>=count { return; }
    let p=skin(i,vec4<f32>(rest(i),1));
    let base=11u+(count+u32(input[0].z))*4u;
    var delta=vec3<f32>(0);
    if input[10].z!=0.0 {
        let binding=topology[3]+u32(input[0].y)*2u+i*6u;
        for(var k=0u;k<3u;k++) {
            let w=bitcast<f32>(topology[binding+3u+k]);
            if w!=0.0 { delta+=w*displacement(base,topology[binding+k]); }
        }
    } else { delta=displacement(base,i); }
    var position=p.xyz;
    if input[0].w!=0.0 {
        // Fitted wear retains the regular vertex shader's morphs and skin.
        let at=topology[3]+u32(input[0].y)*2u+count*6u+i*3u;
        let n=bitcast<vec3<f32>>(vec3<u32>(topology[at],topology[at+1u],topology[at+2u]));
        position=rest(i);
        delta=n*max(0.0,dot(delta,skin(i,vec4<f32>(n,0)).xyz));
    }
    points[u32(input[10].x)+i]=vec4<f32>(position+delta*input[10].w,1);
}

@compute @workgroup_size(64)
fn scatter(@builtin(global_invocation_id) id: vec3<u32>) {
    let v=index(id);
    if v>=u32(input[0].y) { return; }
    let map=topology[3]+v*2u;
    let point=topology[map];
    let sign=bitcast<f32>(topology[map+1u]);
    let rest_normal=input[11u+point*4u+1u].xyz;
    var normal=vec3<f32>(0);
    var blend=input[10].w;
    if input[10].z!=0.0 {
        let binding=topology[3]+u32(input[0].y)*2u+point*6u;
        if (topology[binding+3u]|topology[binding+4u]|topology[binding+5u])==0u { blend=0.0; }
    }
    let offset=topology[1];
    for(var k=topology[offset+point];blend>0.0 && k<topology[offset+point+1u];k++) {
        let t=4u+topology[topology[2]+k]*3u;
        let a=topology[t]; let b=topology[t+1u]; let c=topology[t+2u];
        let face=cross(draw_point(b).xyz-draw_point(a).xyz,draw_point(c).xyz-draw_point(a).xyz);
        let original=cross(rest(b)-rest(a),rest(c)-rest(a));
        let orientation=select(1.0,-1.0,dot(original,rest_normal)<0.0);
        if input[0].w!=0.0 {
            normal += rest_normal*length(original)+(face-original)*orientation;
        } else { normal += face*orientation; }
    }
    let length=dot(normal,normal);
    if length>0.0 { normal *= inverseSqrt(length); } else { normal=rest_normal; }
    if blend<1.0 {
        let authored=select(skin(point,vec4<f32>(rest_normal,0)).xyz,rest_normal,input[0].w!=0.0);
        let mixed=mix(authored,normal,blend);
        if dot(mixed,mixed)>1e-12 { normal=normalize(mixed); }
    }
    let p=draw_point(point);
    let history=u32(input[10].x)+u32(input[0].x)+v;
    var before=p;
    if input[1].w==0.0 { before=matrix(6u)*points[history]; }
    let current=u32(input[1].x)+v*2u;
    let n=vec4<f32>(normal*sign,0);
    put(current,p);
    put(current+1u,n);
    if input[1].z!=0.0 {
        let previous=u32(input[1].y)+v*2u;
        put(previous,before);
        put(previous+1u,n);
    }
    points[history]=matrix(2u)*p;
}
