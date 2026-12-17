use bytemuck::{Pod, Zeroable};
use egui::{ClippedPrimitive, Context, ImageData, TextureId, TexturesDelta, ViewportCommand};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::s;
use windows::Win32::Foundation::{HMODULE, HWND, RECT};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDeviceAndSwapChain, ID3D11BlendState, ID3D11Buffer, ID3D11Device,
    ID3D11DeviceContext, ID3D11InputLayout, ID3D11PixelShader, ID3D11RasterizerState,
    ID3D11RenderTargetView, ID3D11SamplerState, ID3D11ShaderResourceView, ID3D11Texture2D,
    ID3D11VertexShader, D3D11_BIND_CONSTANT_BUFFER, D3D11_BIND_INDEX_BUFFER,
    D3D11_BIND_SHADER_RESOURCE, D3D11_BIND_VERTEX_BUFFER, D3D11_BLEND_DESC,
    D3D11_BLEND_INV_DEST_ALPHA, D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_ONE, D3D11_BLEND_OP_ADD,
    D3D11_BOX, D3D11_BUFFER_DESC, D3D11_COLOR_WRITE_ENABLE_ALL, D3D11_COMPARISON_ALWAYS,
    D3D11_CPU_ACCESS_WRITE, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CULL_NONE, D3D11_FILL_SOLID,
    D3D11_FILTER_MIN_MAG_MIP_LINEAR, D3D11_INPUT_ELEMENT_DESC, D3D11_INPUT_PER_VERTEX_DATA,
    D3D11_MAPPED_SUBRESOURCE, D3D11_MAP_WRITE_DISCARD, D3D11_RASTERIZER_DESC,
    D3D11_RENDER_TARGET_BLEND_DESC, D3D11_SAMPLER_DESC, D3D11_SDK_VERSION, D3D11_SUBRESOURCE_DATA,
    D3D11_TEXTURE2D_DESC, D3D11_TEXTURE_ADDRESS_CLAMP, D3D11_USAGE_DEFAULT, D3D11_USAGE_DYNAMIC,
    D3D11_VIEWPORT,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT_R32G32_FLOAT, DXGI_FORMAT_R32_UINT, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_MODE_DESC,
    DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    IDXGISwapChain, DXGI_PRESENT, DXGI_SWAP_CHAIN_DESC, DXGI_SWAP_EFFECT_DISCARD,
    DXGI_SWAP_EFFECT_FLIP_DISCARD, DXGI_USAGE_RENDER_TARGET_OUTPUT,
};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Fullscreen, Icon, Window, WindowAttributes, WindowId};

const VS_DXBC: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/egui_vs.dxbc"));
const PS_DXBC: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/egui_ps.dxbc"));

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuVertex {
    pos: [f32; 2],
    uv: [f32; 2],
    color: [u8; 4],
}

pub trait D3dApp {
    fn ui(&mut self, ui: &mut egui::Ui);
}

pub struct WindowConfig {
    pub title: String,
    pub width: f32,
    pub height: f32,
    pub min_width: f32,
    pub min_height: f32,
    pub pos: Option<(f32, f32)>,
    pub icon_rgba: Vec<u8>,
    pub icon_size: u32,
}

#[derive(Debug, Clone, Copy)]
enum UserEvent {
    RequestRepaint(Duration),
}

struct D3dRenderer {
    device: ID3D11Device,
    ctx: ID3D11DeviceContext,
    swap_chain: IDXGISwapChain,
    rtv: Option<ID3D11RenderTargetView>,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    input_layout: ID3D11InputLayout,
    blend_state: ID3D11BlendState,
    rasterizer_state: ID3D11RasterizerState,
    sampler_state: ID3D11SamplerState,
    screen_cb: ID3D11Buffer,
    vb: Option<ID3D11Buffer>,
    vb_cap: usize,
    ib: Option<ID3D11Buffer>,
    ib_cap: usize,
    textures: HashMap<TextureId, (ID3D11Texture2D, ID3D11ShaderResourceView)>,
    width: u32,
    height: u32,
}

