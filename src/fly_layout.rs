//! The keyboard layout chooser flyout (the capsule's right input-method button).

use std::ffi::c_void;

use windows::core::{GUID, Interface};
use windows::Win32::Globalization::{GetLocaleInfoW, LOCALE_SLOCALIZEDDISPLAYNAME};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Input::KeyboardAndMouse::HKL;
use windows::Win32::UI::TextServices::{
    CLSID_TF_InputProcessorProfiles, ITfInputProcessorProfileMgr, ITfInputProcessorProfiles,
    TF_INPUTPROCESSORPROFILE, TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE, TF_IPPMF_FORSESSION,
    TF_PROFILETYPE_INPUTPROCESSOR, TF_PROFILETYPE_KEYBOARDLAYOUT,
};

use crate::flyout::{white, Cmd, Content, Ui};

const ID_PROFILE: u32 = 100;
const ID_SETTINGS: u32 = 1;
const ROW_H: f32 = 54.0;
const BADGE_GREEN: (u8, u8, u8, u8) = (0x07, 0xC1, 0x60, 0xFF);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayoutProfile {
    pub profile_type: u32,
    pub langid: u16,
    pub clsid: GUID,
    pub guid_profile: GUID,
    pub hkl: isize,
    pub name: String,
    pub detail: String,
    pub badge: String,
    pub badge_green: bool,
}

fn locale_display_name(lang: u16) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { GetLocaleInfoW(lang as u32, LOCALE_SLOCALIZEDDISPLAYNAME, Some(&mut buf)) };
    if n > 1 {
        String::from_utf16_lossy(&buf[..(n as usize - 1).min(buf.len())])
    } else {
        format!("{lang:04X}")
    }
}

fn layout_detail(lang: u16) -> String {
    let zh = crate::i18n::lang() == crate::i18n::Lang::ZhCn;
    if lang == 0x0409 {
        if zh { "美式键盘".into() } else { "US keyboard".into() }
    } else if zh {
        "键盘布局".into()
    } else {
        "Keyboard layout".into()
    }
}

fn profile_badge(profile_type: u32, lang: u16, desc: &str) -> (String, bool) {
    if profile_type == TF_PROFILETYPE_KEYBOARDLAYOUT {
        return (crate::system_stats::input_layout_label(lang, None), false);
    }
    if lang & 0x03ff == 0x04 {
        if desc.contains("微信") {
            return ("微".into(), true);
        }
        if desc.contains("拼") {
            return ("拼".into(), false);
        }
        if desc.contains("五笔") {
            return ("五".into(), false);
        }
        if let Some(c) = desc.chars().next() {
            return (c.to_string(), false);
        }
    }
    (crate::system_stats::input_layout_label(lang, None), false)
}

/// TSF marks enabled profiles with flag bit 0x2 in EnumProfiles; disabled profiles have 0.
fn keeps_profile(requested_lang: u16, profile_type: u32, lang: u16, flags: u32) -> bool {
    matches!(profile_type, TF_PROFILETYPE_INPUTPROCESSOR | TF_PROFILETYPE_KEYBOARDLAYOUT)
        && lang == requested_lang
        && flags & 0x2 != 0
}

fn enumerate_profiles() -> Vec<LayoutProfile> {
    unsafe {
        let Ok(mgr) = CoCreateInstance::<_, ITfInputProcessorProfileMgr>(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER) else {
            return Vec::new();
        };
        let Ok(profiles) = mgr.cast::<ITfInputProcessorProfiles>() else { return Vec::new() };
        let mut ptr: *mut u16 = std::ptr::null_mut();
        let mut count = 0u32;
        if profiles.GetLanguageList(&mut ptr, &mut count).is_err() || ptr.is_null() {
            return Vec::new();
        }
        let langs = std::slice::from_raw_parts(ptr, count as usize).to_vec();
        CoTaskMemFree(Some(ptr as *const c_void));
        let mut out = Vec::new();
        for lang in langs {
            let Ok(en) = mgr.EnumProfiles(lang) else { continue };
            loop {
                let mut one = [TF_INPUTPROCESSORPROFILE::default()];
                let mut fetched = 0u32;
                if en.Next(&mut one, &mut fetched).is_err() || fetched == 0 {
                    break;
                }
                let p = one[0];
                if !keeps_profile(lang, p.dwProfileType, p.langid, p.dwFlags) {
                    continue;
                }
                let desc = if p.dwProfileType == TF_PROFILETYPE_KEYBOARDLAYOUT {
                    String::new()
                } else {
                    profiles
                        .GetLanguageProfileDescription(&p.clsid, p.langid, &p.guidProfile)
                        .map(|s| s.to_string())
                        .unwrap_or_default()
                };
                let detail = if p.dwProfileType == TF_PROFILETYPE_KEYBOARDLAYOUT || desc.is_empty() {
                    layout_detail(p.langid)
                } else {
                    desc.clone()
                };
                let (badge, badge_green) = profile_badge(p.dwProfileType, p.langid, &desc);
                out.push(LayoutProfile {
                    profile_type: p.dwProfileType,
                    langid: p.langid,
                    clsid: p.clsid,
                    guid_profile: p.guidProfile,
                    hkl: p.hkl.0 as isize,
                    name: locale_display_name(p.langid),
                    detail,
                    badge,
                    badge_green,
                });
            }
        }
        out
    }
}

