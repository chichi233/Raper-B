//! 识别本机「当前在位且可用」的显示适配器，并给出唯一推荐的语音引擎。
//!
//! 枚举走 SetupAPI（`SetupDiGetClassDevsW` 只取 `DIGCF_PRESENT`），驱动版本从
//! SetupAPI 打开的驱动键读取；不扫注册表全集，也不跑 `nvidia-smi`。
//! 推荐策略（沿用旧 Python 版）：只有 NVIDIA 独显 → CUDA；出现 Intel/AMD → Vulkan；
//! 没有可用显卡 → CPU。调用方只展示、下载并启动这一种引擎。
//! 旧版来源：旧版 Python 的 `gpuinfo.py`。

use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GpuInfo {
    pub name: String,
    /// nvidia / amd / intel
    pub vendor: String,
    #[serde(default)]
    pub driver: Option<String>,
}

/// 给界面的推荐结果：`backend` 用于展示（vulkan / cuda12.4 / cuda13.3 / cpu），
/// `engine_id` 对应资源清单里的引擎条目。`label` 是唯一展示名。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GpuPlan {
    pub backend: String,
    pub engine_id: String,
    pub label: String,
    pub summary: String,
    pub gpus: Vec<GpuInfo>,
}

static PLAN: OnceLock<GpuPlan> = OnceLock::new();

/// 进程内只扫描一次；启动时调用，界面和引擎监督线程读同一份缓存。
pub fn cached_plan() -> &'static GpuPlan {
    PLAN.get_or_init(scan_plan)
}

pub fn scan_plan() -> GpuPlan {
    plan_from_adapters(scan_present_adapters())
}

/// 非显示适配器 / 虚拟屏 / 远程显示一律当没有这张卡。
pub fn is_usable_adapter(name: &str) -> bool {
    let lower = name.trim().to_lowercase();
    if lower.is_empty() {
        return false;
    }
    const FAKE: [&str; 11] = [
        "microsoft basic",
        "basic display",
        "remote display",
        "indirect display",
        "idd",
        "virtual",
        "mirror",
        "parsec",
        "spacedesk",
        "usb display",
        "citrix",
    ];
    !FAKE.iter().any(|p| lower.contains(p)) && classify_vendor(&lower).is_some()
}

fn classify_vendor(lower_name: &str) -> Option<&'static str> {
    if lower_name.contains("nvidia") {
        Some("nvidia")
    } else if lower_name.contains("amd") || lower_name.contains("radeon") || lower_name.contains("advanced micro devices") {
        Some("amd")
    } else if lower_name.contains("intel") {
        Some("intel")
    } else {
        None
    }
}

/// 从 Windows 的 NVIDIA 驱动版本串（如 `32.0.15.7602`）取驱动号（576）。
fn nvidia_driver_major(driver: &str) -> Option<u32> {
    let parts: Vec<&str> = driver.split('.').collect();
    if parts.len() < 4 {
        return None;
    }
    let tail = parts[parts.len() - 2..].concat();
    if tail.len() < 5 || !tail.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let last_five = &tail[tail.len() - 5..];
    last_five[..3].parse::<u32>().ok()
}

/// 显卡型号到计算能力（粗略，用于决定 CUDA 12.4 还是 13.3）。识别不了返回 None，按保守的 12.4 处理。
fn nvidia_capability(lower_name: &str) -> Option<u32> {
    if lower_name.contains("rtx 50") || lower_name.contains("rtx pro 60") {
        Some(120)
    } else if lower_name.contains("rtx 40") {
        Some(89)
    } else if lower_name.contains("rtx 30") {
        Some(86)
    } else if lower_name.contains("rtx 20") || lower_name.contains("gtx 16") {
        Some(75)
    } else if lower_name.contains("a100")
        || lower_name.contains("a10")
        || lower_name.contains("a40")
        || lower_name.contains("l4")
        || lower_name.contains("l40")
        || lower_name.contains("h100")
        || lower_name.contains("h200")
    {
        Some(80)
    } else if lower_name.contains("v100") {
        Some(70)
    } else if lower_name.contains("gtx 10")
        || lower_name.contains("mx")
        || lower_name.contains("quadro p")
        || lower_name.contains("tesla p")
    {
        Some(61)
    } else {
        None
    }
}

