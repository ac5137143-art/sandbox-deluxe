//! Caps устройства и проверка планов compute.
//!
//! Значения сняты с Realme Note 50 (Mali-G57, Vulkan 1.3.278):
//!   subgroupSize                   = 16
//!   maxComputeWorkGroupInvocations = 512
//!   maxPushConstantsSize           = 256
//!   maxImageDimension2D            = 16384
//!   compute                        = да
//!   apiVersion                     = 4206870 (1.3.278)
//!
//! Проверки основаны на рекомендациях Arm: размер воркгруппы должен быть
//! кратным размеру subgroup (Valhall — 16-ширинные warp'ы), иначе часть
//! слотов простаивает; стартовый размер — 64 нити.

/// Графический API, под который собирается пайплайн.
#[repr(u8)]
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Api {
    /// Рабочий путь по умолчанию: GLES 3.0/3.1 (окно + фрагментные проходы).
    Gles3 = 0,
    /// Доступно на устройстве; используется только там, где даёт измеренный выигрыш.
    Vulkan13 = 1,
}

/// Ошибка проверки плана compute против caps.
#[derive(Debug, PartialEq, Eq)]
pub enum CapsError {
    ComputeUnsupported,
    TooManyInvocations { requested: u32, max: u32 },
    DimExceedsLimit { dim: u8, requested: u32, max: u32 },
    NotSubgroupMultiple { requested: u32, subgroup: u32 },
    PushConstantsTooLarge { requested: u32, max: u32 },
    ImageTooLarge { requested: u32, max: u32 },
}

/// Возможности GPU/API, от которых зависит выбор проходов.
#[derive(Clone, Copy, Debug)]
pub struct DeviceCaps {
    pub api: Api,
    pub api_version_raw: u32,
    pub subgroup_size: u32,
    pub max_workgroup_invocations: u32,
    /// true, если лимит по отдельным осям не снят с устройства и мы
    /// считаем его равным max_workgroup_invocations (консервативно).
    pub per_dim_limit_assumed: bool,
    pub max_push_constant_bytes: u32,
    pub max_image_dim_2d: u32,
    pub compute_supported: bool,
    pub astc_ldr: bool,
    /// На Mali VkQueue не мэпится на отдельное железо: одна queue family
    /// на графику и compute, настоящего параллелизма двух ядер нет.
    pub single_queue_family: bool,
}

impl DeviceCaps {
    /// Значения, снятые с Mali-G57 (Realme Note 50).
    pub fn mali_g57_mp1() -> Self {
        Self {
            api: Api::Vulkan13,
            api_version_raw: 4_206_870, // 1.3.278
            subgroup_size: 16,
            max_workgroup_invocations: 512,
            per_dim_limit_assumed: true,
            max_push_constant_bytes: 256,
            max_image_dim_2d: 16384,
            compute_supported: true,
            astc_ldr: true, // ASTC LDR обязателен для Mali
            single_queue_family: true,
        }
    }

    /// GLES-путь на том же железе: лимиты те же, меняется только API.
    pub fn gles3_same_device() -> Self {
        Self {
            api: Api::Gles3,
            ..Self::mali_g57_mp1()
        }
    }

    /// Рекомендованный стартовый размер воркгруппы (Arm: начинать с 64).
    pub const RECOMMENDED_LOCAL_SIZE: [u32; 3] = [64, 1, 1];
    /// Все параметры кадра укладываются в 128 B из 256 доступных.
    pub const RECOMMENDED_PUSH_CONSTANTS: u32 = 128;

    /// Проверяет план dispatch против caps устройства.
    pub fn validate(&self, plan: &ComputePlan) -> Result<(), CapsError> {
        if !self.compute_supported {
            return Err(CapsError::ComputeUnsupported);
        }

        let dim_max = self.max_workgroup_invocations;
        for (i, &d) in plan.local_size.iter().enumerate() {
            if d > dim_max {
                return Err(CapsError::DimExceedsLimit {
                    dim: i as u8,
                    requested: d,
                    max: dim_max,
                });
            }
        }

        let total: u32 = plan.local_size.iter().product();
        if total > self.max_workgroup_invocations {
            return Err(CapsError::TooManyInvocations {
                requested: total,
                max: self.max_workgroup_invocations,
            });
        }

        // Arm: workgroup должен быть кратным subgroup size, иначе слоты простаивают.
        if self.subgroup_size > 0 && total % self.subgroup_size != 0 {
            return Err(CapsError::NotSubgroupMultiple {
                requested: total,
                subgroup: self.subgroup_size,
            });
        }

        if plan.push_constant_bytes > self.max_push_constant_bytes {
            return Err(CapsError::PushConstantsTooLarge {
                requested: plan.push_constant_bytes,
                max: self.max_push_constant_bytes,
            });
        }

        if plan.image_dim > self.max_image_dim_2d {
            return Err(CapsError::ImageTooLarge {
                requested: plan.image_dim,
                max: self.max_image_dim_2d,
            });
        }

        Ok(())
    }
}

/// Параметры одного compute-диспатча или планируемой текстуры.
#[derive(Clone, Copy, Debug)]
pub struct ComputePlan {
    pub local_size: [u32; 3],
    pub push_constant_bytes: u32,
    pub image_dim: u32,
}

impl ComputePlan {
    pub fn recommended() -> Self {
        Self {
            local_size: DeviceCaps::RECOMMENDED_LOCAL_SIZE,
            push_constant_bytes: DeviceCaps::RECOMMENDED_PUSH_CONSTANTS,
            image_dim: 4096, // detail-атлас
        }
    }

    pub fn invocations(&self) -> u32 {
        self.local_size.iter().product()
    }

    pub fn subgroup_count(&self, subgroup_size: u32) -> u32 {
        if subgroup_size == 0 {
            return 0;
        }
        self.invocations() / subgroup_size
    }
}
