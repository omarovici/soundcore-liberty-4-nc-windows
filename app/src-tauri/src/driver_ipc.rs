use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Must match `shared/include/l4nc_ioctl.h`
const FILE_DEVICE_L4NC_A2DP: u32 = 0x847A;
const METHOD_BUFFERED: u32 = 0;
const FILE_READ_ACCESS: u32 = 0x0001;
const FILE_WRITE_ACCESS: u32 = 0x0002;

const fn ctl_code(device_type: u32, function: u32, method: u32, access: u32) -> u32 {
    (device_type << 16) | (access << 14) | (function << 2) | method
}

pub const IOCTL_L4NC_GET_STATUS: u32 =
    ctl_code(FILE_DEVICE_L4NC_A2DP, 0x800, METHOD_BUFFERED, FILE_READ_ACCESS);
pub const IOCTL_L4NC_SET_CODEC: u32 =
    ctl_code(FILE_DEVICE_L4NC_A2DP, 0x801, METHOD_BUFFERED, FILE_WRITE_ACCESS);
pub const IOCTL_L4NC_RECONFIGURE_STREAM: u32 =
    ctl_code(FILE_DEVICE_L4NC_A2DP, 0x802, METHOD_BUFFERED, FILE_WRITE_ACCESS);

#[derive(Debug, Error)]
pub enum DriverIpcError {
    #[error("l4nc_a2dp.sys kernel driver is not installed or not running")]
    DriverNotInstalled,
    #[error("DeviceIoControl failed (Win32 error {0})")]
    IoctlFailed(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u32)]
pub enum CodecType {
    None = 0,
    Sbc = 1,
    Aac = 2,
    Ldac = 3,
}

impl From<u32> for CodecType {
    fn from(v: u32) -> Self {
        match v {
            1 => Self::Sbc,
            2 => Self::Aac,
            3 => Self::Ldac,
            _ => Self::None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u32)]
pub enum LdacQuality {
    Hq990 = 0,
    Sq660 = 1,
    Mq330 = 2,
    Abr = 3,
}

impl From<u32> for LdacQuality {
    fn from(v: u32) -> Self {
        match v {
            0 => Self::Hq990,
            1 => Self::Sq660,
            2 => Self::Mq330,
            _ => Self::Abr,
        }
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
#[repr(C, packed)]
#[derive(Default)]
struct RawDriverStatus {
    struct_version: u32,
    stream_state: u32,
    active_codec: u32,
    ldac_quality: u32,
    sample_rate_hz: u32,
    bits_per_sample: u32,
    bitrate_kbps: u32,
    channel_mode: u32,
    remote_bt_addr: u64,
    packets_sent: u64,
    packets_dropped: u64,
    last_avdtp_error: u32,
}

#[cfg_attr(not(windows), allow(dead_code))]
#[repr(C, packed)]
struct RawSetCodecRequest {
    struct_version: u32,
    target_codec: u32,
    ldac_quality: u32,
    sample_rate_hz: u32,
    bits_per_sample: u32,
    channel_mode: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriverStatus {
    /// The LDAC driver only exists for Windows. Elsewhere the system chooses the codec.
    pub supported: bool,
    pub driver_installed: bool,
    pub stream_state: String,
    pub active_codec: CodecType,
    pub ldac_quality: LdacQuality,
    pub sample_rate_hz: u32,
    pub bits_per_sample: u32,
    pub bitrate_kbps: u32,
    pub packets_sent: u64,
    pub packets_dropped: u64,
}

impl Default for DriverStatus {
    fn default() -> Self {
        Self {
            supported: cfg!(windows),
            driver_installed: false,
            stream_state: "Driver Not Loaded".to_string(),
            active_codec: CodecType::Aac,
            ldac_quality: LdacQuality::Hq990,
            sample_rate_hz: 48000,
            bits_per_sample: 16,
            bitrate_kbps: 256,
            packets_sent: 0,
            packets_dropped: 0,
        }
    }
}

#[cfg(windows)]
fn open_driver_handle() -> Result<windows_sys::Win32::Foundation::HANDLE, DriverIpcError> {
    use windows_sys::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };

    let path: Vec<u16> = "\\\\.\\L4NCLdacA2dp\0".encode_utf16().collect();
    unsafe {
        let handle = CreateFileW(
            path.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            std::ptr::null_mut(),
        );
        if handle == INVALID_HANDLE_VALUE {
            return Err(DriverIpcError::DriverNotInstalled);
        }
        Ok(handle)
    }
}

pub fn get_driver_status() -> DriverStatus {
    #[cfg(windows)]
    {
        use std::mem::size_of;
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::IO::DeviceIoControl;

        let handle = match open_driver_handle() {
            Ok(h) => h,
            Err(_) => return DriverStatus::default(),
        };

        let mut raw = RawDriverStatus::default();
        let mut bytes_returned: u32 = 0;

        let ok = unsafe {
            let r = DeviceIoControl(
                handle,
                IOCTL_L4NC_GET_STATUS,
                std::ptr::null(),
                0,
                &mut raw as *mut RawDriverStatus as *mut _,
                size_of::<RawDriverStatus>() as u32,
                &mut bytes_returned,
                std::ptr::null_mut(),
            );
            CloseHandle(handle);
            r != 0
        };

        if !ok {
            return DriverStatus::default();
        }

        let state_str = match raw.stream_state {
            1 => "Idle",
            2 => "Configured",
            3 => "Open",
            4 => "Streaming",
            5 => "Suspended",
            _ => "Disconnected",
        };

        DriverStatus {
            supported: true,
            driver_installed: true,
            stream_state: state_str.to_string(),
            active_codec: CodecType::from(raw.active_codec),
            ldac_quality: LdacQuality::from(raw.ldac_quality),
            sample_rate_hz: raw.sample_rate_hz,
            bits_per_sample: raw.bits_per_sample,
            bitrate_kbps: raw.bitrate_kbps,
            packets_sent: raw.packets_sent,
            packets_dropped: raw.packets_dropped,
        }
    }
    #[cfg(not(windows))]
    {
        DriverStatus::default()
    }
}

pub fn set_driver_codec(
    codec: CodecType,
    quality: LdacQuality,
    sample_rate_hz: u32,
    bits_per_sample: u32,
) -> Result<(), DriverIpcError> {
    #[cfg(windows)]
    {
        use std::mem::size_of;
        use windows_sys::Win32::Foundation::{CloseHandle, GetLastError};
        use windows_sys::Win32::System::IO::DeviceIoControl;

        let handle = open_driver_handle()?;
        let req = RawSetCodecRequest {
            struct_version: 1,
            target_codec: codec as u32,
            ldac_quality: quality as u32,
            sample_rate_hz,
            bits_per_sample,
            channel_mode: 0x01, // Stereo
        };
        let mut bytes_returned: u32 = 0;

        unsafe {
            let ok = DeviceIoControl(
                handle,
                IOCTL_L4NC_SET_CODEC,
                &req as *const RawSetCodecRequest as *const _,
                size_of::<RawSetCodecRequest>() as u32,
                std::ptr::null_mut(),
                0,
                &mut bytes_returned,
                std::ptr::null_mut(),
            );
            let err = GetLastError();
            CloseHandle(handle);
            if ok == 0 {
                return Err(DriverIpcError::IoctlFailed(err));
            }
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = (codec, quality, sample_rate_hz, bits_per_sample);
        Err(DriverIpcError::DriverNotInstalled)
    }
}