/// 纯函数：显卡列表 → 唯一推荐。空列表就是 CPU。
pub fn plan_from_adapters(gpus: Vec<GpuInfo>) -> GpuPlan {
    let gpus: Vec<GpuInfo> = gpus.into_iter().filter(|g| is_usable_adapter(&g.name)).collect();
    let names = gpus.iter().map(|g| g.name.clone()).collect::<Vec<_>>().join(" / ");
    let has_nvidia = gpus.iter().any(|g| g.vendor == "nvidia");
    let has_other = gpus.iter().any(|g| g.vendor == "intel" || g.vendor == "amd");
    let (backend, engine_id, label) = if has_other {
        ("vulkan".to_string(), "vulkan-server".to_string(), "Vulkan".to_string())
    } else if has_nvidia {
        // 新架构且驱动 >= 580 才用 CUDA 13.3；其余用兼容面更大的 12.4。
        let cuda13 = gpus
            .iter()
            .filter(|g| g.vendor == "nvidia")
            .all(|g| {
                let cap = nvidia_capability(&g.name.to_lowercase());
                let drv = g.driver.as_deref().and_then(nvidia_driver_major);
                cap.is_some_and(|c| c >= 75) && drv.is_some_and(|d| d >= 580)
            });
        if cuda13 {
            ("cuda13.3".to_string(), "cuda13.3-server".to_string(), "CUDA 13.3".to_string())
        } else {
            ("cuda12.4".to_string(), "cuda12.4-server".to_string(), "CUDA 12.4".to_string())
        }
    } else {
        ("cpu".to_string(), "cpu-server".to_string(), "CPU 识别".to_string())
    };
    let summary = if names.is_empty() {
        "未发现可用显卡 → CPU 识别".to_string()
    } else {
        format!("{names} → {label}")
    };
    GpuPlan { backend, engine_id, label, summary, gpus }
}

#[cfg(windows)]
mod win_scan {
    use super::{classify_vendor, is_usable_adapter, GpuInfo};
    use std::ffi::c_void;

    type HdevInfo = *mut c_void;
    type Hkey = isize;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    /// `SP_DEVINFO_DATA`: cbSize(4) + ClassGuid(16) + DevInst(4) + 对齐(4) + Reserved(usize)。
    #[repr(C)]
    struct SpDevInfoData {
        cb_size: u32,
        class_guid: Guid,
        dev_inst: u32,
        reserved: usize,
    }

    #[link(name = "setupapi")]
    extern "system" {
        fn SetupDiGetClassDevsW(class_guid: *const Guid, enumerator: *const u16, hwnd: *mut c_void, flags: u32) -> HdevInfo;
        fn SetupDiEnumDeviceInfo(device_info_set: HdevInfo, member_index: u32, device_info_data: *mut SpDevInfoData) -> i32;
        fn SetupDiGetDeviceRegistryPropertyW(
            device_info_set: HdevInfo,
            device_info_data: *const SpDevInfoData,
            property: u32,
            property_reg_data_type: *mut u32,
            property_buffer: *mut u8,
            property_buffer_size: u32,
            required_size: *mut u32,
        ) -> i32;
        fn SetupDiDestroyDeviceInfoList(device_info_set: HdevInfo) -> i32;
        fn SetupDiOpenDevRegKey(
            device_info_set: HdevInfo,
            device_info_data: *const SpDevInfoData,
            scope: u32,
            hw_profile: u32,
            key_type: u32,
            sam_desired: u32,
        ) -> Hkey;
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn RegQueryValueExW(
            hkey: Hkey,
            value_name: *const u16,
            reserved: *mut u32,
            value_type: *mut u32,
            data: *mut u8,
            data_len: *mut u32,
        ) -> i32;
        fn RegCloseKey(hkey: Hkey) -> i32;
    }

    const DIGCF_PRESENT: u32 = 0x02;
    const SPDRP_DEVICEDESC: u32 = 0x00;
    const DICS_FLAG_GLOBAL: u32 = 0x01;
    const DIREG_DRV: u32 = 0x02;
    const KEY_READ: u32 = 0x20019;
    const ERROR_SUCCESS: i32 = 0;
    const ERROR_INSUFFICIENT_BUFFER: i32 = 122;
    const ERROR_MORE_DATA: i32 = 234;

