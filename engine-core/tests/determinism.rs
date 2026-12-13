//! Тесты детерминированности симуляции.
//!
//! Зачем: у нас нет RNG, но детерминизм легко сломать случайно — порядком
//! обхода, глобальным состоянием, зависимостью от времени/потока.
//! Такую регрессию ловит только сравнение двух прогонов.
//! Источник идеи: практика Rapier/Jolt (опция reproducible simulation).

use engine_core::world::{Mat, World};

/// Детерминированная сцена: без времени, без случайности.
fn build_scene(shift: usize) -> World {
    let mut w = World::new(64, 48);

    for x in 0..64 {
        w.set_cell(x, 47, Mat::Wall);
    }
    for i in 0..20 {
        w.set_cell((8 + i + shift) % 64, 10, Mat::Sand);
        w.set_cell((30 + i) % 64, 6, Mat::Water);
        if i % 5 == 0 {
            w.set_cell((50 + i) % 64, 20, Mat::Lava);
        }
    }
    w
}

fn run(shift: usize, steps: usize) -> Vec<u8> {
    let mut w = build_scene(shift);
    for _ in 0..steps {
        w.step();
    }
    w.mat.clone()
}

#[test]
fn identical_scene_gives_identical_state() {
    let a = run(3, 150);
    let b = run(3, 150);
    assert_eq!(a, b, "два одинаковых прогона должны совпадать клетка в клетку");
}

#[test]
fn different_scene_gives_different_state() {
    let a = run(3, 150);
    let b = run(4, 150);
    assert_ne!(a, b, "сдвинутая сцена должна давать другой результат");
}

#[test]
fn input_queue_is_reproducible() {
    let mut w1 = World::new(32, 32);
    let mut w2 = World::new(32, 32);

    for (x, y, m) in [(4.0f32, 4.0f32, 1u8), (10.0, 6.0, 2), (18.0, 9.0, 3)] {
        assert!(w1.push_input(x, y, m, 0));
        assert!(w2.push_input(x, y, m, 0));
    }

    for _ in 0..90 {
        w1.step();
        w2.step();
    }

    assert_eq!(w1.mat, w2.mat, "одинаковые команды ввода → одинаковое состояние");
    assert_eq!(w1.tick, w2.tick);
}

#[test]
fn tick_counter_advances_exactly_once_per_step() {
    let mut w = World::new(16, 16);
    for expected in 1..=25u64 {
        w.step();
        assert_eq!(w.tick, expected);
    }
}
