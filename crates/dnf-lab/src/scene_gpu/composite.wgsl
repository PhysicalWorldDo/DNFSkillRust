// A dispatch owns a rectangle of the room canvas. Values stay in byte
// space, including the rounding after *each* layer. See cpu.rs.
struct Params {
    rect: vec4u,
    kind: u32,
    flags: u32,
    start: u32,
    columns: u32,
    transform: vec4f,
    color: vec4f,
    width: u32,
    payload: u32,
    strength: f32,
    zero: u32,
    source_size: vec2u,
    crop_origin: vec2u,
}
@group(0) @binding(0) var<uniform> p: Params;
@group(0) @binding(1) var<storage,read_write> canvas: array<u32>;
@group(0) @binding(2) var<storage,read> data: array<u32>;
@group(0) @binding(3) var<storage,read> snapshot: array<u32>;
@group(1) @binding(0) var image: texture_2d<u32>;

const LINEAR = 4u;
const DISTORT = 32u;
const NORMAL = 0u;
const ADD = 1u;
const DODGE = 2u;
const MONOCHROME = 5u;
const OVERLAY = 6u;
const HSL = 7u;

// Buffer-to-texture rows are padded to 256 bytes. Displacement must
// clamp at the visible width, never in the padding.
fn stride() -> u32 {
    return (p.width + 63u) & ~63u;
}

fn unpack(c: u32) -> vec4u {
    return (vec4u(c) >> vec4u(0u, 8u, 16u, 24u)) & vec4u(255u);
}

fn pack(c: vec4u) -> u32 {
    return c.r | (c.g << 8u) | (c.b << 16u) | (c.a << 24u);
}

// Materialize the product before adding it: the CPU sampler does not
// contract multiply/add. The uniform mask is always zero at runtime.
fn separate(v: vec4f) -> vec4f {
    return bitcast<vec4f>(bitcast<vec4u>(v) ^ vec4u(p.zero));
}

// WGSL division can approximate the reciprocal. Correct the last few bits
// using the exact residual of the positive, normal f32 significands. The
// quotient is already close enough that the residual fits a signed word,
// even though both products wrap modulo 2^32.
fn divide(a: f32, b: f32) -> f32 {
    if a == 0.0 || b == 1.0 { return a; }
    let x = bitcast<u32>(a);
    let y = bitcast<u32>(b);
    let m = (x & 0x7fffffu) | 0x800000u;
    let n = (y & 0x7fffffu) | 0x800000u;
    let shift = select(0u, 1u, m < n);
    let base = ((x >> 23u) + 126u - (y >> 23u) - shift) << 23u;
    var q = bitcast<u32>(a / b) - base;
    var r = bitcast<i32>((m << (23u + shift)) - n * q);
    for (var i = 0; i < 4; i++) {
        let error = abs(r) * 2;
        if error < i32(n) || (error == i32(n) && (q & 1u) == 0u) { break; }
        let sign = select(-1, 1, r > 0);
        q += u32(sign);
        r -= sign * i32(n);
    }
    return bitcast<f32>(base + q);
}

fn divide_rgb(rgb: vec3f, a: f32) -> vec3f {
    return vec3f(divide(rgb.r, a), divide(rgb.g, a), divide(rgb.b, a));
}

// Rust rounds positive ties up. Some Windows runtimes first add 0.5
// in f32, so the predecessor of 0.5 rounds to 1 as well.
override ADD_HALF: bool = true;
fn rounded(v: vec4f) -> vec4u {
    let x = clamp(v, vec4f(0.), vec4f(255.));
    if ADD_HALF { return vec4u(x + 0.5); }
    return vec4u(x) + select(vec4u(0u), vec4u(1u), fract(x) >= vec4f(0.5));
}

