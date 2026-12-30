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

// AeroThemePlasma smodglow nine-slice parameters (shader_core.frag):
// borderleft = MINMAXGLOW_SML / CLOSEGLOW_SML = 9, bordertop = MINMAXGLOW_SMT / CLOSEGLOW_SMT = 8.
uniform float bordertop;
uniform float borderleft;
uniform vec2 targetrect;
uniform vec2 texturerect;

float map_range(float value, float originalMin, float originalMax, float newMin, float newMax) {
    return (value - originalMin) / (originalMax - originalMin) * (newMax - newMin) + newMin;
}

float process_axis(float coord, float textureBorder, float windowBorder, float texSize) {
    float halfTexel = 0.5 / max(texSize, 1.0);
    if (coord < windowBorder)
        return map_range(coord, 0.0, windowBorder, 0.0, max(textureBorder - halfTexel, 0.0));
    else if (coord < 1.0 - windowBorder)
        return map_range(coord, windowBorder, 1.0 - windowBorder, textureBorder + halfTexel, 1.0 - textureBorder - halfTexel);
    else
        return map_range(coord, 1.0 - windowBorder, 1.0, min(1.0 - textureBorder + halfTexel, 1.0), 1.0);
}

void main() {
    // Borders normalized for the scaled target and for the original texture.
    // bordertop/borderleft are passed in physical target pixels, while u_borders uses
    // the texture nine-slice margins (9, 8) in texels.
    vec2 u_dimensions = vec2(borderleft / targetrect.x, bordertop / targetrect.y);
    vec2 u_borders = vec2(9.0 / texturerect.x, 8.0 / texturerect.y);
    vec2 newUV = vec2(
        process_axis(v_coords.x, u_borders.x, u_dimensions.x, texturerect.x),
        process_axis(v_coords.y, u_borders.y, u_dimensions.y, texturerect.y)
    );
    // Premultiplied texture * opacity (hover_progress * window alpha), as in smodglow.
    // smodglow's colorMatrix(brightness, saturation) is identity at the default
    // brightness = 1.0 / saturation = 1.0, so it is omitted.
    gl_FragColor = texture2D(tex, newUV) * alpha;
}
