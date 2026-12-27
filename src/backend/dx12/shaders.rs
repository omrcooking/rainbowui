//! Embedded HLSL shaders compiled via `siftx12::compile_hlsl`.
//! Warning-free for `D3DCOMPILE_WARNINGS_ARE_ERRORS` at optimization level 3.

/// Shared constant buffer packed as 8 inline 32-bit root constants (`b0`).
/// - `res_time.xy` = viewport width/height in pixels
/// - `res_time.z`  = animation time in seconds
/// - `res_time.w`  = backdrop style (0=Obsidian, 1=Crystal, 2=Aurora, 3=Sunset)
/// - `cursor_dir.xy` = cursor position in pixels
/// - `cursor_dir.zw` = blur direction (`(1,0)` or `(0,1)`) in texels
pub const BACKDROP_HLSL: &str = r#"
cbuffer FrameConstants : register(b0)
{
    float4 res_time;
    float4 cursor_dir;
};

struct VSOut
{
    float4 pos : SV_Position;
    float2 uv  : TEXCOORD0;
};

VSOut vs_main(uint vid : SV_VertexID)
{
    float2 uv = float2((vid << 1) & 2, vid & 2);
    VSOut o;
    o.uv = uv;
    o.pos = float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
    return o;
}

float soft_orb(float2 p, float2 center, float radius, float softness)
{
    float d = length(p - center);
    return exp(-pow(d / max(radius, 0.001), 2.0) * softness);
}

float ring_glow(float2 p, float2 center, float radius, float width)
{
    float d = abs(length(p - center) - radius);
    return exp(-(d * d) / max(width * width, 0.0001));
}

float4 ps_main(VSOut i) : SV_Target
{
    float2 res = max(res_time.xy, float2(1.0, 1.0));
    float style = res_time.w;
    float aspect = res.x / res.y;
    float2 uv = i.uv;
    float2 p = (uv - 0.5) * float2(aspect, 1.0);

    // Clean, restrained architectural studio backdrop — zero purple/blue neon slop.
    // Glass mode bends the crisp hairline grid & geometric rings cleanly via real refraction.
    float3 base = float3(0.068, 0.071, 0.078); // Graphite
    float3 grid_col = float3(1.0, 1.0, 1.0);
    float grid_alpha = 0.055;
    float ring_alpha = 0.10;

    if (style > 0.5 && style < 1.5)
    {
        // Paper: clean warm daylight matte
        base = float3(0.925, 0.925, 0.910);
        grid_col = float3(0.10, 0.10, 0.11);
        grid_alpha = 0.065;
        ring_alpha = 0.10;
    }
    else if (style > 1.5 && style < 2.5)
    {
        // Stone: warm charcoal architectural stone
        base = float3(0.095, 0.088, 0.080);
        grid_col = float3(0.96, 0.91, 0.84);
        grid_alpha = 0.055;
        ring_alpha = 0.09;
    }
    else if (style > 2.5)
    {
        // Sage: muted matte dark sage
        base = float3(0.075, 0.090, 0.082);
        grid_col = float3(0.86, 0.95, 0.90);
        grid_alpha = 0.055;
        ring_alpha = 0.09;
    }

    // Subtle soft studio light falloff from top center
    float studio_light = exp(-dot(p - float2(0.0, -0.25), p - float2(0.0, -0.25)) * 1.45);
    float light_amt = (style > 0.5 && style < 1.5) ? 0.035 : 0.055;
    float3 col = base + grid_col * (studio_light * light_amt);

    // Subtle dot/line drafting grid (crisp optical reference behind Liquid Glass)
    float2 gcoord = abs(frac(p * 8.0) - 0.5);
    float grid_line = 1.0 - smoothstep(0.0, 0.018, min(gcoord.x, gcoord.y));
    float2 major = abs(frac(p * 2.0) - 0.5);
    float major_line = 1.0 - smoothstep(0.0, 0.008, min(major.x, major.y));
    col = lerp(col, grid_col, saturate(grid_line * grid_alpha + major_line * grid_alpha * 1.4));

    // Clean thin geometric reference rings (neutral tone)
    float r0 = ring_glow(p, float2(-0.26, -0.05), 0.30, 0.0028);
    float r1 = ring_glow(p, float2( 0.28,  0.07), 0.22, 0.0025);
    col = lerp(col, grid_col, saturate((r0 + r1) * ring_alpha));

    // Subtle matte grain to eliminate 8-bit banding
    float grain = (frac(sin(dot(uv * res, float2(12.9898, 78.233))) * 43758.5453) - 0.5) * 0.006;
    return float4(saturate(col + grain), 1.0);
}
"#;

