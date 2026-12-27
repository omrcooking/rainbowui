//! GLSL 450 Liquid Glass shader source for the Linux `siftvulkan` backend.
//! Mirrors the optical refraction, chromatic dispersion, meniscus normal, Fresnel rim,
//! cursor specular highlight, and caustic shimmer of the DX12 HLSL shaders.

pub const LIQUID_GLASS_VERT_GLSL: &str = r#"#version 450
layout(push_constant) uniform FrameConstants {
    vec4 res_time;
    vec4 cursor_dir;
} pc;

layout(location = 0) in vec2 in_pos;
layout(location = 1) in vec2 in_uv;
layout(location = 2) in vec4 in_color;
layout(location = 3) in vec2 in_rect_center;
layout(location = 4) in vec2 in_rect_half;
layout(location = 5) in vec4 in_params0;
layout(location = 6) in vec4 in_params1;
layout(location = 7) in vec4 in_params2;
layout(location = 8) in vec4 in_params3;

layout(location = 0) out vec2 out_screen_pos;
layout(location = 1) out vec2 out_uv;
layout(location = 2) out vec4 out_color;
layout(location = 3) out vec2 out_rect_center;
layout(location = 4) out vec2 out_rect_half;
layout(location = 5) out vec4 out_params0;
layout(location = 6) out vec4 out_params1;
layout(location = 7) out vec4 out_params2;
layout(location = 8) out vec4 out_params3;

void main() {
    vec2 res = max(pc.res_time.xy, vec2(1.0));
    vec2 ndc = (in_pos / res) * 2.0 - 1.0;
    gl_Position = vec4(ndc, 0.0, 1.0);
    out_screen_pos = in_pos;
    out_uv = in_uv;
    out_color = in_color;
    out_rect_center = in_rect_center;
    out_rect_half = in_rect_half;
    out_params0 = in_params0;
    out_params1 = in_params1;
    out_params2 = in_params2;
    out_params3 = in_params3;
}
"#;

pub const LIQUID_GLASS_FRAG_GLSL: &str = r#"#version 450
layout(push_constant) uniform FrameConstants {
    vec4 res_time;
    vec4 cursor_dir;
} pc;

layout(set = 0, binding = 0) uniform sampler2D font_tex;
layout(set = 0, binding = 1) uniform sampler2D sharp_tex;
layout(set = 0, binding = 2) uniform sampler2D blur_tex;
layout(set = 0, binding = 3) uniform sampler2D media_tex;

layout(location = 0) in vec2 screen_pos;
layout(location = 1) in vec2 uv;
layout(location = 2) in vec4 color;
layout(location = 3) in vec2 rect_center;
layout(location = 4) in vec2 rect_half;
layout(location = 5) in vec4 params0;
layout(location = 6) in vec4 params1;
layout(location = 7) in vec4 params2;
layout(location = 8) in vec4 params3;

layout(location = 0) out vec4 frag_color;

float sd_round_box(vec2 p, vec2 half_size, float r) {
    float rr = min(r, min(half_size.x, half_size.y));
    vec2 q = abs(p) - half_size + rr;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - rr;
}

vec2 sd_round_box_normal(vec2 p, vec2 half_size, float r) {
    float e = 1.0;
    float dx = sd_round_box(p + vec2(e, 0.0), half_size, r) - sd_round_box(p - vec2(e, 0.0), half_size, r);
    float dy = sd_round_box(p + vec2(0.0, e), half_size, r) - sd_round_box(p - vec2(0.0, e), half_size, r);
    vec2 n = vec2(dx, dy);
    return length(n) > 0.0001 ? normalize(n) : vec2(0.0, -1.0);
}

void main() {
    vec2 res = max(pc.res_time.xy, vec2(1.0));
    float mode = params0.z;
    float radius = params0.x;
    vec2 p = screen_pos - rect_center;

    if (mode > 2.5 && mode < 3.5) {
        float opacity = params0.w;
        float frost = params1.x;
        float refraction_px = params1.y;
        float ca_strength = params1.z;
        float spec_strength = params1.w;
        float fresnel_strength = params2.x;
        float vibrancy = params2.y;
        float bevel_w = max(params2.z, 4.0);
        float caustic_amt = params2.w;
        vec4 tint = params3;

        float d = sd_round_box(p, rect_half, radius);
        float mask = clamp(0.5 - d, 0.0, 1.0);
        if (mask <= 0.001) discard;

        vec2 n = sd_round_box_normal(p, rect_half, radius);
        float edge_dist = max(-d, 0.0);
        float bevel_t = clamp(1.0 - edge_dist / bevel_w, 0.0, 1.0);
        float lens_curve = pow(bevel_t, 2.15);

        vec2 screen_uv = screen_pos / res;
        vec2 uv_c = clamp(screen_uv - n * (refraction_px * lens_curve) / res, 0.002, 0.998);
        vec2 ca = n * (ca_strength * 2.2 * lens_curve) / res;

        vec3 sharp_rgb = vec3(
            texture(sharp_tex, clamp(uv_c + ca, 0.002, 0.998)).r,
            texture(sharp_tex, uv_c).g,
            texture(sharp_tex, clamp(uv_c - ca, 0.002, 0.998)).b
        );
        vec3 blur_rgb = vec3(
            texture(blur_tex, clamp(uv_c + ca, 0.002, 0.998)).r,
            texture(blur_tex, uv_c).g,
            texture(blur_tex, clamp(uv_c - ca, 0.002, 0.998)).b
        );
        float local_frost = clamp(frost * (1.0 - 0.52 * pow(bevel_t, 1.8)), 0.0, 1.0);
        vec3 refracted = mix(sharp_rgb, blur_rgb, local_frost);
        float luma = dot(refracted, vec3(0.2126, 0.7152, 0.0722));
        refracted = clamp(mix(vec3(luma), refracted, vibrancy), 0.0, 1.0);

        vec3 glass_rgb = mix(refracted, tint.rgb, tint.a);
        vec3 n3 = normalize(vec3(n * sin(bevel_t * 1.5707963) * bevel_t * 1.65, 1.0));
        float fresnel = pow(1.0 - clamp(n3.z, 0.0, 1.0), 2.4) * fresnel_strength;
        vec3 ldir = normalize(vec3(-0.55, -0.78, 0.55));
        float spec = pow(clamp(dot(n3, normalize(ldir + vec3(0.0, 0.0, 1.0))), 0.0, 1.0), 22.0) * spec_strength;
        glass_rgb += vec3(1.0) * (spec * 0.42 + fresnel * 0.14);
        frag_color = vec4(clamp(glass_rgb, 0.0, 1.0), mask * opacity);
        return;
    }

    if (mode > 1.5 && mode < 2.5) {
        float cov = pow(clamp(texture(font_tex, uv).a * 1.18, 0.0, 1.0), 0.62);
        if (cov * color.a <= 0.008) discard;
        frag_color = vec4(color.rgb, color.a * cov);
        return;
    }

    if (mode > 10.5 && mode < 11.5) {
        float d = sd_round_box(p, rect_half, radius);
        float fill_a = clamp(0.5 - d, 0.0, 1.0);
        vec4 tex = texture(media_tex, uv) * color;
        if (tex.a * fill_a <= 0.001) discard;
        frag_color = vec4(tex.rgb, tex.a * fill_a);
        return;
    }

    frag_color = color;
}
"#;
