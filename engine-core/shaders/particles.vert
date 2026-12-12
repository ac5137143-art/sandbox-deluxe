#version 300 es
// Инстансированные частицы: один draw call на все искры/дым/брызги.

layout(location = 0) in vec2 aQuad;    // 0..1 квад
layout(location = 1) in vec4 aInst;    // xy = позиция (px), z = размер (px), w = поворот
layout(location = 2) in vec4 aColor;   // rgba

uniform vec2 uScreen;   // ширина, высота в px

out vec2 vUV;
out vec4 vColor;

void main() {
    vec2 p = (aQuad - 0.5) * aInst.z;
    float s = sin(aInst.w);
    float c = cos(aInst.w);
    p = vec2(p.x * c - p.y * s, p.x * s + p.y * c);

    vec2 px  = aInst.xy + p;
    vec2 ndc = px / uScreen * 2.0 - 1.0;

    gl_Position = vec4(ndc.x, -ndc.y, 0.0, 1.0);
    vUV = aQuad;
    vColor = aColor;
}
