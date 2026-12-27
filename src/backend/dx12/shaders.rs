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
    float3 acc = src_tex.Sample(linear_samp, i.uv).rgb * 0.1964825;

    float offsets[3] = { 1.4117647, 3.2941176, 5.1764706 };
    float weights[3] = { 0.2969069, 0.0944704, 0.0103814 };

    [unroll]
    for (int k = 0; k < 3; ++k)
    {
        float2 off = texel * offsets[k] * 1.45;
        acc += src_tex.Sample(linear_samp, i.uv + off).rgb * weights[k];
        acc += src_tex.Sample(linear_samp, i.uv - off).rgb * weights[k];
    }
    return float4(acc, 1.0);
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
    float e = 1.0;
    float dx = sd_round_box(p + float2(e, 0.0), half_size, r) - sd_round_box(p - float2(e, 0.0), half_size, r);
    float dy = sd_round_box(p + float2(0.0, e), half_size, r) - sd_round_box(p - float2(0.0, e), half_size, r);
    float2 n = float2(dx, dy);
    float len = length(n);
    return (len > 0.0001) ? (n / len) : float2(0.0, -1.0);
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

    // 0: Solid / AA line strip / area chart
    if (mode < 0.5)
    {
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

    // 3: REAL OPTICAL LIQUID GLASS!
    if (mode < 3.5)
    {
        float opacity = i.params0.w;
        float frost = i.params1.x;
        float refraction_px = i.params1.y;
        float ca_strength = i.params1.z;
        float spec_strength = i.params1.w;
        float fresnel_strength = i.params2.x;
        float vibrancy = i.params2.y;
        float bevel_w = max(i.params2.z, 4.0);
        float4 tint = i.params3;

        float d = sd_round_box(p, i.rect_half, radius);
        float mask = saturate(0.5 - d);
        if (mask <= 0.001) discard;

        // Analytic outward surface normal of rounded glass slab
        float2 n = sd_round_box_normal(p, i.rect_half, radius);

        // Curved optical meniscus height profile near the glass rim
        float edge_dist = max(-d, 0.0);
        float bevel_t = saturate(1.0 - edge_dist / bevel_w);
        // Smooth dome lens slope (steepest right near the outer lip, flat inside)
        float lens_curve = pow(bevel_t, 2.15);
        float meniscus_slope = sin(bevel_t * 1.5707963) * bevel_t;

        float2 screen_uv = i.screen_pos / res;
        // Snell-inspired UV refraction bending background along the curved bevel!
        float2 refract_offset = -n * (refraction_px * lens_curve) / res;
        float2 uv_center = clamp(screen_uv + refract_offset, 0.002, 0.998);

        // Spectral chromatic aberration (RGB prism dispersion along the curved rim!)
        float2 ca_offset = n * (ca_strength * 2.2 * lens_curve) / res;
        float2 uv_r = clamp(uv_center + ca_offset, 0.002, 0.998);
        float2 uv_b = clamp(uv_center - ca_offset, 0.002, 0.998);

        // Sample BOTH sharp refracted scene AND velvety dual-blurred frosted scene
        float3 sharp_rgb;
        sharp_rgb.r = sharp_tex.Sample(linear_samp, uv_r).r;
        sharp_rgb.g = sharp_tex.Sample(linear_samp, uv_center).g;
        sharp_rgb.b = sharp_tex.Sample(linear_samp, uv_b).b;

        float3 blur_rgb;
        blur_rgb.r = blur_tex.Sample(linear_samp, uv_r).r;
        blur_rgb.g = blur_tex.Sample(linear_samp, uv_center).g;
        blur_rgb.b = blur_tex.Sample(linear_samp, uv_b).b;

        // Real Liquid Glass stays crystal-refractant on the curved bevel and frosted inside!
        float local_frost = saturate(frost * (1.0 - 0.52 * pow(bevel_t, 1.8)));
        float3 refracted = lerp(sharp_rgb, blur_rgb, local_frost);

        // Vibrancy / saturation boost so backdrop colors glow richly behind glass
        refracted = boost_vibrancy(refracted, vibrancy);

        // Subtle volumetric tint absorption
        float3 glass_rgb = lerp(refracted, tint.rgb, tint.a);

        // Subtle internal top-to-bottom ambient thickness shading
        float y_norm = saturate((p.y / max(i.rect_half.y, 1.0)) * 0.5 + 0.5);
        glass_rgb += float3(1.0, 1.0, 1.0) * (1.0 - y_norm) * 0.055;
        glass_rgb -= float3(0.02, 0.025, 0.04) * y_norm * 0.35;

        // 3D tilted surface normal for specular & Fresnel reflections
        float3 n3 = normalize(float3(n.x * meniscus_slope * 1.65, n.y * meniscus_slope * 1.65, 1.0));
        float3 view_dir = float3(0.0, 0.0, 1.0);
        float ndotv = saturate(dot(n3, view_dir));
        float fresnel = pow(1.0 - ndotv, 2.4) * fresnel_strength;

        // Primary directional skylight specular glint
        float3 light_dir = normalize(float3(-0.55, -0.78, 0.55));
        float3 half_vec = normalize(light_dir + view_dir);
        float spec = pow(saturate(dot(n3, half_vec)), 22.0) * spec_strength;

        // Opposite cool rim bounce light (gives liquid thickness!)
        float3 bounce_dir = normalize(float3(0.55, 0.72, 0.42));
        float bounce = pow(saturate(dot(n3, bounce_dir)), 14.0) * spec_strength * 0.38;

        // Interactive cursor-reactive specular sheen across the glass surface!
        float2 to_cursor = i.screen_pos - cursor_dir.xy;
        float cur_dist = length(to_cursor);
        float cur_glow = exp(-(cur_dist * cur_dist) / (210.0 * 210.0)) * (0.14 + 0.22 * bevel_t);

        // Neutral optical Fresnel & specular glint (no rainbow/iridescent slop)
        glass_rgb += float3(1.0, 1.0, 1.0) * (fresnel * 0.14 + spec * 0.42 + bounce * 0.18 + cur_glow * 0.35 * spec_strength);

        // Crisp hairline specular border (brighter top-left, subtle bottom-right)
        float border_mask = saturate(0.5 - d) - saturate(0.5 - (d + max(border_w, 1.0)));
        float top_left = saturate(dot(-n, normalize(float2(0.65, 0.76))) * 0.5 + 0.55);
        float rim_a = i.color.a * border_mask * (0.48 + 0.72 * top_left);
        glass_rgb = lerp(glass_rgb, i.color.rgb * (0.9 + 0.4 * top_left), saturate(rim_a));

        // Ultra-subtle inner bright lip highlight
        float inner_lip = exp(-pow((edge_dist - 1.5) / 2.2, 2.0)) * 0.16 * top_left;
        glass_rgb += float3(1.0, 1.0, 1.0) * inner_lip;

        return float4(saturate(glass_rgb), mask * opacity);
    }

    // 4: Anti-aliased arc / circular ring
    if (mode < 4.5)
    {
        float thickness = i.params0.y;
        float start_a = i.params1.x;
        float sweep_a = i.params1.y;
        float dist = abs(length(p) - radius) - thickness * 0.5;
        float aa = saturate(0.5 - dist);
        if (aa <= 0.001) discard;

        if (sweep_a < 6.26)
        {
            float ang = atan2(p.y, p.x);
            float rel = ang - start_a;
            rel = rel - 6.2831853 * floor(rel / 6.2831853);
            if (rel > sweep_a)
            {
                // Smooth rounded endcaps
                float2 p0 = float2(cos(start_a), sin(start_a)) * radius;
                float2 p1 = float2(cos(start_a + sweep_a), sin(start_a + sweep_a)) * radius;
                float cap = min(length(p - p0), length(p - p1)) - thickness * 0.5;
                aa = saturate(0.5 - cap);
            }
        }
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

    // 8: Anti-aliased circle
    if (mode < 8.5)
    {
        float d = length(p) - radius;
        float aa = saturate(0.5 - d);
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