fn activate_profile(p: &LayoutProfile) -> bool {
    unsafe {
        let Ok(mgr) = CoCreateInstance::<_, ITfInputProcessorProfileMgr>(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER) else {
            return false;
        };
        let hkl = HKL(p.hkl as *mut c_void);
        mgr.ActivateProfile(
            p.profile_type,
            p.langid,
            &p.clsid,
            &p.guid_profile,
            hkl,
            TF_IPPMF_FORSESSION | TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE,
        )
        .is_ok()
    }
}

pub struct KeyboardLayoutFly {
    profiles: Vec<LayoutProfile>,
    /// Windows 11 input-switcher look for the capsule taskbar; classic mode keeps the original layout.
    win_style: bool,
    cur_idx: Option<usize>,
}

/// Match the exact active profile: TSF IMEs (hkl == 0) share langid 0x0804 so match on profile description;
/// plain keyboard layouts match on HKL, falling back to language only when no exact profile is known.
fn match_active_index(profiles: &[LayoutProfile], sig: Option<(usize, String)>, langid: u16) -> Option<usize> {
    if let Some((hkl, desc)) = &sig {
        if *hkl == 0 && !desc.is_empty() {
            if let Some(i) = profiles.iter().position(|p| p.profile_type == TF_PROFILETYPE_INPUTPROCESSOR && p.detail == *desc && p.langid == langid) {
                return Some(i);
            }
            if let Some(i) = profiles.iter().position(|p| p.profile_type == TF_PROFILETYPE_INPUTPROCESSOR && p.detail == *desc) {
                return Some(i);
            }
        } else if *hkl != 0 {
            if let Some(i) = profiles.iter().position(|p| p.profile_type == TF_PROFILETYPE_KEYBOARDLAYOUT && p.hkl == *hkl as isize) {
                return Some(i);
            }
        }
    }
    profiles.iter().position(|p| p.langid == langid)
}

impl KeyboardLayoutFly {
    pub fn new() -> KeyboardLayoutFly {
        Self::with_style(false)
    }

    pub fn new_win() -> KeyboardLayoutFly {
        Self::with_style(true)
    }

    fn with_style(win_style: bool) -> KeyboardLayoutFly {
        let profiles = enumerate_profiles();
        let langid = crate::system_stats::current_input_method().lang as u16;
        let cur_idx = match_active_index(&profiles, crate::system_stats::active_profile_signature(), langid);
        KeyboardLayoutFly { profiles, win_style, cur_idx }
    }

    #[cfg(test)]
    fn with_profiles(profiles: Vec<LayoutProfile>) -> KeyboardLayoutFly {
        KeyboardLayoutFly { profiles, win_style: false, cur_idx: None }
    }