impl D3dRenderer {
    fn new(hwnd: HWND, width: u32, height: u32) -> Result<Self, String> {
        let w = width.max(1);
        let h = height.max(1);

        let make_desc = |effect| DXGI_SWAP_CHAIN_DESC {
            BufferDesc: DXGI_MODE_DESC {
                Width: w,
                Height: h,
                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                ..Default::default()
            },
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            OutputWindow: hwnd,
            Windowed: true.into(),
            SwapEffect: effect,
            Flags: 0,
        };

        let mut swap_chain: Option<IDXGISwapChain> = None;
        let mut device: Option<ID3D11Device> = None;
        let mut ctx: Option<ID3D11DeviceContext> = None;
        let levels = [D3D_FEATURE_LEVEL_11_0];

        let created = unsafe {
            D3D11CreateDeviceAndSwapChain(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&levels),
                D3D11_SDK_VERSION,
                Some(&make_desc(DXGI_SWAP_EFFECT_FLIP_DISCARD)),
                Some(&mut swap_chain),
                Some(&mut device),
                None,
                Some(&mut ctx),
            )
            .or_else(|_| {
                D3D11CreateDeviceAndSwapChain(
                    None,
                    D3D_DRIVER_TYPE_HARDWARE,
                    HMODULE::default(),
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                    Some(&levels),
                    D3D11_SDK_VERSION,
                    Some(&make_desc(DXGI_SWAP_EFFECT_DISCARD)),
                    Some(&mut swap_chain),
                    Some(&mut device),
                    None,
                    Some(&mut ctx),
                )
            })
        };
        created.map_err(|e| format!("D3D11CreateDeviceAndSwapChain failed: {e}"))?;

        let device = device.ok_or("Missing D3D11 device")?;
        let ctx = ctx.ok_or("Missing D3D11 context")?;
        let swap_chain = swap_chain.ok_or("Missing DXGI swap chain")?;

        let rtv = Self::create_rtv(&device, &swap_chain)?;

        let mut vs: Option<ID3D11VertexShader> = None;
        let mut ps: Option<ID3D11PixelShader> = None;
        unsafe {
            device
                .CreateVertexShader(VS_DXBC, None, Some(&mut vs))
                .map_err(|e| format!("CreateVertexShader: {e}"))?;
            device
                .CreatePixelShader(PS_DXBC, None, Some(&mut ps))
                .map_err(|e| format!("CreatePixelShader: {e}"))?;
        }
        let vs = vs.ok_or("Missing VS")?;
        let ps = ps.ok_or("Missing PS")?;

        let layout_desc = [
            D3D11_INPUT_ELEMENT_DESC {
                SemanticName: s!("POSITION"),
                SemanticIndex: 0,
                Format: DXGI_FORMAT_R32G32_FLOAT,
                InputSlot: 0,
                AlignedByteOffset: 0,
                InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                InstanceDataStepRate: 0,
            },
            D3D11_INPUT_ELEMENT_DESC {
                SemanticName: s!("TEXCOORD"),
                SemanticIndex: 0,
                Format: DXGI_FORMAT_R32G32_FLOAT,
                InputSlot: 0,
                AlignedByteOffset: 8,
                InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                InstanceDataStepRate: 0,
            },
            D3D11_INPUT_ELEMENT_DESC {
                SemanticName: s!("COLOR"),
                SemanticIndex: 0,
                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                InputSlot: 0,
                AlignedByteOffset: 16,
                InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                InstanceDataStepRate: 0,
            },
        ];
        let mut input_layout: Option<ID3D11InputLayout> = None;
        unsafe {
            device
                .CreateInputLayout(&layout_desc, VS_DXBC, Some(&mut input_layout))
                .map_err(|e| format!("CreateInputLayout: {e}"))?;
        }
        let input_layout = input_layout.ok_or("Missing input layout")?;