fn texel_at(pos: vec2u) -> vec4f {
    // Underflow is outside the crop as well. The CPU canvas is transparent
    // there. Clamp bilinear coordinates at the original canvas boundary.
    let xy = pos - p.crop_origin;
    if any(xy >= textureDimensions(image, 0)) { return vec4f(0.); }
    let c = textureLoad(image, xy, 0);
    // shade() in shader.rs only replaces covered RGB. Straight bilinear
    // DODGE samples can still see the original RGB of transparent neighbors.
    if c.a == 0u || p.kind < MONOCHROME { return vec4f(c); }
    var rgb = unpack(p.payload).rgb;
    if p.kind == OVERLAY {
        let opacity = p.payload >> 24u;
        rgb = (rgb * opacity + c.rgb * (255u - opacity) + 127u) / 255u;
    } else if p.kind == HSL {
        let key = max(max(c.r, c.g), c.b) + min(min(c.r, c.g), c.b);
        rgb = unpack(data[p.payload + key]).rgb;
    }
    return vec4f(vec4u(rgb, c.a));
}

fn weighted(pos: vec2u, weight: f32, straight: bool) -> vec4f {
    let c = texel_at(pos);
    let a = weight * c.a;
    return separate(vec4f(c.rgb * select(a, weight, straight), a));
}

fn bilinear(uv: vec2f, size: vec2u, straight: bool) -> vec4f {
    let xy = clamp(uv - 0.5, vec2f(0.), vec2f(size - 1u));
    let lo = vec2u(xy);
    let hi = min(lo + 1u, size - 1u);
    let t = fract(xy);
    var c = weighted(lo, (1. - t.x) * (1. - t.y), straight);
    c = separate(c + weighted(vec2u(hi.x, lo.y), t.x * (1. - t.y), straight));
    c = separate(c + weighted(vec2u(lo.x, hi.y), (1. - t.x) * t.y, straight));
    c += weighted(hi, t.x * t.y, straight);
    if !straight && c.a != 0. {
        return vec4f(divide_rgb(c.rgb, c.a), c.a);
    }
    return c;
}

fn blend(dst: vec4u, sampled: vec4f, mode: u32, linear: bool) -> vec4u {
    var src = sampled;
    if linear && mode == NORMAL { src = vec4f(rounded(src)); }
    if src.a == 0. { return dst; }
    let plain = all(p.color == vec4f(1.));
    if dst.a == 255u {
        if mode == NORMAL && plain {
            let s = vec4u(src);
            return vec4u((s.rgb * s.a + dst.rgb * (255u - s.a) + 127u) / 255u, 255u);
        }
        if !linear && mode != DODGE {
            let rgb = divide_rgb(src.rgb * p.color.rgb * src.a * p.color.a, 255.);
            let pre = rounded(vec4f(rgb, src.a * p.color.a));
            if mode == NORMAL && pre.a == 0u { return dst; }
            let remain = select((dst.rgb * (255u - pre.a) + 127u) / 255u, dst.rgb, mode == ADD);
            return vec4u(min(pre.rgb + remain, vec3u(255u)), 255u);
        }
    }
    let d = vec4f(dst);
    let a = divide(src.a, 255.) * p.color.a;
    let rgb = divide_rgb(src.rgb, 255.) * p.color.rgb;
    if mode == ADD {
        return rounded(d + separate(vec4f(rgb, a) * a * 255.));
    }
    if mode == DODGE {
        let tail = separate(vec4f(0., 0., 0., (255. - d.a) * a)).a;
        return rounded(vec4f(d.rgb * (rgb + a), d.a + tail));
    }
    let da = divide(d.a, 255.);
    let under = separate(vec4f(divide_rgb(d.rgb, 255.) * da * (1. - a), da * (1. - a)));
    let result = separate(vec4f(rgb * a, a)) + under;
    if result.a <= 0. { return dst; }
    return rounded(vec4f(divide_rgb(result.rgb, result.a), result.a) * 255.);
}

