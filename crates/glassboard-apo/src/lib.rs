#![cfg(target_os = "windows")]

use shared_bus::{MappedAudioBus, MODE_MIC_AND_SOUNDBOARD, MODE_MIC_ONLY, MODE_SOUNDBOARD_ONLY};
use std::cell::UnsafeCell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};
use windows::core::{implement, Error, GUID, HRESULT, IUnknown, Interface, Result};
use windows::Win32::Foundation::{
    BOOL, CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_INVALIDARG, E_POINTER, S_FALSE, S_OK,
};
use windows::Win32::Media::Audio::Apo::{
    IAudioMediaType, IAudioProcessingObject, IAudioProcessingObjectConfiguration,
    IAudioProcessingObjectConfiguration_Impl, IAudioProcessingObjectRT,
    IAudioProcessingObjectRT_Impl, IAudioProcessingObject_Impl, IAudioSystemEffects,
    IAudioSystemEffects_Impl, APO_CONNECTION_DESCRIPTOR, APO_CONNECTION_PROPERTY, APO_FLAG,
    APO_FLAG_BITSPERSAMPLE_MUST_MATCH, APO_FLAG_FRAMESPERSECOND_MUST_MATCH, APO_FLAG_INPLACE,
    APO_FLAG_SAMPLESPERFRAME_MUST_MATCH, APO_REG_PROPERTIES, BUFFER_SILENT, BUFFER_VALID,
};
use windows::Win32::System::Com::{CoTaskMemAlloc, IClassFactory, IClassFactory_Impl};

pub const CLSID_GLASSBOARD_APO: GUID = GUID::from_u128(0x7e4a1c90_8b3f_4d2e_9f1a_3c5e7a9b1d42);
static DLL_REF_COUNT: AtomicU32 = AtomicU32::new(0);

struct RtState {
    channels: u32,
    mic_sample_rate: u32,
    bus: Option<MappedAudioBus>,
    resample_accum: f64,
    prev_sb: (f32, f32),
    cur_sb: (f32, f32),
}

impl Default for RtState {
    fn default() -> Self {
        Self {
            channels: 1,
            mic_sample_rate: 48_000,
            bus: None,
            resample_accum: 0.0,
            prev_sb: (0.0, 0.0),
            cur_sb: (0.0, 0.0),
        }
    }
}

#[implement(
    IAudioProcessingObject,
    IAudioProcessingObjectConfiguration,
    IAudioProcessingObjectRT,
    IAudioSystemEffects
)]
struct GlassBoardApo {
    rt: UnsafeCell<RtState>,
}

unsafe impl Send for GlassBoardApo {}
unsafe impl Sync for GlassBoardApo {}

impl GlassBoardApo {
    fn new() -> Self {
        DLL_REF_COUNT.fetch_add(1, Ordering::Relaxed);
        Self {
            rt: UnsafeCell::new(RtState {
                bus: MappedAudioBus::open_or_create().ok(),
                ..Default::default()
            }),
        }
    }
}

impl Drop for GlassBoardApo {
    fn drop(&mut self) {
        DLL_REF_COUNT.fetch_sub(1, Ordering::Relaxed);
    }
}

impl IAudioSystemEffects_Impl for GlassBoardApo_Impl {}

impl IAudioProcessingObject_Impl for GlassBoardApo_Impl {
    fn Reset(&self) -> Result<()> {
        unsafe {
            let st = &mut *self.rt.get();
            st.resample_accum = 0.0;
            st.prev_sb = (0.0, 0.0);
            st.cur_sb = (0.0, 0.0);
        }
        Ok(())
    }

    fn GetLatency(&self) -> Result<i64> {
        Ok(0)
    }

    fn GetRegistrationProperties(&self) -> Result<*mut APO_REG_PROPERTIES> {
        unsafe {
            let mem = CoTaskMemAlloc(std::mem::size_of::<APO_REG_PROPERTIES>()) as *mut APO_REG_PROPERTIES;
            if mem.is_null() {
                return Err(Error::from(E_POINTER));
            }
            std::ptr::write_bytes(mem, 0, 1);
            let props = &mut *mem;
            props.clsid = CLSID_GLASSBOARD_APO;
            props.Flags = APO_FLAG(
                APO_FLAG_INPLACE.0
                    | APO_FLAG_SAMPLESPERFRAME_MUST_MATCH.0
                    | APO_FLAG_FRAMESPERSECOND_MUST_MATCH.0
                    | APO_FLAG_BITSPERSAMPLE_MUST_MATCH.0,
            );
            write_wide(&mut props.szFriendlyName, "GlassBoard Microphone Injector APO");
            write_wide(&mut props.szCopyrightInfo, "GlassBoard Local Audio");
            props.u32MajorVersion = 1;
            props.u32MinorVersion = 0;
            props.u32MinInputConnections = 1;
            props.u32MaxInputConnections = 1;
            props.u32MinOutputConnections = 1;
            props.u32MaxOutputConnections = 1;
            props.u32MaxInstances = 16;
            props.u32NumAPOInterfaces = 1;
            props.iidAPOInterfaceList[0] = IAudioProcessingObject::IID;
            Ok(mem)
        }
    }

