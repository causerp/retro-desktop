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

fn sample_at(p: vec2<i32>, dims: vec2<i32>) -> vec3<f32> {
    let q = clamp(p, vec2<i32>(0, 0), dims - vec2<i32>(1, 1));
    return textureLoad(src_tex, q, 0).rgb;
}
fn reduce(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(65536.0, 256.0, 1.0));
}
fn dist(a: vec3<f32>, b: vec3<f32>) -> f32 {
    let w = vec3<f32>(0.2627, 0.6780, 0.0593);
    let diff = a - b;
    let y = dot(diff, w);
    let cb = 0.5 / (1.0 - w.b) * (diff.b - y);
    let cr = 0.5 / (1.0 - w.r) * (diff.r - y);
    return sqrt(y * y + cb * cb + cr * cr);
}
fn pix_equal(a: vec3<f32>, b: vec3<f32>) -> bool {
    return dist(a, b) < (30.0 / 255.0);
}
fn blend_needed(b: array<i32, 4>) -> bool {
    return b[0] != 0 || b[1] != 0 || b[2] != 0 || b[3] != 0;
}
fn stepf(edge: f32, x: f32) -> f32 {
    return select(0.0, 1.0, x >= edge);
}

@fragment
fn xbrz(in: VsOut) -> @location(0) vec4<f32> {
    let du = textureDimensions(src_tex);
    let dims = vec2<i32>(i32(du.x), i32(du.y));
    let dims_f = vec2<f32>(f32(du.x), f32(du.y));
    let block = vec2<i32>(floor(in.uv * dims_f));
    let f = fract(in.uv * dims_f);
    var src: array<vec3<f32>, 25>;
    src[0] = sample_at(block + vec2<i32>(0, 0), dims);
    src[1] = sample_at(block + vec2<i32>(1, 0), dims);
    src[2] = sample_at(block + vec2<i32>(1, 1), dims);
    src[3] = sample_at(block + vec2<i32>(0, 1), dims);
    src[4] = sample_at(block + vec2<i32>(-1, 1), dims);
    src[5] = sample_at(block + vec2<i32>(-1, 0), dims);
    src[6] = sample_at(block + vec2<i32>(-1, -1), dims);
    src[7] = sample_at(block + vec2<i32>(0, -1), dims);
    src[8] = sample_at(block + vec2<i32>(1, -1), dims);
    src[9] = sample_at(block + vec2<i32>(2, -1), dims);
    src[10] = sample_at(block + vec2<i32>(2, 0), dims);
    src[11] = sample_at(block + vec2<i32>(2, 1), dims);
    src[12] = sample_at(block + vec2<i32>(2, 2), dims);
    src[13] = sample_at(block + vec2<i32>(1, 2), dims);
    src[14] = sample_at(block + vec2<i32>(0, 2), dims);
    src[15] = sample_at(block + vec2<i32>(-1, 2), dims);
    src[16] = sample_at(block + vec2<i32>(-2, 2), dims);
    src[17] = sample_at(block + vec2<i32>(-2, 1), dims);
    src[18] = sample_at(block + vec2<i32>(-2, 0), dims);
    src[19] = sample_at(block + vec2<i32>(-2, -1), dims);
    src[20] = sample_at(block + vec2<i32>(-2, -2), dims);
    src[21] = sample_at(block + vec2<i32>(-1, -2), dims);
    src[22] = sample_at(block + vec2<i32>(0, -2), dims);
    src[23] = sample_at(block + vec2<i32>(1, -2), dims);
    src[24] = sample_at(block + vec2<i32>(2, -2), dims);

    let v0 = reduce(src[0]); let v1 = reduce(src[1]); let v2 = reduce(src[2]);
    let v3 = reduce(src[3]); let v4 = reduce(src[4]); let v5 = reduce(src[5]);
    let v6 = reduce(src[6]); let v7 = reduce(src[7]); let v8 = reduce(src[8]);
    var br: array<i32, 4> = array<i32, 4>(0, 0, 0, 0);

    if !((v0 == v1 && v3 == v2) || (v0 == v3 && v1 == v2)) {
        let d03 = dist(src[4], src[0]) + dist(src[0], src[8]) + dist(src[14], src[2]) + dist(src[2], src[10]) + 4.0 * dist(src[3], src[1]);
        let d00 = dist(src[5], src[3]) + dist(src[3], src[13]) + dist(src[7], src[1]) + dist(src[1], src[11]) + 4.0 * dist(src[0], src[2]);
        let dom = 3.6 * d03 < d00;
        br[2] = select(0, select(1, 2, dom), d03 < d00 && v0 != v1 && v0 != v3);
    }
    if !((v5 == v0 && v4 == v3) || (v5 == v4 && v0 == v3)) {
        let d04 = dist(src[17], src[5]) + dist(src[5], src[7]) + dist(src[15], src[3]) + dist(src[3], src[1]) + 4.0 * dist(src[4], src[0]);
        let d05 = dist(src[18], src[4]) + dist(src[4], src[14]) + dist(src[6], src[0]) + dist(src[0], src[2]) + 4.0 * dist(src[5], src[3]);
        let dom = 3.6 * d05 < d04;
        br[3] = select(0, select(1, 2, dom), d04 > d05 && v0 != v5 && v0 != v3);
    }
    if !((v7 == v8 && v0 == v1) || (v7 == v0 && v8 == v1)) {
        let d00 = dist(src[5], src[7]) + dist(src[7], src[23]) + dist(src[3], src[1]) + dist(src[1], src[9]) + 4.0 * dist(src[0], src[8]);
        let d07 = dist(src[6], src[0]) + dist(src[0], src[2]) + dist(src[22], src[8]) + dist(src[8], src[10]) + 4.0 * dist(src[7], src[1]);
        let dom = 3.6 * d07 < d00;
        br[1] = select(0, select(1, 2, dom), d00 > d07 && v0 != v7 && v0 != v1);
    }
    if !((v6 == v7 && v5 == v0) || (v6 == v5 && v7 == v0)) {
        let d05 = dist(src[18], src[6]) + dist(src[6], src[22]) + dist(src[4], src[0]) + dist(src[0], src[8]) + 4.0 * dist(src[5], src[7]);
        let d06 = dist(src[19], src[5]) + dist(src[5], src[3]) + dist(src[21], src[7]) + dist(src[7], src[1]) + 4.0 * dist(src[6], src[0]);
        let dom = 3.6 * d05 < d06;
        br[0] = select(0, select(1, 2, dom), d05 < d06 && v0 != v5 && v0 != v7);
    }

    var dst: array<vec3<f32>, 16>;
    for (var i = 0u; i < 16u; i++) { dst[i] = src[0]; }

    if blend_needed(br) {
        var d01 = dist(src[1], src[4]);
        var d03 = dist(src[3], src[8]);
        var shallow = (2.2 * d01 <= d03) && v0 != v4 && v5 != v4;
        var steep = (2.2 * d03 <= d01) && v0 != v8 && v7 != v8;
        var need = br[2] != 0;
        var line = br[2] >= 2 || !((br[1] != 0 && !pix_equal(src[0], src[4])) || (br[3] != 0 && !pix_equal(src[0], src[8])) || (pix_equal(src[4], src[3]) && pix_equal(src[3], src[2]) && pix_equal(src[2], src[1]) && pix_equal(src[1], src[8]) && !pix_equal(src[0], src[2])));
        var blend = select(src[3], src[1], dist(src[0], src[1]) <= dist(src[0], src[3]));
        var m = select(0.0, select(select(0.0, 0.25, shallow), 0.25, steep), need && line);
        dst[2] = mix(dst[2], blend, m);
        dst[9] = mix(dst[9], blend, select(0.0, 0.25, need && line && steep));
        dst[10] = mix(dst[10], blend, select(0.0, 0.75, need && line && steep));
        dst[11] = mix(dst[11], blend, select(0.0, select(0.08677704501, select(0.5, select(0.75, 1.0, shallow), steep), line), need));
        dst[12] = mix(dst[12], blend, select(0.0, select(0.6848532563, 1.0, line), need));
        dst[13] = mix(dst[13], blend, select(0.0, select(0.08677704501, select(0.5, select(0.75, 1.0, steep), shallow), line), need));
        dst[14] = mix(dst[14], blend, select(0.0, 0.75, need && line && shallow));
        dst[15] = mix(dst[15], blend, select(0.0, 0.25, need && line && shallow));

        d01 = dist(src[7], src[2]);
        d03 = dist(src[1], src[6]);
        shallow = (2.2 * d01 <= d03) && v0 != v2 && v3 != v2;
        steep = (2.2 * d03 <= d01) && v0 != v6 && v5 != v6;
        need = br[1] != 0;
        line = br[1] >= 2 || !((br[0] != 0 && !pix_equal(src[0], src[2])) || (br[2] != 0 && !pix_equal(src[0], src[6])) || (pix_equal(src[2], src[1]) && pix_equal(src[1], src[8]) && pix_equal(src[8], src[7]) && pix_equal(src[7], src[6]) && !pix_equal(src[0], src[8])));
        blend = select(src[1], src[7], dist(src[0], src[7]) <= dist(src[0], src[1]));
        m = select(0.0, select(select(0.0, 0.25, shallow), 0.25, steep), need && line);
        dst[1] = mix(dst[1], blend, m);
        dst[6] = mix(dst[6], blend, select(0.0, 0.25, need && line && steep));
        dst[7] = mix(dst[7], blend, select(0.0, 0.75, need && line && steep));
        dst[8] = mix(dst[8], blend, select(0.0, select(0.08677704501, select(0.5, select(0.75, 1.0, steep), shallow), line), need));
        dst[9] = mix(dst[9], blend, select(0.0, select(0.6848532563, 1.0, line), need));
        dst[10] = mix(dst[10], blend, select(0.0, select(0.08677704501, select(0.5, select(0.75, 1.0, shallow), steep), line), need));
        dst[11] = mix(dst[11], blend, select(0.0, 0.75, need && line && shallow));
        dst[12] = mix(dst[12], blend, select(0.0, 0.25, need && line && shallow));

        d01 = dist(src[5], src[8]);
        d03 = dist(src[7], src[4]);
        shallow = (2.2 * d01 <= d03) && v0 != v8 && v1 != v8;
        steep = (2.2 * d03 <= d01) && v0 != v4 && v3 != v4;
        need = br[0] != 0;
        line = br[0] >= 2 || !((br[3] != 0 && !pix_equal(src[0], src[8])) || (br[1] != 0 && !pix_equal(src[0], src[4])) || (pix_equal(src[8], src[7]) && pix_equal(src[7], src[6]) && pix_equal(src[6], src[5]) && pix_equal(src[5], src[4]) && !pix_equal(src[0], src[6])));
        blend = select(src[7], src[5], dist(src[0], src[5]) <= dist(src[0], src[7]));
        m = select(0.0, select(select(0.0, 0.25, shallow), 0.25, steep), need && line);
        dst[0] = mix(dst[0], blend, m);
        dst[15] = mix(dst[15], blend, select(0.0, 0.25, need && line && steep));
        dst[4] = mix(dst[4], blend, select(0.0, 0.75, need && line && steep));
        dst[5] = mix(dst[5], blend, select(0.0, select(0.08677704501, select(0.5, select(0.75, 1.0, steep), shallow), line), need));
        dst[6] = mix(dst[6], blend, select(0.0, select(0.6848532563, 1.0, line), need));
        dst[7] = mix(dst[7], blend, select(0.0, select(0.08677704501, select(0.5, select(0.75, 1.0, shallow), steep), line), need));
        dst[8] = mix(dst[8], blend, select(0.0, 0.75, need && line && shallow));
        dst[9] = mix(dst[9], blend, select(0.0, 0.25, need && line && shallow));

        d01 = dist(src[3], src[6]);
        d03 = dist(src[5], src[2]);
        shallow = (2.2 * d01 <= d03) && v0 != v6 && v7 != v6;
        steep = (2.2 * d03 <= d01) && v0 != v2 && v1 != v2;
        need = br[3] != 0;
        line = br[3] >= 2 || !((br[2] != 0 && !pix_equal(src[0], src[6])) || (br[0] != 0 && !pix_equal(src[0], src[2])) || (pix_equal(src[6], src[5]) && pix_equal(src[5], src[4]) && pix_equal(src[4], src[3]) && pix_equal(src[3], src[2]) && !pix_equal(src[0], src[4])));
        blend = select(src[5], src[3], dist(src[0], src[3]) <= dist(src[0], src[5]));
        m = select(0.0, select(select(0.0, 0.25, shallow), 0.25, steep), need && line);
        dst[3] = mix(dst[3], blend, m);
        dst[12] = mix(dst[12], blend, select(0.0, 0.25, need && line && steep));
        dst[13] = mix(dst[13], blend, select(0.0, 0.75, need && line && steep));
        dst[14] = mix(dst[14], blend, select(0.0, select(0.08677704501, select(0.5, select(0.75, 1.0, steep), shallow), line), need));
        dst[15] = mix(dst[15], blend, select(0.0, select(0.6848532563, 1.0, line), need));
        dst[4] = mix(dst[4], blend, select(0.0, select(0.08677704501, select(0.5, select(0.75, 1.0, shallow), steep), line), need));
        dst[5] = mix(dst[5], blend, select(0.0, 0.75, need && line && shallow));
        dst[6] = mix(dst[6], blend, select(0.0, 0.25, need && line && shallow));
    }

    let a = mix(dst[6], dst[7], stepf(0.25, f.x));
    let b = mix(dst[8], dst[9], stepf(0.75, f.x));
    let c = mix(a, b, stepf(0.50, f.x));
    let d = mix(dst[5], dst[0], stepf(0.25, f.x));
    let e = mix(dst[1], dst[10], stepf(0.75, f.x));
    let g = mix(d, e, stepf(0.50, f.x));
    let h = mix(c, g, stepf(0.25, f.y));
    let i = mix(dst[4], dst[3], stepf(0.25, f.x));
    let j = mix(dst[2], dst[11], stepf(0.75, f.x));
    let k = mix(i, j, stepf(0.50, f.x));
    let l = mix(dst[15], dst[14], stepf(0.25, f.x));
    let m2 = mix(dst[13], dst[12], stepf(0.75, f.x));
    let n = mix(l, m2, stepf(0.50, f.x));
    let o = mix(k, n, stepf(0.75, f.y));
    let res = mix(h, o, stepf(0.50, f.y));
    return vec4<f32>(res, 1.0);
}

@fragment
fn composite(in: VsOut) -> @location(0) vec4<f32> {
    return textureSampleLevel(src_tex, src_samp, in.uv, 0.0);
}