/// Fast fullscreen blit + separable 13-tap Gaussian frosted glass blur shader.
pub const BLUR_HLSL: &str = r#"
cbuffer FrameConstants : register(b0)
{
    float4 res_time;
    float4 cursor_dir;
};

Texture2D<float4> src_tex : register(t0);
SamplerState linear_samp : register(s0);
SamplerState point_samp  : register(s1);

struct VSOut
{
    float4 pos : SV_Position;
    float2 uv  : TEXCOORD0;
};

VSOut vs_main(uint vid : SV_VertexID)
{
    float2 uv = float2((vid << 1) & 2, vid & 2);
    VSOut o;
    o.uv = uv;
    o.pos = float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
    return o;
}

float4 ps_blit(VSOut i) : SV_Target
{
    return src_tex.Sample(point_samp, i.uv);
}

float4 ps_blur(VSOut i) : SV_Target
{
    float2 texel = cursor_dir.zw;
    // Wide 9-tap separable Gaussian (bilinear-paired) with clamped UVs for velvety optical frost.
    // Eliminates grid/text ghosting behind glass while keeping GPU cost tiny at half-res.
    float3 acc = src_tex.Sample(linear_samp, clamp(i.uv, 0.001, 0.999)).rgb * 0.2270270;

    float offsets[4] = { 1.3846154, 3.2307692, 5.0769231, 6.9230769 };
    float weights[4] = { 0.3162162, 0.0702703, 0.0156156, 0.0038960 };
    // Normalize exact weight sum: 0.2270270 + 2 * 0.4059981 = 1.0390 -> exact gain compensation below
    float w_sum = 0.2270270;

    [unroll]
    for (int k = 0; k < 4; ++k)
    {
        float2 off = texel * offsets[k] * 1.65;
        acc += src_tex.Sample(linear_samp, clamp(i.uv + off, 0.001, 0.999)).rgb * weights[k];
        acc += src_tex.Sample(linear_samp, clamp(i.uv - off, 0.001, 0.999)).rgb * weights[k];
        w_sum += weights[k] * 2.0;
    }
    return float4(acc / w_sum, 1.0);
}
"#;

/// Unified immediate-mode UI shader featuring real optical **Liquid Glass** refraction,
/// spectral chromatic aberration, curved meniscus normals, Fresnel rim lighting,
/// interactive cursor specular sheen, animated caustics, SDF primitives, and crisp glyphs.
pub const UI_HLSL: &str = r#"
cbuffer FrameConstants : register(b0)
{
    float4 res_time;
    float4 cursor_dir;
};

Texture2D<float4> font_tex  : register(t0);
Texture2D<float4> sharp_tex : register(t1);
Texture2D<float4> blur_tex  : register(t2);
Texture2D<float4> media_tex : register(t3);
SamplerState linear_samp    : register(s0);
SamplerState point_samp     : register(s1);

struct VSIn
{
    float2 pos         : POSITION;
    float2 uv          : TEXCOORD0;
    float4 color       : COLOR0;
    float2 rect_center : TEXCOORD1;
    float2 rect_half   : TEXCOORD2;
    float4 params0     : TEXCOORD3;
    float4 params1     : TEXCOORD4;
    float4 params2     : TEXCOORD5;
    float4 params3     : TEXCOORD6;
};

