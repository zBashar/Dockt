//! The moving wallpapers of space. They are no videos: real pictures from space (`space/`, where each comes from is in
//! `space/SOURCES.md`) are laid on globes and into the distance, and the graphics card lights and turns them for the
//! very screen they are on (`space/space.fx`). So they are sharp on a very wide screen, never begin again with a jump,
//! and cost next to nothing. All screens share one set of pictures.
use crate::base::*;
use std::cell::RefCell;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::core::*;

/// One scene: its name in the settings, what people read, a small still of it, and its pictures. A picture of three
/// files has one of them in each colour: they are no colours but a ground and how steep it is.
pub struct Scene {
    pub name: &'static str,
    pub title: &'static str,
    pub still: &'static [u8],
    maps: &'static [&'static [&'static [u8]]],
}

macro_rules! file {
    ($name:literal) => {
        include_bytes!(concat!("space/", $name, ".jpg")) as &[u8]
    };
}

pub const SCENES: [Scene; 5] = [
    Scene { name: "moon", title: "Moon", still: file!("still-moon"), maps: &[&[file!("moon"), file!("moon-east"), file!("moon-north")]] },
    Scene { name: "earth", title: "Earth", still: file!("still-earth"), maps: &[&[file!("earth-day")], &[file!("earth-night")], &[file!("earth-clouds")]] },
    Scene { name: "jupiter", title: "Jupiter", still: file!("still-jupiter"), maps: &[&[file!("jupiter")]] },
    Scene { name: "carina", title: "Carina Nebula", still: file!("still-carina"), maps: &[&[file!("carina")]] },
    Scene { name: "milky way", title: "Milky Way", still: file!("still-milky-way"), maps: &[&[file!("milky-way")]] },
];

pub fn number(name: &str) -> Option<usize> {
    SCENES.iter().position(|s| s.name == name)
}

/// What stands around `space.fx` for the graphics card.
const HEAD: &str = "Texture2D map0 : register(t0); Texture2D map1 : register(t1); Texture2D map2 : register(t2);
SamplerState around : register(s0);
cbuffer Now : register(b0) { float2 size; float now; float unused; };
#define TEXG(n, uv, dx, dy) map##n.SampleGrad(around, uv, dx, dy)
#define TEXL(n, uv, l) map##n.SampleLevel(around, uv, l)
";
const FOOT: &str = "
float4 whole(uint i : SV_VertexID) : SV_Position { return float4(i == 1 ? 3.0 : -1.0, i == 2 ? -3.0 : 1.0, 0.0, 1.0); }
float4 main(float4 at : SV_Position) : SV_Target { return shown(at.xy, size, now); }
";

/// The graphics card, and the scene that is on it.
struct Card {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    scene: usize,
    /// This PC has no graphics card that can do it: Windows reckons the picture on the processor. Then it is made half
    /// as wide and high, and is waited for, so that `live.rs` knows what it costs and gives everything else its room.
    slow: Option<ID3D11Query>,
    whole: ID3D11VertexShader,
    paint: ID3D11PixelShader,
    maps: Vec<Option<ID3D11ShaderResourceView>>,
    around: ID3D11SamplerState,
    now: ID3D11Buffer,
}

thread_local! {
    static CARD: RefCell<Option<Card>> = const { RefCell::new(None) };
}

fn lost() -> Error {
    Error::from_hresult(E_FAIL)
}

/// Windows' own translator of such texts, a part of every Windows since 8.1.
fn translate(text: &str, entry: PCSTR, kind: PCSTR) -> Result<ID3DBlob> {
    type Compile = unsafe extern "system" fn(*const u8, usize, PCSTR, *const std::ffi::c_void, *const std::ffi::c_void, PCSTR, PCSTR, u32, u32, *mut Option<ID3DBlob>, *mut Option<ID3DBlob>) -> HRESULT;
    unsafe {
        let library = LoadLibraryW(w!("d3dcompiler_47.dll"))?;
        let compile: Compile = std::mem::transmute(GetProcAddress(library, s!("D3DCompile")).ok_or_else(lost)?);
        let (mut code, mut said) = (None, None);
        let done = compile(text.as_ptr(), text.len(), PCSTR::null(), std::ptr::null(), std::ptr::null(), entry, kind, 1 << 15, 0, &mut code, &mut said);
        if done.is_err() && let Some(said) = said {
            let words = std::slice::from_raw_parts(said.GetBufferPointer() as *const u8, said.GetBufferSize());
            _ = std::fs::write(join(&crate::settings::folder(), "space-error.txt"), words);
        }
        code.ok_or_else(lost)
    }
}

fn bytes(blob: &ID3DBlob) -> &[u8] {
    unsafe { std::slice::from_raw_parts(blob.GetBufferPointer() as *const u8, blob.GetBufferSize()) }
}

/// The pixels of a picture, one after the other in blue, green, red.
fn open(files: &[&[u8]]) -> Option<Picture> {
    let mut whole = crate::media::decode(files[0], u32::MAX)?;
    if files.len() == 3 {
        // The first file is read as red, the next as green, the last as blue.
        for (n, file) in files.iter().enumerate().skip(1) {
            let part = crate::media::decode(file, u32::MAX)?;
            if (part.width, part.height) != (whole.width, whole.height) {
                return None;
            }
            for (to, from) in whole.pixels.chunks_exact_mut(4).zip(part.pixels.chunks_exact(4)) {
                to[2 - n] = from[0];
            }
        }
    }
    Some(whole)
}

impl Card {
    fn new(scene: usize) -> Result<Card> {
        unsafe {
            let (mut device, mut context) = (None, None);
            let mut slow = false;
            for kind in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
                slow = kind == D3D_DRIVER_TYPE_WARP;
                if D3D11CreateDevice(None, kind, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, Some(&[D3D_FEATURE_LEVEL_11_0]), D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context)).is_ok() {
                    break;
                }
            }
            let (device, context): (ID3D11Device, ID3D11DeviceContext) = (device.ok_or_else(lost)?, context.ok_or_else(lost)?);
            // A PC without a card may still name Windows' own processor drawing ("Basic Render") as one.
            let adapter = device.cast::<IDXGIDevice>()?.GetAdapter()?.GetDesc()?;
            slow |= adapter.VendorId == 0x1414;
            let mut done = None;
            if slow {
                device.CreateQuery(&D3D11_QUERY_DESC { Query: D3D11_QUERY_EVENT, MiscFlags: 0 }, Some(&mut done))?;
            }
            // Never more than one picture waits for the card: a slow one is noticed, and gets fewer to draw.
            device.cast::<IDXGIDevice1>()?.SetMaximumFrameLatency(1)?;
            let mut maps = Vec::new();
            let mut about = (1, 1);
            for files in SCENES[scene].maps {
                let picture = open(files).ok_or_else(lost)?;
                about = (picture.width as u32, picture.height as u32);
                let sort = D3D11_TEXTURE2D_DESC {
                    Width: about.0,
                    Height: about.1,
                    MipLevels: 0,
                    ArraySize: 1,
                    Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
                    CPUAccessFlags: 0,
                    MiscFlags: D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32,
                };
                let (mut map, mut view) = (None, None);
                device.CreateTexture2D(&sort, None, Some(&mut map))?;
                let map = map.ok_or_else(lost)?;
                context.UpdateSubresource(&map, 0, None, picture.pixels.as_ptr() as *const _, about.0 * 4, 0);
                device.CreateShaderResourceView(&map, None, Some(&mut view))?;
                context.GenerateMips(view.as_ref().ok_or_else(lost)?);
                maps.push(view);
            }
            let text = format!("#define SCENE {scene}\n#define PICTURE {:.6}\n#define TALL {:.1}\n{HEAD}{}{FOOT}", about.0 as f32 / about.1 as f32, about.1 as f32, include_str!("space/space.fx"));
            let (mut whole, mut paint, mut around, mut now) = (None, None, None, None);
            device.CreateVertexShader(bytes(&translate(&text, s!("whole"), s!("vs_5_0"))?), None, Some(&mut whole))?;
            device.CreatePixelShader(bytes(&translate(&text, s!("main"), s!("ps_5_0"))?), None, Some(&mut paint))?;
            let how = D3D11_SAMPLER_DESC { Filter: D3D11_FILTER_ANISOTROPIC, AddressU: D3D11_TEXTURE_ADDRESS_WRAP, AddressV: D3D11_TEXTURE_ADDRESS_CLAMP, AddressW: D3D11_TEXTURE_ADDRESS_CLAMP, MaxAnisotropy: 8, MaxLOD: f32::MAX, ..Default::default() };
            device.CreateSamplerState(&how, Some(&mut around))?;
            let sort = D3D11_BUFFER_DESC { ByteWidth: 16, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() };
            device.CreateBuffer(&sort, None, Some(&mut now))?;
            Ok(Card { device, context, scene, slow: done, whole: whole.ok_or_else(lost)?, paint: paint.ok_or_else(lost)?, maps, around: around.ok_or_else(lost)?, now: now.ok_or_else(lost)? })
        }
    }
}

