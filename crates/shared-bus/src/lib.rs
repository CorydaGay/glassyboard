use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU32, Ordering};
use windows_sys::Win32::Foundation::{
    CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_ALWAYS,
};
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, MapViewOfFile, UnmapViewOfFile, FILE_MAP_ALL_ACCESS,
    MEMORY_MAPPED_VIEW_ADDRESS, PAGE_READWRITE,
};

pub const BUS_MAGIC: u32 = 0x474C_4253;
pub const BUS_SAMPLE_RATE: u32 = 48_000;
pub const RING_CAP: usize = 32_768; // 16384 stereo frames (~341ms @ 48kHz), power of 2
pub const RING_MASK: usize = RING_CAP - 1;

pub const MODE_SOUNDBOARD_ONLY: u32 = 0;
pub const MODE_MIC_AND_SOUNDBOARD: u32 = 1;
pub const MODE_MIC_ONLY: u32 = 2;

const SHM_DIR: &str = r"C:\ProgramData\GlassBoard";
const SHM_FILE_PATH: &str = "C:\\ProgramData\\GlassBoard\\audio_bus.shm\0";

#[repr(C)]
pub struct SharedAudioBus {
    pub magic: AtomicU32,
    pub sample_rate: AtomicU32,
    pub routing_enabled: AtomicU32,
    pub routing_mode: AtomicU32,
    pub muted: AtomicU32,
    pub sb_gain_bits: AtomicU32,
    pub mic_gain_bits: AtomicU32,
    pub apo_heartbeat: AtomicU32,
    pub write_pos: AtomicU32,
    pub read_pos: AtomicU32,
    pub ring: [f32; RING_CAP],
}

impl SharedAudioBus {
    pub fn init_defaults(&self) {
        if self.magic.load(Ordering::Acquire) == BUS_MAGIC {
            return;
        }
        self.sample_rate.store(BUS_SAMPLE_RATE, Ordering::Relaxed);
        self.routing_enabled.store(1, Ordering::Relaxed);
        self.routing_mode.store(MODE_MIC_AND_SOUNDBOARD, Ordering::Relaxed);
        self.muted.store(0, Ordering::Relaxed);
        self.sb_gain_bits.store(0.85_f32.to_bits(), Ordering::Relaxed);
        self.mic_gain_bits.store(1.0_f32.to_bits(), Ordering::Relaxed);
        self.write_pos.store(0, Ordering::Relaxed);
        self.read_pos.store(0, Ordering::Relaxed);
        self.magic.store(BUS_MAGIC, Ordering::Release);
    }

    pub fn set_params(&self, enabled: bool, mode: u32, muted: bool, sb_gain: f32, mic_gain: f32) {
        self.routing_enabled.store(enabled as u32, Ordering::Relaxed);
        self.routing_mode.store(mode, Ordering::Relaxed);
        self.muted.store(muted as u32, Ordering::Relaxed);
        self.sb_gain_bits.store(sb_gain.to_bits(), Ordering::Relaxed);
        self.mic_gain_bits.store(mic_gain.to_bits(), Ordering::Relaxed);
    }

    #[inline] pub fn sb_gain(&self) -> f32 { f32::from_bits(self.sb_gain_bits.load(Ordering::Relaxed)) }
    #[inline] pub fn mic_gain(&self) -> f32 { f32::from_bits(self.mic_gain_bits.load(Ordering::Relaxed)) }
    #[inline] pub fn heartbeat(&self) -> u32 { self.apo_heartbeat.load(Ordering::Relaxed) }
    #[inline] pub fn bump_heartbeat(&self) { self.apo_heartbeat.fetch_add(1, Ordering::Relaxed); }

    #[inline]
    pub fn push_stereo(&mut self, l: f32, r: f32) {
        let w = self.write_pos.load(Ordering::Relaxed) as usize;
        let r_pos = self.read_pos.load(Ordering::Acquire) as usize;
        if w.wrapping_sub(r_pos) + 2 >= RING_CAP {
            self.read_pos.store(r_pos.wrapping_add(2) as u32, Ordering::Release);
        }
        self.ring[w & RING_MASK] = l;
        self.ring[(w + 1) & RING_MASK] = r;
        self.write_pos.store(w.wrapping_add(2) as u32, Ordering::Release);
    }

    #[inline]
    pub fn pop_stereo(&self) -> Option<(f32, f32)> {
        let r = self.read_pos.load(Ordering::Relaxed) as usize;
        let w = self.write_pos.load(Ordering::Acquire) as usize;
        let avail = w.wrapping_sub(r);
        if avail < 2 {
            return None;
        }
        let cur = if avail > 4096 { w.wrapping_sub(2048) & !1 } else { r };
        let l = self.ring[cur & RING_MASK];
        let r_samp = self.ring[(cur + 1) & RING_MASK];
        self.read_pos.store(cur.wrapping_add(2) as u32, Ordering::Release);
        Some((l, r_samp))
    }
}

/// File-backed shared memory across Session 0 (audiodg.exe) and Session 1 (glassboard.exe).
/// Works without SeCreateGlobalPrivilege and has zero startup-order race conditions.
pub struct MappedAudioBus {
    file_handle: HANDLE,
    map_handle: HANDLE,
    view: *mut SharedAudioBus,
}

unsafe impl Send for MappedAudioBus {}
unsafe impl Sync for MappedAudioBus {}

impl MappedAudioBus {
    pub fn open_or_create() -> Result<Self, String> {
        let _ = std::fs::create_dir_all(SHM_DIR);
        let path_w: Vec<u16> = SHM_FILE_PATH.encode_utf16().collect();
        let size = std::mem::size_of::<SharedAudioBus>() as u32;
        unsafe {
            let file_handle = CreateFileW(
                path_w.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                null(),
                OPEN_ALWAYS,
                FILE_ATTRIBUTE_NORMAL,
                null_mut(),
            );
            if file_handle == INVALID_HANDLE_VALUE || file_handle.is_null() {
                return Err("Cannot open C:\\ProgramData\\GlassBoard\\audio_bus.shm (click 'Install Local Mic APO' once).".into());
            }
            let map_handle = CreateFileMappingW(file_handle, null(), PAGE_READWRITE, 0, size, null());
            if map_handle.is_null() {
                CloseHandle(file_handle);
                return Err("CreateFileMappingW failed for audio_bus.shm.".into());
            }
            let view_addr = MapViewOfFile(map_handle, FILE_MAP_ALL_ACCESS, 0, 0, size as usize);
            if view_addr.Value.is_null() {
                CloseHandle(map_handle);
                CloseHandle(file_handle);
                return Err("MapViewOfFile failed for audio_bus.shm.".into());
            }
            let ptr = view_addr.Value as *mut SharedAudioBus;
            (*ptr).init_defaults();
            Ok(Self { file_handle, map_handle, view: ptr })
        }
    }

    #[inline] pub fn bus(&self) -> &SharedAudioBus { unsafe { &*self.view } }
    #[inline] pub fn bus_mut(&mut self) -> &mut SharedAudioBus { unsafe { &mut *self.view } }
}

impl Drop for MappedAudioBus {
    fn drop(&mut self) {
        unsafe {
            if !self.view.is_null() {
                UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: self.view as *mut c_void });
            }
            if !self.map_handle.is_null() { CloseHandle(self.map_handle); }
            if !self.file_handle.is_null() && self.file_handle != INVALID_HANDLE_VALUE {
                CloseHandle(self.file_handle);
            }
        }
    }
}
