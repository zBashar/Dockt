//! For the tests: what a screen really showed. Every new picture of the first screen is noted with its moment and
//! where it differed from the one before, whoever drew it. `Dockt.exe --eye <file> <seconds>`.
use crate::base::*;
use windows::Win32::Foundation::{HMODULE, RECT};
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::core::Interface;

pub fn watch(file: &str, seconds: f32) {
    let mut out = String::new();
    if let Err(why) = look(&mut out, seconds) {
        out += &format!("failed {why}\r\n");
    }
    _ = std::fs::write(join(".", file), out);
}

fn look(out: &mut String, seconds: f32) -> windows::core::Result<()> {
    unsafe {
        let mut d3d: Option<ID3D11Device> = None;
        D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d3d), None, None)
            .or_else(|_| D3D11CreateDevice(None, D3D_DRIVER_TYPE_WARP, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d3d), None, None))?;
        let Some(d3d) = d3d else { return Ok(()) };
        let output: IDXGIOutput1 = d3d.cast::<IDXGIDevice>()?.GetAdapter()?.EnumOutputs(0)?.cast()?;
        let copy = output.DuplicateOutput(&d3d)?;
        let about = copy.GetDesc();
        let rate = about.ModeDesc.RefreshRate;
        *out += &format!("screen {}x{} at {:.1}\r\n", about.ModeDesc.Width, about.ModeDesc.Height, rate.Numerator as f32 / rate.Denominator.max(1) as f32);
        let (mut now, mut each) = (0i64, 0i64);
        _ = QueryPerformanceFrequency(&mut each);
        _ = QueryPerformanceCounter(&mut now);
        let end = now + (seconds * each as f32) as i64;
        let mut rects = vec![RECT::default(); 256];
        while now < end {
            _ = QueryPerformanceCounter(&mut now);
            let (mut info, mut picture) = (DXGI_OUTDUPL_FRAME_INFO::default(), None);
            if copy.AcquireNextFrame(100, &mut info, &mut picture).is_err() {
                continue;
            }
            if info.LastPresentTime != 0 {
                let mut size = 0u32;
                let mut all = RECT { left: i32::MAX, top: i32::MAX, right: 0, bottom: 0 };
                if copy.GetFrameDirtyRects((rects.len() * size_of::<RECT>()) as u32, rects.as_mut_ptr(), &mut size).is_ok() {
                    for r in &rects[..size as usize / size_of::<RECT>()] {
                        all = RECT { left: all.left.min(r.left), top: all.top.min(r.top), right: all.right.max(r.right), bottom: all.bottom.max(r.bottom) };
                    }
                }
                *out += &format!("{:.3} {} {} {} {} {}\r\n", info.LastPresentTime as f64 * 1000. / each as f64, info.AccumulatedFrames, all.left, all.top, all.right, all.bottom);
            }
            _ = copy.ReleaseFrame();
        }
    }
    Ok(())
}
