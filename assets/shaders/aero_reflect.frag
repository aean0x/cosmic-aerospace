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
uniform vec2 screen_res;
uniform vec2 window_pos;
uniform vec2 window_phys_size;
uniform float translate;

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

    float middle_line = window_pos.x + window_phys_size.x * 0.5;
    float middle_screen = screen_res.x * 0.5;
    float dx = translate * (middle_screen - middle_line) * 0.13;

    float u = fract((gl_FragCoord.x + dx) / max(screen_res.x, 1.0));
    float v = fract(1.0 - (gl_FragCoord.y / max(screen_res.y, 1.0)));

    vec4 refl = clamp(texture2D(tex, vec2(u, v)) * alpha, 0.0, 1.0) * mask;

    #if defined(DEBUG_FLAGS)
    if (tint == 1.0) {
        refl = vec4(0.0, 0.2, 0.0, 0.2) + refl * 0.8;
    }
    #endif

    gl_FragColor = refl;
}