        let mut blend_desc = D3D11_BLEND_DESC::default();
        blend_desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
            BlendEnable: true.into(),
            SrcBlend: D3D11_BLEND_ONE,
            DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
            BlendOp: D3D11_BLEND_OP_ADD,
            SrcBlendAlpha: D3D11_BLEND_INV_DEST_ALPHA,
            DestBlendAlpha: D3D11_BLEND_ONE,
            BlendOpAlpha: D3D11_BLEND_OP_ADD,
            RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
        };
        let mut blend_state: Option<ID3D11BlendState> = None;
        unsafe {
            device
                .CreateBlendState(&blend_desc, Some(&mut blend_state))
                .map_err(|e| format!("CreateBlendState: {e}"))?;
        }
        let blend_state = blend_state.ok_or("Missing blend state")?;

        let rast_desc = D3D11_RASTERIZER_DESC {
            FillMode: D3D11_FILL_SOLID,
            CullMode: D3D11_CULL_NONE,
            ScissorEnable: true.into(),
            DepthClipEnable: false.into(),
            ..Default::default()
        };
        let mut rasterizer_state: Option<ID3D11RasterizerState> = None;
        unsafe {
            device
                .CreateRasterizerState(&rast_desc, Some(&mut rasterizer_state))
                .map_err(|e| format!("CreateRasterizerState: {e}"))?;
        }
        let rasterizer_state = rasterizer_state.ok_or("Missing rasterizer state")?;

        let samp_desc = D3D11_SAMPLER_DESC {
            Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
            AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
            ComparisonFunc: D3D11_COMPARISON_ALWAYS,
            MaxLOD: f32::MAX,
            ..Default::default()
        };
        let mut sampler_state: Option<ID3D11SamplerState> = None;
        unsafe {
            device
                .CreateSamplerState(&samp_desc, Some(&mut sampler_state))
                .map_err(|e| format!("CreateSamplerState: {e}"))?;
        }
        let sampler_state = sampler_state.ok_or("Missing sampler state")?;

        let cb_desc = D3D11_BUFFER_DESC {
            ByteWidth: 16,
            Usage: D3D11_USAGE_DYNAMIC,
            BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
            CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
            ..Default::default()
        };
        let mut screen_cb: Option<ID3D11Buffer> = None;
        unsafe {
            device
                .CreateBuffer(&cb_desc, None, Some(&mut screen_cb))
                .map_err(|e| format!("CreateBuffer CB: {e}"))?;
        }
        let screen_cb = screen_cb.ok_or("Missing screen CB")?;

        Ok(Self {
            device,
            ctx,
            swap_chain,
            rtv: Some(rtv),
            vs,
            ps,
            input_layout,
            blend_state,
            rasterizer_state,
            sampler_state,
            screen_cb,
            vb: None,
            vb_cap: 0,
            ib: None,
            ib_cap: 0,
            textures: HashMap::new(),
            width: w,
            height: h,
        })
    }

    fn create_rtv(
        device: &ID3D11Device,
        swap_chain: &IDXGISwapChain,
    ) -> Result<ID3D11RenderTargetView, String> {
        unsafe {
            let back_buf: ID3D11Texture2D = swap_chain
                .GetBuffer(0)
                .map_err(|e| format!("GetBuffer(0): {e}"))?;
            let mut rtv: Option<ID3D11RenderTargetView> = None;
            device
                .CreateRenderTargetView(&back_buf, None, Some(&mut rtv))
                .map_err(|e| format!("CreateRenderTargetView: {e}"))?;
            rtv.ok_or_else(|| "Missing RTV".to_owned())
        }
    }

    fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 || (width == self.width && height == self.height) {
            return;
        }
        self.width = width;
        self.height = height;
        unsafe {
            self.ctx.OMSetRenderTargets(None, None);
        }
        self.rtv = None;
        unsafe {
            if self
                .swap_chain
                .ResizeBuffers(
                    0,
                    width,
                    height,
                    DXGI_FORMAT_R8G8B8A8_UNORM,
                    Default::default(),
                )
                .is_ok()
            {
                self.rtv = Self::create_rtv(&self.device, &self.swap_chain).ok();
            }
        }
    }

    fn apply_textures_delta(&mut self, delta: &TexturesDelta) {
        for (id, img_delta) in &delta.set {
            let (w, h, pixels): (u32, u32, Vec<u8>) = match &img_delta.image {
                ImageData::Color(c) => {
                    let mut buf = Vec::with_capacity(c.pixels.len() * 4);
                    for px in &c.pixels {
                        buf.extend_from_slice(&px.to_array());
                    }
                    (c.width() as u32, c.height() as u32, buf)
                }
            };

            if let Some([x, y]) = img_delta.pos {
                if let Some((tex, _)) = self.textures.get(id) {
                    let bx = D3D11_BOX {
                        left: x as u32,
                        top: y as u32,
                        front: 0,
                        right: x as u32 + w,
                        bottom: y as u32 + h,
                        back: 1,
                    };
                    unsafe {
                        self.ctx.UpdateSubresource(
                            tex,
                            0,
                            Some(&bx),
                            pixels.as_ptr() as *const _,
                            w * 4,
                            0,
                        );
                    }
                }
            } else {
                let desc = D3D11_TEXTURE2D_DESC {
                    Width: w.max(1),
                    Height: h.max(1),
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC {
                        Count: 1,
                        Quality: 0,
                    },
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                    ..Default::default()
                };
                let init = D3D11_SUBRESOURCE_DATA {
                    pSysMem: pixels.as_ptr() as *const _,
                    SysMemPitch: w * 4,
                    SysMemSlicePitch: 0,
                };
                unsafe {
                    let mut tex: Option<ID3D11Texture2D> = None;
                    if self
                        .device
                        .CreateTexture2D(&desc, Some(&init), Some(&mut tex))
                        .is_ok()
                    {
                        if let Some(tex) = tex {
                            let mut srv: Option<ID3D11ShaderResourceView> = None;
                            if self
                                .device
                                .CreateShaderResourceView(&tex, None, Some(&mut srv))
                                .is_ok()
                            {
                                if let Some(srv) = srv {
                                    self.textures.insert(*id, (tex, srv));
                                }
                            }
                        }
                    }
                }
            }
        }

        for id in &delta.free {
            self.textures.remove(id);
        }
    }

    fn ensure_buffers(&mut self, vert_count: usize, idx_count: usize) {
        if vert_count > self.vb_cap {
            let cap = vert_count.next_power_of_two().max(1024);
            let desc = D3D11_BUFFER_DESC {
                ByteWidth: (cap * std::mem::size_of::<GpuVertex>()) as u32,
                Usage: D3D11_USAGE_DYNAMIC,
                BindFlags: D3D11_BIND_VERTEX_BUFFER.0 as u32,
                CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                ..Default::default()
            };
            let mut buf: Option<ID3D11Buffer> = None;
            unsafe {
                if self
                    .device
                    .CreateBuffer(&desc, None, Some(&mut buf))
                    .is_ok()
                {
                    self.vb = buf;
                    self.vb_cap = cap;
                }
            }
        }
        if idx_count > self.ib_cap {
            let cap = idx_count.next_power_of_two().max(2048);
            let desc = D3D11_BUFFER_DESC {
                ByteWidth: (cap * std::mem::size_of::<u32>()) as u32,
                Usage: D3D11_USAGE_DYNAMIC,
                BindFlags: D3D11_BIND_INDEX_BUFFER.0 as u32,
                CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                ..Default::default()
            };
            let mut buf: Option<ID3D11Buffer> = None;
            unsafe {
                if self
                    .device
                    .CreateBuffer(&desc, None, Some(&mut buf))
                    .is_ok()
                {
                    self.ib = buf;
                    self.ib_cap = cap;
                }
            }
        }
    }

    fn render(&mut self, primitives: &[ClippedPrimitive], pixels_per_point: f32) {
        let Some(rtv) = self.rtv.clone() else {
            return;
        };

        let mut verts: Vec<GpuVertex> = Vec::new();
        let mut indices: Vec<u32> = Vec::new();
        let mut draw_calls: Vec<(RECT, TextureId, u32, u32, i32)> = Vec::new();

        for cp in primitives {
            if let egui::epaint::Primitive::Mesh(mesh) = &cp.primitive {
                if mesh.vertices.is_empty() || mesh.indices.is_empty() {
                    continue;
                }
                let base_vertex = verts.len() as i32;
                let start_index = indices.len() as u32;
                for v in &mesh.vertices {
                    verts.push(GpuVertex {
                        pos: [v.pos.x, v.pos.y],
                        uv: [v.uv.x, v.uv.y],
                        color: v.color.to_array(),
                    });
                }
                indices.extend_from_slice(&mesh.indices);

                let clip = cp.clip_rect;
                let left =
                    ((clip.min.x * pixels_per_point).round() as i32).clamp(0, self.width as i32);
                let top =
                    ((clip.min.y * pixels_per_point).round() as i32).clamp(0, self.height as i32);
                let right =
                    ((clip.max.x * pixels_per_point).round() as i32).clamp(left, self.width as i32);
                let bottom =
                    ((clip.max.y * pixels_per_point).round() as i32).clamp(top, self.height as i32);

                if right > left && bottom > top {
                    draw_calls.push((
                        RECT {
                            left,
                            top,
                            right,
                            bottom,
                        },
                        mesh.texture_id,
                        mesh.indices.len() as u32,
                        start_index,
                        base_vertex,
                    ));
                }
            }
        }

        self.ensure_buffers(verts.len(), indices.len());

        unsafe {
            // Update screen size constant buffer (in egui logical points)
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            if self
                .ctx
                .Map(
                    &self.screen_cb,
                    0,
                    D3D11_MAP_WRITE_DISCARD,
                    0,
                    Some(&mut mapped),
                )
                .is_ok()
            {
                let data = [
                    self.width as f32 / pixels_per_point,
                    self.height as f32 / pixels_per_point,
                    0.0_f32,
                    0.0_f32,
                ];
                std::ptr::copy_nonoverlapping(data.as_ptr(), mapped.pData as *mut f32, 4);
                self.ctx.Unmap(&self.screen_cb, 0);
            }

            if !verts.is_empty() {
                if let Some(ref vb) = self.vb {
                    let mut m = D3D11_MAPPED_SUBRESOURCE::default();
                    if self
                        .ctx
                        .Map(vb, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut m))
                        .is_ok()
                    {
                        std::ptr::copy_nonoverlapping(
                            verts.as_ptr(),
                            m.pData as *mut GpuVertex,
                            verts.len(),
                        );
                        self.ctx.Unmap(vb, 0);
                    }
                }
            }
            if !indices.is_empty() {
                if let Some(ref ib) = self.ib {
                    let mut m = D3D11_MAPPED_SUBRESOURCE::default();
                    if self
                        .ctx
                        .Map(ib, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut m))
                        .is_ok()
                    {
                        std::ptr::copy_nonoverlapping(
                            indices.as_ptr(),
                            m.pData as *mut u32,
                            indices.len(),
                        );
                        self.ctx.Unmap(ib, 0);
                    }
                }
            }

            let clear = [0.11_f32, 0.08, 0.08, 1.0];
            self.ctx.ClearRenderTargetView(&rtv, &clear);
            self.ctx.OMSetRenderTargets(Some(&[Some(rtv)]), None);

            let vp = D3D11_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: 0.0,
                Width: self.width as f32,
                Height: self.height as f32,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            };
            self.ctx.RSSetViewports(Some(&[vp]));
            self.ctx
                .IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            self.ctx.IASetInputLayout(&self.input_layout);

            let stride = std::mem::size_of::<GpuVertex>() as u32;
            let offset = 0u32;
            if let Some(ref vb) = self.vb {
                self.ctx.IASetVertexBuffers(
                    0,
                    1,
                    Some(&Some(vb.clone())),
                    Some(&stride),
                    Some(&offset),
                );
            }
            if let Some(ref ib) = self.ib {
                self.ctx.IASetIndexBuffer(ib, DXGI_FORMAT_R32_UINT, 0);
            }

            self.ctx.VSSetShader(&self.vs, None);
            self.ctx
                .VSSetConstantBuffers(0, Some(&[Some(self.screen_cb.clone())]));
            self.ctx.PSSetShader(&self.ps, None);
            self.ctx
                .PSSetSamplers(0, Some(&[Some(self.sampler_state.clone())]));
            self.ctx
                .OMSetBlendState(&self.blend_state, None, 0xFFFF_FFFF);
            self.ctx.RSSetState(&self.rasterizer_state);

            for (scissor, tex_id, count, start_idx, base_vert) in draw_calls {
                if let Some((_, srv)) = self.textures.get(&tex_id) {
                    self.ctx.RSSetScissorRects(Some(&[scissor]));
                    self.ctx.PSSetShaderResources(0, Some(&[Some(srv.clone())]));
                    self.ctx.DrawIndexed(count, start_idx, base_vert);
                }
            }

            let _ = self.swap_chain.Present(1, DXGI_PRESENT(0));
        }
    }
}

