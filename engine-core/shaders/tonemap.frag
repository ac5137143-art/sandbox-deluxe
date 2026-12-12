#version 300 es
// Финальный проход: bloom composite → ACES tonemap → sRGB → виньетка.
// Один проход, 3 texture fetch.

precision mediump float;

in vec2 vUV;
out vec4 fragColor;

uniform sampler2D uColor;   // мир + частицы (в render scale)
uniform sampler2D uBloom;   // bloom (низкое разрешение, LINEAR)
uniform float uExposure;
uniform float uVignette;

// ACES filmic approximation (Narkowicz)
vec3 aces(vec3 x) {
    const float a = 2.51;
    const float b = 0.03;
    const float c = 2.43;
    const float d = 0.59;
    const float e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), 0.0, 1.0);
}

void main() {
    vec3 col = texture(uColor, vUV).rgb;
    vec3 bl  = texture(uBloom, vUV).rgb;

    col = (col + bl * 0.65) * uExposure;
    col = aces(col);

    // виньетка — считается из UV, без доп. текстуры
    vec2  q = vUV - 0.5;
    col *= 1.0 - dot(q, q) * uVignette;

    // sRGB encode
    col = pow(max(col, vec3(0.0)), vec3(1.0 / 2.2));

    fragColor = vec4(col, 1.0);
}
