//! Files carried over one of Dockt's windows. The window says what lies under them: a folder, a place of its own, or
//! nothing. For a folder Windows' own code for that folder takes over, the very one File Explorer uses, so that Ctrl,
//! Shift and Alt, moving and copying, pictures out of a browser, the question about a name that is there already and
//! the undo are all as everywhere else.

use std::cell::RefCell;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::*;
use windows::core::*;

/// What lies under the files.
#[derive(Clone, PartialEq)]
pub enum Onto {
    Nothing,
    /// The window takes them itself; the number is the sign Windows shows meanwhile: 1 copy, 2 move, 4 link.
    Own(u32),
    /// The same as a link, and these words stand beside the pointer. `%1` in them is the second one.
    Said(String, String),
    /// A folder, or the Recycle Bin.
    Folder(String),
}

/// What the window does with them.
pub struct Ways {
    /// Asked again and again while they hang above it. The flag: Ctrl is held.
    pub over: fn(POINT, bool) -> Onto,
    pub leave: fn(),
    /// Let go on something of the window's own.
    pub drop: fn(Vec<String>, POINT),
    /// About to be let go on this folder.
    pub into: fn(&str),
}

/// The files on their way, and the folder that has been told of them.
#[derive(Default)]
struct Now {
    data: Option<IDataObject>,
    folder: Option<(String, Option<IDropTarget>)>,
    /// What the folder said last it would do: 1 copy, 2 move.
    way: u32,
    /// Carried with the right button: Windows asks then what is to be done.
    right: bool,
    /// The words of ours that stand beside the pointer now.
    says: Option<(String, String)>,
    /// The sign that nothing can be let go here is shown.
    no: bool,
}

/// Puts words of ours beside the pointer in the place of Windows' own ("Copy", "Link"), or takes them away again.
fn say(data: &IDataObject, words: Option<&(String, String)>, no: bool) {
    use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
    use windows::Win32::System::Memory::*;
    unsafe {
        let size = size_of::<DROPDESCRIPTION>();
        let Ok(memory) = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, size) else { return };
        let to = GlobalLock(memory) as *mut u8;
        if to.is_null() {
            _ = GlobalFree(Some(memory));
            return;
        }
        // Its kind, then two lines of 260 letters each.
        let kind: i32 = if no { DROPIMAGE_NONE.0 } else if words.is_some() { DROPIMAGE_LINK.0 } else { DROPIMAGE_INVALID.0 };
        std::ptr::write_unaligned(to as *mut i32, kind);
        if let Some((message, insert)) = words {
            for (n, line) in [message, insert].into_iter().enumerate() {
                let line: Vec<u16> = line.encode_utf16().take(259).collect();
                std::ptr::copy_nonoverlapping(line.as_ptr() as *const u8, to.add(4 + n * 520), line.len() * 2);
            }
        }
        _ = GlobalUnlock(memory);
        let about = FORMATETC { cfFormat: RegisterClipboardFormatW(CFSTR_DROPDESCRIPTION) as u16, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
        let medium = STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal: memory }, pUnkForRelease: std::mem::ManuallyDrop::new(None) };
        // Who carries them may not take words of others: then the memory stays ours.
        if data.SetData(&about, &medium, true).is_err() {
            _ = GlobalFree(Some(memory));
        }
    }
}

/// Belongs to the one thread of the window: Windows calls the target of a drag only there, where it was registered.
struct Here<T>(T);
unsafe impl<T> Send for Here<T> {}
unsafe impl<T> Sync for Here<T> {}
impl<T> std::ops::Deref for Here<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}

#[implement(IDropTarget)]
struct Target {
    window: isize,
    ways: Ways,
    now: Here<RefCell<Now>>,
    /// Draws the picture of the files under the pointer.
    picture: Here<Option<IDropTargetHelper>>,
}

/// Windows' own way of taking things into this folder.
fn taker(folder: &str) -> Option<IDropTarget> {
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(folder), None).ok()?;
        item.BindToHandler(None, &BHID_SFUIObject).ok()
    }
}

/// Hands it to Kept, when it runs. What lies there already is left to Windows, which does nothing or makes a second one.
fn by_kept(folder: &str, way: u32, paths: &[String]) -> bool {
    let bin = folder == crate::stack::BIN;
    let here = |p: &String| std::path::Path::new(p).parent().is_some_and(|parent| parent.to_string_lossy().eq_ignore_ascii_case(folder.trim_end_matches('\\')));
    if !bin && (!std::path::Path::new(folder).is_dir() || paths.iter().any(here)) {
        return false;
    }
    match way {
        _ if bin => crate::kept::does("recycle", "", paths),
        1 => crate::kept::does("copy", folder, paths),
        2 => crate::kept::does("move", folder, paths),
        _ => false,
    }
}

