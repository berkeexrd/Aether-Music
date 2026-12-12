//! Native OS audio playback endpoint enumeration and default-output switching.
//! On Windows, WebView2 frequently hides non-default `audiooutput` devices in
//! `navigator.mediaDevices.enumerateDevices()` unless microphone permission is
//! granted (and fails completely when no microphone is attached). Enumerating
//! WASAPI render endpoints directly via COM avoids any mic prompt and exposes
//! every active speaker, headset, and HDMI monitor.

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioOutputDevice {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

#[cfg(target_os = "windows")]
mod imp {
    use super::AudioOutputDevice;
    use std::ffi::c_void;
    use windows::core::{GUID, HRESULT, IUnknown, Interface, PCWSTR, PWSTR};
    use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
    use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
    use windows::Win32::Media::Audio::{
        DEVICE_STATE_ACTIVE, ERole, IMMDeviceEnumerator, MMDeviceEnumerator, eCommunications,
        eConsole, eMultimedia, eRender,
    };
    use windows::Win32::System::Com::StructuredStorage::PropVariantClear;
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
        CoUninitialize, STGM_READ,
    };

    const CLSID_POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    const IID_POLICY_CONFIG: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);

    struct ComGuard(bool);
    impl ComGuard {
        fn enter() -> Result<Self, String> {
            let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            if hr.is_ok() {
                Ok(Self(true))
            } else if hr == RPC_E_CHANGED_MODE {
                Ok(Self(false))
            } else {
                Err(format!("COM init failed: {hr:?}"))
            }
        }
    }
    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.0 {
                unsafe { CoUninitialize() };
            }
        }
    }

    unsafe fn take_pwstr(p: PWSTR) -> String {
        if p.is_null() {
            return String::new();
        }
        let s = unsafe { p.to_string() }.unwrap_or_default();
        unsafe { CoTaskMemFree(Some(p.as_ptr() as *const c_void)) };
        s
    }

    pub fn list_audio_outputs() -> Result<Vec<AudioOutputDevice>, String> {
        let _com = ComGuard::enter()?;
        unsafe {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                    .map_err(|e| format!("MMDeviceEnumerator failed: {e}"))?;

            let default_id = enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .and_then(|dev| dev.GetId())
                .map(|p| take_pwstr(p))
                .unwrap_or_default();

            let collection = enumerator
                .EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)
                .map_err(|e| format!("EnumAudioEndpoints failed: {e}"))?;

            let count = collection
                .GetCount()
                .map_err(|e| format!("GetCount failed: {e}"))?;

            let mut out = Vec::with_capacity(count as usize);
            for idx in 0..count {
                let Ok(dev) = collection.Item(idx) else {
                    continue;
                };
                let id = match dev.GetId() {
                    Ok(p) => take_pwstr(p),
                    Err(_) => continue,
                };
                if id.is_empty() {
                    continue;
                }

                let mut name = String::new();
                if let Ok(store) = dev.OpenPropertyStore(STGM_READ) {
                    if let Ok(mut pv) = store.GetValue(&PKEY_Device_FriendlyName) {
                        let s = pv.to_string();
                        if !s.trim().is_empty() {
                            name = s.trim().to_string();
                        }
                        let _ = PropVariantClear(&mut pv);
                    }
                }
                if name.is_empty() {
                    name = format!("Audio Output {}", idx + 1);
                }

                out.push(AudioOutputDevice {
                    is_default: id == default_id,
                    id,
                    name,
                });
            }

            Ok(out)
        }
    }

    pub fn set_default_audio_output(device_id: &str) -> Result<(), String> {
        let trimmed = device_id.trim();
        if trimmed.is_empty() {
            return Err("Missing audio output device id".into());
        }
        let _com = ComGuard::enter()?;
        let wide: Vec<u16> = trimmed.encode_utf16().chain(std::iter::once(0)).collect();

        unsafe {
            let unk: IUnknown = CoCreateInstance(&CLSID_POLICY_CONFIG, None, CLSCTX_ALL)
                .map_err(|e| format!("PolicyConfig unavailable: {e}"))?;

            let mut policy_ptr: *mut c_void = std::ptr::null_mut();
            unk.query(&IID_POLICY_CONFIG, &mut policy_ptr)
                .ok()
                .map_err(|e| format!("QueryInterface IPolicyConfig failed: {e}"))?;

            if policy_ptr.is_null() {
                return Err("IPolicyConfig pointer was null".into());
            }

            // Vtable slots:
            //   0..=2: IUnknown (QueryInterface, AddRef, Release)
            //   3..=12: IPolicyConfig methods
            //   13: SetDefaultEndpoint(PCWSTR wszDeviceId, ERole eRole)
            let vtbl = *(policy_ptr as *const *const *const c_void);
            let set_default_fn: unsafe extern "system" fn(*mut c_void, PCWSTR, ERole) -> HRESULT =
                std::mem::transmute(*vtbl.add(13));
            let release_fn: unsafe extern "system" fn(*mut c_void) -> u32 =
                std::mem::transmute(*vtbl.add(2));

            let mut last_hr = HRESULT(0);
            for role in [eConsole, eMultimedia, eCommunications] {
                let hr = set_default_fn(policy_ptr, PCWSTR(wide.as_ptr()), role);
                if hr.is_err() {
                    last_hr = hr;
                }
            }
            release_fn(policy_ptr);

            if last_hr.is_err() {
                return Err(format!("SetDefaultEndpoint failed: {last_hr:?}"));
            }
            Ok(())
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use super::AudioOutputDevice;

    pub fn list_audio_outputs() -> Result<Vec<AudioOutputDevice>, String> {
        Ok(Vec::new())
    }

    pub fn set_default_audio_output(_device_id: &str) -> Result<(), String> {
        Err("Native default audio switching is only implemented on Windows".into())
    }
}

pub use imp::{list_audio_outputs, set_default_audio_output};
