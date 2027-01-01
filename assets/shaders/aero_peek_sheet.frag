// Compiled via Smithay compile_custom_pixel_shader, which prepends #version 100.
precision highp float;
uniform float alpha;
uniform float opacity;
#if defined(DEBUG_FLAGS)
uniform float tint;
#endif
uniform vec2 size;
varying vec2 v_coords;

uniform vec3 glass_color;
uniform vec3 bevel_color;
uniform vec3 outer_color;
uniform vec4 radius;
uniform float scale;

float sd_rounded_box(vec2 p, vec2 b, vec4 r) {
    // r = (tl, tr, br, bl) in top-left-origin coordinates (y down)
    float corner_r;
    if (p.x > 0.0) {
        corner_r = (p.y > 0.0) ? r.z : r.y;
    } else {
        corner_r = (p.y > 0.0) ? r.w : r.x;
    }
    vec2 q = abs(p) - b + vec2(corner_r);
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - corner_r;
}

void main() {
    vec2 px = v_coords * size;
    vec2 half_size = size * 0.5;
    float max_r = min(half_size.x, half_size.y);
    vec4 rad = min(radius, vec4(max_r));

    float d = sd_rounded_box(px - half_size, half_size, rad);
    float aa = 0.5 / max(scale, 1.0);

    float inside = 1.0 - smoothstep(-aa, aa, d);
    if (inside <= 0.001) {
        gl_FragColor = vec4(0.0);
        return;
    }

    float inset = -d;

    // 1. Crisp 1px dark outer glass edge hairline
    float outer_ring = 1.0 - smoothstep(1.0 - aa, 1.0 + aa, inset);
    // 2. Crisp 1px luminous white / ice-blue inner specular bevel
    float inner_bevel = smoothstep(1.0 - aa, 1.0 + aa, inset)
                      * (1.0 - smoothstep(2.1 - aa, 2.1 + aa, inset));
    // 3. Soft 3px inner rim glint right inside the bevel
    float rim_glow = smoothstep(2.0 - aa, 2.0 + aa, inset)
                   * (1.0 - smoothstep(2.0, 5.5, inset));

    float top_left_bias = clamp(1.0 - (v_coords.x * 0.22 + v_coords.y * 0.30), 0.62, 1.0);

    // 4. Win7-style diagonal glass shimmer streaks across the transparent sheet
    float diag = v_coords.x * 0.78 + v_coords.y * 0.52;
    float d1 = (diag - 0.34) / 0.11;
    float d2 = (diag - 0.50) / 0.032;
    float d3 = (diag - 0.76) / 0.085;
    float band1 = exp(-(d1 * d1)) * 0.20;
    float band2 = exp(-(d2 * d2)) * 0.24;
    float band3 = exp(-(d3 * d3)) * 0.11;
    float light_falloff = mix(1.0, 0.42, clamp(v_coords.x * 0.45 + v_coords.y * 0.55, 0.0, 1.0));
    float shimmer = (band1 + band2 + band3) * light_falloff;

    float interior_mask = smoothstep(2.0 - aa, 2.0 + aa, inset);
    float glass_a = (shimmer + rim_glow * 0.12) * interior_mask;
    vec3 shimmer_rgb = mix(glass_color, vec3(0.96, 0.99, 1.0), 0.78);

    // Composite layers in premultiplied alpha
    vec3 rgb = shimmer_rgb * glass_a;
    float out_a = glass_a;

    float bevel_a = inner_bevel * 0.88 * top_left_bias;
    rgb = rgb * (1.0 - bevel_a) + bevel_color * bevel_a;
    out_a = bevel_a + out_a * (1.0 - bevel_a);

    float outer_a = outer_ring * 0.52;
    rgb = rgb * (1.0 - outer_a) + outer_color * outer_a;
    out_a = outer_a + out_a * (1.0 - outer_a);

    float final_a = clamp(out_a * alpha * opacity * inside, 0.0, 1.0);
    vec3 final_rgb = rgb * alpha * opacity * inside;

    #if defined(DEBUG_FLAGS)
    if (tint == 1.0)
        final_rgb = vec3(0.0, 0.3, 0.0) * 0.2 + final_rgb * 0.8;
    #endif

    gl_FragColor = vec4(final_rgb, final_a);
}
