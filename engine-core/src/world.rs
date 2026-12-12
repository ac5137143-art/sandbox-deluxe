//! World: SoA (Structure of Arrays) для клеток симуляции.
//!
//! Нет жёсткого лимита клеток — размер сетки подбирается адаптивно.
//! Аллокация — один раз в new(); step() не аллоцирует.
//!
//! Материалы (14): Empty, Sand, Water, Lava, Fire, Steam, Smoke, Acid,
//! Metal, Stone, Wood, Ice, Oil, Wall.
//!
//! Таблицы движения/плотности — из sim/motion.rs, реакции — из sim/reactions.rs.
//!
//! Очередь ввода (SPSC) принадлежит миру, а не процессу: иначе команда,
//! отправленная одному миру, могла быть съедена другим (в тестах — соседним).

use crate::ring::{InputCommand, SpscRing};
use crate::sim::motion;

/// Максимальный размер сетки (ограничение памяти, не игровое)
pub const MAX_CELLS: usize = 1_048_576; // 1024×1024

/// Бит флагов: клетка уже сдвинулась в этом тике.
/// Без него обход снизу вверх заставляет пар/дым/огонь лететь на много клеток
/// за один тик: клетка после хода попадает в ещё не пройденную точку цикла.
const FLAG_MOVED: u8 = 0b0000_0100;

/// Материалы
#[repr(u8)]
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Mat {
    Empty = 0,
    Sand = 1,
    Water = 2,
    Lava = 3,
    Fire = 4,
    Steam = 5,
    Smoke = 6,
    Acid = 7,
    Metal = 8,
    Stone = 9,
    Wood = 10,
    Ice = 11,
    Oil = 12,
    Wall = 13,
}

impl Mat {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Mat::Sand,
            2 => Mat::Water,
            3 => Mat::Lava,
            4 => Mat::Fire,
            5 => Mat::Steam,
            6 => Mat::Smoke,
            7 => Mat::Acid,
            8 => Mat::Metal,
            9 => Mat::Stone,
            10 => Mat::Wood,
            11 => Mat::Ice,
            12 => Mat::Oil,
            13 => Mat::Wall,
            _ => Mat::Empty,
        }
    }

    pub fn is_static(self) -> bool {
        matches!(self, Mat::Wall | Mat::Metal | Mat::Stone | Mat::Wood | Mat::Ice)
    }

    /// Стартовое время жизни: 60 тиков для огня (1 с при 60 Гц),
    /// 120 для пара/дыма (2 с). Остальные — бессмертны (0).
    pub fn initial_life(self) -> u16 {
        match self {
            Mat::Fire => 60,
            Mat::Steam | Mat::Smoke => 120,
            _ => 0,
        }
    }
}

/// Адаптивные tier'ы для сетки (жёсткого лимита 10k нет)
#[repr(u8)]
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Tier {
    Performance = 0, // 320×180  ≈ 57.6k
    Balanced = 1,    // 480×270  ≈ 129.6k — основной для Note 50
    High = 2,        // 640×360  ≈ 230.4k
    Ultra = 3,       // 1024×576 ≈ 589.8k
}

impl Tier {
    pub fn grid_size(self) -> (usize, usize) {
        match self {
            Tier::Performance => (320, 180),
            Tier::Balanced => (480, 270),
            Tier::High => (640, 360),
            Tier::Ultra => (1024, 576),
        }
    }
}

/// Статистика кадра (для FFI и логов раз в 60 кадров)
#[derive(Clone, Copy, Default)]
pub struct WorldStats {
    pub sim_ms: f32,
    pub render_ms: f32,
    pub frame_ms: f32,
    pub tier: u8,
    pub render_scale: f32,
    pub active_cells: u32,
}

/// Мир: SoA-массивы, адаптивный размер, 14 материалов.
pub struct World {
    pub width: usize,
    pub height: usize,
    pub mat: Vec<u8>,
    pub temp: Vec<f32>,
    pub life: Vec<u16>,
    pub flags: Vec<u8>,
    pub tick: u64,
    pub stats: WorldStats,

    /// Очередь команд ввода (producer — UI-поток, consumer — sim-поток).
    input: SpscRing,

    move_mask: [u8; 16],
    density_lut: [f32; 16],
    reaction_lut: [[u16; 16]; 16],
}