impl Drop for Card {
    fn drop(&mut self) {
        // Windows takes such things apart later, when it next has something to draw: here nothing comes next. The large
        // pictures are let go first, or the last flush would find them still in use and leave them lying.
        unsafe {
            self.context.ClearState();
            self.maps.clear();
            self.context.Flush();
        }
    }
}

/// What one window shows of it.
pub struct Face {
    window: HWND,
    scene: usize,
    size: (i32, i32),
    /// How large the picture itself is.
    drawn: (i32, i32),
    /// Made with the first picture, and again when the graphics card was taken away (a new driver, a long sleep).
    swap: Option<(IDXGISwapChain, ID3D11RenderTargetView)>,
}

impl Face {
    /// Nothing when this PC cannot draw it: then the desktop stays as it is.
    pub fn new(window: HWND, scene: usize, size: (i32, i32)) -> Option<Face> {
        let mut face = Face { window, scene, size, drawn: size, swap: None };
        face.ready().ok().map(|_| face)
    }

    fn ready(&mut self) -> Result<()> {
        CARD.with(|c| {
            let mut c = c.borrow_mut();
            let fresh = c.as_ref().is_some_and(|c| c.scene == self.scene && unsafe { c.device.GetDeviceRemovedReason() }.is_ok());
            if !fresh {
                self.swap = None;
                *c = None;
                *c = Some(Card::new(self.scene)?);
            }
            let card = c.as_ref().ok_or_else(lost)?;
            if self.swap.is_none() {
                self.drawn = if card.slow.is_some() { (self.size.0 / 2, self.size.1 / 2) } else { self.size };
                let about = DXGI_SWAP_CHAIN_DESC {
                    BufferDesc: DXGI_MODE_DESC { Width: self.drawn.0.max(1) as u32, Height: self.drawn.1.max(1) as u32, Format: DXGI_FORMAT_B8G8R8A8_UNORM, ..Default::default() },
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                    BufferCount: 1,
                    OutputWindow: self.window,
                    Windowed: true.into(),
                    // The older way: a window inside the desktop's own takes no other.
                    SwapEffect: DXGI_SWAP_EFFECT_DISCARD,
                    Flags: 0,
                };
                unsafe {
                    let factory: IDXGIFactory = card.device.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent()?;
                    let mut swap = None;
                    factory.CreateSwapChain(&card.device, &about, &mut swap).ok()?;
                    let swap = swap.ok_or_else(lost)?;
                    let mut view = None;
                    card.device.CreateRenderTargetView(&swap.GetBuffer::<ID3D11Texture2D>(0)?, None, Some(&mut view))?;
                    self.swap = Some((swap, view.ok_or_else(lost)?));
                }
            }
            Ok(())
        })
    }

