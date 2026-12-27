//! Files carried over one of Dockt's windows: the window is told where they are while they hang above it, so that it
//! can answer (a folder opens, a program comes to the front), and gets their names when they are let go.

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, IDataObject, TYMED_HGLOBAL};
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
use windows::core::*;

/// What the window does with them. `over` answers what letting go here would do: 0 nothing, 1 copy, 2 move, 4 link.
pub struct Ways {
    pub over: fn(POINT) -> u32,
    pub leave: fn(),
    pub drop: fn(Vec<String>, POINT),
}

#[implement(IDropTarget)]
struct Target {
    window: isize,
    ways: Ways,
}

impl Target {
    fn inside(&self, at: &POINTL) -> POINT {
        let mut p = POINT { x: at.x, y: at.y };
        unsafe { _ = ScreenToClient(HWND(self.window as *mut _), &mut p) };
        p
    }
}

impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(&self, _: Ref<IDataObject>, keys: MODIFIERKEYS_FLAGS, at: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        self.DragOver(keys, at, effect)
    }

    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, at: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        let way = (self.ways.over)(self.inside(at));
        unsafe {
            if !effect.is_null() {
                // Only what the one who carries allows.
                let allowed = (*effect).0;
                *effect = DROPEFFECT(if allowed & way != 0 { way } else if way != 0 && allowed & 1 != 0 { 1 } else { 0 });
            }
        }
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        (self.ways.leave)();
        Ok(())
    }

    fn Drop(&self, data: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, at: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        let mut paths = Vec::new();
        unsafe {
            let wanted = FORMATETC { cfFormat: CF_HDROP.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
            if let Some(data) = data.as_ref()
                && let Ok(mut got) = data.GetData(&wanted)
            {
                let drop = HDROP(got.u.hGlobal.0);
                for i in 0..DragQueryFileW(drop, u32::MAX, None) {
                    let mut path = [0u16; 1024];
                    let n = DragQueryFileW(drop, i, Some(&mut path)) as usize;
                    paths.push(String::from_utf16_lossy(&path[..n]));
                }
                ReleaseStgMedium(&mut got);
            }
            // The window moves or links the files itself: the one who carried them has nothing left to do.
            if !effect.is_null() {
                *effect = DROPEFFECT_COPY;
            }
        }
        (self.ways.leave)();
        if !paths.is_empty() {
            (self.ways.drop)(paths, self.inside(at));
        }
        Ok(())
    }
}

/// From now on the window hears of files carried over it.
pub fn listen(window: HWND, ways: Ways) {
    unsafe {
        _ = OleInitialize(None);
        let target: IDropTarget = Target { window: window.0 as isize, ways }.into();
        _ = RegisterDragDrop(window, &target);
    }
}