impl World {
    pub fn new(width: usize, height: usize) -> Self {
        assert!(width > 0 && height > 0, "Grid must be non-zero");
        assert!(width * height <= MAX_CELLS, "Grid too large");

        let n = width * height;

        // Таблицы строятся один раз из единых источников правды
        let mut move_mask = [0u8; 16];
        let mut density_lut = [0.0f32; 16];
        for i in 0..16u8 {
            let m = Mat::from_u8(i);
            move_mask[i as usize] = motion::get_move_mask(m);
            density_lut[i as usize] = motion::get_density(m);
        }

        Self {
            width,
            height,
            mat: vec![0u8; n],
            temp: vec![20.0f32; n],
            life: vec![0u16; n],
            flags: vec![0u8; n],
            tick: 0,
            stats: WorldStats::default(),
            input: SpscRing::new(),
            move_mask,
            density_lut,
            reaction_lut: crate::sim::reactions::build_reaction_lut(),
        }
    }

    /// Один фикс-тик симуляции (без аллокаций).
    pub fn step(&mut self) {
        let start = std::time::Instant::now();

        self.apply_pending_input();
        self.apply_reactions();
        self.apply_motion();
        self.apply_thermal();
        self.decay_life();

        self.tick += 1;
        self.stats.sim_ms = start.elapsed().as_secs_f32() * 1000.0;
        self.stats.active_cells = self.count_active();
    }

    /// Producer: кладёт команду ввода в очередь этого мира (lock-free).
    pub fn push_input(&self, x: f32, y: f32, mat: u8, action: u8) -> bool {
        self.input.push(InputCommand {
            x,
            y,
            mat,
            action,
            _padding: [0; 2],
        })
    }

    /// Consumer: забирает команды из очереди и применяет кисть.
    pub fn apply_pending_input(&mut self) {
        while let Some(cmd) = self.input.pop() {
            if cmd.action == 2 {
                continue; // up — ничего не рисует
            }
            let mat = Mat::from_u8(cmd.mat);
            // Кисть 1 клетка в v2.0; радиус/линия — M3 (UI-инструменты)
            let x = cmd.x as isize;
            let y = cmd.y as isize;
            if x >= 0 && y >= 0 {
                self.set_cell(x as usize, y as usize, mat);
            }
        }
    }

    /// Реакции между соседями: lookup в jump table 16×16.
    fn apply_reactions(&mut self) {
        let w = self.width;
        let h = self.height;
        let lut = &self.reaction_lut;

        for y in 0..h {
            for x in 0..w {
                let idx = y * w + x;
                let m = self.mat[idx];
                if m == 0 {
                    continue;
                }

                for (nidx, valid) in [
                    (if y > 0 { (y - 1) * w + x } else { 0 }, y > 0),
                    (if y + 1 < h { (y + 1) * w + x } else { 0 }, y + 1 < h),
                    (if x > 0 { y * w + (x - 1) } else { 0 }, x > 0),
                    (if x + 1 < w { y * w + (x + 1) } else { 0 }, x + 1 < w),
                ] {
                    if !valid {
                        continue;
                    }
                    let nm = self.mat[nidx];
                    if nm == 0 {
                        continue;
                    }

                    let product = lut[m as usize][nm as usize];
                    if product != 0 {
                        let new_a = (product >> 8) as u8;
                        let new_b = (product & 0xFF) as u8;
                        if new_a != 0 {
                            let m_a = Mat::from_u8(new_a);
                            self.mat[idx] = new_a;
                            self.life[idx] = m_a.initial_life();
                        }
                        if new_b != 0 {
                            let m_b = Mat::from_u8(new_b);
                            self.mat[nidx] = new_b;
                            self.life[nidx] = m_b.initial_life();
                        }
                    }
                }
            }
        }
    }