    /// Draws it as it looks `t` seconds after its start. False when nothing came of it.
    pub fn paint(&mut self, t: f32) -> bool {
        let other = CARD.with(|c| c.borrow().as_ref().is_none_or(|c| c.scene != self.scene || unsafe { c.device.GetDeviceRemovedReason() }.is_err()));
        if (other || self.swap.is_none()) && self.ready().is_err() {
            return false;
        }
        let shown = CARD.with(|c| {
            let c = c.borrow();
            let (Some(card), Some((swap, view))) = (c.as_ref(), self.swap.as_ref()) else { return false };
            let (w, h) = (self.drawn.0 as f32, self.drawn.1 as f32);
            let now = [w, h, t, 0f32];
            unsafe {
                let x = &card.context;
                x.UpdateSubresource(&card.now, 0, None, now.as_ptr() as *const _, 0, 0);
                x.OMSetRenderTargets(Some(&[Some(view.clone())]), None);
                x.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: w, Height: h, MaxDepth: 1., ..Default::default() }]));
                x.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                x.VSSetShader(&card.whole, None);
                x.PSSetShader(&card.paint, None);
                x.PSSetShaderResources(0, Some(&card.maps));
                x.PSSetSamplers(0, Some(&[Some(card.around.clone())]));
                x.PSSetConstantBuffers(0, Some(&[Some(card.now.clone())]));
                x.Draw(3, 0);
                if let Some(done) = &card.slow {
                    x.End(done);
                    x.Flush();
                    // S_FALSE until it is drawn.
                    for _ in 0..500 {
                        let mut yes = BOOL(0);
                        if x.GetData(done, Some(&mut yes as *mut _ as *mut _), 4, 0).is_err() || yes.as_bool() {
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(1));
                    }
                }
                swap.Present(0, DXGI_PRESENT(0)).is_ok()
            }
        });
        if !shown {
            self.swap = None;
        }
        shown
    }
}

/// Gives back the pictures and the card, once no window shows space any more.
pub fn done() {
    CARD.with(|c| *c.borrow_mut() = None);
}
