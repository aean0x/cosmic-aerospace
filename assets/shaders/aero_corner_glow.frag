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
uniform vec2 glow_scale;
uniform vec4 strip_to_win;

// Keep the Win7 corner bloom subtle so it blends with the glass instead of
// reading as a bright patch on dark browser titlebars.
const float AERO_CORNER_GLOW_INTENSITY = 0.62;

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

    vec2 win_px = coords_geo.xy * geo_size + strip_to_win.xy;
    float edge_x = min(win_px.x, max(strip_to_win.z - win_px.x, 0.0));
    vec2 t_uv = vec2(
        edge_x / max(glow_scale.x, 1.0),
        win_px.y / max(glow_scale.y, 1.0)
    );
    if (t_uv.x < 0.0 || t_uv.y < 0.0 || t_uv.x > 1.0 || t_uv.y > 1.0) {
        discard;
    }

    vec4 glow = texture2D(tex, t_uv) * (alpha * mask * AERO_CORNER_GLOW_INTENSITY);

    #if defined(DEBUG_FLAGS)
    if (tint == 1.0) {
        glow = vec4(0.0, 0.2, 0.0, 0.2) + glow * 0.8;
    }
    #endif

    gl_FragColor = glow;
}
