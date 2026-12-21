//! CubeCL 0.11.4 官方 GELU 示例的可复用封装。
//!
//! 内核和启动方式对应 CubeCL 官方示例 `examples/gelu`，这里保留
//! `#[cube]` 内核、`launch_unchecked` 和 BufferHandle 的完整流程，只补充了
//! 设备选择和错误转换，便于后续在 `models_core` 及 `fundamental` 其他模块中
//! 直接参考或替换内核。
//!
//! 运行前需要安装 CUDA 或 ROCm/HIP 运行时，并在 `models_core` 上启用对应的
//! `cuda` / `rocm` feature（也可以启用 `gpu` 同时打开两者）。

use cubecl::{Device, num_traits::One, prelude::*};

use crate::ModelsError;

/// 官方 GELU 示例的输入。
pub const GELU_INPUT: [f32; 4] = [-1.0, 0.0, 1.0, 5.0];

/// 官方 GELU 示例的参考输出。
pub const GELU_EXPECTED: [f32; 4] = [-0.1587, 0.0, 0.8413, 5.0];

/// 每个 GPU 线程处理的向量宽度。
pub const GELU_VECTOR_SIZE: usize = 4;

/// 官方 GELU 内核。
///
/// `input` 和 `output` 使用 `Vector<F, N>` 表达 SIMD 向量，`ABSOLUTE_POS` 由
/// CubeCL 在编译内核时展开成当前线程的全局索引。
#[cube(launch_unchecked)]
fn gelu_array<F: Float, N: Size>(input: &[Vector<F, N>], output: &mut [Vector<F, N>]) {
    if ABSOLUTE_POS < input.len() {
        output[ABSOLUTE_POS] = gelu_scalar(input[ABSOLUTE_POS]);
    }
}

/// 官方 GELU 标量计算。
///
/// `comptime!` 会强制 `sqrt(2)` 在编译内核时求值，避免每个元素重复计算。
#[cube]
fn gelu_scalar<F: Float, N: Size>(x: Vector<F, N>) -> Vector<F, N> {
    let sqrt2 = F::new(comptime!(2.0f32.sqrt()));
    let tmp = x / Vector::new(sqrt2);

    x * (Vector::erf(tmp) + Vector::one()) / Vector::new(F::new(2.0f32))
}

/// 在指定 CubeCL 设备上运行官方 GELU 示例。
///
/// 该函数创建输入 BufferHandle，启动内核，再从输出 BufferHandle 读回 `f32`
/// 结果。设备本身由调用方提供，因此调用方可以直接选择 CUDA、ROCm/HIP 或
/// 其他已启用的 CubeCL 后端。
///
/// ```no_run
/// use models_core::{GELU_EXPECTED, run_gelu_example};
/// # fn demo(device: &cubecl::Device) -> Result<(), models_core::ModelsError> {
/// let output = run_gelu_example(device)?;
/// assert_eq!(output.len(), GELU_EXPECTED.len());
/// # Ok(())
/// # }
/// ```
pub fn run_gelu_example(device: &Device) -> Result<Vec<f32>, ModelsError> {
    let client = device.client();
    let output_handle = client.empty(GELU_INPUT.len() * core::mem::size_of::<f32>());
    let input_handle = client.create_from_slice(f32::as_bytes(&GELU_INPUT));

    // SAFETY: 输入和输出缓冲区都创建在同一个 client 上，长度都等于
    // `GELU_INPUT.len()`；内核只读取输入缓冲区并写入输出缓冲区，且启动配置
    // 恰好覆盖 GELU_INPUT.len() / GELU_VECTOR_SIZE 个向量。
    unsafe {
        gelu_array::launch_unchecked::<f32>(
            &client,
            CubeCount::Static(1, 1, 1),
            CubeDim::new_1d((GELU_INPUT.len() / GELU_VECTOR_SIZE) as u32),
            GELU_VECTOR_SIZE,
            BufferArg::from_raw_parts(input_handle, GELU_INPUT.len()),
            BufferArg::from_raw_parts(output_handle.clone(), GELU_INPUT.len()),
        );
    }

    let bytes = client
        .read_one(output_handle)
        .map_err(|error| ModelsError::new(format!("CubeCL GELU 示例读取输出失败: {error}")))?;

    Ok(f32::from_bytes(&bytes).to_vec())
}

/// 选择第一个可用的 GPU：优先 CUDA，其次 ROCm/HIP。
///
/// 如果两个运行时都不可用，返回的错误中会同时保留 CUDA 和 ROCm 的失败原因，
/// 便于判断是未启用对应 feature，还是机器上没有可用设备。
pub fn select_gpu_device() -> Result<Device, ModelsError> {
    match Device::cuda(0) {
        Ok(device) => Ok(device),
        Err(cuda_error) => Device::rocm(0).map_err(|rocm_error| {
            ModelsError::new(format!(
                "找不到可用的 CUDA 或 ROCm 设备；CUDA 错误: {cuda_error}；ROCm 错误: {rocm_error}"
            ))
        }),
    }
}

/// 自动选择 GPU 并运行官方 GELU 示例。
pub fn run_official_gelu_example() -> Result<Vec<f32>, ModelsError> {
    let device = select_gpu_device()?;
    run_gelu_example(&device)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "需要 CUDA 或 ROCm/HIP GPU 以及对应的驱动运行时"]
    fn official_gelu_example_matches_reference() {
        let output = run_official_gelu_example().expect("未能运行 CubeCL GELU 示例");
        assert_eq!(output.len(), GELU_EXPECTED.len());
        for (actual, expected) in output.iter().zip(GELU_EXPECTED) {
            assert!(
                (actual - expected).abs() < 1e-3,
                "GELU 输出不匹配: actual={actual}, expected={expected}"
            );
        }
    }
}