struct Runner<A: D3dApp, F: FnOnce(Context) -> A> {
    cfg: WindowConfig,
    factory: Option<F>,
    proxy: EventLoopProxy<UserEvent>,
    window: Option<Arc<Window>>,
    egui_ctx: Context,
    egui_state: Option<egui_winit::State>,
    renderer: Option<D3dRenderer>,
    app: Option<A>,
    next_repaint: Option<Instant>,
}

impl<A: D3dApp, F: FnOnce(Context) -> A> ApplicationHandler<UserEvent> for Runner<A, F> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let monitors: Vec<MonitorRect> = event_loop
            .available_monitors()
            .map(|m| {
                let pos = m.position();
                let size = m.size();
                MonitorRect {
                    x: pos.x,
                    y: pos.y,
                    width: size.width,
                    height: size.height,
                    scale_factor: m.scale_factor(),
                }
            })
            .collect();
        let primary_idx = event_loop.primary_monitor().and_then(|pm| {
            let p_pos = pm.position();
            let p_size = pm.size();
            monitors
                .iter()
                .position(|m| m.x == p_pos.x && m.y == p_pos.y && m.width == p_size.width && m.height == p_size.height)
        });
        let placement = resolve_window_placement(
            self.cfg.pos,
            self.cfg.width,
            self.cfg.height,
            self.cfg.min_width,
            self.cfg.min_height,
            &monitors,
            primary_idx,
        );

        let mut attrs = WindowAttributes::default()
            .with_title(self.cfg.title.clone())
            .with_inner_size(LogicalSize::new(placement.width, placement.height))
            .with_min_inner_size(LogicalSize::new(self.cfg.min_width, self.cfg.min_height));
        if let Some((x, y)) = placement.pos {
            attrs = attrs.with_position(PhysicalPosition::new(x, y));
        }
        if let Ok(icon) = Icon::from_rgba(
            self.cfg.icon_rgba.clone(),
            self.cfg.icon_size,
            self.cfg.icon_size,
        ) {
            attrs = attrs.with_window_icon(Some(icon));
        }

        let window = Arc::new(
            event_loop
                .create_window(attrs)
                .expect("failed to create window"),
        );

        let hwnd = match window.window_handle().expect("window handle").as_raw() {
            RawWindowHandle::Win32(h) => HWND(h.hwnd.get() as *mut _),
            _ => panic!("expected Win32 HWND"),
        };
        let size = window.inner_size();
        let renderer =
            D3dRenderer::new(hwnd, size.width, size.height).expect("failed to init D3D11");

        let egui_state = egui_winit::State::new(
            self.egui_ctx.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            None,
        );

        let proxy = self.proxy.clone();
        self.egui_ctx.set_request_repaint_callback(move |info| {
            let _ = proxy.send_event(UserEvent::RequestRepaint(info.delay));
        });

        if let Some(factory) = self.factory.take() {
            self.app = Some(factory(self.egui_ctx.clone()));
        }

        window.request_redraw();
        self.window = Some(window);
        self.egui_state = Some(egui_state);
        self.renderer = Some(renderer);
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: UserEvent) {
        let UserEvent::RequestRepaint(delay) = event;
        if delay.is_zero() {
            if let Some(ref w) = self.window {
                w.request_redraw();
            }
        } else {
            let target = Instant::now() + delay;
            self.next_repaint = Some(match self.next_repaint {
                Some(prev) => prev.min(target),
                None => target,
            });
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(window) = self.window.as_ref().cloned() else {
            return;
        };

        if let Some(ref mut egui_state) = self.egui_state {
            let resp = egui_state.on_window_event(&window, &event);
            if resp.repaint {
                window.request_redraw();
            }
        }

        match event {
            WindowEvent::CloseRequested => {
                self.app = None;
                event_loop.exit();
            }
            WindowEvent::Resized(new_size) => {
                if let Some(ref mut renderer) = self.renderer {
                    renderer.resize(new_size.width, new_size.height);
                }
                window.request_redraw();
            }
            WindowEvent::RedrawRequested => {
                self.next_repaint = None;
                let (Some(ref mut egui_state), Some(ref mut renderer), Some(ref mut app)) = (
                    self.egui_state.as_mut(),
                    self.renderer.as_mut(),
                    self.app.as_mut(),
                ) else {
                    return;
                };

                let raw_input = egui_state.take_egui_input(&window);
                let full_output = self.egui_ctx.run_ui(raw_input, |ui| {
                    app.ui(ui);
                });

                egui_state.handle_platform_output(&window, full_output.platform_output);

                // Handle root viewport commands (Title, Fullscreen, Close)
                if let Some(vp_out) = full_output.viewport_output.get(&egui::ViewportId::ROOT) {
                    for cmd in &vp_out.commands {
                        match cmd {
                            ViewportCommand::Title(t) => window.set_title(t),
                            ViewportCommand::Fullscreen(fs) => {
                                window.set_fullscreen(if *fs {
                                    Some(Fullscreen::Borderless(None))
                                } else {
                                    None
                                });
                            }
                            ViewportCommand::Close => {
                                self.app = None;
                                event_loop.exit();
                                return;
                            }
                            _ => {}
                        }
                    }
                    if vp_out.repaint_delay.is_zero() {
                        window.request_redraw();
                    } else if vp_out.repaint_delay < Duration::from_secs(3600) {
                        self.next_repaint = Some(Instant::now() + vp_out.repaint_delay);
                    }
                }

                let ppp = full_output.pixels_per_point;
                let primitives = self.egui_ctx.tessellate(full_output.shapes, ppp);
                renderer.apply_textures_delta(&full_output.textures_delta);
                renderer.render(&primitives, ppp);
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(when) = self.next_repaint {
            if Instant::now() >= when {
                self.next_repaint = None;
                if let Some(ref w) = self.window {
                    w.request_redraw();
                }
            } else {
                event_loop.set_control_flow(ControlFlow::WaitUntil(when));
                return;
            }
        }
        event_loop.set_control_flow(ControlFlow::Wait);
    }
}

pub fn run<A: D3dApp + 'static>(cfg: WindowConfig, factory: impl FnOnce(Context) -> A + 'static) {
    let event_loop = EventLoop::<UserEvent>::with_user_event()
        .build()
        .expect("failed to build winit event loop");
    let proxy = event_loop.create_proxy();
    let mut runner = Runner {
        cfg,
        factory: Some(factory),
        proxy,
        window: None,
        egui_ctx: Context::default(),
        egui_state: None,
        renderer: None,
        app: None,
        next_repaint: None,
    };
    let _ = event_loop.run_app(&mut runner);
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct MonitorRect {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    scale_factor: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ResolvedWindowPlacement {
    width: f32,
    height: f32,
    pos: Option<(i32, i32)>,
}

fn is_window_visible_on_monitor(px: i32, py: i32, pw: i32, ph: i32, m: &MonitorRect) -> bool {
    let mon_right = m.x.saturating_add(m.width as i32);
    let mon_bottom = m.y.saturating_add(m.height as i32);
    let win_right = px.saturating_add(pw);
    let win_bottom = py.saturating_add(ph);

    let overlap_x = win_right.min(mon_right) - px.max(m.x);
    let overlap_y = win_bottom.min(mon_bottom) - py.max(m.y);
    let title_bar_accessible = py >= m.y.saturating_sub(16) && py <= mon_bottom.saturating_sub(40);

    overlap_x >= 100 && overlap_y >= 40 && title_bar_accessible
}

fn resolve_window_placement(
    saved_pos: Option<(f32, f32)>,
    width: f32,
    height: f32,
    min_width: f32,
    min_height: f32,
    monitors: &[MonitorRect],
    primary_idx: Option<usize>,
) -> ResolvedWindowPlacement {
    let base_w = if width.is_finite() {
        width.max(min_width)
    } else {
        min_width
    };
    let base_h = if height.is_finite() {
        height.max(min_height)
    } else {
        min_height
    };

    if monitors.is_empty() {
        return ResolvedWindowPlacement {
            width: base_w,
            height: base_h,
            pos: None,
        };
    }

    let primary = primary_idx
        .and_then(|i| monitors.get(i))
        .unwrap_or(&monitors[0]);
    let primary_scale = if primary.scale_factor.is_finite() && primary.scale_factor > 0.0 {
        primary.scale_factor
    } else {
        1.0
    };

    if let Some((x, y)) = saved_pos {
        if x.is_finite() && y.is_finite() {
            let px = (x as f64 * primary_scale).round() as i32;
            let py = (y as f64 * primary_scale).round() as i32;
            let pw = (base_w as f64 * primary_scale).round() as i32;
            let ph = (base_h as f64 * primary_scale).round() as i32;

            if monitors
                .iter()
                .any(|m| is_window_visible_on_monitor(px, py, pw, ph, m))
            {
                return ResolvedWindowPlacement {
                    width: base_w,
                    height: base_h,
                    pos: Some((px, py)),
                };
            }
        }
    }

    let mon_w = (primary.width as f64 / primary_scale) as f32;
    let mon_h = (primary.height as f64 / primary_scale) as f32;
    let clamped_w = if base_w > mon_w {
        (mon_w - 40.0).max(min_width).min(mon_w)
    } else {
        base_w
    };
    let clamped_h = if base_h > mon_h {
        (mon_h - 60.0).max(min_height).min(mon_h)
    } else {
        base_h
    };

    if saved_pos.is_none() {
        return ResolvedWindowPlacement {
            width: clamped_w,
            height: clamped_h,
            pos: None,
        };
    }

    let pw = (clamped_w as f64 * primary_scale).round() as i32;
    let ph = (clamped_h as f64 * primary_scale).round() as i32;
    let cx = primary.x + ((primary.width as i32 - pw) / 2).max(0);
    let cy = primary.y + ((primary.height as i32 - ph) / 2).max(0);

    ResolvedWindowPlacement {
        width: clamped_w,
        height: clamped_h,
        pos: Some((cx, cy)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mon(x: i32, y: i32, width: u32, height: u32, scale_factor: f64) -> MonitorRect {
        MonitorRect {
            x,
            y,
            width,
            height,
            scale_factor,
        }
    }

    #[test]
    fn falls_back_to_remaining_monitor_when_right_monitor_unplugged() {
        // Previously on monitor A at x=2100; monitor A unplugged, only monitor B (0..1920) remains.
        let monitors = [mon(0, 0, 1920, 1080, 1.0)];
        let res = resolve_window_placement(
            Some((2100.0, 120.0)),
            1120.0,
            740.0,
            480.0,
            360.0,
            &monitors,
            Some(0),
        );
        assert_eq!(res.pos, Some((400, 170)));
        assert_eq!(res.width, 1120.0);
        assert_eq!(res.height, 740.0);
    }

    #[test]
    fn falls_back_when_left_monitor_unplugged() {
        // Previously on left monitor A at x=-1500; monitor A unplugged, only monitor B remains.
        let monitors = [mon(0, 0, 1920, 1080, 1.0)];
        let res = resolve_window_placement(
            Some((-1500.0, 100.0)),
            1120.0,
            740.0,
            480.0,
            360.0,
            &monitors,
            Some(0),
        );
        assert_eq!(res.pos, Some((400, 170)));
    }

    #[test]
    fn preserves_position_when_left_monitor_is_still_connected() {
        let monitors = [mon(-1920, 0, 1920, 1080, 1.0), mon(0, 0, 1920, 1080, 1.0)];
        let res = resolve_window_placement(
            Some((-1500.0, 100.0)),
            1120.0,
            740.0,
            480.0,
            360.0,
            &monitors,
            Some(1),
        );
        assert_eq!(res.pos, Some((-1500, 100)));
    }

    #[test]
    fn recovers_from_minimized_windows_offscreen_coordinates() {
        let monitors = [mon(0, 0, 1920, 1080, 1.0)];
        let res = resolve_window_placement(
            Some((-32000.0, -32000.0)),
            1120.0,
            740.0,
            480.0,
            360.0,
            &monitors,
            Some(0),
        );
        assert_eq!(res.pos, Some((400, 170)));
    }

    #[test]
    fn clamps_oversized_window_to_smaller_remaining_monitor() {
        let monitors = [mon(0, 0, 1366, 768, 1.0)];
        let res = resolve_window_placement(
            Some((2000.0, 100.0)),
            2000.0,
            1200.0,
            480.0,
            360.0,
            &monitors,
            Some(0),
        );
        assert_eq!(res.width, 1326.0);
        assert_eq!(res.height, 708.0);
        assert_eq!(res.pos, Some((20, 30)));
    }

    #[test]
    fn handles_high_dpi_fallback_centering() {
        // 1920x1080 physical at 150% scaling = 1280x720 logical
        let monitors = [mon(0, 0, 1920, 1080, 1.5)];
        let res = resolve_window_placement(
            Some((2000.0, 100.0)),
            1120.0,
            740.0,
            480.0,
            360.0,
            &monitors,
            Some(0),
        );
        // height 740 > 720 -> clamped to 660 logical (990 physical)
        assert_eq!(res.width, 1120.0);
        assert_eq!(res.height, 660.0);
        assert_eq!(res.pos, Some((120, 45)));
    }

    #[test]
    fn leaves_position_unset_on_first_launch() {
        let monitors = [mon(0, 0, 1920, 1080, 1.0)];
        let res = resolve_window_placement(None, 1120.0, 740.0, 480.0, 360.0, &monitors, Some(0));
        assert_eq!(res.pos, None);
    }
}
