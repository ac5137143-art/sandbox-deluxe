#version 300 es
// Карта света 1/4 разрешения: эмиссия огня/лавы с широким bleed.
//
// Бюджет: 9 texture fetch на пиксель 1/4-разрешения = 1/16 стоимости
// полноэкранного прохода. Один проход, без ping-pong.
// Урок Unity 2D: light render texture 0.25-0.5x почти без визуальной разницы.

precision mediump float;

in vec2 vUV;
out vec4 fragColor;

uniform sampler2D uId;   // R=matId, G=tempNorm
uniform vec2 uTexel;     // 1/idW, 1/idH
uniform float uRadius;   // радиус bleed в клетках (~8.0)

// Эмиссивность по id материала, без LUT-fetch и без ветвлений.
// Lava=3, Fire=4 (см. Mat в world.rs)
float emissiveOf(float r) {
    float m = floor(r * 255.0 + 0.5);
    return step(2.5, m) * step(m, 4.5);
}

// Цвет источника: лава — оранжевый, огонь — жёлтый
vec3 tintOf(float r) {
    float m = floor(r * 255.0 + 0.5);
    return mix(vec3(1.00, 0.42, 0.10), vec3(1.00, 0.78, 0.30), step(3.5, m));
}

void main() {
    vec2 uv = vUV;
    vec2 o  = uTexel * uRadius;

    vec4 c0 = texture(uId, uv);
    vec4 c1 = texture(uId, uv + vec2( o.x, 0.0));
    vec4 c2 = texture(uId, uv + vec2(-o.x, 0.0));
    vec4 c3 = texture(uId, uv + vec2(0.0,  o.y));
    vec4 c4 = texture(uId, uv + vec2(0.0, -o.y));
    vec4 c5 = texture(uId, uv + vec2( o.x,  o.y));
    vec4 c6 = texture(uId, uv + vec2(-o.x,  o.y));
    vec4 c7 = texture(uId, uv + vec2( o.x, -o.y));
    vec4 c8 = texture(uId, uv + vec2(-o.x, -o.y));

    vec3 sum = tintOf(c0.r) * emissiveOf(c0.r) * 1.00
             + tintOf(c1.r) * emissiveOf(c1.r) * 0.60
             + tintOf(c2.r) * emissiveOf(c2.r) * 0.60
             + tintOf(c3.r) * emissiveOf(c3.r) * 0.60
             + tintOf(c4.r) * emissiveOf(c4.r) * 0.60
             + tintOf(c5.r) * emissiveOf(c5.r) * 0.35
             + tintOf(c6.r) * emissiveOf(c6.r) * 0.35
             + tintOf(c7.r) * emissiveOf(c7.r) * 0.35
             + tintOf(c8.r) * emissiveOf(c8.r) * 0.35;

    // температура источника модулирует яркость
    sum *= (0.6 + 0.8 * clamp(c0.g, 0.0, 1.0));

    fragColor = vec4(sum * 0.55, 1.0);
}
