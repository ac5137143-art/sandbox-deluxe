#version 300 es
// Bloom upsample: tent-фильтр + аддитивное смешивание с предыдущим уровнем.
// Смешивание: GL_ONE, GL_ONE (аддитивно) — без ping-pong на Mali.

precision mediump float;

in vec2 vUV;
out vec4 fragColor;

uniform sampler2D uSrc;    // меньший уровень (blurred)
uniform vec2 uTexel;       // 1/srcW, 1/srcH
uniform float uIntensity;

void main() {
    vec2 t = uTexel;

    // tent 3x3
    vec3 c = texture(uSrc, vUV).rgb * 4.0;
    c += texture(uSrc, vUV + vec2(-t.x, 0.0)).rgb * 2.0;
    c += texture(uSrc, vUV + vec2( t.x, 0.0)).rgb * 2.0;
    c += texture(uSrc, vUV + vec2(0.0, -t.y)).rgb * 2.0;
    c += texture(uSrc, vUV + vec2(0.0,  t.y)).rgb * 2.0;
    c += texture(uSrc, vUV + vec2(-t.x, -t.y)).rgb;
    c += texture(uSrc, vUV + vec2( t.x, -t.y)).rgb;
    c += texture(uSrc, vUV + vec2(-t.x,  t.y)).rgb;
    c += texture(uSrc, vUV + vec2( t.x,  t.y)).rgb;
    c *= 1.0 / 16.0;

    fragColor = vec4(c * uIntensity, 1.0);
}
