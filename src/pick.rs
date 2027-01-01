//! 윈도의 폴더 고르기 창.

use crate::ui::wide;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::Com::*;
use windows_sys::Win32::UI::Shell::*;

type P = *mut c_void;
const FILE_OPEN_DIALOG: GUID = GUID::from_u128(0xd57c7288_d4ad_4768_be02_9d969532d960);

/// COM 물건의 n 번째 함수.
unsafe fn method<T: Copy>(o: P, n: usize) -> T { std::mem::transmute_copy(&*(*(o as *const *const usize)).add(n)) }
unsafe fn free(o: P) { method::<unsafe extern "system" fn(P) -> u32>(o, 2)(o); }

pub fn folder(owner: HWND, title: &str) -> Option<String> {
    unsafe {
        CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        let mut d: P = null_mut();
        if CoCreateInstance(&FileOpenDialog, null_mut(), CLSCTX_INPROC_SERVER, &FILE_OPEN_DIALOG, &mut d) < 0 { return None }
        method::<unsafe extern "system" fn(P, u32) -> i32>(d, 9)(d, (FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST) as u32);
        let t = wide(title);
        method::<unsafe extern "system" fn(P, *const u16) -> i32>(d, 17)(d, t.as_ptr());
        let mut out = None;
        let mut r: P = null_mut();
        if method::<unsafe extern "system" fn(P, HWND) -> i32>(d, 3)(d, owner) >= 0 && method::<unsafe extern "system" fn(P, *mut P) -> i32>(d, 20)(d, &mut r) >= 0 {
            let mut s: *mut u16 = null_mut();
            if method::<unsafe extern "system" fn(P, i32, *mut *mut u16) -> i32>(r, 5)(r, SIGDN_FILESYSPATH, &mut s) >= 0 {
                let n = (0..).take_while(|&n| *s.add(n) != 0).count();
                out = Some(String::from_utf16_lossy(std::slice::from_raw_parts(s, n)));
                CoTaskMemFree(s as _);
            }
            free(r);
        }
        free(d);
        out
    }
}
