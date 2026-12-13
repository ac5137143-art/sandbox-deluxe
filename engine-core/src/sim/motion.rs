//! Branchless motion: предрасчитанные move_mask + density_lut.
//!
//! Основная логика в world.rs (apply_motion). Здесь — таблицы и правила.

use crate::world::Mat;

/// Директива движения (битовая маска)
pub const DIR_DOWN: u8 = 0b0000_0001;
pub const DIR_DOWN_LEFT: u8 = 0b0000_0010;
pub const DIR_DOWN_RIGHT: u8 = 0b0000_0100;
pub const DIR_LEFT: u8 = 0b0000_1000;
pub const DIR_RIGHT: u8 = 0b0001_0000;
pub const DIR_UP: u8 = 0b0010_0000;

/// Маска направлений: что материал вообще способен делать.
/// Порядок обхода в world.rs: down, down-left, down-right, left, right, up —
/// поэтому биты up-left/up-right здесь не используются.
#[inline(always)]
pub fn get_move_mask(mat: Mat) -> u8 {
    match mat {
        Mat::Empty | Mat::Wall | Mat::Metal | Mat::Stone | Mat::Wood | Mat::Ice => 0,
        Mat::Sand => DIR_DOWN | DIR_DOWN_LEFT | DIR_DOWN_RIGHT,
        Mat::Water => DIR_DOWN | DIR_DOWN_LEFT | DIR_DOWN_RIGHT | DIR_LEFT | DIR_RIGHT,
        Mat::Lava => DIR_DOWN | DIR_LEFT | DIR_RIGHT,
        Mat::Acid => DIR_DOWN | DIR_DOWN_LEFT | DIR_DOWN_RIGHT | DIR_LEFT | DIR_RIGHT,
        Mat::Oil => DIR_DOWN | DIR_DOWN_LEFT | DIR_DOWN_RIGHT | DIR_LEFT | DIR_RIGHT,
        Mat::Fire | Mat::Steam => DIR_UP,
        Mat::Smoke => DIR_UP | DIR_LEFT | DIR_RIGHT,
    }
}

/// Плотность материала (для замены при падении).
#[inline(always)]
pub fn get_density(mat: Mat) -> f32 {
    match mat {
        Mat::Empty => 0.0,
        Mat::Sand => 1.6,
        Mat::Water => 1.0,
        Mat::Lava => 2.7,
        Mat::Fire => 0.1,
        Mat::Steam => 0.3,
        Mat::Smoke => 0.2,
        Mat::Acid => 1.1,
        Mat::Metal => 7.8,
        Mat::Stone => 2.5,
        Mat::Wood => 0.7,
        Mat::Ice => 0.9,
        Mat::Oil => 0.8,
        Mat::Wall => 100.0,
    }
}

/// Может ли материал `a` занять клетку с материалом `b`.
///
/// Правила (те же, что в шейдере EngineBridge.cpp):
/// - статичные материалы не вытесняются (включая дерево и лёд — это твёрдые тела);
/// - в пустоту — всегда;
/// - иначе вытесняет только более плотный.
#[inline(always)]
pub fn can_replace(a: Mat, b: Mat) -> bool {
    if a.is_static() || b.is_static() {
        return false;
    }
    if b == Mat::Empty {
        return true;
    }
    get_density(a) > get_density(b)
}
