struct Params {
    min_re: f64,
    max_re: f64,
    min_im: f64,
    max_im: f64,
    julia_re: f64,
    julia_im: f64,
    width: u32,
    height: u32,
    iterations: u32,
    palette_iterations: u32,
    mode: u32,
    _pad0: u32,
}

struct Palette {
    colors: array<vec4<f32>, 9>,
}

@group(0) @binding(0) var<storage, read> params: Params;
@group(0) @binding(1) var output_image: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(2) var<storage, read> palette: Palette;

fn palette_sample(normalized_escape: f32) -> vec4<f32> {
    let wrapped = fract(normalized_escape);
    let scaled = wrapped * 8.0;
    let left_index = u32(floor(scaled)) % 8u;
    let right_index = (left_index + 1u) % 8u;
    let amount = scaled - floor(scaled);
    return mix(palette.colors[left_index + 1u], palette.colors[right_index + 1u], amount);
}

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= params.width || id.y >= params.height) {
        return;
    }

    let normalized_x = (f64(id.x) + 0.5) / f64(params.width);
    let normalized_y = (f64(id.y) + 0.5) / f64(params.height);
    let point = vec2<f64>(
        params.min_re + normalized_x * (params.max_re - params.min_re),
        params.max_im - normalized_y * (params.max_im - params.min_im),
    );

    var z: vec2<f64>;
    var c: vec2<f64>;
    if (params.mode == 0u) {
        z = vec2<f64>(0.0, 0.0);
        c = point;
    } else {
        z = point;
        c = vec2<f64>(params.julia_re, params.julia_im);
    }

    var escaped_at = params.iterations;
    for (var i = 0u; i < params.iterations; i = i + 1u) {
        if (dot(z, z) > 4.0) {
            escaped_at = i;
            break;
        }
        z = vec2<f64>(z.x * z.x - z.y * z.y + c.x, 2.0 * z.x * z.y + c.y);
    }

    var color: vec4<f32>;
    if (escaped_at == params.iterations) {
        color = palette.colors[0u];
    } else {
        color = palette_sample((f32(escaped_at) / f32(params.palette_iterations)) * 4.0);
    }

    textureStore(output_image, vec2<i32>(i32(id.x), i32(id.y)), color);
}
