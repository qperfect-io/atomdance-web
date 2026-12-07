// Copyright (c) 2025-2026 QPerfect SAS
// SPDX-License-Identifier: Apache-2.0

use wasm_bindgen::JsValue;
use web_sys::HtmlCanvasElement;

/// Manages a WebGPU (or WebGL2 if no WebGPU) surface backed by an HTML canvas element.
pub struct Canvas {
    pub surface: wgpu::Surface<'static>,
    pub config: wgpu::SurfaceConfiguration,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    // Keeps the canvas element alive for the surface's lifetime — the
    // surface holds a non-owning reference, so dropping the element
    // before the surface would invalidate it.
    #[allow(dead_code)]
    pub canvas_el: HtmlCanvasElement,
}

impl Canvas {
    /// WebGPU when the browser has a usable adapter, WebGL2 otherwise.
    pub async fn new(canvas: HtmlCanvasElement) -> Result<Self, JsValue> {
        let (surface, adapter) = match Self::webgpu(&canvas).await {
            Ok(found) => found,
            Err(webgpu) => Self::webgl2(&canvas).await.map_err(|webgl2| {
                JsValue::from_str(&format!("no WebGPU ({webgpu}) and no WebGL2 ({webgl2})"))
            })?,
        };
        log::info!("atomdance: rendering with {:?}", adapter.get_info().backend);

        // WebGL2 cannot meet WebGPU's default limits; ask only for what it has.
        let required_limits = if adapter.get_info().backend == wgpu::Backend::Gl {
            wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits())
        } else {
            wgpu::Limits::default()
        };
        let (device, queue): (wgpu::Device, wgpu::Queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                required_limits,
                ..Default::default()
            })
            .await
            .map_err(|e| JsValue::from_str(&format!("failed to create device: {e}")))?;

        let width = canvas.width().max(1);
        let height = canvas.height().max(1);
        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .find(|f| f.is_srgb())
            .copied()
            .unwrap_or(caps.formats[0]);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width,
            height,
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&device, &config);

        Ok(Self {
            surface,
            config,
            device,
            queue,
            canvas_el: canvas,
        })
    }

    // A canvas keeps the first context type it hands out, so the WebGPU path asks for an
    // adapter before touching the canvas: a browser that exposes `navigator.gpu` but has no
    // adapter must leave the canvas free for WebGL2.
    async fn webgpu(
        canvas: &HtmlCanvasElement,
    ) -> Result<(wgpu::Surface<'static>, wgpu::Adapter), String> {
        let instance = Self::instance(wgpu::Backends::BROWSER_WEBGPU);
        let adapter = instance
            .request_adapter(&Self::adapter_options(None))
            .await
            .map_err(|e| e.to_string())?;
        let surface = instance
            .create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone()))
            .map_err(|e| e.to_string())?;
        Ok((surface, adapter))
    }

    // On WebGL2 the adapter comes from the canvas' context, so the surface goes first.
    async fn webgl2(
        canvas: &HtmlCanvasElement,
    ) -> Result<(wgpu::Surface<'static>, wgpu::Adapter), String> {
        let instance = Self::instance(wgpu::Backends::GL);
        let surface = instance
            .create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone()))
            .map_err(|e| e.to_string())?;
        let adapter = instance
            .request_adapter(&Self::adapter_options(Some(&surface)))
            .await
            .map_err(|e| e.to_string())?;
        Ok((surface, adapter))
    }

    fn instance(backends: wgpu::Backends) -> wgpu::Instance {
        wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        })
    }

    fn adapter_options<'a>(
        surface: Option<&'a wgpu::Surface<'static>>,
    ) -> wgpu::RequestAdapterOptions<'a, 'static> {
        wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
    }

    pub fn width(&self) -> u32 {
        self.config.width
    }

    pub fn height(&self) -> u32 {
        self.config.height
    }
}