fn position(id: vec2u) -> vec2f {
    if p.columns != 0u {
        return bitcast<vec2f>(vec2u(data[p.columns + id.x], data[p.start + id.y]));
    }
    let height = p.rect.w - p.rect.y;
    let at = p.start + 2u * ((id.x / 64u) * height + id.y);
    var xy = bitcast<vec2f>(vec2u(data[at], data[at + 1u]));
    for (var i = 0u; i < (id.x % 64u); i++) {
        xy += p.transform.zw;
    }
    return xy;
}

fn sprite(id: vec2u, coord: vec2u, index: u32) {
    let xy = position(id);
    let flip = (vec2u(p.flags) & vec2u(8u, 16u)) != vec2u(0u);
    let uv = select(xy, -abs(xy), flip) - p.transform.xy;
    let size = p.source_size;
    if any(uv < vec2f(0.)) || any(uv >= vec2f(size)) { return; }
    let mode = p.flags & 3u;
    let linear = (p.flags & LINEAR) != 0u;
    let distort = (p.flags & DISTORT) != 0u;
    var sample: vec4f;
    if linear {
        sample = bilinear(uv, size, distort || mode == DODGE);
    } else {
        let texel = select(vec2u(uv), min(vec2u(uv), vec2u(ceil(-p.transform.xy)) - 1u), flip);
        sample = texel_at(texel);
    }
    if sample.a <= 0. { return; }
    if distort {
        let pad = i32(ceil(abs(p.strength)));
        let origin = vec2u(max(vec2i(0), vec2i(p.rect.xy) - pad));
        let end = vec2u(min(p.width, p.rect.z + u32(pad)), p.payload);
        let factor = divide(abs(p.strength) * sample.a, 255.) * sign(p.strength);
        let offset = separate(vec4f(sample.rg * (2. / 255.), 0., 0.)).xy - 1.;
        let point = vec2f(coord - origin) + 0.5 + separate(vec4f(offset * factor, 0., 0.)).xy;
        let src_coord = min(origin + vec2u(max(point, vec2f(0.))), end - 1u);
        canvas[index] = snapshot[src_coord.y * stride() + src_coord.x];
    } else {
        canvas[index] = pack(blend(unpack(canvas[index]), sample, mode, linear));
    }
}

@compute @workgroup_size(8, 8)
fn composite(@builtin(global_invocation_id) id: vec3u) {
    let coord = id.xy + p.rect.xy;
    if any(coord >= p.rect.zw) { return; }
    let index = coord.y * stride() + coord.x;
    if p.kind == 0u {
        var row = u32(max(0, i32(coord.y) + bitcast<i32>(p.columns)));
        if row >= p.rect.w {
            row = p.rect.w - p.payload + (row - p.rect.w) % p.payload;
        }
        canvas[index] = pack(textureLoad(image, vec2u(p.start + coord.x, row), 0));
    } else if p.kind == 1u {
        canvas[index] = 0xff000000u;
    } else if p.kind == 2u {
        let c = unpack(p.start);
        let d = unpack(canvas[index]);
        var sum = c.rgb * c.a + d.rgb * (255u - c.a);
        if p.flags == ADD { sum = c.rgb * c.a + d.rgb * 255u; }
        if p.flags == DODGE { sum = d.rgb * (c.rgb + c.a); }
        canvas[index] = pack(vec4u(min((sum + 127u) / 255u, vec3u(255u)), d.a));
    } else if p.kind == 3u {
        let k = id.y * 256u + id.x;
        if k >= p.columns { return; }
        let base = p.start + k * 3u;
        let pos = data[base];
        let at = (pos >> 16u) * stride() + (pos & 65535u);
        let d = vec4f(unpack(canvas[at]));
        let c = vec4f(unpack(data[base + 1u]));
        let a = bitcast<f32>(data[base + 2u]);
        let rgb = separate(d * (1. - a)) + separate(c * a);
        canvas[at] = pack(rounded(vec4f(rgb.rgb, max(d.a, a * 255.))));
    } else {
        sprite(id.xy, coord, index);
    }
}
