#version 300 es
// Пространственный апскейл с edge-aware уточнением и CAS-подобным шарпом.
//
// Почему так, а не DLSS 4: DLSS 4 использует transformer-модель на Tensor
// Cores + optical flow для Multi Frame Generation — на Mali-G57 MP1 нет ни
// тензорных блоков, ни аппаратного optical flow. Что реально переносится:
//   • рендерить меньше пикселей и восстанавливать их дешевле, чем рисовать нативно
//     (главный вывод DLSS/FSR: качество на флоп важнее нативного разрешения);
//   • ограничивать ореолы шарпа локальным min/max (как в CAS из FSR 1.0);
//   • temporal-накопление — только при статичной камере (иначе гостинг).
//
// Цена: 5 texture fetch на выходной пиксель. Полный проход выполняется
// ПОСЛЕ bloom, на разрешении экрана.

precision mediump float;

in vec2 vUV;
out vec4 fragColor;

uniform sampler2D uSrc;      // мир в пониженном разрешении
uniform vec2 uSrcTexel;      // 1/srcW, 1/srcH
uniform float uSharpness;    // 0.0 .. 1.0

void main() {
    vec2 t = uSrcTexel;

    vec3 c = texture(uSrc, vUV).rgb;
    vec3 l = texture(uSrc, vUV + vec2(-t.x, 0.0)).rgb;
    vec3 r = texture(uSrc, vUV + vec2( t.x, 0.0)).rgb;
    vec3 d = texture(uSrc, vUV + vec2(0.0, -t.y)).rgb;
    vec3 u = texture(uSrc, vUV + vec2(0.0,  t.y)).rgb;

    // локальный диапазон — ограничивает ореолы после шарпа
    vec3 mn = min(min(min(l, r), min(d, u)), c);
    vec3 mx = max(max(max(l, r), max(d, u)), c);

    // контрастно-адаптивный вес: на плоских областях шарп сильнее,
    // на краях — слабее (иначе звенит на границах материалов)
    vec3 amp = clamp(min(mn, vec3(1.0) - mx) / max(mx, vec3(1e-4)), 0.0, 1.0);
    vec3 k   = amp * uSharpness * 0.12;

    vec3 sharp = c + k * (4.0 * c - l - r - d - u);
    sharp = clamp(sharp, mn - 0.02, mx + 0.02);

    fragColor = vec4(sharp, 1.0);
}
