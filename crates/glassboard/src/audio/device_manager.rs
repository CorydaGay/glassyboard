use cpal::traits::{DeviceTrait, HostTrait};

#[derive(Debug, Clone)]
pub struct AudioDeviceInfo {
    pub name: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, Default)]
pub struct DeviceList {
    pub outputs: Vec<AudioDeviceInfo>,
    pub inputs: Vec<AudioDeviceInfo>,
}

pub fn enumerate_devices() -> DeviceList {
    let host = cpal::default_host();
    let def_out = host.default_output_device().and_then(|d| d.name().ok());
    let def_in = host.default_input_device().and_then(|d| d.name().ok());

    let outputs = host.output_devices().into_iter().flatten()
        .filter_map(|d| d.name().ok())
        .map(|name| AudioDeviceInfo { is_default: def_out.as_deref() == Some(name.as_str()), name })
        .collect();
    let inputs = host.input_devices().into_iter().flatten()
        .filter_map(|d| d.name().ok())
        .map(|name| AudioDeviceInfo { is_default: def_in.as_deref() == Some(name.as_str()), name })
        .collect();
    DeviceList { outputs, inputs }
}

pub fn find_output_device(preferred_name: Option<&str>) -> Option<cpal::Device> {
    let host = cpal::default_host();
    if let Some(target) = preferred_name {
        if let Ok(mut devs) = host.output_devices() {
            if let Some(found) = devs.find(|d| d.name().ok().as_deref() == Some(target)) {
                return Some(found);
            }
        }
    }
    host.default_output_device()
}