    fn draw_win(&mut self, ui: &mut Ui) -> f32 {
        let w = ui.w;
        let cur_idx = self.cur_idx;
        const ROW_H: f32 = 44.0;
        let mut y = 0.0;
        for (i, p) in self.profiles.iter().enumerate() {
            let id = ID_PROFILE + i as u32;
            let hov = ui.hit(id, 0.0, y, w, ROW_H);
            let is_cur = cur_idx == Some(i);
            if is_cur {
                ui.fill(0.0, y, w, ROW_H, 4.0, white(0x24));
            } else if hov {
                ui.fill(0.0, y, w, ROW_H, 4.0, white(0x12));
            }
            ui.fill(10.0, y + 10.0, 24.0, 24.0, 4.0, white(0x14));
            let bsize = if p.badge.chars().count() > 2 { 9.0 } else { 12.0 };
            let bw = ui.text_w(&p.badge, bsize, 600);
            ui.text_mid(22.0 - bw / 2.0, y + 22.0, &p.badge, bsize, 600, white(0xF0), 22.0);
            ui.text_mid(44.0, y + 14.0, &p.name, 12.5, 600, white(0xF5), w - 76.0);
            ui.text_mid(44.0, y + 31.0, &p.detail, 11.0, 400, white(0xA0), w - 76.0);
            if is_cur {
                ui.glyph(w - 16.0, y + ROW_H / 2.0, '\u{E73E}', 12.0, (0x4C, 0xC2, 0xFF, 0xFF));
            }
            y += ROW_H;
        }
        if self.profiles.is_empty() {
            let msg = if crate::i18n::lang() == crate::i18n::Lang::ZhCn { "未找到键盘布局" } else { "No keyboard layouts" };
            ui.text_mid(10.0, y + 18.0, msg, 12.0, 400, white(0x99), w - 20.0);
            y += 38.0;
        }
        y += 4.0;
        ui.divider(y);
        y += 6.0;
        if ui.hit(ID_SETTINGS, 0.0, y, w, 34.0) {
            ui.fill(0.0, y, w, 34.0, 4.0, white(0x12));
        }
        ui.glyph(22.0, y + 17.0, '\u{E713}', 13.0, white(0xD0));
        ui.text_mid(44.0, y + 17.0, crate::i18n::t("Language settings"), 12.0, 400, white(0xEC), w - 50.0);
        y + 34.0
    }

    fn pick_with(&mut self, index: usize, activate: impl FnOnce(&LayoutProfile) -> bool) -> Cmd {
        let Some(p) = self.profiles.get(index) else { return Cmd::None };
        if activate(p) {
            Cmd::Close
        } else {
            Cmd::None
        }
    }
}

impl Content for KeyboardLayoutFly {
    fn width(&self) -> f32 {
        if self.win_style { 272.0 + 2.0 * crate::flyout::MARGIN } else { 320.0 + 2.0 * 8.0 + 2.0 * 13.0 }
    }

    fn padding(&self) -> (f32, f32) {
        if self.win_style { (6.0, 8.0) } else { (8.0, 10.0) }
    }

    fn panel_radius(&self) -> f32 {
        if self.win_style { 8.0 } else { 16.0 }
    }

    fn panel_fill(&self) -> (u8, u8, u8, u8) {
        if self.win_style { (0x24, 0x24, 0x28, 0xF6) } else { (0x1C, 0x1C, 0x1F, 0xF2) }
    }

    fn draw(&mut self, ui: &mut Ui) -> f32 {
        if self.win_style {
            return self.draw_win(ui);
        }
        let w = ui.w;
        let zh = crate::i18n::lang() == crate::i18n::Lang::ZhCn;
        let title = if zh { "键盘布局" } else { "Keyboard layout" };
        ui.text_mid(8.0, 15.0, title, 13.5, 600, white(0xF2), w - 110.0);
        let hint = "Win + Space";
        let hw = ui.text_w(hint, 11.0, 500);
        ui.text_mid(w - 8.0 - hw, 15.0, hint, 11.0, 500, white(0x88), hw + 2.0);

        let mut y = 32.0;
        for (i, p) in self.profiles.iter().enumerate() {
            let id = ID_PROFILE + i as u32;
            ui.row(id, 0.0, y, w, ROW_H);
            if p.badge_green {
                ui.circle(28.0, y + ROW_H / 2.0, 14.0, BADGE_GREEN);
            }
            let (size, weight) = if p.badge.chars().count() <= 1 { (15.0, 500) } else { (10.5, 600) };
            let bw = ui.text_w(&p.badge, size, weight);
            ui.text_mid(28.0 - bw / 2.0, y + ROW_H / 2.0, &p.badge, size, weight, white(0xFA), 0.0);
            ui.text_mid(52.0, y + 20.0, &p.name, 13.5, 600, white(0xF2), w - 58.0);
            ui.text_mid(52.0, y + 38.0, &p.detail, 11.5, 400, white(0x99), w - 58.0);
            y += ROW_H;
        }
        if self.profiles.is_empty() {
            let msg = if zh { "未找到键盘布局" } else { "No keyboard layouts" };
            ui.text_mid(8.0, y + 18.0, msg, 12.0, 400, white(0x88), w - 16.0);
            y += 36.0;
        }
        y += 4.0;
        ui.divider(y);
        y += 6.0;
        ui.row(ID_SETTINGS, 0.0, y, w, 36.0);
        let more = if zh { "更多键盘设置" } else { "More keyboard settings" };
        ui.text_mid(12.0, y + 18.0, more, 12.5, 400, white(0xE6), w - 24.0);
        y + 36.0
    }