struct PSIn
{
    float4 pos         : SV_Position;
    float2 screen_pos  : TEXCOORD7;
    float2 uv          : TEXCOORD0;
    float4 color       : COLOR0;
    float2 rect_center : TEXCOORD1;
    float2 rect_half   : TEXCOORD2;
    float4 params0     : TEXCOORD3;
    float4 params1     : TEXCOORD4;
    float4 params2     : TEXCOORD5;
    float4 params3     : TEXCOORD6;
};

PSIn vs_main(VSIn v)
{
    float2 res = max(res_time.xy, float2(1.0, 1.0));
    float2 ndc = (v.pos / res) * float2(2.0, -2.0) + float2(-1.0, 1.0);
    PSIn o;
    o.pos = float4(ndc, 0.0, 1.0);
    o.screen_pos = v.pos;
    o.uv = v.uv;
    o.color = v.color;
    o.rect_center = v.rect_center;
    o.rect_half = v.rect_half;
    o.params0 = v.params0;
    o.params1 = v.params1;
    o.params2 = v.params2;
    o.params3 = v.params3;
    return o;
}

float sd_round_box(float2 p, float2 half_size, float r)
{
    float rr = min(r, min(half_size.x, half_size.y));
    float2 q = abs(p) - half_size + rr;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - rr;
}

float2 sd_round_box_normal(float2 p, float2 half_size, float r)
{
    // Exact analytical rounded-box SDF gradient (zero corner creases or step banding!)
    float rr = min(r, min(half_size.x, half_size.y));
    float2 s = float2(p.x < 0.0 ? -1.0 : 1.0, p.y < 0.0 ? -1.0 : 1.0);
    float2 q = abs(p) - half_size + rr;
    float2 grad;
    if (q.x > 0.0 || q.y > 0.0)
    {
        float2 w = max(q, 0.0);
        float l = length(w);
        grad = (l > 0.0001) ? (w / l) : float2(0.0, 1.0);
    }
    else
    {
        grad = (q.x > q.y) ? float2(1.0, 0.0) : float2(0.0, 1.0);
    }
    return grad * s;
}

float3 hsv_to_rgb(float3 c)
{
    float4 K = float4(1.0, 2.0 / 3.0, 1.0 / 3.0, 3.0);
    float3 p = abs(frac(c.xxx + K.xyz) * 6.0 - K.www);
    return c.z * lerp(K.xxx, saturate(p - K.xxx), c.y);
}

float3 boost_vibrancy(float3 col, float vibrancy)
{
    float luma = dot(col, float3(0.2126, 0.7152, 0.0722));
    return saturate(lerp(luma.xxx, col, vibrancy));
}

