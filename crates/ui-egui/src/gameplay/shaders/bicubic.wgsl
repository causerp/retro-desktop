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

fn eq(a: vec4<f32>, b: vec4<f32>) -> bool { return all(a == b); }
fn interp(a: vec4<f32>, b: vec4<f32>) -> vec4<f32> { return (a + b) * 0.5; }
fn interp2(a: vec4<f32>, b: vec4<f32>, c: vec4<f32>, d: vec4<f32>) -> vec4<f32> {
    return (a + b + c + d) * 0.25;
}
fn sample_at(p: vec2<i32>, dims: vec2<i32>) -> vec4<f32> {
    let q = clamp(p, vec2<i32>(0, 0), dims - vec2<i32>(1, 1));
    return textureLoad(src_tex, q, 0);
}

fn cubic_weight(x: f32) -> f32 {
    let ax = abs(x);
    let b = 0.33;
    let c = 0.33;
    if ax < 1.0 {
        return (x * x * ((12.0 - 9.0 * b - 6.0 * c) * ax + (-18.0 + 12.0 * b + 6.0 * c)) + (6.0 - 2.0 * b)) / 6.0;
    } else if ax < 2.0 {
        return (x * x * ((-b - 6.0 * c) * ax + (6.0 * b + 30.0 * c)) + (-12.0 * b - 48.0 * c) * ax + (8.0 * b + 24.0 * c)) / 6.0;
    }
    return 0.0;
}
fn weight4(x: f32) -> vec4<f32> {
    return vec4<f32>(cubic_weight(x - 2.0), cubic_weight(x - 1.0), cubic_weight(x), cubic_weight(x + 1.0));
}
fn bicubic_pixel(p: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(src_tex, src_samp, p, 0.0).rgb;
}
fn line_run(y: f32, xpos: vec4<f32>, taps: vec4<f32>) -> vec3<f32> {
    return bicubic_pixel(vec2<f32>(xpos.x, y)) * taps.x
         + bicubic_pixel(vec2<f32>(xpos.y, y)) * taps.y
         + bicubic_pixel(vec2<f32>(xpos.z, y)) * taps.z
         + bicubic_pixel(vec2<f32>(xpos.w, y)) * taps.w;
}
@fragment
fn bicubic(in: VsOut) -> @location(0) vec4<f32> {
    let du = textureDimensions(src_tex);
    let dims = vec2<f32>(f32(du.x), f32(du.y));
    let step = vec2<f32>(1.0 / dims.x, 1.0 / dims.y);
    let pos = in.uv + step * 0.5;
    let f = fract(pos / step);
    var xt = weight4(1.0 - f.x);
    var yt = weight4(1.0 - f.y);
    xt /= xt.x + xt.y + xt.z + xt.w;
    yt /= yt.x + yt.y + yt.z + yt.w;
    let start = (-1.5 - f) * step + pos;
    let xpos = vec4<f32>(start.x, start.x + step.x, start.x + step.x * 2.0, start.x + step.x * 3.0);
    let rgb = line_run(start.y, xpos, xt) * yt.x
            + line_run(start.y + step.y, xpos, xt) * yt.y
            + line_run(start.y + step.y * 2.0, xpos, xt) * yt.z
            + line_run(start.y + step.y * 3.0, xpos, xt) * yt.w;
    return vec4<f32>(rgb, 1.0);
}

@fragment
fn composite(in: VsOut) -> @location(0) vec4<f32> {
    return textureSample(src_tex, src_samp, in.uv);
}