    fn click(&mut self, id: u32, _fx: f32) -> Cmd {
        if id == ID_SETTINGS {
            return Cmd::Launch("ms-settings:regionlanguage".into());
        }
        if id >= ID_PROFILE {
            return self.pick_with((id - ID_PROFILE) as usize, activate_profile);
        }
        Cmd::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(lang: u16, guid_profile: GUID, badge: &str) -> LayoutProfile {
        LayoutProfile {
            profile_type: TF_PROFILETYPE_INPUTPROCESSOR,
            langid: lang,
            clsid: GUID::zeroed(),
            guid_profile,
            hkl: 0,
            name: locale_display_name(lang),
            detail: badge.into(),
            badge: badge.into(),
            badge_green: false,
        }
    }

    #[test]
    fn active_match_picks_pinyin_over_wechat_for_same_langid() {
        let wechat = profile(0x0804, GUID::zeroed(), "微信输入法");
        let pinyin = profile(0x0804, GUID::zeroed(), "微软拼音");
        let list = vec![wechat, pinyin];
        assert_eq!(match_active_index(&list, Some((0, "微软拼音".into())), 0x0804), Some(1));
        assert_eq!(match_active_index(&list, Some((0, "微信输入法".into())), 0x0804), Some(0));
        // Unknown profile description falls back to first of that language, not an out-of-bounds index.
        assert_eq!(match_active_index(&list, Some((0, "其他输入法".into())), 0x0804), Some(0));
    }

    #[test]
    fn badge_matches_native_layout_style() {
        assert_eq!(profile_badge(TF_PROFILETYPE_INPUTPROCESSOR, 0x0804, "微信输入法"), ("微".into(), true));
        assert_eq!(profile_badge(TF_PROFILETYPE_INPUTPROCESSOR, 0x0804, "微软拼音"), ("拼".into(), false));
        assert_eq!(profile_badge(TF_PROFILETYPE_KEYBOARDLAYOUT, 0x0409, ""), ("ENG".into(), false));
    }

    #[test]
    fn only_enabled_profiles_for_user_languages_are_listed() {
        assert!(keeps_profile(0x0804, TF_PROFILETYPE_INPUTPROCESSOR, 0x0804, 0x2));
        assert!(!keeps_profile(0x0804, TF_PROFILETYPE_INPUTPROCESSOR, 0x0804, 0x0));
        assert!(!keeps_profile(0x0804, TF_PROFILETYPE_INPUTPROCESSOR, 0x0000, 0x3));
        assert!(keeps_profile(0x0409, TF_PROFILETYPE_KEYBOARDLAYOUT, 0x0409, 0x2));
    }

    #[test]
    fn choosing_a_layout_activates_it_and_closes_the_popup() {
        let first = GUID::from_u128(1);
        let second = GUID::from_u128(2);
        let mut fly = KeyboardLayoutFly::with_profiles(vec![profile(0x0804, first, "拼"), profile(0x0804, second, "微")]);
        let mut picked = None;
        let cmd = fly.pick_with(1, |p| {
            picked = Some(p.guid_profile);
            true
        });
        assert!(matches!(cmd, Cmd::Close));
        assert_eq!(picked, Some(second));
        let cmd = fly.pick_with(0, |_| false);
        assert!(matches!(cmd, Cmd::None));
        assert!(matches!(fly.click(ID_SETTINGS, 0.0), Cmd::Launch(uri) if uri == "ms-settings:regionlanguage"));
    }
}
