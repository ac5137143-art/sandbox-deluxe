//! World: SoA (Structure of Arrays) для клеток симуляции.
//!
//! Нет жёсткого лимита клеток — размер сетки подбирается адаптивно.
//! Никаких Box/Arc/Mutex в горячем пути — только Vec (однократная аллокация).
//!
//! Материалы (14):
//! Empty, Sand, Water, Lava, Fire, Steam, Smoke, Acid, Metal, Stone, Wood, Ice, Oil, Wall

use crate::scheduler::SimStats;

/// Максимальный размер сетки (ограничение памяти, не игровое)
pub const MAX_CELLS: usize = 1_048_576; // 1024×1024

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
}

/// Адаптивные tier'ы для сетки
#[repr(u8)]
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Tier {
    Performance = 0, // 320×180 = 57.6k
    Balanced = 1,    // 480×270 = 129.6k (основной для Note 50)
    High = 2,        // 640×360 = 230.4k
    Ultra = 3,       // 1024×576 = 589.8k
}

impl Tier {
    pub fn grid_size(&self) -> (usize, usize) {
        match self {
            Tier::Performance => (320, 180),
            Tier::Balanced => (480, 270),
            Tier::High => (640, 360),
            Tier::Ultra => (1024, 576),
        }
    }
}

/// Статистика кадра (для FFI)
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
///
/// Аллокация происходит один раз в new(). В step() никаких аллокаций.
pub struct World {
    pub width: usize,
    pub height: usize,
    pub mat: Vec<u8>,      // materialId per cell
    pub temp: Vec<f32>,    // temperature per cell (°C)
    pub life: Vec<u16>,    // remaining life (fire, steam, smoke)
    pub flags: Vec<u8>,    // bitfield: 0=active, 1=dirty, 2=just_moved
    pub tick: u64,
    pub stats: WorldStats,

    // Предрасчитанные данные для branchless motion
    move_mask: Vec<u8>,     // bitmask направлений для каждого материала
    density_lut: [f32; 16], // плотность по материалу

    // Таблица реакций 16×16 → u16 (матрица пар материалов)
    reaction_lut: [[u16; 16]; 16],
}

impl World {
    /// Создаёт мир с заданным размером сетки.
    /// Нет жёсткого лимита 10 000 — сетка подбирается адаптивно.
    pub fn new(width: usize, height: usize) -> Self {
        assert!(width > 0 && height > 0, "Grid must be non-zero");
        assert!(width * height <= MAX_CELLS, "Grid too large");

        let n = width * height;

        // Предрасчитанные данные для branchless motion
        let mut move_mask = vec![0u8; 16];
        // Sand: падает вниз, чуть в стороны
        move_mask[Mat::Sand as usize] = 0b0000_0101; // down + down-left + down-right
        // Water: падает + растекается
        move_mask[Mat::Water as usize] = 0b0000_1111; // все 4 направления + вниз
        // Lava: медленно падает + растекается
        move_mask[Mat::Lava as usize] = 0b0000_0111;
        // Fire: вверх
        move_mask[Mat::Fire as usize] = 0b0010_0000;
        // Steam: вверх
        move_mask[Mat::Steam as usize] = 0b0010_0000;
        // Smoke: вверх + в стороны
        move_mask[Mat::Smoke as usize] = 0b0010_0011;
        // Acid: падает + растекается (агрессивно)
        move_mask[Mat::Acid as usize] = 0b0000_1111;
        // Oil: плавает на воде, медленно падает
        move_mask[Mat::Oil as usize] = 0b0000_0111;

        // Плотности
        let mut density_lut = [0.0f32; 16];
        density_lut[Mat::Sand as usize] = 1.6;
        density_lut[Mat::Water as usize] = 1.0;
        density_lut[Mat::Lava as usize] = 2.7;
        density_lut[Mat::Oil as usize] = 0.8;
        density_lut[Mat::Acid as usize] = 1.1;
        density_lut[Mat::Metal as usize] = 7.8;
        density_lut[Mat::Stone as usize] = 2.5;
        density_lut[Mat::Wood as usize] = 0.7;
        density_lut[Mat::Ice as usize] = 0.9;

        // Таблица реакций: [mat_a][mat_b] → product_mat
        let mut reaction_lut = [[0u16; 16]; 16];
        // Lava + Water → Stone + Steam
        reaction_lut[Mat::Lava as usize][Mat::Water as usize] = ((Mat::Stone as u16) << 8) | (Mat::Steam as u16);
        // Lava + Ice → Water
        reaction_lut[Mat::Lava as usize][Mat::Ice as usize] = (Mat::Water as u16) << 8;
        // Acid + Stone → (растворяется) Empty + Smoke
        reaction_lut[Mat::Acid as usize][Mat::Stone as usize] = (Mat::Smoke as u16);
        // Acid + Metal → (растворяется) Empty + Smoke
        reaction_lut[Mat::Acid as usize][Mat::Metal as usize] = (Mat::Smoke as u16);
        // Fire + Wood → Fire + Smoke
        reaction_lut[Mat::Fire as usize][Mat::Wood as usize] = ((Mat::Fire as u16) << 8) | (Mat::Smoke as u16);
        // Fire + Oil → Fire + Smoke
        reaction_lut[Mat::Fire as usize][Mat::Oil as usize] = ((Mat::Fire as u16) << 8) | (Mat::Smoke as u16);
        // Fire + Ice → Water
        reaction_lut[Mat::Fire as usize][Mat::Ice as usize] = (Mat::Water as u16) << 8;

        Self {
            width,
            height,
            mat: vec![0u8; n],
            temp: vec![20.0f32; n],
            life: vec![0u16; n],
            flags: vec![0u8; n],
            tick: 0,
            stats: WorldStats::default(),
            move_mask,
            density_lut,
            reaction_lut,
        }
    }

