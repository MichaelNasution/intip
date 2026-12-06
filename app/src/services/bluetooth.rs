#![allow(dead_code)]

use crate::services::to_wide_null;
use windows::core::PCWSTR;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_DevNode_PropertyW, CM_Get_Device_ID_ListW, CM_Get_Device_ID_List_SizeW,
    CM_Locate_DevNodeW, CM_GETIDLIST_FILTER_ENUMERATOR, CM_GETIDLIST_FILTER_PRESENT,
    CM_LOCATE_DEVNODE_NORMAL, CONFIGRET,
};
use windows::Win32::Devices::Properties::{
    DEVPKEY_Device_FriendlyName, DEVPKEY_NAME, DEVPROPTYPE, DEVPROP_TYPE_STRING,
};

const CR_SUCCESS: CONFIGRET = CONFIGRET(0);

/// Audio profile UUID substrings present in `BTHENUM` Bluetooth audio PnP device instance IDs:
/// - `{0000110B-...}`: A2DP Audio Sink (headphones/speakers)
/// - `{0000111E-...}`: Hands-Free Profile (HFP)
/// - `{00001108-...}`: Headset Profile (HSP)
const BT_AUDIO_UUIDS: [&str; 3] = ["{0000110B-", "{0000111E-", "{00001108-"];

fn clean_bt_audio_name(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    for suffix in [
        " Hands-Free AG Audio",
        " Hands-Free HF Audio",
        " Hands-Free",
        " Avrcp Transport",
        " Stereo",
    ] {
        if let Some(stripped) = s.strip_suffix(suffix) {
            s = stripped.trim().to_string();
        }
    }
    s
}

fn read_devnode_string_prop(devinst: u32, key: &windows::Win32::Devices::Properties::DEVPROPKEY) -> Option<String> {
    let mut prop_type = DEVPROPTYPE::default();
    let mut size_bytes: u32 = 0;
    unsafe {
        let _ = CM_Get_DevNode_PropertyW(devinst, key, &mut prop_type, None, &mut size_bytes, 0);
        if size_bytes < 2 || size_bytes > 4096 {
            return None;
        }
        let mut buf = vec![0u8; size_bytes as usize];
        let cr = CM_Get_DevNode_PropertyW(
            devinst,
            key,
            &mut prop_type,
            Some(buf.as_mut_ptr()),
            &mut size_bytes,
            0,
        );
        if cr != CR_SUCCESS || prop_type != DEVPROP_TYPE_STRING {
            return None;
        }
        let u16_len = (size_bytes as usize) / 2;
        let words = std::slice::from_raw_parts(buf.as_ptr() as *const u16, u16_len);
        let end = words.iter().position(|&c| c == 0).unwrap_or(words.len());
        let s = String::from_utf16_lossy(&words[..end]).trim().to_string();
        if s.is_empty() {
            None
        } else {
            Some(s)
        }
    }
}

/// Enumerates currently connected Bluetooth audio devices via Windows `cfgmgr32.dll` (`BTHENUM` query).
pub fn list_connected_bt_audio_names() -> Vec<String> {
    let filter = to_wide_null("BTHENUM");
    let flags = CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT;
    let mut len_chars: u32 = 0;
    unsafe {
        if CM_Get_Device_ID_List_SizeW(&mut len_chars, PCWSTR(filter.as_ptr()), flags) != CR_SUCCESS
            || len_chars == 0
        {
            return Vec::new();
        }
        let mut buf = vec![0u16; (len_chars as usize) + 2];
        if CM_Get_Device_ID_ListW(PCWSTR(filter.as_ptr()), &mut buf, flags) != CR_SUCCESS {
            return Vec::new();
        }

        let mut names = Vec::new();
        let mut pos = 0usize;
        while pos < buf.len() && buf[pos] != 0 {
            let end = buf[pos..].iter().position(|&c| c == 0).unwrap_or(0);
            if end == 0 {
                break;
            }
            let dev_id_wide = &buf[pos..pos + end];
            let dev_id = String::from_utf16_lossy(dev_id_wide);
            let upper = dev_id.to_ascii_uppercase();
            if BT_AUDIO_UUIDS.iter().any(|u| upper.contains(u)) {
                let mut dev_id_z = Vec::with_capacity(dev_id_wide.len() + 1);
                dev_id_z.extend_from_slice(dev_id_wide);
                dev_id_z.push(0);
                let mut devinst = 0u32;
                if CM_Locate_DevNodeW(
                    &mut devinst,
                    PCWSTR(dev_id_z.as_ptr()),
                    CM_LOCATE_DEVNODE_NORMAL,
                ) == CR_SUCCESS
                {
                    if let Some(raw_name) = read_devnode_string_prop(devinst, &DEVPKEY_Device_FriendlyName)
                        .or_else(|| read_devnode_string_prop(devinst, &DEVPKEY_NAME))
                    {
                        let clean = clean_bt_audio_name(&raw_name);
                        if !clean.is_empty()
                            && !names.iter().any(|n: &String| n.eq_ignore_ascii_case(&clean))
                        {
                            names.push(clean);
                        }
                    }
                }
            }
            pos += end + 1;
        }
        names
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_bt_name_strips_profile_suffixes() {
        assert_eq!(clean_bt_audio_name("AirPods Pro Stereo"), "AirPods Pro");
        assert_eq!(clean_bt_audio_name("Sony WH-1000XM5 Hands-Free AG Audio"), "Sony WH-1000XM5");
        assert_eq!(clean_bt_audio_name("Bose QC45"), "Bose QC45");
    }

    #[test]
    fn enumerate_bt_audio_does_not_panic() {
        let _ = list_connected_bt_audio_names();
    }
}