float4 ps_main(PSIn i) : SV_Target
{
    float2 res = max(res_time.xy, float2(1.0, 1.0));
    float mode = i.params0.z;
    float radius = i.params0.x;
    float border_w = i.params0.y;
    float2 p = i.screen_pos - i.rect_center;

    // 0: Solid fill OR analytical anti-aliased line segment (when border_w / thickness > 0.01)
    if (mode < 0.5)
    {
        if (border_w > 0.01)
        {
            float half_w = border_w * 0.5;
            float pad_half = half_w + 1.0;
            float dist = abs(i.uv.y - 0.5) * (pad_half * 2.0) - half_w;
            float aa = smoothstep(0.65, -0.65, dist);
            float a = i.color.a * aa;
            if (a <= 0.002) discard;
            return float4(i.color.rgb, a);
        }
        return i.color;
    }

    // 1: Anti-aliased SDF rounded rectangle with optional border
    if (mode < 1.5)
    {
        float d = sd_round_box(p, i.rect_half, radius);
        float fill_a = saturate(0.5 - d);
        float4 col = float4(i.color.rgb, i.color.a * fill_a);
        if (border_w > 0.01 && i.params1.a > 0.001)
        {
            float inner = saturate(0.5 - (d + border_w));
            float ring = saturate(fill_a - inner);
            float ba = i.params1.a * ring;
            col.rgb = lerp(col.rgb, i.params1.rgb, saturate(ba / max(fill_a, 0.001)));
            col.a = max(col.a, ba);
        }
        if (col.a <= 0.001) discard;
        return col;
    }

    // 2: Crisp 1:1 point-sampled Semibold glyph with optical stem-weight boost
    // (solid, legible strokes on both dark Graphite and light Paper themes!)
    if (mode < 2.5)
    {
        float cov = saturate(font_tex.Sample(point_samp, i.uv).a);
        float luma = dot(i.color.rgb, float3(0.2126, 0.7152, 0.0722));
        if (luma > 0.45)
        {
            // Light text on dark surfaces: macOS/DirectWrite-style fuller stem curve
            cov = pow(saturate(cov * 1.18), 0.62);
        }
        else
        {
            // Dark text on light surfaces: rich crisp ink weight
            cov = pow(saturate(cov * 1.12), 0.72);
        }
        float a = i.color.a * cov;
        if (a <= 0.008) discard;
        return float4(i.color.rgb, a);
    }

    // 3: CLEAN REAL GPU OPTICAL FROSTED LIQUID GLASS
    // Zero plastic double-ring halos, exact analytical normals, velvety dual-pass blur,
    // subtle edge-only refraction + dispersion, crisp 1px specular rim, and dithered anti-banding.
    if (mode < 3.5)
    {
        float opacity = i.params0.w;
        float frost = i.params1.x;
        float refraction_px = i.params1.y;
        float ca_strength = i.params1.z;
        float spec_strength = i.params1.w;
        float fresnel_strength = i.params2.x;
        float vibrancy = i.params2.y;
        float bevel_w = clamp(i.params2.z, 4.0, 14.0);
        float4 tint = i.params3;

        float d = sd_round_box(p, i.rect_half, radius);
        float mask = saturate(0.5 - d);
        if (mask <= 0.001) discard;

        float2 n = sd_round_box_normal(p, i.rect_half, radius);
        float edge_dist = max(-d, 0.0);

        // Smooth cubic optical meniscus localized strictly to the thin outer glass bevel
        float bevel_t = saturate(1.0 - edge_dist / bevel_w);
        float lens_curve = bevel_t * bevel_t * bevel_t;

        float2 screen_uv = i.screen_pos / res;
        float2 refract_offset = -n * (refraction_px * 0.45 * lens_curve) / res;
        float2 uv_center = clamp(screen_uv + refract_offset, 0.002, 0.998);

        // Subtle optical RGB edge dispersion (only right on the curved lip)
        float2 ca_offset = n * (ca_strength * 1.4 * lens_curve) / res;
        float2 uv_r = clamp(uv_center + ca_offset, 0.002, 0.998);
        float2 uv_b = clamp(uv_center - ca_offset, 0.002, 0.998);

        float3 sharp_rgb = float3(
            sharp_tex.Sample(linear_samp, uv_r).r,
            sharp_tex.Sample(linear_samp, uv_center).g,
            sharp_tex.Sample(linear_samp, uv_b).b
        );
        float3 blur_rgb = float3(
            blur_tex.Sample(linear_samp, uv_r).r,
            blur_tex.Sample(linear_samp, uv_center).g,
            blur_tex.Sample(linear_samp, uv_b).b
        );

        // Smooth frosted crystal core with slight clarity peek at the thin curved rim
        float local_frost = saturate(0.18 + frost * 0.82 - 0.28 * lens_curve);
        float3 refracted = lerp(sharp_rgb, blur_rgb, local_frost);

        // Subtle vibrancy boost so real colors behind glass glow softly through the frost
        refracted = boost_vibrancy(refracted, clamp(vibrancy, 1.0, 1.18));

        // Clean volumetric glass tint absorption
        float tint_amt = saturate(tint.a * (0.78 + 0.16 * frost));
        float3 glass_rgb = lerp(refracted, tint.rgb, tint_amt);

        // Gentle satin top-light sheen (NO dark plastic bottom shadow!)
        float y_norm = saturate((p.y / max(i.rect_half.y, 1.0)) * 0.5 + 0.5);
        float satin_top = pow(1.0 - y_norm, 2.2) * 0.032 * spec_strength;
        glass_rgb += float3(1.0, 1.0, 1.0) * satin_top;

        // Subtle soft Fresnel edge catch (very restrained so it looks like real glass, not neon)
        float fresnel = pow(bevel_t, 3.0) * fresnel_strength * 0.075;
        glass_rgb += float3(1.0, 1.0, 1.0) * fresnel;

        // Soft cursor-proximity frosted reflection sheen
        float2 to_cur = i.screen_pos - cursor_dir.xy;
        float cur_glow = exp(-dot(to_cur, to_cur) / (240.0 * 240.0)) * 0.025 * spec_strength;
        glass_rgb += float3(1.0, 1.0, 1.0) * cur_glow;

        // Razor-crisp 1px top-left lit glass hairline border
        float border_mask = saturate(0.5 - d) - saturate(0.5 - (d + 1.0));
        float light_dir_2d = saturate(dot(-n, normalize(float2(0.55, 0.83))) * 0.5 + 0.5);
        float rim_a = i.color.a * border_mask * (0.42 + 0.58 * light_dir_2d);
        glass_rgb = lerp(glass_rgb, lerp(i.color.rgb, float3(1.0, 1.0, 1.0), 0.35 * light_dir_2d), saturate(rim_a));

        // Interleaved gradient noise dither to completely eliminate 8-bit dark-glass banding
        float ign = frac(52.9829189 * frac(dot(i.screen_pos, float2(0.06711056, 0.00583715))));
        glass_rgb += (ign - 0.5) * 0.0065;

        return float4(saturate(glass_rgb), mask * opacity);
    }

    // 4: Ultra-smooth derivative anti-aliased arc / circular ring
    if (mode < 4.5)
    {
        float thickness = i.params0.y;
        float start_a = i.params1.x;
        float sweep_a = i.params1.y;
        float dist = abs(length(p) - radius) - thickness * 0.5;
        float w = max(fwidth(dist), 0.85) * 0.85;
        float aa = smoothstep(w, -w, dist);

        if (sweep_a < 6.26)
        {
            float ang = atan2(p.y, p.x);
            float rel = ang - start_a;
            rel = rel - 6.2831853 * floor(rel / 6.2831853);
            if (rel > sweep_a)
            {
                // Smooth rounded endcaps with matching derivative AA
                float2 p0 = float2(cos(start_a), sin(start_a)) * radius;
                float2 p1 = float2(cos(start_a + sweep_a), sin(start_a + sweep_a)) * radius;
                float cap = min(length(p - p0), length(p - p1)) - thickness * 0.5;
                float cw = max(fwidth(cap), 0.85) * 0.85;
                aa = smoothstep(cw, -cw, cap);
            }
        }
        if (aa <= 0.001) discard;
        float a = i.color.a * aa;
        if (a <= 0.001) discard;
        return float4(i.color.rgb, a);
    }

    // 5: Soft analytical Gaussian drop shadow
    if (mode < 5.5)
    {
        float spread = max(i.params0.w, 1.0);
        float d = sd_round_box(p, i.rect_half, radius);
        float x = max(d, 0.0) / spread;
        float sh = exp(-x * x * 3.8);
        float a = i.color.a * sh;
        if (a <= 0.001) discard;
        return float4(i.color.rgb, a);
    }

    // 6: Horizontal gradient rounded rect
    if (mode < 6.5)
    {
        float d = sd_round_box(p, i.rect_half, radius);
        float fill_a = saturate(0.5 - d);
        float t = saturate((p.x / max(i.rect_half.x, 1.0)) * 0.5 + 0.5);
        float4 g = lerp(i.color, i.params1, t);
        float4 col = float4(g.rgb, g.a * fill_a);
        if (border_w > 0.01 && i.params2.a > 0.001)
        {
            float inner = saturate(0.5 - (d + border_w));
            float ring = saturate(fill_a - inner);
            col.rgb = lerp(col.rgb, i.params2.rgb, saturate(i.params2.a * ring / max(fill_a, 0.001)));
        }
        if (col.a <= 0.001) discard;
        return col;
    }

    // 7: Vertical gradient rounded rect
    if (mode < 7.5)
    {
        float d = sd_round_box(p, i.rect_half, radius);
        float fill_a = saturate(0.5 - d);
        float t = saturate((p.y / max(i.rect_half.y, 1.0)) * 0.5 + 0.5);
        float4 g = lerp(i.color, i.params1, t);
        float4 col = float4(g.rgb, g.a * fill_a);
        if (border_w > 0.01 && i.params2.a > 0.001)
        {
            float inner = saturate(0.5 - (d + border_w));
            float ring = saturate(fill_a - inner);
            col.rgb = lerp(col.rgb, i.params2.rgb, saturate(i.params2.a * ring / max(fill_a, 0.001)));
        }
        if (col.a <= 0.001) discard;
        return col;
    }

    // 8: Ultra-smooth derivative anti-aliased circle
    if (mode < 8.5)
    {
        float d = length(p) - radius;
        float w = max(fwidth(d), 0.85) * 0.85;
        float aa = smoothstep(w, -w, d);
        float a = i.color.a * aa;
        if (a <= 0.001) discard;
        return float4(i.color.rgb, a);
    }

    // 9: HSV Saturation-Value color picker square
    if (mode < 9.5)
    {
        float d = sd_round_box(p, i.rect_half, radius);
        float fill_a = saturate(0.5 - d);
        if (fill_a <= 0.001) discard;
        float s = saturate((p.x / max(i.rect_half.x, 1.0)) * 0.5 + 0.5);
        float v = saturate(1.0 - ((p.y / max(i.rect_half.y, 1.0)) * 0.5 + 0.5));
        float3 rgb = hsv_to_rgb(float3(i.params0.w, s, v));
        return float4(rgb, fill_a);
    }

    // 10: HSV Hue rainbow gradient bar
    if (mode < 10.5)
    {
        float d = sd_round_box(p, i.rect_half, radius);
        float fill_a = saturate(0.5 - d);
        if (fill_a <= 0.001) discard;
        float h = saturate((p.x / max(i.rect_half.x, 1.0)) * 0.5 + 0.5);
        float3 rgb = hsv_to_rgb(float3(h, 1.0, 1.0));
        return float4(rgb, fill_a);
    }

    // 11: Media Atlas (SVG icon / PNG / JPEG / WebP / Live Video frame) with SDF rounding
    if (mode < 11.5)
    {
        float d = sd_round_box(p, i.rect_half, radius);
        float fill_a = saturate(0.5 - d);
        float4 tex = media_tex.Sample(linear_samp, i.uv) * i.color;
        float4 col = float4(tex.rgb, tex.a * fill_a);
        if (border_w > 0.01 && i.params1.a > 0.001)
        {
            float inner = saturate(0.5 - (d + border_w));
            float ring = saturate(fill_a - inner);
            float ba = i.params1.a * ring;
            col.rgb = lerp(col.rgb, i.params1.rgb, saturate(ba / max(fill_a, 0.001)));
            col.a = max(col.a, ba);
        }
        if (col.a <= 0.001) discard;
        return col;
    }

    return i.color;
}
"#;
