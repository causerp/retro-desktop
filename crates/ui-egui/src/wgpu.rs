//! Linux wgpu device configuration for eframe. Enables
//! `VULKAN_EXTERNAL_MEMORY_DMA_BUF` on the parent device so hardware
//! rendering can import worker-exported textures (§15).

use std::sync::Arc;

pub(crate) fn linux_wgpu_configuration() -> eframe::egui_wgpu::WgpuConfiguration {
    let device_descriptor: Arc<
        dyn Fn(&eframe::wgpu::Adapter) -> eframe::wgpu::DeviceDescriptor<'static> + Send + Sync,
    > = Arc::new(|adapter| {
        let info = adapter.get_info();
        log::info!(
            "parent wgpu device: adapter={:?} device_type={:?} backend={:?} driver={:?}",
            info.name,
            info.device_type,
            info.backend,
            info.driver,
        );
        let mut features = eframe::wgpu::Features::empty();
        if adapter
            .features()
            .contains(eframe::wgpu::Features::VULKAN_EXTERNAL_MEMORY_DMA_BUF)
        {
            features |= eframe::wgpu::Features::VULKAN_EXTERNAL_MEMORY_DMA_BUF;
            log::info!(
                "wgpu: enabling VULKAN_EXTERNAL_MEMORY_DMA_BUF on the parent device (required for HW render import)"
            );
        } else {
            log::warn!(
                "wgpu: adapter does not advertise VULKAN_EXTERNAL_MEMORY_DMA_BUF; HW render import will return None and the UI will stay on the CPU path"
            );
        }
        eframe::wgpu::DeviceDescriptor {
            label: Some("retro-desktop"),
            required_features: features,
            required_limits: eframe::wgpu::Limits::default(),
            ..Default::default()
        }
    });

    let mut instance_descriptor = eframe::wgpu::InstanceDescriptor::new_without_display_handle();
    instance_descriptor.backends = eframe::wgpu::Backends::VULKAN;

    let setup = eframe::egui_wgpu::WgpuSetupCreateNew {
        instance_descriptor,
        display_handle: None,
        power_preference: eframe::wgpu::PowerPreference::HighPerformance,
        native_adapter_selector: None,
        device_descriptor,
    };

    eframe::egui_wgpu::WgpuConfiguration {
        wgpu_setup: eframe::egui_wgpu::WgpuSetup::CreateNew(setup),
        ..Default::default()
    }
}