    fn wide_to_string(buf: &[u8]) -> String {
        let units: Vec<u16> = buf.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
        String::from_utf16_lossy(&units[..end]).trim().to_string()
    }

    fn device_string(set: HdevInfo, data: &SpDevInfoData, property: u32) -> Option<String> {
        let mut buf = vec![0u8; 2048];
        let mut ty: u32 = 0;
        let mut need: u32 = 0;
        let ok = unsafe {
            SetupDiGetDeviceRegistryPropertyW(
                set,
                data as *const _,
                property,
                &mut ty as *mut u32,
                buf.as_mut_ptr(),
                buf.len() as u32,
                &mut need as *mut u32,
            )
        };
        if ok == 0 {
            let err = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
            if err == ERROR_INSUFFICIENT_BUFFER || err == ERROR_MORE_DATA {
                buf.resize((need as usize).max(2), 0);
                let ok2 = unsafe {
                    SetupDiGetDeviceRegistryPropertyW(set, data as *const _, property, &mut ty as *mut u32, buf.as_mut_ptr(), buf.len() as u32, &mut need as *mut u32)
                };
                if ok2 != 0 {
                    return Some(wide_to_string(&buf));
                }
            }
            return None;
        }
        Some(wide_to_string(&buf))
    }

    fn driver_version(set: HdevInfo, data: &SpDevInfoData) -> Option<String> {
        let key = unsafe { SetupDiOpenDevRegKey(set, data as *const _, DICS_FLAG_GLOBAL, 0, DIREG_DRV, KEY_READ) };
        if key == 0 || key == -1 {
            return None;
        }
        let name: Vec<u16> = "DriverVersion\0".encode_utf16().collect();
        let mut buf = vec![0u8; 512];
        let mut len = buf.len() as u32;
        let mut ty: u32 = 0;
        let rc = unsafe { RegQueryValueExW(key, name.as_ptr(), std::ptr::null_mut(), &mut ty as *mut u32, buf.as_mut_ptr(), &mut len as *mut u32) };
        unsafe { RegCloseKey(key) };
        if rc != ERROR_SUCCESS {
            return None;
        }
        let s = wide_to_string(&buf[..(len as usize).min(buf.len())]);
        if s.is_empty() { None } else { Some(s) }
    }

    pub(super) fn scan_present_adapters() -> Vec<GpuInfo> {
        // {4d36e968-e325-11ce-bfc1-08002be10318}，GUID_DEVCLASS_DISPLAY
        let display_class = Guid { data1: 0x4d36e968, data2: 0xe325, data3: 0x11ce, data4: [0xbf, 0xc1, 0x08, 0x00, 0x2b, 0xe1, 0x03, 0x18] };
        let set = unsafe { SetupDiGetClassDevsW(&display_class as *const _, std::ptr::null(), std::ptr::null_mut(), DIGCF_PRESENT) };
        if set.is_null() || set as isize == -1 {
            return Vec::new();
        }
        let mut out: Vec<GpuInfo> = Vec::new();
        let mut seen: Vec<String> = Vec::new();
        for index in 0..128u32 {
            let mut data = SpDevInfoData { cb_size: std::mem::size_of::<SpDevInfoData>() as u32, class_guid: display_class, dev_inst: 0, reserved: 0 };
            let ok = unsafe { SetupDiEnumDeviceInfo(set, index, &mut data as *mut _) };
            if ok == 0 {
                break;
            }
            let Some(name) = device_string(set, &data, SPDRP_DEVICEDESC) else { continue };
            if !is_usable_adapter(&name) {
                continue;
            }
            let lower = name.to_lowercase();
            if seen.iter().any(|s| *s == lower) {
                continue;
            }
            let Some(vendor) = classify_vendor(&lower) else { continue };
            seen.push(lower);
            let driver = driver_version(set, &data);
            out.push(GpuInfo { name, vendor: vendor.to_string(), driver });
        }
        unsafe { SetupDiDestroyDeviceInfoList(set) };
        out
    }
}

#[cfg(windows)]
pub fn scan_present_adapters() -> Vec<GpuInfo> {
    win_scan::scan_present_adapters()
}