    fn Initialize(&self, _cbdatasize: u32, _pbydata: *const u8) -> Result<()> {
        unsafe {
            let st = &mut *self.rt.get();
            if st.bus.is_none() {
                st.bus = MappedAudioBus::open_or_create().ok();
            }
        }
        Ok(())
    }

    fn IsInputFormatSupported(
        &self,
        _poppositeformat: Option<&IAudioMediaType>,
        prequestedinputformat: Option<&IAudioMediaType>,
    ) -> Result<IAudioMediaType> {
        prequestedinputformat.cloned().ok_or_else(|| Error::from(E_INVALIDARG))
    }

    fn IsOutputFormatSupported(
        &self,
        _poppositeformat: Option<&IAudioMediaType>,
        prequestedoutputformat: Option<&IAudioMediaType>,
    ) -> Result<IAudioMediaType> {
        prequestedoutputformat.cloned().ok_or_else(|| Error::from(E_INVALIDARG))
    }

    fn GetInputChannelCount(&self) -> Result<u32> {
        unsafe { Ok((*self.rt.get()).channels.max(1)) }
    }
}

impl IAudioProcessingObjectConfiguration_Impl for GlassBoardApo_Impl {
    fn LockForProcess(
        &self,
        u32numinputconnections: u32,
        ppinputconnections: *const *const APO_CONNECTION_DESCRIPTOR,
        u32numoutputconnections: u32,
        _ppoutputconnections: *const *const APO_CONNECTION_DESCRIPTOR,
    ) -> Result<()> {
        if u32numinputconnections < 1 || u32numoutputconnections < 1 || ppinputconnections.is_null() {
            return Err(Error::from(E_INVALIDARG));
        }
        unsafe {
            let desc = &*(*ppinputconnections);
            if let Some(fmt) = desc.pFormat.as_ref() {
                if let Ok(ufmt) = fmt.GetUncompressedAudioFormat() {
                    let st = &mut *self.rt.get();
                    st.channels = ufmt.dwSamplesPerFrame.max(1);
                    st.mic_sample_rate = (ufmt.fFramesPerSecond as u32).max(8_000);
                }
            }
            let st = &mut *self.rt.get();
            if st.bus.is_none() {
                st.bus = MappedAudioBus::open_or_create().ok();
            }
        }
        Ok(())
    }

    fn UnlockForProcess(&self) -> Result<()> {
        Ok(())
    }
}

