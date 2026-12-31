use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::dsp::effects::RenderedBuffers;
use crate::state::{encode_wav_24bit, RenderedAudio};

/// Writes the rendered stereo audio to a 24-bit WAV in a temporary directory.
pub fn write_rendered_wav(rendered: &RenderedAudio, base_name: &str) -> Result<PathBuf, String> {
    if rendered.len() == 0 {
        return Err("No rendered audio to export".to_string());
    }

    let export_dir = std::env::temp_dir().join("vantal_exports");
    fs::create_dir_all(&export_dir)
        .map_err(|e| format!("Failed to create export folder: {e}"))?;

    let clean_stem = sanitize_filename(base_name);
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);

    let file_name = format!("vantal_{clean_stem}_{ts}.wav");
    let out_path = export_dir.join(file_name);

    let wav_bytes = encode_wav_24bit(&rendered.left, &rendered.right, rendered.sample_rate)?;
    fs::write(&out_path, wav_bytes)
        .map_err(|e| format!("Failed to write WAV export: {e}"))?;

    Ok(out_path)
}

/// Exports the rendered stereo audio to a 24-bit WAV and reveals it in Explorer / Finder.
pub fn export_rendered_wav(rendered: &RenderedAudio, base_name: &str) -> Result<PathBuf, String> {
    let out_path = write_rendered_wav(rendered, base_name)?;
    reveal_in_file_manager(&out_path);
    Ok(out_path)
}

