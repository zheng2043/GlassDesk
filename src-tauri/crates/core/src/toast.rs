//! Windows 通知。到点由 Windows 自己弹，GlassDesk 没开着也行。
use crate::notify::Reminder;
use chrono::{Local, NaiveDateTime, TimeZone};
use std::{ffi::c_void, path::Path};
use windows::{
    core::{HSTRING, PCWSTR},
    Data::Xml::Dom::XmlDocument,
    Foundation::DateTime,
    Win32::System::Registry::{RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ},
    UI::Notifications::{
        NotificationSetting, ScheduledToastNotification, ToastNotification, ToastNotificationManager, ToastNotifier,
    },
};

/// Windows 用它认出通知是谁发的
const APP: &str = "GlassDesk.Desktop";
const GROUP: &str = "glassdesk";
type Result<T> = windows::core::Result<T>;

fn text(s: &str) -> HSTRING {
    HSTRING::from(s)
}

fn set(key: &str, name: Option<&str>, value: &str) -> Result<()> {
    let (key, value) = (text(key), text(value));
    let name = name.map(HSTRING::from);
    let name = name.as_ref().map_or(PCWSTR::null(), |n| PCWSTR(n.as_ptr()));
    let bytes = (value.len() as u32 + 1) * 2;
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &key, name, REG_SZ.0, Some(value.as_ptr() as *const c_void), bytes) }.ok()
}

/// 告诉 Windows 通知的名字和图标，以及点了通知该打开哪个程序。只写当前用户自己的设置。
/// 每次启动都写一遍，这样挪了程序的位置也不会失效。
pub fn register(exe: &Path, icon: &Path) -> Result<()> {
    let app = &format!(r"Software\Classes\AppUserModelId\{APP}");
    set(app, Some("DisplayName"), "GlassDesk")?;
    set(app, Some("IconUri"), &icon.to_string_lossy())?;
    let link = r"Software\Classes\glassdesk";
    set(link, None, "URL:GlassDesk")?;
    set(link, Some("URL Protocol"), "")?;
    set(&format!(r"{link}\shell\open\command"), None, &format!("\"{}\" \"%1\"", exe.display()))
}

fn escape(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .map(|c| match c {
            '&' => "&amp;".into(),
            '<' => "&lt;".into(),
            '>' => "&gt;".into(),
            '"' => "&quot;".into(),
            c => c.to_string(),
        })
        .collect()
}

pub fn xml(page: &str, title: &str, body: &str) -> String {
    format!(
        "<toast launch=\"glassdesk:{page}\" activationType=\"protocol\"><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual></toast>",
        escape(title),
        escape(body)
    )
}

fn load(xml: &str) -> Result<XmlDocument> {
    let doc = XmlDocument::new()?;
    doc.LoadXml(&text(xml))?;
    Ok(doc)
}

fn time(t: NaiveDateTime) -> Option<DateTime> {
    // Windows 从 1601 年算起，单位是 100 纳秒
    let unix = Local.from_local_datetime(&t).earliest()?.timestamp();
    Some(DateTime { UniversalTime: (unix + 11_644_473_600) * 10_000_000 })
}

fn notifier() -> Result<ToastNotifier> {
    ToastNotificationManager::CreateToastNotifierWithId(&text(APP))
}

/// 用户在 Windows 设置里关掉了 GlassDesk 的通知。还没弹过通知时 Windows 查不到，当作没关。
pub fn blocked() -> bool {
    notifier().and_then(|n| n.Setting()).is_ok_and(|s| s != NotificationSetting::Enabled)
}

/// 马上弹一条。
pub fn show(tag: &str, page: &str, title: &str, body: &str) -> Result<()> {
    let toast = ToastNotification::CreateToastNotification(&load(&xml(page, title, body))?)?;
    toast.SetTag(&text(tag))?;
    toast.SetGroup(&text(GROUP))?;
    notifier()?.Show(&toast)
}

/// 已经弹过、还留在通知中心里。
pub fn in_center(tag: &str) -> bool {
    let find = || -> Result<bool> {
        for t in ToastNotificationManager::History()?.GetHistoryWithId(&text(APP))? {
            if t.Tag()? == text(tag) {
                return Ok(true);
            }
        }
        Ok(false)
    };
    find().unwrap_or(false)
}

/// 用新的一份替换掉之前交给 Windows 的全部提醒。
pub fn schedule<'a>(all: impl Iterator<Item = &'a Reminder>) -> Result<()> {
    let n = notifier()?;
    for old in n.GetScheduledToastNotifications()? {
        n.RemoveFromSchedule(&old)?;
    }
    for r in all {
        let Some(at) = time(r.at) else { continue };
        let toast = ScheduledToastNotification::CreateScheduledToastNotification(&load(&xml(r.page, &r.title, &r.body(r.at)))?, at)?;
        toast.SetTag(&text(&r.tag))?;
        toast.SetGroup(&text(GROUP))?;
        n.AddToSchedule(&toast)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_text_cannot_break_the_xml() {
        let x = xml("exams", "A&B <Quiz>", "\"LT 3\"\n");
        assert!(x.contains("<text>A&amp;B &lt;Quiz&gt;</text><text>&quot;LT 3&quot;</text>"));
        assert!(x.starts_with("<toast launch=\"glassdesk:exams\""));
    }

    #[test]
    fn time_counts_from_1601() {
        let t = "2027-01-12T10:00:00".parse::<NaiveDateTime>().unwrap();
        let back = time(t).unwrap().UniversalTime / 10_000_000 - 11_644_473_600;
        assert_eq!(Local.timestamp_opt(back, 0).unwrap().naive_local(), t);
    }
}