impl IAudioProcessingObjectRT_Impl for GlassBoardApo_Impl {
    fn APOProcess(
        &self,
        u32numinputconnections: u32,
        ppinputconnections: *const *const APO_CONNECTION_PROPERTY,
        u32numoutputconnections: u32,
        ppoutputconnections: *mut *mut APO_CONNECTION_PROPERTY,
    ) {
        if u32numinputconnections < 1
            || u32numoutputconnections < 1
            || ppinputconnections.is_null()
            || ppoutputconnections.is_null()
        {
            return;
        }
        unsafe {
            let in_prop = &*(*ppinputconnections);
            let out_prop = &mut *(*ppoutputconnections);
            let frames = in_prop.u32ValidFrameCount as usize;
            let st = &mut *self.rt.get();
            let channels = st.channels.max(1) as usize;
            let in_ptr = in_prop.pBuffer as *const f32;
            let out_ptr = out_prop.pBuffer as *mut f32;

            out_prop.u32ValidFrameCount = in_prop.u32ValidFrameCount;
            if in_ptr.is_null() || out_ptr.is_null() || frames == 0 {
                return;
            }
            let in_silent = in_prop.u32BufferFlags == BUFFER_SILENT;
            let Some(ref mapped) = st.bus else {
                if !in_silent && in_ptr != out_ptr {
                    std::ptr::copy_nonoverlapping(in_ptr, out_ptr, frames * channels);
                }
                out_prop.u32BufferFlags = in_prop.u32BufferFlags;
                return;
            };

            let bus = mapped.bus();
            bus.bump_heartbeat();

            let enabled = bus.routing_enabled.load(Ordering::Relaxed) != 0;
            let muted = bus.muted.load(Ordering::Relaxed) != 0;
            let mode = bus.routing_mode.load(Ordering::Relaxed);

            if !enabled || muted || mode == MODE_MIC_ONLY {
                while bus.pop_stereo().is_some() {}
                let mic_gain = if muted { 0.0 } else { bus.mic_gain() };
                for i in 0..(frames * channels) {
                    let s = if in_silent { 0.0 } else { *in_ptr.add(i) };
                    *out_ptr.add(i) = soft_limit(s * mic_gain);
                }
                out_prop.u32BufferFlags = if in_silent || muted { BUFFER_SILENT } else { BUFFER_VALID };
                return;
            }

            let sb_gain = bus.sb_gain();
            let mic_gain = if mode == MODE_SOUNDBOARD_ONLY { 0.0 } else { bus.mic_gain() };
            let bus_rate = bus.sample_rate.load(Ordering::Relaxed).max(8_000) as f64;
            let ratio = bus_rate / st.mic_sample_rate.max(8_000) as f64;
            let mut has_sb_audio = false;

            for f in 0..frames {
                st.resample_accum += ratio;
                while st.resample_accum >= 1.0 {
                    st.resample_accum -= 1.0;
                    st.prev_sb = st.cur_sb;
                    st.cur_sb = bus.pop_stereo().unwrap_or((st.cur_sb.0 * 0.9, st.cur_sb.1 * 0.9));
                }
                let frac = st.resample_accum as f32;
                let sb_l = (st.prev_sb.0 + (st.cur_sb.0 - st.prev_sb.0) * frac) * sb_gain;
                let sb_r = (st.prev_sb.1 + (st.cur_sb.1 - st.prev_sb.1) * frac) * sb_gain;
                if sb_l.abs() > 1e-5 || sb_r.abs() > 1e-5 {
                    has_sb_audio = true;
                }
                let base = f * channels;
                if channels == 1 {
                    let mic_s = if in_silent { 0.0 } else { *in_ptr.add(base) };
                    *out_ptr.add(base) = soft_limit(mic_s * mic_gain + (sb_l + sb_r) * 0.5);
                } else {
                    for ch in 0..channels {
                        let mic_s = if in_silent { 0.0 } else { *in_ptr.add(base + ch) };
                        let sb_s = match ch { 0 => sb_l, 1 => sb_r, _ => 0.0 };
                        *out_ptr.add(base + ch) = soft_limit(mic_s * mic_gain + sb_s);
                    }
                }
            }
            out_prop.u32BufferFlags = if !in_silent || has_sb_audio { BUFFER_VALID } else { BUFFER_SILENT };
        }
    }

    fn CalcInputFrames(&self, u32outputframecount: u32) -> u32 { u32outputframecount }
    fn CalcOutputFrames(&self, u32inputframecount: u32) -> u32 { u32inputframecount }
}

#[implement(IClassFactory)]
struct GlassBoardFactory;

impl IClassFactory_Impl for GlassBoardFactory_Impl {
    fn CreateInstance(
        &self,
        punkouter: Option<&IUnknown>,
        riid: *const GUID,
        ppvobject: *mut *mut c_void,
    ) -> Result<()> {
        if punkouter.is_some() { return Err(Error::from(CLASS_E_NOAGGREGATION)); }
        if riid.is_null() || ppvobject.is_null() { return Err(Error::from(E_POINTER)); }
        unsafe {
            *ppvobject = std::ptr::null_mut();
            let obj: IAudioProcessingObject = GlassBoardApo::new().into();
            let unk: IUnknown = obj.into();
            unk.query(riid, ppvobject).ok()
        }
    }

    fn LockServer(&self, flock: BOOL) -> Result<()> {
        if flock.as_bool() { DLL_REF_COUNT.fetch_add(1, Ordering::Relaxed); }
        else { DLL_REF_COUNT.fetch_sub(1, Ordering::Relaxed); }
        Ok(())
    }
}

#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(
    rclsid: *const GUID,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if rclsid.is_null() || riid.is_null() || ppv.is_null() { return E_POINTER; }
    *ppv = std::ptr::null_mut();
    if *rclsid != CLSID_GLASSBOARD_APO { return CLASS_E_CLASSNOTAVAILABLE; }
    let factory: IClassFactory = GlassBoardFactory.into();
    let unk: IUnknown = factory.into();
    unk.query(riid, ppv)
}

#[no_mangle]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    if DLL_REF_COUNT.load(Ordering::Relaxed) == 0 { S_OK } else { S_FALSE }
}

#[inline]
fn soft_limit(s: f32) -> f32 {
    if s.abs() <= 0.85 { s } else { (s * 1.15).tanh() * 0.98 }
}

fn write_wide(dst: &mut [u16], text: &str) {
    for (slot, ch) in dst.iter_mut().zip(text.encode_utf16()) { *slot = ch; }
    if let Some(last) = dst.last_mut() { *last = 0; }
}