/// The names of the files, when they are files that exist.
pub fn names(data: &IDataObject) -> Vec<String> {
    let mut paths = Vec::new();
    unsafe {
        let wanted = FORMATETC { cfFormat: CF_HDROP.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
        if let Ok(mut got) = data.GetData(&wanted) {
            let drop = HDROP(got.u.hGlobal.0);
            for i in 0..DragQueryFileW(drop, u32::MAX, None) {
                let mut path = vec![0u16; DragQueryFileW(drop, i, None) as usize + 1];
                let n = DragQueryFileW(drop, i, Some(&mut path)) as usize;
                paths.push(String::from_utf16_lossy(&path[..n]));
            }
            ReleaseStgMedium(&mut got);
        }
    }
    paths
}

impl Target {
    fn inside(&self, at: &POINTL) -> POINT {
        let mut p = POINT { x: at.x, y: at.y };
        unsafe { _ = ScreenToClient(HWND(self.window as *mut _), &mut p) };
        p
    }

    /// The folder that was told of the files hears that they are gone.
    fn let_go(&self) {
        let before = self.now.borrow_mut().folder.take();
        if let Some((_, Some(target))) = before {
            unsafe { _ = target.DragLeave() };
        }
    }

    /// Asks the window what lies under the files, and that what it would do with them.
    fn ask(&self, keys: MODIFIERKEYS_FLAGS, at: &POINTL, effect: *mut DROPEFFECT) {
        if effect.is_null() {
            return;
        }
        let onto = (self.ways.over)(self.inside(at), keys.0 & 8 != 0);
        let says = if let Onto::Said(message, insert) = &onto { Some((message.clone(), insert.clone())) } else { None };
        let no = matches!(onto, Onto::Nothing);
        if self.now.borrow().says != says || self.now.borrow().no != no {
            let data = self.now.borrow().data.clone();
            self.now.borrow_mut().says = says.clone();
            self.now.borrow_mut().no = no;
            if let Some(data) = data {
                say(&data, says.as_ref(), no);
            }
        }
        let onto = if let Onto::Said(..) = onto { Onto::Own(4) } else { onto };
        unsafe {
            let allowed = *effect;
            match onto {
                Onto::Folder(folder) => {
                    let known = self.now.borrow().folder.as_ref().filter(|f| f.0 == folder).map(|f| f.1.clone());
                    let told = match known {
                        Some(Some(target)) => target.DragOver(keys, *at, effect).is_ok(),
                        Some(None) => false,
                        None => {
                            self.let_go();
                            let (target, data) = (taker(&folder), self.now.borrow().data.clone());
                            let told = match (&target, &data) {
                                (Some(target), Some(data)) => target.DragEnter(data, keys, *at, effect).is_ok(),
                                _ => false,
                            };
                            self.now.borrow_mut().folder = Some((folder, target.filter(|_| told)));
                            told
                        }
                    };
                    if !told {
                        *effect = DROPEFFECT_NONE;
                    }
                    self.now.borrow_mut().way = (*effect).0;
                }
                Onto::Own(way) => {
                    self.let_go();
                    // Only what the one who carries allows.
                    *effect = DROPEFFECT(if allowed.0 & way != 0 { way } else { allowed.0 & 1 });
                }
                Onto::Nothing | Onto::Said(..) => {
                    self.let_go();
                    *effect = DROPEFFECT_NONE;
                }
            }
        }
    }
}

impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(&self, data: Ref<IDataObject>, keys: MODIFIERKEYS_FLAGS, at: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        *self.now.borrow_mut() = Now { data: data.cloned(), folder: None, way: 0, right: keys.0 & 2 != 0, says: None, no: false };
        self.ask(keys, at, effect);
        if let (Some(picture), Some(data)) = (self.picture.as_ref(), data.as_ref()) {
            let p = POINT { x: at.x, y: at.y };
            unsafe { _ = picture.DragEnter(HWND(self.window as *mut _), data, &p, if effect.is_null() { DROPEFFECT_NONE } else { *effect }) };
        }
        Ok(())
    }

    fn DragOver(&self, keys: MODIFIERKEYS_FLAGS, at: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        self.ask(keys, at, effect);
        if let Some(picture) = self.picture.as_ref() {
            let p = POINT { x: at.x, y: at.y };
            unsafe { _ = picture.DragOver(&p, if effect.is_null() { DROPEFFECT_NONE } else { *effect }) };
        }
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        if let Some(picture) = self.picture.as_ref() {
            unsafe { _ = picture.DragLeave() };
        }
        self.let_go();
        let Now { data, says, no, .. } = std::mem::take(&mut *self.now.borrow_mut());
        if let Some(data) = data.filter(|_| says.is_some() || no) {
            say(&data, None, false);
        }
        (self.ways.leave)();
        Ok(())
    }

    fn Drop(&self, data: Ref<IDataObject>, keys: MODIFIERKEYS_FLAGS, at: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        let Some(data) = data.as_ref() else { return self.DragLeave() };
        let here = self.inside(at);
        unsafe {
            if let Some(picture) = self.picture.as_ref() {
                let p = POINT { x: at.x, y: at.y };
                _ = picture.Drop(data, &p, if effect.is_null() { DROPEFFECT_NONE } else { *effect });
            }
            let Now { folder, way, right, .. } = std::mem::take(&mut *self.now.borrow_mut());
            match folder {
                Some((folder, Some(target))) => {
                    (self.ways.into)(&folder);
                    (self.ways.leave)();
                    if !right && by_kept(&folder, way, &names(data)) {
                        _ = target.DragLeave();
                        // The one who carried them has nothing left to do, above all nothing to delete.
                        if !effect.is_null() {
                            *effect = if way == 1 { DROPEFFECT_COPY } else { DROPEFFECT_NONE };
                        }
                        return Ok(());
                    }
                    // From here on it is between the one who carried them and the folder, the way back included.
                    return target.Drop(data, keys, *at, effect);
                }
                Some(_) => {
                    (self.ways.leave)();
                    if !effect.is_null() {
                        *effect = DROPEFFECT_NONE;
                    }
                }
                None => {
                    let paths = names(data);
                    // The window does the work itself: the one who carried them has nothing left to do.
                    if !effect.is_null() {
                        *effect = if paths.is_empty() { DROPEFFECT_NONE } else { DROPEFFECT_COPY };
                    }
                    if !paths.is_empty() {
                        (self.ways.drop)(paths, here);
                    }
                    (self.ways.leave)();
                }
            }
        }
        Ok(())
    }
}

