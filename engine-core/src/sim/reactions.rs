//! Таблица реакций: jump table 16×16 → u16.
//!
//! Нет ветвлений в хот-путь — только LUT lookup.
//! Каждая пара (материала) → продукт (2 байта: high=mat_a, low=mat_b).

use crate::world::Mat;

/// Создаёт таблицу реакций 16×16.
/// Возвращает [[u16; 16]; 16], где [a][b] = (mat_a << 8) | mat_b.
pub fn build_reaction_lut() -> [[u16; 16]; 16] {
    let mut lut = [[0u16; 16]; 16];

    let l = Mat::Lava as usize;
    let w = Mat::Water as usize;
    let i = Mat::Ice as usize;
    let ac = Mat::Acid as usize;
    let st = Mat::Stone as usize;
    let me = Mat::Metal as usize;
    let f = Mat::Fire as usize;
    let wd = Mat::Wood as usize;
    let o = Mat::Oil as usize;

    // Lava + Water → Stone + Steam
    lut[l][w] = ((Mat::Stone as u16) << 8) | (Mat::Steam as u16);
    lut[w][l] = lut[l][w]; // симметрично

    // Lava + Ice → Water
    lut[l][i] = (Mat::Water as u16) << 8;
    lut[i][l] = lut[l][i];

    // Acid + Stone → Smoke (растворяется)
    lut[ac][st] = (Mat::Smoke as u16) << 8;
    lut[st][ac] = lut[ac][st];

    // Acid + Metal → Smoke (растворяется)
    lut[ac][me] = (Mat::Smoke as u16) << 8;
    lut[me][ac] = lut[ac][me];

    // Fire + Wood → Fire + Smoke
    lut[f][wd] = ((Mat::Fire as u16) << 8) | (Mat::Smoke as u16);
    lut[wd][f] = lut[f][wd];

    // Fire + Oil → Fire + Smoke
    lut[f][o] = ((Mat::Fire as u16) << 8) | (Mat::Smoke as u16);
    lut[o][f] = lut[f][o];

    // Fire + Ice → Water
    lut[f][i] = (Mat::Water as u16) << 8;
    lut[i][f] = lut[f][i];

    // Fire + Water → Steam
    lut[f][w] = (Mat::Steam as u16) << 8;
    lut[w][f] = lut[f][w];

    lut
}
