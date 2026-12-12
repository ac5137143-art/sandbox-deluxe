#version 300 es
// Sandbox Deluxe — surface shader мира.
//
// Бюджет Mali-G57 MP1: mediump, без циклов, без зависимых ветвлений,
// 6 texture fetch на пиксель, ~40 ALU. Всё, что дороже — в отдельные
// проходы низкого разрешения (свет, bloom, upscale).

precision mediump float;

in vec2 vUV;
out vec4 fragColor;

uniform sampler2D uId;      // NEAREST: R=matId, G=tempNorm, B=life, A=flags
uniform sampler2D uField;   // LINEAR:  R=density — гладкое поле для нормалей
uniform sampler2D uProps;   // NEAREST 16x1: R=emissive, G=water, B=specPower, A=tileIndex
uniform sampler2D uDetail;  // LINEAR атлас 4x4 detail-тайлов
uniform sampler2D uLight;   // LINEAR карта света 1/4 разрешения (bleed)

uniform vec2  uTexel;       // 1/gridW, 1/gridH
uniform vec4  uView;        // xy = смещение мира в клетках, zw = размер мира в клетках
uniform vec4  uCam;         // x = px на клетку, y = время, z = thermalMode, w = detailScale
uniform vec3  uLightDir;    // нормализованный направленный свет
uniform vec4  uWater;       // x=caustic scale, y=wave amp, z=fresnel, w=foam threshold

void main() {
    vec2 uv = vUV;

    // --- материал и его свойства (2 fetch) ---
    vec4  id    = texture(uId, uv);
    float matId = floor(id.r * 255.0 + 0.5);
    vec4  props = texture(uProps, vec2((matId + 0.5) / 16.0, 0.5));

    // --- нормаль из гладкого поля плотности (2 fetch, LINEAR = без ступенек) ---
    float dC = texture(uField, uv).r;
    float dR = texture(uField, uv + vec2(uTexel.x, 0.0)).r;
    float dU = texture(uField, uv + vec2(0.0, uTexel.y)).r;
    vec2  grad = vec2(dR - dC, dU - dC);
    vec3  n    = normalize(vec3(-grad * 7.0, 1.0));
    float gmag = length(grad);

    // --- мировой UV для detail-текстуры: тайлинг, не растягивается зумом ---
    vec2 worldCell = uView.xy + uv * uView.zw;
    vec2 worldUV   = worldCell * uCam.w;

    float water = props.g;

    // дешёвая «рефракция»: искажаем detail по нормали
    vec2 distort = n.xy * (0.10 + 0.10 * water) * uWater.y;
    vec2 duv     = fract(worldUV + distort);

    // тайл из атласа 4x4
    float tile    = props.a;
    vec2  tileOff = vec2(mod(tile, 4.0), floor(tile / 4.0)) * 0.25;
    vec3  detail  = texture(uDetail, clamp(duv * 0.25 + tileOff, 0.002, 0.248)).rgb;

    // --- освещение ---
    float ndl = max(dot(n, uLightDir), 0.0);
    vec3  lit = detail * (0.30 + 0.70 * ndl);

    // specular (вода, металл, мокрые поверхности)
    vec3  V    = vec3(0.0, 0.0, 1.0);
    vec3  H    = normalize(uLightDir + V);
    float spec = pow(max(dot(n, H), 0.0), max(props.b * 64.0, 4.0));
    lit += spec * (0.25 + 0.75 * water) * vec3(1.0, 0.98, 0.92);

    // --- каустика (процедурная, дешёвая) ---
    vec2  c    = worldCell * uWater.x + vec2(uCam.y * 0.15, -uCam.y * 0.11);
    float caus = max(sin(c.x) * sin(c.y * 1.3 + c.x * 0.7), 0.0) * 0.5 * water;

    // френель на кромках воды
    float fres = pow(1.0 - clamp(n.z, 0.0, 1.0), 3.0) * uWater.z * water;

    // пена на границе вода/воздух
    float foam = smoothstep(uWater.w, uWater.w + 0.15, gmag) * water;

    // эмиссия: ядро огня/лавы остаётся ярким и после bloom
    vec3 emissive = detail * props.r * 1.6;

    // --- свет из low-res карты (bleed от огня/лавы) ---
    vec3 light = texture(uLight, uv).rgb;

    vec3 col = lit
             + caus * vec3(0.35, 0.75, 0.90)
             + fres * vec3(0.70, 0.85, 1.00)
             + foam * vec3(0.85, 0.92, 1.00)
             + emissive
             + light;

    // --- thermal view (без дополнительного прохода) ---
    if (uCam.z > 0.5) {
        float t = clamp(id.g, 0.0, 1.0);
        vec3 tc = vec3(
            smoothstep(0.60, 0.95, t),
            smoothstep(0.55, 0.90, t) * (1.0 - smoothstep(0.90, 1.0, t)),
            smoothstep(0.10, 0.55, t)
        );
        col = mix(vec3(tc.b * 0.15, 0.0, 0.35), tc, clamp(t * 1.4, 0.0, 1.0));
    }

    // линейный выход — tonemap и sRGB отдельным проходом
    fragColor = vec4(col, 1.0);
}
