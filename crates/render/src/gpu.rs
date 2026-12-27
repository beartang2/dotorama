use std::fmt;

/// 그래픽 카드 연결. 복제해도 같은 장치를 가리킵니다.
#[derive(Clone)]
pub struct Gpu {
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

#[derive(Debug)]
pub struct GpuError(String);

impl GpuError {
    pub(crate) fn new(message: String) -> Self {
        Self(message)
    }
}

impl fmt::Display for GpuError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "그래픽 장치를 쓸 수 없습니다: {}", self.0)
    }
}

impl std::error::Error for GpuError {}

impl Gpu {
    /// 창 없이 엽니다.
    pub async fn headless() -> Result<Self, GpuError> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            // OpenGL은 화면 없이 열 때 오류 기록만 남기므로 뺍니다.
            backends: wgpu::Backends::PRIMARY,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        Self::open(&instance, None).await
    }

    /// 창 화면에 그릴 수 있는 장치를 엽니다.
    pub async fn open(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
    ) -> Result<Self, GpuError> {
        let options = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface,
            ..Default::default()
        };
        // 진짜 그래픽 카드가 없으면 소프트웨어 렌더러라도 씁니다 (CI 등).
        let adapter = match instance.request_adapter(&options).await {
            Ok(adapter) => adapter,
            Err(_) => instance
                .request_adapter(&wgpu::RequestAdapterOptions {
                    force_fallback_adapter: true,
                    ..options
                })
                .await
                .map_err(|e| GpuError(e.to_string()))?,
        };
        let info = adapter.get_info();
        log::info!("그래픽: {} ({:?})", info.name, info.backend);
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("dotorama"),
                // 큰 화면을 위해 텍스처 크기 한도만 장치가 되는 만큼 올립니다.
                required_limits: wgpu::Limits::downlevel_defaults()
                    .using_resolution(adapter.limits()),
                ..Default::default()
            })
            .await
            .map_err(|e| GpuError(e.to_string()))?;
        Ok(Self { adapter, device, queue })
    }

    /// 사람이 읽는 장치 이름
    pub fn describe(&self) -> String {
        let info = self.adapter.get_info();
        format!("{} ({:?})", info.name, info.backend)
    }

    /// 텍스처를 읽어 옵니다. BGRA 형식이면 RGBA로 바꿉니다.
    pub fn read_rgba(&self, texture: &wgpu::Texture) -> Vec<u8> {
        let (width, height) = (texture.width(), texture.height());
        let row = width * 4;
        let padded = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: u64::from(padded) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: None,
                },
            },
            texture.size(),
        );
        self.queue.submit([encoder.finish()]);
        buffer.map_async(wgpu::MapMode::Read, .., |result| {
            if let Err(error) = result {
                log::error!("화면 읽기 실패: {error}");
            }
        });
        if let Err(error) = self.device.poll(wgpu::PollType::wait_indefinitely()) {
            log::error!("그래픽 장치 대기 실패: {error}");
        }
        let mut out = Vec::with_capacity((row * height) as usize);
        let view = buffer.get_mapped_range(..).expect("바로 위에서 매핑했습니다");
        for line in view.chunks_exact(padded as usize) {
            out.extend_from_slice(&line[..row as usize]);
        }
        let bgra = matches!(
            texture.format(),
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
        );
        if bgra {
            out.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p.swap(0, 2));
        }
        out
    }
}