#[cfg(not(windows))]
pub fn scan_present_adapters() -> Vec<GpuInfo> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gpu(name: &str, vendor: &str, driver: Option<&str>) -> GpuInfo {
        GpuInfo { name: name.to_string(), vendor: vendor.to_string(), driver: driver.map(str::to_string) }
    }

    #[test]
    fn intel_or_amd_recommends_vulkan_only() {
        let p = plan_from_adapters(vec![gpu("Intel(R) Arc(TM) A770 Graphics", "intel", Some("32.0.101.8626"))]);
        assert_eq!(p.backend, "vulkan");
        assert_eq!(p.engine_id, "vulkan-server");
        assert!(p.summary.contains("Vulkan"));
        let p = plan_from_adapters(vec![gpu("AMD Radeon RX 7900 XTX", "amd", None)]);
        assert_eq!(p.engine_id, "vulkan-server");
    }

    #[test]
    fn hybrid_laptop_prefers_igpu_vulkan() {
        let p = plan_from_adapters(vec![
            gpu("NVIDIA GeForce RTX 4090 Laptop GPU", "nvidia", Some("32.0.15.7602")),
            gpu("Intel(R) UHD Graphics", "intel", Some("31.0.101.4502")),
        ]);
        assert_eq!(p.engine_id, "vulkan-server");
    }

    #[test]
    fn nvidia_only_picks_compatible_cuda_build() {
        // 4090 + 576 驱动：能力够但驱动 < 580 → 12.4
        let p = plan_from_adapters(vec![gpu("NVIDIA GeForce RTX 4090", "nvidia", Some("32.0.15.7602"))]);
        assert_eq!(p.engine_id, "cuda12.4-server");
        // 5090 + 新驱动 → 13.3
        let p = plan_from_adapters(vec![gpu("NVIDIA GeForce RTX 5090", "nvidia", Some("32.0.16.1234"))]);
        assert_eq!(p.engine_id, "cuda13.3-server");
        // 老卡 GTX 1060 → 12.4
        let p = plan_from_adapters(vec![gpu("NVIDIA GeForce GTX 1060", "nvidia", Some("32.0.15.7602"))]);
        assert_eq!(p.engine_id, "cuda12.4-server");
        // 型号未知 → 保守 12.4
        let p = plan_from_adapters(vec![gpu("NVIDIA CMP 50HX", "nvidia", Some("32.0.16.1234"))]);
        assert_eq!(p.engine_id, "cuda12.4-server");
    }

    #[test]
    fn no_real_gpu_falls_back_to_cpu() {
        let p = plan_from_adapters(Vec::new());
        assert_eq!(p.engine_id, "cpu-server");
        assert_eq!(p.backend, "cpu");
        assert!(p.summary.contains("CPU"));
        // 虚拟 / 远程显示适配器不算显卡
        let p = plan_from_adapters(vec![
            gpu("Microsoft Basic Display Adapter", "intel", None),
            gpu("Parsec Virtual Display Adapter", "nvidia", None),
            gpu("Oray IddDriver Device", "intel", None),
            gpu("Citrix Indirect Display Adapter", "amd", None),
        ]);
        assert_eq!(p.engine_id, "cpu-server");
        assert!(p.gpus.is_empty());
    }

    #[test]
    fn driver_version_parsing() {
        assert_eq!(nvidia_driver_major("32.0.15.7602"), Some(576));
        assert_eq!(nvidia_driver_major("31.0.15.4633"), Some(546));
        assert_eq!(nvidia_driver_major("32.0.16.1234"), Some(612));
        assert_eq!(nvidia_driver_major("garbage"), None);
    }

    #[cfg(windows)]
    #[test]
    fn real_scan_only_returns_known_physical_vendors() {
        // 只读探测；结果取决于测试机（当前为 Intel Arc A770），但绝不能出现虚拟/未知厂商。
        let plan = scan_plan();
        assert!(!plan.engine_id.is_empty());
        assert!(plan.engine_id.ends_with("-server"));
        for g in &plan.gpus {
            assert!(is_usable_adapter(&g.name));
            assert!(["nvidia", "intel", "amd"].contains(&g.vendor.as_str()));
        }
        println!("gpu plan: {plan:?}");
    }
}