    /// Branchless motion: move_mask + density-таблица.
    ///
    /// FLAG_MOVED снимается перед проходом и ставится клетке-приёмнику:
    /// без этого пар/дым/огонь улетают на весь экран за один тик.
    fn apply_motion(&mut self) {
        let w = self.width;
        let h = self.height;

        for f in self.flags.iter_mut() {
            *f &= !FLAG_MOVED;
        }

        for y in (0..h).rev() {
            for x in 0..w {
                let idx = y * w + x;
                let m = self.mat[idx];
                if m == 0 || self.move_mask[m as usize] == 0 {
                    continue;
                }
                if self.flags[idx] & FLAG_MOVED != 0 {
                    continue; // уже сдвинулась в этом тике
                }

                let mask = self.move_mask[m as usize];

                let candidates: [(u8, isize, isize); 6] = [
                    (motion::DIR_DOWN, 0, 1),
                    (motion::DIR_DOWN_LEFT, -1, 1),
                    (motion::DIR_DOWN_RIGHT, 1, 1),
                    (motion::DIR_LEFT, -1, 0),
                    (motion::DIR_RIGHT, 1, 0),
                    (motion::DIR_UP, 0, -1),
                ];

                for (bit, dx, dy) in candidates {
                    if mask & bit == 0 {
                        continue;
                    }
                    let nx = x as isize + dx;
                    let ny = y as isize + dy;
                    if nx < 0 || ny < 0 || nx >= w as isize || ny >= h as isize {
                        continue;
                    }
                    let nidx = ny as usize * w + nx as usize;
                    let nm = self.mat[nidx];

                    if motion::can_replace(Mat::from_u8(m), Mat::from_u8(nm)) {
                        self.mat[idx] = nm;
                        self.mat[nidx] = m;
                        self.temp.swap(idx, nidx);
                        self.life.swap(idx, nidx);
                        self.flags[nidx] |= FLAG_MOVED;
                        break;
                    }
                }
            }
        }
    }

    /// Thermal diffusion. На aarch64 — NEON (4 клетки за инструкцию),
    /// на host — scalar-путь для тестов.
    fn apply_thermal(&mut self) {
        let w = self.width;
        let h = self.height;

        #[cfg(target_arch = "aarch64")]
        unsafe {
            crate::sim::neon::thermal_step_neon(
                self.mat.as_ptr(),
                self.temp.as_mut_ptr(),
                w,
                h,
            );
        }

        #[cfg(not(target_arch = "aarch64"))]
        {
            let temp = &mut self.temp;
            for y in 0..h {
                for x in 0..w {
                    let idx = y * w + x;
                    let mut sum = temp[idx];
                    let mut count = 1.0f32;

                    if y > 0 {
                        sum += temp[(y - 1) * w + x];
                        count += 1.0;
                    }
                    if y + 1 < h {
                        sum += temp[(y + 1) * w + x];
                        count += 1.0;
                    }
                    if x > 0 {
                        sum += temp[y * w + (x - 1)];
                        count += 1.0;
                    }
                    if x + 1 < w {
                        sum += temp[y * w + (x + 1)];
                        count += 1.0;
                    }

                    temp[idx] = temp[idx] * 0.7 + (sum / count) * 0.3;
                }
            }
        }
    }

    /// Огонь/пар/дым исчезают по life-таймеру (без аллокаций и без списков).
    fn decay_life(&mut self) {
        for i in 0..self.life.len() {
            let l = self.life[i];
            if l == 0 {
                continue;
            }
            let nl = l - 1;
            self.life[i] = nl;
            if nl == 0 {
                match Mat::from_u8(self.mat[i]) {
                    Mat::Fire | Mat::Smoke | Mat::Steam => self.mat[i] = Mat::Empty as u8,
                    _ => {}
                }
            }
        }
    }

    fn count_active(&self) -> u32 {
        self.mat
            .iter()
            .filter(|&&m| m != Mat::Empty as u8 && m != Mat::Wall as u8)
            .count() as u32
    }

    pub fn set_cell(&mut self, x: usize, y: usize, mat: Mat) {
        if x < self.width && y < self.height {
            let idx = y * self.width + x;
            self.mat[idx] = mat as u8;
            self.life[idx] = mat.initial_life();
            self.flags[idx] |= 0b0000_0011;
        }
    }

    pub fn get_cell(&self, x: usize, y: usize) -> Mat {
        if x < self.width && y < self.height {
            Mat::from_u8(self.mat[y * self.width + x])
        } else {
            Mat::Empty
        }
    }

    /// Плотность в клетке — нужно рендеру для поля нормалей.
    pub fn density_at(&self, x: usize, y: usize) -> f32 {
        if x < self.width && y < self.height {
            self.density_lut[self.mat[y * self.width + x] as usize]
        } else {
            0.0
        }
    }
}