/// From now on the window hears of files carried over it.
pub fn listen(window: HWND, ways: Ways) {
    unsafe {
        _ = OleInitialize(None);
        let picture = CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER).ok();
        let target: IDropTarget = Target { window: window.0 as isize, ways, now: Here(RefCell::default()), picture: Here(picture) }.into();
        _ = RegisterDragDrop(window, &target);
    }
}

/// Carries files away the way File Explorer does: their picture under the pointer, with their number when there are
/// several, and whatever they are let go on decides whether they are moved, copied or linked. Esc lets them fall back.
/// Comes back when they have been let go.
pub fn carry(window: HWND, paths: &[String]) {
    unsafe {
        _ = OleInitialize(None);
        let mut ids = Vec::new();
        // Out of the Recycle Bin they are carried as Windows' own window of it carries them: by their real names.
        let bin = paths.first().is_some_and(|p| p.to_lowercase().contains(":\\$recycle.bin\\"));
        if bin {
            ids = in_bin(paths);
        }
        for path in paths.iter().filter(|_| !bin) {
            let mut id = std::ptr::null_mut();
            if SHParseDisplayName(&HSTRING::from(path.as_str()), None, &mut id, 0, None).is_ok() {
                ids.push(id as *const _);
            }
        }
        let data = SHCreateShellItemArrayFromIDLists(&ids).and_then(|all| all.BindToHandler::<_, IDataObject>(None, &BHID_DataObject));
        for id in &ids {
            CoTaskMemFree(Some(*id as *const _));
        }
        if let Ok(data) = data {
            _ = SHDoDragDrop(Some(window), &data, None, if bin { DROPEFFECT_MOVE } else { DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK });
        }
    }
}

/// These things of the Recycle Bin as Windows' own window of it knows them.
unsafe fn in_bin(paths: &[String]) -> Vec<*const Common::ITEMIDLIST> {
    let mut ids = Vec::new();
    unsafe {
        let Ok(all) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(crate::stack::BIN), None).and_then(|bin| bin.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems)) else { return ids };
        loop {
            let mut one = [None];
            if all.Next(&mut one, None).is_err() || ids.len() == paths.len() {
                break;
            }
            let [Some(item)] = one else { break };
            let Ok(name) = item.GetDisplayName(SIGDN_FILESYSPATH) else { continue };
            let path = name.to_string().unwrap_or_default();
            CoTaskMemFree(Some(name.0 as *const _));
            if paths.iter().any(|p| p.eq_ignore_ascii_case(&path))
                && let Ok(id) = SHGetIDListFromObject(&item)
            {
                ids.push(id as *const _);
            }
        }
    }
    ids
}
