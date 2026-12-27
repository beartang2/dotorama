//! 그래픽 카드에 오래 남아 있는 것들: 지형, 스프라이트 시트, 매 프레임 채우는 버퍼

use std::marker::PhantomData;

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};
use wgpu::util::DeviceExt;

use crate::Gpu;
use crate::passes::{scene::ScenePass, shadow::ShadowPass};

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct WorldVertex {
    pub position: Vec3,
    pub normal: Vec3,
    /// 타일 한 칸 안의 좌표 0~1
    pub uv: Vec2,
    pub layer: u32,
    /// 구석이 어두워지는 정도. 1이면 트인 곳
    pub openness: f32,
    /// 0 = 땅, 1 = 물 표면, 2 = 아래에 물이나 땅이 있는 폭포, 3 = 지도 끝에서 떨어지는 폭포
    pub water: f32,
}

/// 타일 한 장의 RGBA 픽셀
pub type TileLayer<'a> = &'a [u8];

/// 지형 메시와 타일 그림, 그림자 계산용 높이 격자
pub struct WorldUpload<'a> {
    pub vertices: &'a [WorldVertex],
    pub indices: &'a [u32],
    pub tile_size: u32,
    pub tiles: Vec<TileLayer<'a>>,
    /// 지형 [너비, 깊이]
    pub map_size: [u32; 2],
    /// 칸마다 [표면 높이, 물이면 1]
    pub heights: &'a [[f32; 2]],
}

pub struct SheetUpload<'a> {
    pub size: [u32; 2],
    pub color: &'a [u8],
    /// RGB = 노멀, A = 빛나는 정도
    pub normal_glow: &'a [u8],
}

pub struct WorldGpu {
    pub vertices: wgpu::Buffer,
    pub indices: wgpu::Buffer,
    pub count: u32,
    pub tiles: wgpu::BindGroup,
    pub heights: wgpu::TextureView,
    pub map_size: [u32; 2],
}

impl WorldGpu {
    pub fn new(gpu: &Gpu, scene: &ScenePass, world: &WorldUpload<'_>) -> Self {
        let buffer = |label, contents, usage| {
            gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            })
        };
        let [width, depth] = world.map_size;
        let heights = gpu.device.create_texture_with_data(
            &gpu.queue,
            &wgpu::TextureDescriptor {
                label: Some("heights"),
                size: wgpu::Extent3d { width, height: depth, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rg32Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            bytemuck::cast_slice(world.heights),
        );
        let tiles = tile_array(gpu, world.tile_size, &world.tiles);
        Self {
            vertices: buffer(
                "world vertices",
                bytemuck::cast_slice(world.vertices),
                wgpu::BufferUsages::VERTEX,
            ),
            indices: buffer(
                "world indices",
                bytemuck::cast_slice(world.indices),
                wgpu::BufferUsages::INDEX,
            ),
            count: world.indices.len() as u32,
            tiles: scene.bind_tiles(gpu, &tiles),
            heights: heights.create_view(&Default::default()),
            map_size: world.map_size,
        }
    }
}

/// 타일마다 따로 줄인 밉맵을 만들어, 멀리서도 옆 타일 색이 섞이지 않게 합니다.
fn tile_array(gpu: &Gpu, size: u32, layers: &[TileLayer<'_>]) -> wgpu::TextureView {
    let levels = size.max(1).ilog2() + 1;
    let mut data = Vec::new();
    for layer in layers {
        let mut level = layer.to_vec();
        let mut side = size;
        data.extend_from_slice(&level);
        for _ in 1..levels {
            level = halve(&level, side);
            side = (side / 2).max(1);
            data.extend_from_slice(&level);
        }
    }
    let texture = gpu.device.create_texture_with_data(
        &gpu.queue,
        &wgpu::TextureDescriptor {
            label: Some("tiles"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: layers.len() as u32,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        &data,
    );
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

/// 2×2 평균. 밝기가 변하지 않게 제곱 공간에서 평균 냅니다.
fn halve(pixels: &[u8], side: u32) -> Vec<u8> {
    let next = (side / 2).max(1);
    let at = |x: u32, y: u32, c: usize| {
        let i = (y.min(side - 1) * side + x.min(side - 1)) as usize * 4 + c;
        f32::from(pixels[i])
    };
    let mut out = Vec::with_capacity((next * next * 4) as usize);
    for y in 0..next {
        for x in 0..next {
            for c in 0..4 {
                let corners = [(0, 0), (1, 0), (0, 1), (1, 1)];
                let sum: f32 =
                    corners.iter().map(|(dx, dy)| at(x * 2 + dx, y * 2 + dy, c).powi(2)).sum();
                out.push((sum / 4.0).sqrt().round() as u8);
            }
        }
    }
    out
}

pub struct SheetGpu {
    pub main: wgpu::BindGroup,
    pub shadow: wgpu::BindGroup,
}

impl SheetGpu {
    pub fn new(gpu: &Gpu, scene: &ScenePass, shadow: &ShadowPass, sheet: &SheetUpload<'_>) -> Self {
        let texture = |label, format, data: &[u8]| {
            gpu.device
                .create_texture_with_data(
                    &gpu.queue,
                    &wgpu::TextureDescriptor {
                        label: Some(label),
                        size: crate::targets::extent(sheet.size),
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format,
                        usage: wgpu::TextureUsages::TEXTURE_BINDING,
                        view_formats: &[],
                    },
                    wgpu::util::TextureDataOrder::LayerMajor,
                    data,
                )
                .create_view(&Default::default())
        };
        let color = texture("sheet", wgpu::TextureFormat::Rgba8UnormSrgb, sheet.color);
        let normal = texture("sheet normal", wgpu::TextureFormat::Rgba8Unorm, sheet.normal_glow);
        Self {
            main: scene.bind_sheet(gpu, &color, &normal),
            shadow: shadow.bind_sheet(gpu, &color),
        }
    }
}

/// 매 프레임 내용이 바뀌는 정점 버퍼. 모자라면 두 배씩 늘립니다.
pub struct Dynamic<T> {
    label: &'static str,
    buffer: wgpu::Buffer,
    capacity: usize,
    kind: PhantomData<T>,
}

impl<T: Pod> Dynamic<T> {
    pub fn new(gpu: &Gpu, label: &'static str) -> Self {
        let capacity = 256;
        Self { label, buffer: Self::allocate(gpu, label, capacity), capacity, kind: PhantomData }
    }

    fn allocate(gpu: &Gpu, label: &str, capacity: usize) -> wgpu::Buffer {
        gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: (capacity * size_of::<T>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    pub fn write(&mut self, gpu: &Gpu, items: &[T]) {
        if items.len() > self.capacity {
            self.capacity = items.len().next_power_of_two();
            self.buffer = Self::allocate(gpu, self.label, self.capacity);
        }
        if !items.is_empty() {
            gpu.queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(items));
        }
    }

    pub fn slice(&self) -> wgpu::BufferSlice<'_> {
        self.buffer.slice(..)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halving_keeps_flat_color() {
        let flat = [90, 120, 200, 255].repeat(16);
        assert_eq!(halve(&flat, 4), [90, 120, 200, 255].repeat(4));
    }
}
