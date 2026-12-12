#version 300 es
// Bloom downsample: 4-tap box (дешёвый, без Karis average).
// Half-res звенья 1/4 → 1/8 → 1/16 экрана.

precision mediump float;

in vec2 vUV;
out vec4 fragColor;

uniform sampler2D uSrc;
uniform vec2 uTexel;      // 1/srcW, 1/srcH
uniform float uThreshold; // отсечение тусклых областей

void main() {
    vec2 t = uTexel;
    vec3 a = texture(uSrc, vUV + vec2(-t.x, -t.y)).rgb;
    vec3 b = texture(uSrc, vUV + vec2( t.x, -t.y)).rgb;
    vec3 c = texture(uSrc, vUV + vec2(-t.x,  t.y)).rgb;
    vec3 d = texture(uSrc, vUV + vec2( t.x,  t.y)).rgb;

    vec3 col = (a + b + c + d) * 0.25;

    // soft knee: подсвечиваем только яркое (огонь, лава, металл)
    float l = max(max(col.r, col.g), col.b);
    float w = smoothstep(uThreshold, uThreshold + 0.35, l);

    fragColor = vec4(col * w, 1.0);
}