    /// Один фикс-тик симуляции.
    /// Никаких аллокаций — только in-place обновление SoA-массивов.
    pub fn step(&mut self) {
        let start = std::time::Instant::now();

        self.apply_reactions();
        self.apply_motion();
        self.apply_thermal();

        self.tick += 1;
        self.stats.sim_ms = start.elapsed().as_secs_f32() * 1000.0;
        self.stats.active_cells = self.count_active();
    }

    /// Применяет реакции между соседними клетками (branchless через LUT).
    fn apply_reactions(&mut self) {
        let w = self.width;
        let h = self.height;
        let mat = &mut self.mat;
        let life = &mut self.life;

        for y in 0..h {
            for x in 0..w {
                let idx = y * w + x;
                let m = mat[idx];
                if m == 0 {
                    continue;
                }

                // Проверяем 4 соседа (N, S, E, W)
                let neighbors = [
                    if y > 0 { Some((y - 1) * w + x) } else { None },
                    if y + 1 < h { Some((y + 1) * w + x) } else { None },
                    if x > 0 { Some(y * w + (x - 1)) } else { None },
                    if x + 1 < w { Some(y * w + (x + 1)) } else { None },
                ];

                for &nidx in &neighbors {
                    if let Some(ni) = nidx {
                        let nm = mat[ni];
                        if nm == 0 {
                            continue;
                        }

                        let product = self.reaction_lut[m as usize][nm as usize];
                        if product != 0 {
                            // Применяем реакцию
                            let new_a = (product >> 8) as u8;
                            let new_b = (product & 0xFF) as u8;
                            if new_a != 0 {
                                mat[idx] = new_a;
                                if new_a == Mat::Fire as u8 {
                                    life[idx] = 60; // 1 секунда при 60 FPS
                                }
                            }
                            if new_b != 0 {
                                mat[ni] = new_b;
                                if new_b == Mat::Steam as u8 || new_b == Mat::Smoke as u8 {
                                    life[ni] = 120; // 2 секунды
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// Branchless motion: предрасчитанный move_mask + density_lut.
    fn apply_motion(&mut self) {
        let w = self.width;
        let h = self.height;

        // Обрабатываем снизу вверх (для падения)
        for y in (0..h).rev() {
            for x in 0..w {
                let idx = y * w + x;
                let m = self.mat[idx];
                if m == 0 || m == Mat::Wall as u8 || m == Mat::Metal as u8 || m == Mat::Stone as u8 {
                    continue;
                }

                let mask = self.move_mask[m as usize];

                // Директива: вниз (бит 0)
                if mask & 0b0000_0001 != 0 && y + 1 < h {
                    let below = (y + 1) * w + x;
                    let bm = self.mat[below];
                    if bm == 0 || (self.density_lut[m as usize] > self.density_lut[bm as usize] && bm != Mat::Wall as u8) {
                        // Меняемся местами
                        self.mat[idx] = bm;
                        self.mat[below] = m;
                        self.temp.swap(idx, below);
                        self.life.swap(idx, below);
                        continue;
                    }
                }

                // Директива: вниз-влево (бит 1)
                if mask & 0b0000_0010 != 0 && y + 1 < h && x > 0 {
                    let bl = (y + 1) * w + (x - 1);
                    let bm = self.mat[bl];
                    if bm == 0 || (self.density_lut[m as usize] > self.density_lut[bm as usize] && bm != Mat::Wall as u8) {
                        self.mat[idx] = bm;
                        self.mat[bl] = m;
                        self.temp.swap(idx, bl);
                        self.life.swap(idx, bl);
                        continue;
                    }
                }

                // Директива: вниз-вправо (бит 2)
                if mask & 0b0000_0100 != 0 && y + 1 < h && x + 1 < w {
                    let br = (y + 1) * w + (x + 1);
                    let bm = self.mat[br];
                    if bm == 0 || (self.density_lut[m as usize] > self.density_lut[bm as usize] && bm != Mat::Wall as u8) {
                        self.mat[idx] = bm;
                        self.mat[br] = m;
                        self.temp.swap(idx, br);
                        self.life.swap(idx, br);
                        continue;
                    }
                }

                // Директива: влево (бит 3) — для жидкостей
                if mask & 0b0000_1000 != 0 && x > 0 {
                    let left = y * w + (x - 1);
                    if self.mat[left] == 0 {
                        self.mat[idx] = 0;
                        self.mat[left] = m;
                        self.temp.swap(idx, left);
                        self.life.swap(idx, left);
                        continue;
                    }
                }

                // Директива: вправо (бит 4)
                if mask & 0b0001_0000 != 0 && x + 1 < w {
                    let right = y * w + (x + 1);
                    if self.mat[right] == 0 {
                        self.mat[idx] = 0;
                        self.mat[right] = m;
                        self.temp.swap(idx, right);
                        self.life.swap(idx, right);
                        continue;
                    }
                }

                // Директива: вверх (бит 5) — для огня, пара, дыма
                if mask & 0b0010_0000 != 0 && y > 0 {
                    let above = (y - 1) * w + x;
                    if self.mat[above] == 0 {
                        self.mat[idx] = 0;
                        self.mat[above] = m;
                        self.temp.swap(idx, above);
                        self.life.swap(idx, above);
                        continue;
                    }
                }
            }
        }
    }

    /// Thermal pass:扩散 температуры между соседями.
    /// Оптимизирован для NEON на aarch64 (4 клетки за инструкцию).
    fn apply_thermal(&mut self) {
        let w = self.width;
        let h = self.height;
        let temp = &mut self.temp;
        let mat = &self.mat;

        // Простой diffusion: temp[i] += 0.1 * (temp[neighbor] - temp[i])
        // NEON-оптимизация: обрабатываем 4 клетки за раз
        #[cfg(target_arch = "aarch64")]
        {
            crate::sim::neon::thermal_step_neon(mat.as_ptr(), temp.as_mut_ptr(), w, h);
        }

        #[cfg(not(target_arch = "aarch64"))]
        {
            // Scalar fallback для host-тестов
            for y in 0..h {
                for x in 0..w {
                    let idx = y * w + x;
                    let mut avg = temp[idx];
                    let mut count = 1.0f32;

                    if y > 0 {
                        avg += temp[(y - 1) * w + x];
                        count += 1.0;
                    }
                    if y + 1 < h {
                        avg += temp[(y + 1) * w + x];
                        count += 1.0;
                    }
                    if x > 0 {
                        avg += temp[y * w + (x - 1)];
                        count += 1.0;
                    }
                    if x + 1 < w {
                        avg += temp[y * w + (x + 1)];
                        count += 1.0;
                    }

                    temp[idx] = temp[idx] * 0.7 + (avg / count) * 0.3;
                }
            }
        }
    }

    /// Считает активные клетки (не Empty, не Wall).
    fn count_active(&self) -> u32 {
        self.mat.iter()
            .filter(|&&m| m != Mat::Empty as u8 && m != Mat::Wall as u8)
            .count() as u32
    }

    /// Ставит материал в клетку (x, y).
    pub fn set_cell(&mut self, x: usize, y: usize, mat: Mat) {
        if x < self.width && y < self.height {
            let idx = y * self.width + x;
            self.mat[idx] = mat as u8;
            self.flags[idx] |= 0b0000_0011; // active + dirty
        }
    }

    /// Получает материал клетки (x, y).
    pub fn get_cell(&self, x: usize, y: usize) -> Mat {
        if x < self.width && y < self.height {
            let idx = y * self.width + x;
            Mat::from_u8(self.mat[idx])
        } else {
            Mat::Empty
        }
    }
}