/// Exports the rendered stereo audio to a 24-bit WAV and starts a native OS file drag-and-drop
/// operation (Windows OLE `DoDragDrop` via `SHCreateDataObject`) so the user can drop it
/// directly onto FL Studio's Playlist or any DAW timeline.
pub fn drag_out_rendered_wav(
    rendered: &RenderedAudio,
    base_name: &str,
) -> Result<(PathBuf, bool), String> {
    let out_path = write_rendered_wav(rendered, base_name)?;

    #[cfg(target_os = "windows")]
    {
        match win32_ole_drag::start_file_drag(&out_path) {
            Ok(dropped) => return Ok((out_path, dropped)),
            Err(_) => {
                reveal_in_file_manager(&out_path);
                return Ok((out_path, false));
            }
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        reveal_in_file_manager(&out_path);
        Ok((out_path, false))
    }
}


pub fn write_stems_folder(
    stems: &[(String, RenderedBuffers)],
    base_name: &str,
) -> Result<(PathBuf, Vec<PathBuf>), String> {
    if stems.is_empty() {
        return Err("No rendered audio to export stems".to_string());
    }
    let clean_stem = sanitize_filename(base_name);
    let ts = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let folder = std::env::temp_dir().join("vantal_exports").join(format!("vantal_{clean_stem}_stems_{ts}"));
    fs::create_dir_all(&folder).map_err(|e| format!("Failed to create stems folder: {e}"))?;
    let mut paths = Vec::with_capacity(stems.len());
    for (label, buf) in stems {
        let wav_bytes = encode_wav_24bit(&buf.left, &buf.right, buf.sample_rate)?;
        let file_path = folder.join(format!("{label}.wav"));
        fs::write(&file_path, wav_bytes).map_err(|e| format!("Failed to write stem {label}: {e}"))?;
        paths.push(file_path);
    }
    Ok((folder, paths))
}

pub fn export_stems_folder(
    stems: &[(String, RenderedBuffers)],
    base_name: &str,
) -> Result<(PathBuf, usize), String> {
    let (folder, paths) = write_stems_folder(stems, base_name)?;
    if let Some(first) = paths.first() {
        reveal_in_file_manager(first);
    }
    Ok((folder, paths.len()))
}

pub fn drag_out_stems(
    stems: &[(String, RenderedBuffers)],
    base_name: &str,
) -> Result<(PathBuf, usize, bool), String> {
    let (folder, paths) = write_stems_folder(stems, base_name)?;
    let count = paths.len();
    #[cfg(target_os = "windows")]
    {
        match win32_ole_drag::start_files_drag(&folder, &paths) {
            Ok(dropped) => return Ok((folder, count, dropped)),
            Err(_) => {
                if let Some(first) = paths.first() {
                    reveal_in_file_manager(first);
                }
                return Ok((folder, count, false));
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Some(first) = paths.first() {
            reveal_in_file_manager(first);
        }
        Ok((folder, count, false))
    }
}

fn sanitize_filename(raw: &str) -> String {
    let stem = Path::new(raw)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("render");

    let cleaned: String = stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .take(40)
        .collect();

    if cleaned.trim_matches('_').is_empty() {
        "render".to_string()
    } else {
        cleaned
    }
}

fn reveal_in_file_manager(path: &Path) {
    #[cfg(target_os = "windows")]
    {
        let _ = Command::new("explorer")
            .arg(format!("/select,{}", path.display()))
            .spawn();
    }

    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg("-R").arg(path).spawn();
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(parent) = path.parent() {
            let _ = Command::new("xdg-open").arg(parent).spawn();
        }
    }
}

#[cfg(target_os = "windows")]
mod win32_ole_drag {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::ptr;
    use std::sync::atomic::{AtomicU32, Ordering};

    type HRESULT = i32;
    type BOOL = i32;

    const S_OK: HRESULT = 0;
    const S_FALSE: HRESULT = 1;
    const E_NOINTERFACE: HRESULT = 0x8000_4002_u32 as i32;
    const E_POINTER: HRESULT = 0x8000_4003_u32 as i32;
    const DRAGDROP_S_DROP: HRESULT = 0x0004_0100;
    const DRAGDROP_S_CANCEL: HRESULT = 0x0004_0101;
    const DRAGDROP_S_USEDEFAULTCURSORS: HRESULT = 0x0004_0102;
    const DROPEFFECT_COPY: u32 = 1;
    const MK_LBUTTON: u32 = 0x0001;

    #[repr(C)]
    #[derive(Clone, Copy, PartialEq, Eq)]
    struct GUID {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    const IID_IUNKNOWN: GUID = GUID {
        data1: 0x0000_0000,
        data2: 0x0000,
        data3: 0x0000,
        data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
    };

    const IID_IDATAOBJECT: GUID = GUID {
        data1: 0x0000_010E,
        data2: 0x0000,
        data3: 0x0000,
        data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
    };

    const IID_IDROPSOURCE: GUID = GUID {
        data1: 0x0000_0121,
        data2: 0x0000,
        data3: 0x0000,
        data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
    };

    #[link(name = "ole32")]
    extern "system" {
        fn OleInitialize(pv_reserved: *mut c_void) -> HRESULT;
        fn OleUninitialize();
        fn DoDragDrop(
            p_data_obj: *mut c_void,
            p_drop_source: *mut c_void,
            dw_ok_effects: u32,
            pdw_effect: *mut u32,
        ) -> HRESULT;
    }

    #[link(name = "shell32")]
    extern "system" {
        fn ILCreateFromPathW(psz_path: *const u16) -> *mut c_void;
        fn ILFindLastID(pidl: *const c_void) -> *const c_void;
        fn ILFree(pidl: *mut c_void);
        fn SHCreateDataObject(
            pidl_folder: *const c_void,
            cidl: u32,
            apidl: *const *const c_void,
            pdt_inner: *mut c_void,
            riid: *const GUID,
            ppv: *mut *mut c_void,
        ) -> HRESULT;
    }

    #[repr(C)]
    struct IDropSourceVtbl {
        query_interface:
            unsafe extern "system" fn(*mut SimpleDropSource, *const GUID, *mut *mut c_void) -> HRESULT,
        add_ref: unsafe extern "system" fn(*mut SimpleDropSource) -> u32,
        release: unsafe extern "system" fn(*mut SimpleDropSource) -> u32,
        query_continue_drag:
            unsafe extern "system" fn(*mut SimpleDropSource, BOOL, u32) -> HRESULT,
        give_feedback: unsafe extern "system" fn(*mut SimpleDropSource, u32) -> HRESULT,
    }

    #[repr(C)]
    struct SimpleDropSource {
        vtbl: *const IDropSourceVtbl,
        ref_count: AtomicU32,
    }

    static DROP_SOURCE_VTBL: IDropSourceVtbl = IDropSourceVtbl {
        query_interface: ds_query_interface,
        add_ref: ds_add_ref,
        release: ds_release,
        query_continue_drag: ds_query_continue_drag,
        give_feedback: ds_give_feedback,
    };

    unsafe extern "system" fn ds_query_interface(
        this: *mut SimpleDropSource,
        riid: *const GUID,
        ppv: *mut *mut c_void,
    ) -> HRESULT {
        if ppv.is_null() {
            return E_POINTER;
        }
        if !riid.is_null() && (*riid == IID_IUNKNOWN || *riid == IID_IDROPSOURCE) {
            *ppv = this as *mut c_void;
            ds_add_ref(this);
            S_OK
        } else {
            *ppv = ptr::null_mut();
            E_NOINTERFACE
        }
    }

    unsafe extern "system" fn ds_add_ref(this: *mut SimpleDropSource) -> u32 {
        (*this).ref_count.fetch_add(1, Ordering::Relaxed) + 1
    }

    unsafe extern "system" fn ds_release(this: *mut SimpleDropSource) -> u32 {
        let prev = (*this).ref_count.fetch_sub(1, Ordering::AcqRel);
        if prev == 1 {
            drop(Box::from_raw(this));
            0
        } else {
            prev - 1
        }
    }

    unsafe extern "system" fn ds_query_continue_drag(
        _this: *mut SimpleDropSource,
        f_escape_pressed: BOOL,
        grf_key_state: u32,
    ) -> HRESULT {
        if f_escape_pressed != 0 {
            return DRAGDROP_S_CANCEL;
        }
        if (grf_key_state & MK_LBUTTON) == 0 {
            return DRAGDROP_S_DROP;
        }
        S_OK
    }

    unsafe extern "system" fn ds_give_feedback(
        _this: *mut SimpleDropSource,
        _dw_effect: u32,
    ) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }

    #[repr(C)]
    struct IUnknownVtbl {
        _query_interface: *const c_void,
        _add_ref: *const c_void,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
    }

    unsafe fn release_com(obj: *mut c_void) {
        if !obj.is_null() {
            let vtbl = *(obj as *const *const IUnknownVtbl);
            if !vtbl.is_null() {
                ((*vtbl).release)(obj);
            }
        }
    }

    fn to_wide_null(path: &Path) -> Vec<u16> {
        path.as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    pub fn start_file_drag(path: &Path) -> Result<bool, String> {
        let parent = path.parent().ok_or_else(|| "Export path has no parent folder".to_string())?;
        start_files_drag(parent, &[path.to_path_buf()])
    }

    pub fn start_files_drag(parent: &Path, paths: &[std::path::PathBuf]) -> Result<bool, String> {
        if paths.is_empty() {
            return Err("No files to drag".to_string());
        }
        let wide_dir = to_wide_null(parent);
        unsafe {
            let ole_hr = OleInitialize(ptr::null_mut());
            let should_uninit = ole_hr == S_OK || ole_hr == S_FALSE;
            let folder_pidl = ILCreateFromPathW(wide_dir.as_ptr());
            if folder_pidl.is_null() {
                if should_uninit { OleUninitialize(); }
                return Err("Failed to resolve shell folder PIDL".to_string());
            }
            let mut full_pidls: Vec<*mut c_void> = Vec::with_capacity(paths.len());
            let mut child_pidls: Vec<*const c_void> = Vec::with_capacity(paths.len());
            for p in paths {
                let wf = to_wide_null(p);
                let fp = ILCreateFromPathW(wf.as_ptr());
                if !fp.is_null() {
                    let cp = ILFindLastID(fp);
                    if !cp.is_null() {
                        full_pidls.push(fp);
                        child_pidls.push(cp);
                    } else {
                        ILFree(fp);
                    }
                }
            }
            if child_pidls.is_empty() {
                ILFree(folder_pidl);
                if should_uninit { OleUninitialize(); }
                return Err("Failed to resolve shell file PIDLs".to_string());
            }
            let mut data_obj: *mut c_void = ptr::null_mut();
            let hr = SHCreateDataObject(folder_pidl, child_pidls.len() as u32, child_pidls.as_ptr(), ptr::null_mut(), &IID_IDATAOBJECT, &mut data_obj);
            for fp in full_pidls { ILFree(fp); }
            ILFree(folder_pidl);
            if hr < 0 || data_obj.is_null() {
                if should_uninit { OleUninitialize(); }
                return Err(format!("SHCreateDataObject failed (0x{:08X})", hr as u32));
            }
            let drop_source = Box::into_raw(Box::new(SimpleDropSource { vtbl: &DROP_SOURCE_VTBL, ref_count: AtomicU32::new(1) }));
            let mut effect: u32 = 0;
            let dd_hr = DoDragDrop(data_obj, drop_source as *mut c_void, DROPEFFECT_COPY, &mut effect);
            ds_release(drop_source);
            release_com(data_obj);
            if should_uninit { OleUninitialize(); }
            Ok(dd_hr == DRAGDROP_S_DROP && effect != 0)
        }
    }
}
