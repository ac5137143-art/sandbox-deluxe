//! Host-тесты симуляции: детерминированные сцены.
//!
//! Проверяют основную механику без GPU и без Android.

use engine_core::world::{Mat, World};

#[test]
fn sand_falls_down_one_cell_per_tick() {
    let mut w = World::new(10, 10);
    w.set_cell(5, 0, Mat::Sand);

    w.step();

    assert_eq!(w.get_cell(5, 0), Mat::Empty, "клетка сверху должна освободиться");
    assert_eq!(w.get_cell(5, 1), Mat::Sand, "песок падает вниз");
}

#[test]
fn sand_keeps_falling_until_bottom() {
    let mut w = World::new(4, 4);
    w.set_cell(1, 0, Mat::Sand);

    for _ in 0..3 {
        w.step();
    }

    assert_eq!(w.get_cell(1, 3), Mat::Sand, "песок должен дойти до дна");
}

#[test]
fn wall_does_not_move() {
    let mut w = World::new(8, 8);
    w.set_cell(3, 0, Mat::Wall);
    for _ in 0..5 {
        w.step();
    }
    assert_eq!(w.get_cell(3, 0), Mat::Wall);
}

#[test]
fn lava_plus_water_becomes_stone_and_steam() {
    let mut w = World::new(8, 8);
    w.set_cell(2, 3, Mat::Lava);
    w.set_cell(2, 2, Mat::Water);

    w.step();

    let mut stone = 0;
    let mut lava = 0;
    let mut steam = 0;
    for y in 0..8 {
        for x in 0..8 {
            match w.get_cell(x, y) {
                Mat::Stone => stone += 1,
                Mat::Lava => lava += 1,
                Mat::Steam => steam += 1,
                _ => {}
            }
        }
    }

    assert_eq!(stone, 1, "лава + вода должны дать камень");
    assert_eq!(lava, 0, "лава расходуется в реакции");
    assert_eq!(steam, 1, "побочный продукт — пар");
}

#[test]
fn steam_rises_and_disappears() {
    let mut w = World::new(6, 12);
    w.set_cell(3, 10, Mat::Steam);

    w.step();
    assert_eq!(w.get_cell(3, 9), Mat::Steam, "пар поднимается вверх");

    // life=120 тиков; после 130 шагов пара быть не должно
    for _ in 0..130 {
        w.step();
    }
    let mut steam = 0;
    for y in 0..12 {
        for x in 0..6 {
            if w.get_cell(x, y) == Mat::Steam {
                steam += 1;
            }
        }
    }
    assert_eq!(steam, 0, "пар должен рассеяться по life-таймеру");
}

#[test]
fn grid_size_is_not_hardcoded_to_10k() {
    // Разные размеры сетки — без жёсткого лимита 100×100
    for (width, height) in [(320, 180), (480, 270), (640, 360)] {
        let w = World::new(width, height);
        assert_eq!(w.width, width);
        assert_eq!(w.height, height);
        assert_eq!(w.mat.len(), width * height);
    }
}

#[test]
fn input_can_be_pushed_and_applied() {
    // Команда ввода через SPSC ring buffer → клетка появляется после step()
    engine_core::ring::push_input(3.0, 4.0, Mat::Sand as u8, 0);

    let mut w = World::new(10, 10);
    w.step();

    // песок поставили в (3,4) и он сразу упал вниз
    assert_eq!(w.get_cell(3, 4), Mat::Empty);
    assert_eq!(w.get_cell(3, 5), Mat::Sand);
}
