struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@group(0) @binding(0) var src_tex: texture_2d<f32>;
@group(0) @binding(1) var src_samp: sampler;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> VsOut {
    var p = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(-1.0, 1.0),
        vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    );
    let q = p[i];
    return VsOut(vec4<f32>(q, 0.0, 1.0), vec2<f32>((q.x + 1.0) * 0.5, (1.0 - q.y) * 0.5));
}

fn texel(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(src_tex, src_samp, uv, 0.0);
}

fn reduce(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(65536.0, 255.0, 1.0));
}

fn get_result(a: vec3<f32>, b: vec3<f32>, c: vec3<f32>, d: vec3<f32>) -> i32 {
    var x = 0;
    var y = 0;
    if all(a == c) { x += 1; } else if all(b == c) { y += 1; }
    if all(a == d) { x += 1; } else if all(b == d) { y += 1; }
    var r = 0;
    if x <= 1 { r += 1; }
    if y <= 1 { r -= 1; }
    return r;
}

@fragment
fn supereagle(in: VsOut) -> @location(0) vec4<f32> {
    let du = textureDimensions(src_tex);
    let dims = vec2<f32>(f32(du.x), f32(du.y));
    let step = vec2<f32>(1.0 / dims.x, 1.0 / dims.y);
    let fp = fract(in.uv * dims);

    let c0 = texel(in.uv + vec2<f32>(-step.x, -step.y)).rgb;
    let c1 = texel(in.uv + vec2<f32>(-step.x, 0.0)).rgb;
    let c2 = texel(in.uv + vec2<f32>(step.x, -step.y)).rgb;
    let d3 = texel(in.uv + vec2<f32>(step.x * 2.0, -step.y)).rgb;
    let c3 = texel(in.uv + vec2<f32>(-step.x, 0.0)).rgb;
    let c4 = texel(in.uv).rgb;
    let c5 = texel(in.uv + vec2<f32>(step.x, 0.0)).rgb;
    let d4 = texel(in.uv + vec2<f32>(step.x * 2.0, 0.0)).rgb;
    let c6 = texel(in.uv + vec2<f32>(-step.x, step.y)).rgb;
    let c7 = texel(in.uv + vec2<f32>(0.0, step.y)).rgb;
    let c8 = texel(in.uv + vec2<f32>(step.x, step.y)).rgb;
    let d5 = texel(in.uv + vec2<f32>(step.x * 2.0, step.y)).rgb;
    let d0 = texel(in.uv + vec2<f32>(-step.x, step.y * 2.0)).rgb;
    let d1 = texel(in.uv + vec2<f32>(0.0, step.y * 2.0)).rgb;
    let d2 = texel(in.uv + vec2<f32>(step.x, step.y * 2.0)).rgb;
    let d6 = texel(in.uv + vec2<f32>(step.x * 2.0, step.y * 2.0)).rgb;

    let r0 = reduce(c0); let r1 = reduce(c1); let r2 = reduce(c2); let r3 = reduce(c3);
    let r4 = reduce(c4); let r5 = reduce(c5); let r6 = reduce(c6); let r7 = reduce(c7);
    let r8 = reduce(c8); let s0 = reduce(d0); let s1 = reduce(d1); let s2 = reduce(d2);
    let s3 = reduce(d3); let s4 = reduce(d4); let s5 = reduce(d5); let s6 = reduce(d6);

    var p00 = c4;
    var p10 = c4;
    var p01 = c4;
    var p11 = c4;

    if r4 != r8 {
        if r7 == r5 {
            p01 = c7;
            p10 = c7;
            if r6 == r7 || r5 == r2 {
                p00 = 0.25 * (3.0 * c7 + c4);
            } else {
                p00 = 0.5 * (c4 + c5);
            }
            if r5 == s4 || r7 == s1 {
                p11 = 0.25 * (3.0 * c7 + c8);
            } else {
                p11 = 0.5 * (c7 + c8);
            }
        } else {
            p11 = 0.125 * (6.0 * c8 + c7 + c5);
            p00 = 0.125 * (6.0 * c4 + c7 + c5);
            p10 = 0.125 * (6.0 * c7 + c4 + c8);
            p01 = 0.125 * (6.0 * c5 + c4 + c8);
        }
    } else {
        if r7 != r5 {
            p11 = c4;
            p00 = c4;
            if r1 == r4 || r8 == s5 {
                p01 = 0.25 * (3.0 * c4 + c5);
            } else {
                p01 = 0.5 * (c4 + c5);
            }
            if r8 == s2 || r3 == r4 {
                p10 = 0.25 * (3.0 * c4 + c7);
            } else {
                p10 = 0.5 * (c7 + c8);
            }
        } else {
            var r = 0;
            r += get_result(c5, c4, c6, d1);
            r += get_result(c5, c4, c3, c1);
            r += get_result(c5, c4, d2, d5);
            r += get_result(c5, c4, c2, d4);
            if r > 0 {
                p01 = c7; p10 = c7;
                p00 = 0.5 * (c4 + c5);
                p11 = p00;
            } else if r < 0 {
                p11 = c4; p00 = c4;
                p01 = 0.5 * (c4 + c5);
                p10 = p01;
            } else {
                p11 = c4; p00 = c4;
                p01 = c7; p10 = c7;
            }
        }
    }

    var out = p00;
    if fp.x >= 0.5 {
        out = select(p01, p11, fp.y >= 0.5);
    } else {
        out = select(p00, p10, fp.y >= 0.5);
    }
    return vec4<f32>(out, 1.0);
}

@fragment
fn composite(in: VsOut) -> @location(0) vec4<f32> {
    return textureSampleLevel(src_tex, src_samp, in.uv, 0.0);
}
