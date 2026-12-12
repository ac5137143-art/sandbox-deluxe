//! Host-тесты caps устройства и правил выбора размеров воркгруппы.
//!
//! Базируются на цифрах с Mali-G57 (Realme Note 50) и рекомендациях Arm
//! по размерам воркгрупп для Valhall.

use engine_core::render::caps::{Api, CapsError, ComputePlan, DeviceCaps};

#[test]
fn reported_device_values_match_the_phone() {
    let c = DeviceCaps::mali_g57_mp1();
    assert_eq!(c.api, Api::Vulkan13);
    assert_eq!(c.api_version_raw, 4_206_870); // 1.3.278
    assert_eq!(c.subgroup_size, 16);
    assert_eq!(c.max_workgroup_invocations, 512);
    assert_eq!(c.max_push_constant_bytes, 256);
    assert_eq!(c.max_image_dim_2d, 16384);
    assert!(c.compute_supported);
}

#[test]
fn gles_path_keeps_the_same_limits() {
    let vk = DeviceCaps::mali_g57_mp1();
    let gl = DeviceCaps::gles3_same_device();
    assert_eq!(gl.api, Api::Gles3);
    assert_eq!(gl.subgroup_size, vk.subgroup_size);
    assert_eq!(gl.max_workgroup_invocations, vk.max_workgroup_invocations);
    assert_eq!(gl.max_image_dim_2d, vk.max_image_dim_2d);
}

#[test]
fn recommended_plan_is_valid() {
    let c = DeviceCaps::mali_g57_mp1();
    let p = ComputePlan::recommended();
    assert_eq!(p.invocations(), 64);
    assert_eq!(p.subgroup_count(c.subgroup_size), 4); // 64 / 16
    assert_eq!(c.validate(&p), Ok(()));
}

#[test]
fn workgroup_must_be_subgroup_multiple() {
    let c = DeviceCaps::mali_g57_mp1();
    let p = ComputePlan {
        local_size: [60, 1, 1], // 60 не кратно 16
        ..ComputePlan::recommended()
    };
    assert_eq!(
        c.validate(&p),
        Err(CapsError::NotSubgroupMultiple {
            requested: 60,
            subgroup: 16
        })
    );
}

#[test]
fn too_many_invocations_is_rejected() {
    let c = DeviceCaps::mali_g57_mp1();
    let p = ComputePlan {
        local_size: [256, 8, 1], // 2048 > 512
        ..ComputePlan::recommended()
    };
    assert_eq!(
        c.validate(&p),
        Err(CapsError::TooManyInvocations {
            requested: 2048,
            max: 512
        })
    );
}

#[test]
fn oversized_push_constants_are_rejected() {
    let c = DeviceCaps::mali_g57_mp1();
    let p = ComputePlan {
        push_constant_bytes: 512,
        ..ComputePlan::recommended()
    };
    assert_eq!(
        c.validate(&p),
        Err(CapsError::PushConstantsTooLarge {
            requested: 512,
            max: 256
        })
    );
}

#[test]
fn oversized_image_is_rejected() {
    let c = DeviceCaps::mali_g57_mp1();
    let p = ComputePlan {
        image_dim: 32768,
        ..ComputePlan::recommended()
    };
    assert_eq!(
        c.validate(&p),
        Err(CapsError::ImageTooLarge {
            requested: 32768,
            max: 16384
        })
    );
}

#[test]
fn detail_atlas_and_light_grid_fit_comfortably() {
    let c = DeviceCaps::mali_g57_mp1();
    // Наши реальные размеры: detail-атлас 4x4 по 256 = 1024, image dim 4096 с mip — с запасом
    for dim in [1024u32, 2048, 4096] {
        let p = ComputePlan {
            image_dim: dim,
            ..ComputePlan::recommended()
        };
        assert_eq!(c.validate(&p), Ok(()), "dim {dim} должен влезать");
    }
    // А вот на такую текстуру уже нет
    let too_big = ComputePlan {
        image_dim: 32768,
        ..ComputePlan::recommended()
    };
    assert!(c.validate(&too_big).is_err());
}
