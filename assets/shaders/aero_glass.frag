#version 100

//_DEFINES_

#if defined(EXTERNAL)
#extension GL_OES_EGL_image_external : require
#endif

precision highp float;
#if defined(EXTERNAL)
uniform samplerExternalOES tex;
#else
uniform sampler2D tex;
#endif

uniform float alpha;
varying vec2 v_coords;

#if defined(DEBUG_FLAGS)
uniform float tint;
#endif

uniform vec2 geo_size;
uniform vec4 corner_radius;
uniform mat3 input_to_geo;
uniform float noise;

uniform vec4 aero_color;
uniform vec4 aero_balances;
uniform float browser_tab_frost_height;
uniform vec4 strip_to_win;
uniform float browser_tab_halo_peak;
uniform float glass_gradient;
uniform vec4 glass_grad_top;
uniform vec4 glass_grad_mid;
uniform vec4 glass_grad_bot;
uniform vec4 panel_vignette;

float rounding_alpha(vec2 coords, vec2 size) {
    vec2 center;
    float radius;

    if (coords.x < corner_radius.x && coords.y < corner_radius.x) {
        radius = corner_radius.x;
        center = vec2(radius, radius);
    } else if (size.x - corner_radius.y < coords.x && coords.y < corner_radius.y) {
        radius = corner_radius.y;
        center = vec2(size.x - radius, radius);
    } else if (size.x - corner_radius.z < coords.x && size.y - corner_radius.z < coords.y) {
        radius = corner_radius.z;
        center = vec2(size.x - radius, size.y - radius);
    } else if (coords.x < corner_radius.w && size.y - corner_radius.w < coords.y) {
        radius = corner_radius.w;
        center = vec2(radius, size.y - radius);
    } else {
        return 1.0;
    }

    float dist = distance(coords, center);
    float half_px = 0.5;
    return 1.0 - smoothstep(radius - half_px, radius + half_px, dist);
}

float hash(vec2 p) {
    vec3 p3 = fract(vec3(p.xyx) * 727.727);
    p3 += dot(p3, p3.xyz + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

void main() {
    if (alpha <= 0.0) {
        discard;
    }

    vec3 coords_geo = input_to_geo * vec3(v_coords, 1.0);
    if (coords_geo.x < 0.0 || 1.0 < coords_geo.x || coords_geo.y < 0.0 || 1.0 < coords_geo.y) {
        discard;
    }

    float mask = rounding_alpha(coords_geo.xy * geo_size, geo_size);
    if (mask <= 0.0) {
        discard;
    }

    vec4 blurred = texture2D(tex, v_coords);
    #if defined(NO_ALPHA)
    blurred = vec4(blurred.rgb, 1.0);
    #endif
    vec3 sum_rgb = blurred.rgb;
    vec3 tint_rgb = aero_color.rgb;
    vec3 out_rgb;

    if (aero_balances.w > 1.5) {
        vec3 base_gray = vec3(0.8745098, 0.8745098, 0.8745098);
        out_rgb = tint_rgb * aero_color.a + base_gray * (1.0 - aero_color.a);
    } else if (aero_balances.w > 0.5) {
        float b = aero_balances.x;
        out_rgb = tint_rgb * b + sum_rgb * (1.0 - b);
    } else {
        float coverage = clamp(blurred.a, 0.0, 1.0);
        float luma = dot(sum_rgb, vec3(0.2126, 0.7152, 0.0722));
        float color_balance = aero_balances.x;
        float afterglow_balance = aero_balances.y;
        float blur_balance = aero_balances.z;
        vec3 fallback_rgb = tint_rgb * max(1.0 - blur_balance, 0.1);
        out_rgb = blur_balance * sum_rgb
            + luma * (tint_rgb * afterglow_balance)
            + coverage * (tint_rgb * color_balance)
            + (1.0 - coverage) * fallback_rgb;

    }

    // Shared Aero glass accent gradient. The Superbar maps it over its own height.
    // Window frames map the same curve over the Superbar height (40 logical px) from
    // the top of the frame, then hold the bottom stop, so titlebars match the taskbar
    // instead of sampling only the light top stop of a tall window.
    if (glass_gradient > 0.5) {
        float grad_h = glass_gradient > 1.5 ? 40.0 : max(strip_to_win.w, 1.0);
        float t = clamp((coords_geo.y * geo_size.y + strip_to_win.y) / grad_h, 0.0, 1.0);
        vec4 g = t < 0.12
            ? mix(glass_grad_top, glass_grad_mid, t / 0.12)
            : mix(glass_grad_mid, glass_grad_bot, (t - 0.12) / 0.88);
        out_rgb = mix(out_rgb, g.rgb, clamp(g.a, 0.0, 1.0));
    }

    // Right-edge Superbar tray vignette, derived from resolved AeroGlassConfig hue/saturation.
    if (panel_vignette.a > 0.5) {
        float pw = max(geo_size.x, 1.0);
        float vig_start = clamp((pw - 230.0) / pw, 0.0, 0.95);
        float vig_ramp = clamp((pw - 170.0) / pw, vig_start + 0.01, 0.98);
        float u = coords_geo.x;
        float vig_a = 0.0;
        if (u >= vig_ramp) {
            float vt = clamp((u - vig_ramp) / max(1.0 - vig_ramp, 1e-4), 0.0, 1.0);
            vig_a = mix(0.18, 0.22, vt);
        } else if (u > vig_start) {
            float vt = clamp((u - vig_start) / max(vig_ramp - vig_start, 1e-4), 0.0, 1.0);
            vig_a = 0.18 * vt;
        }
        out_rgb = mix(out_rgb, panel_vignette.rgb, vig_a);
    }

    // Feathered white Gaussian readability halo behind the CSD browser tab-label band
    // (Brave & Firefox), applied after the glass accent gradient so dark tab labels stay
    // legible over any wallpaper. Fades smoothly to zero BEFORE reaching the 8 px left/right
    // glass border and top/bottom rims so it never cuts off harshly at the border transition.
    if (browser_tab_frost_height > 0.0 && browser_tab_halo_peak > 0.0) {
        float top_h = max(browser_tab_frost_height, 1.0);
        float halo_y = coords_geo.y * geo_size.y + strip_to_win.y;
        float halo_x = coords_geo.x * geo_size.x + strip_to_win.x;
        float halo_w = max(strip_to_win.z, 1.0);
        float dy = (halo_y - top_h * 0.50) / max(top_h * 0.26, 3.0);
        float g = exp(-0.5 * dy * dy);
        float edge_y = smoothstep(2.0, top_h * 0.28, halo_y)
            * (1.0 - smoothstep(top_h * 0.72, top_h * 0.96, halo_y));
        float edge_x = smoothstep(8.0, 44.0, halo_x)
            * smoothstep(8.0, 56.0, halo_w - halo_x);
        float halo = clamp(browser_tab_halo_peak * g * edge_y * edge_x, 0.0, 1.0);
        out_rgb = mix(out_rgb, vec3(1.0), halo);
    }

    if (noise > 0.0) {
        float noise_hash = hash(v_coords);
        float noise_amount = mod(noise_hash, 1.0) - 0.5;
        out_rgb += noise_amount * noise;
    }

    float final_a = mask * alpha;
    vec4 color = vec4(clamp(out_rgb, 0.0, 1.0) * final_a, final_a);

    #if defined(DEBUG_FLAGS)
    if (tint == 1.0) {
        color = vec4(0.0, 0.2, 0.0, 0.2) + color * 0.8;
    }
    #endif

    gl_FragColor = color;
}
