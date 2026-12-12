#version 300 es
// Мягкие частицы: premultiplied alpha, без текстурного fetch —
// сглаженный круг считается аналитически (дешевле, чем выборка атласа).

precision mediump float;

in vec2 vUV;
in vec4 vColor;
out vec4 fragColor;

uniform float uSoftness;   // 0.0 = жёсткий край, 1.0 = очень мягкий

void main() {
    vec2  d  = vUV - 0.5;
    float r2 = dot(d, d) * 4.0;                  // 0 в центре, 1 на кромке
    float a  = 1.0 - smoothstep(1.0 - 0.35 * uSoftness, 1.0, r2);
    a *= a;                                      // чуть плотнее ядро

    // premultiplied: смешивание GL_ONE, GL_ONE_MINUS_SRC_ALPHA
    fragColor = vec4(vColor.rgb * a * vColor.a, a * vColor.a);
}
