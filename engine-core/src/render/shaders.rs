//! Встроенные GLSL ES 3.0 шейдеры (include_str! — без файловой системы в рантайме).
//!
//! Все шейдеры проверяются на лимиты Mali-G57:
//! - mediump по умолчанию
//! - без циклов и динамических ветвлений в хот-пути
//! - ≤6 texture fetch на пиксель в world.frag
//!
//! Список проходов и их разрешений — см. docs/RENDER_PIPELINE.md.

pub const WORLD_VERT: &str = include_str!("../../shaders/world.vert");
pub const WORLD_FRAG: &str = include_str!("../../shaders/world.frag");
pub const LIGHT_FRAG: &str = include_str!("../../shaders/light.frag");
pub const PARTICLES_VERT: &str = include_str!("../../shaders/particles.vert");
pub const PARTICLES_FRAG: &str = include_str!("../../shaders/particles.frag");
pub const BLOOM_DOWN_FRAG: &str = include_str!("../../shaders/bloom_down.frag");
pub const BLOOM_UP_FRAG: &str = include_str!("../../shaders/bloom_up.frag");
pub const UPSCALE_FRAG: &str = include_str!("../../shaders/upscale.frag");
pub const TONEMAP_FRAG: &str = include_str!("../../shaders/tonemap.frag");

/// Все шейдеры с именами для компиляции и логирования ошибок.
pub const ALL: &[(&str, &str)] = &[
    ("world.vert", WORLD_VERT),
    ("world.frag", WORLD_FRAG),
    ("light.frag", LIGHT_FRAG),
    ("particles.vert", PARTICLES_VERT),
    ("particles.frag", PARTICLES_FRAG),
    ("bloom_down.frag", BLOOM_DOWN_FRAG),
    ("bloom_up.frag", BLOOM_UP_FRAG),
    ("upscale.frag", UPSCALE_FRAG),
    ("tonemap.frag", TONEMAP_FRAG),
];
