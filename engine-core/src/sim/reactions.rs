//! Таблица реакций: jump table 16×16 → u16.
//!
//! Нет ветвлений в хот-путь — только LUT lookup.
//! Каждая пара → продукт: (mat_a << 8) | mat_b; 0 = реакции нет.

use crate::world::Mat;

/// Создаёт таблицу реакций 16×16.
pub fn build_reaction_lut() -> [[u16; 16]; 16] {
    let mut lut = [[0u16; 16]; 16];

    let e = Mat::Empty as usize;
    let s = Mat::Sand as usize;
    let w = Mat::Water as usize;
    let l = Mat::Lava as usize;
    let f = Mat::Fire as usize;
    let st = Mat::Steam as usize;
    let sm = Mat::Smoke as usize;
    let a = Mat::Acid as usize;
    let m = Mat::Metal as usize;
    let stone = Mat::Stone as usize;
    let wood = Mat::Wood as usize;
    let ice = Mat::Ice as usize;
    let o = Mat::Oil as usize;

    // helper: A превращается в X, B превращается в Y
    let mut pair = |x: usize, y: usize, ax: u8, by: u8| {
        let v = ((ax as u16) << 8) | (by as u16);
        lut[x][y] = v;
        lut[y][x] = v;
    };

    // Лава + вода → камень + пар
    pair(l, w, Mat::Stone as u8, Mat::Steam as u8);
    // Лава + лёд → вода (лёд тает) + пар
    pair(l, ice, Mat::Water as u8, Mat::Steam as u8);
    // Лава + песок → камень (спекание) + дым
    pair(l, s, Mat::Stone as u8, Mat::Smoke as u8);
    // Лава + дерево → огонь + дым (загорается)
    pair(l, wood, Mat::Fire as u8, Mat::Smoke as u8);

    // Огонь сгорает, оставляя дым/пар
    pair(f, wood, Mat::Smoke as u8, Mat::Fire as u8);
    pair(f, o, Mat::Smoke as u8, Mat::Fire as u8);
    pair(f, ice, Mat::Water as u8, Mat::Steam as u8);
    pair(f, w, Mat::Steam as u8, Mat::Steam as u8);

    // Кислота растворяет: камень, металл, дерево, лёд
    pair(a, stone, Mat::Smoke as u8, Mat::Empty as u8);
    pair(a, m, Mat::Smoke as u8, Mat::Empty as u8);
    pair(a, wood, Mat::Smoke as u8, Mat::Empty as u8);
    pair(a, ice, Mat::Water as u8, Mat::Water as u8);

    // Небольшая страховка: явно пустая реакция с тарой в 0 (без изменений)
    lut[e][e] = 0;

    // (дым и пар не участвуют как реагенты — только как продукты)
    let _ = (st, sm);

    lut
}
