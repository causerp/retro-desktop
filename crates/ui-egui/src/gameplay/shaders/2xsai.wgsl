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

fn result(a: vec4<f32>, b: vec4<f32>, c: vec4<f32>, d: vec4<f32>) -> i32 {
    var x = 0;
    var y = 0;
    if eq(a, c) { x += 1; } else if eq(b, c) { y += 1; }
    if eq(a, d) { x += 1; } else if eq(b, d) { y += 1; }
    var r = 0;
    if x <= 1 { r += 1; }
    if y <= 1 { r -= 1; }
    return r;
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

    let i = sample_at(vec2<i32>(x - 1, y - 1), dims);
    let e = sample_at(vec2<i32>(x, y - 1), dims);
    let f = sample_at(vec2<i32>(x + 1, y - 1), dims);
    let j = sample_at(vec2<i32>(x + 2, y - 1), dims);
    let g = sample_at(vec2<i32>(x - 1, y), dims);
    let a = sample_at(vec2<i32>(x, y), dims);
    let b = sample_at(vec2<i32>(x + 1, y), dims);
    let k = sample_at(vec2<i32>(x + 2, y), dims);
    let h = sample_at(vec2<i32>(x - 1, y + 1), dims);
    let c = sample_at(vec2<i32>(x, y + 1), dims);
    let d = sample_at(vec2<i32>(x + 1, y + 1), dims);
    let l = sample_at(vec2<i32>(x + 2, y + 1), dims);
    let m = sample_at(vec2<i32>(x - 1, y + 2), dims);
    let n = sample_at(vec2<i32>(x, y + 2), dims);
    let o = sample_at(vec2<i32>(x + 1, y + 2), dims);

    var p = a;
    var p1 = a;
    var p2 = a;

    if eq(a, d) && !eq(b, c) {
        if (eq(a, e) && eq(b, l)) || (eq(a, c) && eq(a, f) && !eq(b, e) && eq(b, j)) {
            p = a;
        } else { p = interp(a, b); }
        if (eq(a, g) && eq(c, o)) || (eq(a, b) && eq(a, h) && !eq(g, c) && eq(c, m)) {
            p1 = a;
        } else { p1 = interp(a, c); }
        p2 = a;
    } else if eq(b, c) && !eq(a, d) {
        if (eq(b, f) && eq(a, h)) || (eq(b, e) && eq(b, d) && !eq(a, f) && eq(a, i)) {
            p = b;
        } else { p = interp(a, b); }
        if (eq(c, h) && eq(a, f)) || (eq(c, g) && eq(c, d) && !eq(a, h) && eq(a, i)) {
            p1 = c;
        } else { p1 = interp(a, c); }
        p2 = b;
    } else if eq(a, d) && eq(b, c) {
        if eq(a, b) {
            p = a; p1 = a; p2 = a;
        } else {
            p1 = interp(a, c);
            p = interp(a, b);
            let r = result(a, b, g, e) + result(b, a, k, f)
                  + result(b, a, h, n) + result(a, b, l, o);
            if r > 0 { p2 = a; }
            else if r < 0 { p2 = b; }
            else { p2 = interp2(a, b, c, d); }
        }
    } else {
        p2 = interp2(a, b, c, d);
        if eq(a, c) && eq(a, f) && !eq(b, e) && eq(b, j) { p = a; }
        else if eq(b, e) && eq(b, d) && !eq(a, f) && eq(a, i) { p = b; }
        else { p = interp(a, b); }
        if eq(a, b) && eq(a, h) && !eq(g, c) && eq(c, m) { p1 = a; }
        else if eq(c, g) && eq(c, d) && !eq(a, h) && eq(a, i) { p1 = c; }
        else { p1 = interp(a, c); }
    }

    let top = select(a, p, sub.x > 0.5);
    let bottom = select(p1, p2, sub.x > 0.5);
    return select(top, bottom, sub.y > 0.5);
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


@fragment
fn bicubic_y(in: VsOut) -> @location(0) vec4<f32> {
    let du = textureDimensions(src_tex);
    let dims = vec2<f32>(f32(du.x), f32(du.y));
    let sy = in.uv.y * dims.y - 0.5;
    let base = floor(sy);
    let f = sy - base;
    let w = weight4(1.0 - f);
    let x = in.uv.x;
    var c = vec3<f32>(0.0);
    for (var k = 0; k < 4; k++) {
        let yy = (base + f32(k) + 0.5) / dims.y;
        c += bicubic_pixel(vec2<f32>(x, yy)).rgb * w[k];
    }
    return vec4<f32>(c, 1.0);
}

@fragment
fn bicubic_x(in: VsOut) -> @location(0) vec4<f32> {
    let du = textureDimensions(src_tex);
    let dims = vec2<f32>(f32(du.x), f32(du.y));
    let sx = in.uv.x * dims.x - 0.5;
    let base = floor(sx);
    let f = sx - base;
    let w = weight4(1.0 - f);
    let y = in.uv.y;
    var c = vec3<f32>(0.0);
    for (var k = 0; k < 4; k++) {
        let xx = (base + f32(k) + 0.5) / dims.x;
        c += bicubic_pixel(vec2<f32>(xx, y)).rgb * w[k];
    }
    return vec4<f32>(c, 1.0);
}
