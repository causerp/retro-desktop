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

fn luma(c: vec4<f32>) -> f32 {
    return dot(c.rgb, vec3<f32>(299.0, 587.0, 114.0)) / 1000.0;
}
fn any3(v: vec4<f32>, a: vec4<f32>, b: vec4<f32>, c: vec4<f32>) -> bool {
    return eq(v, a) || eq(v, b) || eq(v, c);
}
fn all2(v: vec4<f32>, a: vec4<f32>, b: vec4<f32>) -> bool { return eq(v, a) && eq(v, b); }
fn all3(v: vec4<f32>, a: vec4<f32>, b: vec4<f32>, c: vec4<f32>) -> bool {
    return eq(v, a) && eq(v, b) && eq(v, c);
}
fn all4(v: vec4<f32>, a: vec4<f32>, b: vec4<f32>, c: vec4<f32>, d: vec4<f32>) -> bool {
    return eq(v, a) && eq(v, b) && eq(v, c) && eq(v, d);
}
fn none2(v: vec4<f32>, a: vec4<f32>, b: vec4<f32>) -> bool { return !eq(v, a) && !eq(v, b); }
fn none4(v: vec4<f32>, a: vec4<f32>, b: vec4<f32>, c: vec4<f32>, d: vec4<f32>) -> bool {
    return !eq(v, a) && !eq(v, b) && !eq(v, c) && !eq(v, d);
}

@fragment
fn shader(in: VsOut) -> @location(0) vec4<f32> {
    let du = textureDimensions(src_tex);
    let dims = vec2<i32>(i32(du.x), i32(du.y));
    let dims_f = vec2<f32>(f32(du.x), f32(du.y));
    let out_px = floor(in.uv * dims_f * 2.0);
    let block = vec2<i32>(out_px * 0.5);
    let sub = out_px - vec2<f32>(block) * 2.0;
    let x = block.x;
    let y = block.y;

    let a = sample_at(vec2<i32>(x - 1, y - 1), dims);
    let b = sample_at(vec2<i32>(x, y - 1), dims);
    let c = sample_at(vec2<i32>(x + 1, y - 1), dims);
    let d = sample_at(vec2<i32>(x - 1, y), dims);
    let e = sample_at(vec2<i32>(x, y), dims);
    let f = sample_at(vec2<i32>(x + 1, y), dims);
    let g = sample_at(vec2<i32>(x - 1, y + 1), dims);
    let h = sample_at(vec2<i32>(x, y + 1), dims);
    let i = sample_at(vec2<i32>(x + 1, y + 1), dims);
    let p = sample_at(vec2<i32>(x, y - 2), dims);
    let q = sample_at(vec2<i32>(x - 2, y), dims);
    let r = sample_at(vec2<i32>(x + 2, y), dims);
    let s = sample_at(vec2<i32>(x, y + 2), dims);

    let bl = luma(b);
    let dl = luma(d);
    let el = luma(e);
    let fl = luma(f);
    let hl = luma(h);
    var j = e;
    var k = e;
    var l = e;
    var m = e;

    if eq(d, b) && !eq(d, h) && !eq(d, f)
        && (el >= dl || eq(e, a)) && any3(e, a, c, g)
        && (el < dl || !eq(a, d) || !eq(e, p) || !eq(e, q)) { j = d; }
    if eq(b, f) && !eq(b, d) && !eq(b, h)
        && (el >= bl || eq(e, c)) && any3(e, a, c, i)
        && (el < bl || !eq(c, b) || !eq(e, p) || !eq(e, r)) { k = b; }
    if eq(h, d) && !eq(h, f) && !eq(h, b)
        && (el >= hl || eq(e, g)) && any3(e, a, g, i)
        && (el < hl || !eq(g, h) || !eq(e, s) || !eq(e, q)) { l = h; }
    if eq(f, h) && !eq(f, b) && !eq(f, d)
        && (el >= fl || eq(e, i)) && any3(e, c, g, i)
        && (el < fl || !eq(i, h) || !eq(e, r) || !eq(e, s)) { m = f; }

    if !eq(e, f) && all4(e, c, i, d, q) && all2(f, b, h)
        && !eq(f, sample_at(vec2<i32>(x + 3, y), dims)) { k = f; m = f; }
    if !eq(e, d) && all4(e, a, g, f, r) && all2(d, b, h)
        && !eq(d, sample_at(vec2<i32>(x - 3, y), dims)) { j = d; l = d; }
    if !eq(e, h) && all4(e, g, i, b, p) && all2(h, d, f)
        && !eq(h, sample_at(vec2<i32>(x, y + 3), dims)) { l = h; m = h; }
    if !eq(e, b) && all4(e, a, c, h, s) && all2(b, d, f)
        && !eq(b, sample_at(vec2<i32>(x, y - 3), dims)) { j = b; k = b; }

    if bl < el && all4(e, g, h, i, s) && none4(e, a, d, c, f) { j = b; k = b; }
    if hl < el && all4(e, a, b, c, p) && none4(e, d, g, i, f) { l = h; m = h; }
    if fl < el && all4(e, a, d, g, q) && none4(e, b, c, i, h) { k = f; m = f; }
    if dl < el && all4(e, c, f, i, r) && none4(e, b, a, g, h) { j = d; l = d; }

    if !eq(h, b) {
        if !eq(h, a) && !eq(h, e) && !eq(h, c) {
            if all3(h, g, f, r) && none2(h, d, sample_at(vec2<i32>(x + 2, y - 1), dims)) { l = m; }
            if all3(h, i, d, q) && none2(h, f, sample_at(vec2<i32>(x - 2, y - 1), dims)) { m = l; }
        }
        if !eq(b, i) && !eq(b, g) && !eq(b, e) {
            if all3(b, a, f, r) && none2(b, d, sample_at(vec2<i32>(x + 2, y + 1), dims)) { j = k; }
            if all3(b, c, d, q) && none2(b, f, sample_at(vec2<i32>(x - 2, y + 1), dims)) { k = j; }
        }
    }
    if !eq(f, d) {
        if !eq(d, i) && !eq(d, e) && !eq(d, c) {
            if all3(d, a, h, s) && none2(d, b, sample_at(vec2<i32>(x + 1, y + 2), dims)) { j = l; }
            if all3(d, g, b, p) && none2(d, h, sample_at(vec2<i32>(x + 1, y - 2), dims)) { l = j; }
        }
        if !eq(f, e) && !eq(f, a) && !eq(f, g) {
            if all3(f, c, h, s) && none2(f, b, sample_at(vec2<i32>(x - 1, y + 2), dims)) { k = m; }
            if all3(f, i, b, p) && none2(f, h, sample_at(vec2<i32>(x - 1, y - 2), dims)) { m = k; }
        }
    }

    let left = select(j, k, sub.x > 0.5);
    let right = select(l, m, sub.x > 0.5);
    return select(left, right, sub.y > 0.5);
}

@fragment
fn composite(in: VsOut) -> @location(0) vec4<f32> {
    return textureSample(src_tex, src_samp, in.uv);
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

