//! 把考试、作业和其他事的提醒交给 Windows，并补上关机时错过的。
use crate::{dock::Dock, Store};
use glassdesk_core::{notify, toast};
use std::{
    path::Path,
    sync::{
        mpsc::{channel, RecvTimeoutError, Sender},
        Arc,
    },
    time::Duration,
};
use tauri::{AppHandle, Manager};

pub struct Notices(Sender<()>);

/// 通知里的地址只认这两页，别的程序写什么都不会执行。
pub fn page_of(arg: &str) -> Option<&'static str> {
    match arg.strip_prefix("glassdesk:")?.trim_matches('/') {
        // 其他提醒和考试在同一页
        "exams" | "memos" => Some("exams"),
        "assignments" => Some("assignments"),
        _ => None,
    }
}

impl Notices {
    pub fn start(app: &AppHandle, data: &Path) -> Notices {
        let (send, receive) = channel();
        let (app, icon) = (app.clone(), data.join("icon.png"));
        std::thread::spawn(move || {
            let _ = std::fs::write(&icon, include_bytes!("../icons/128x128.png"));
            if let Err(e) = std::env::current_exe().map_err(|e| e.to_string()).and_then(|exe| toast::register(&exe, &icon).map_err(|e| e.message())) {
                eprintln!("通知没能登记：{e}");
            }
            // 第一次有这个功能时，以前的提醒都不补
            let first = app.state::<Store>().db().get("notify_ready").is_none();
            let mut at = sync(&app, first, true);
            let _ = app.state::<Store>().db().set("notify_ready", "1");
            loop {
                match receive.recv_timeout(Duration::from_secs(30)) {
                    Ok(()) => {
                        // 连着改几处时只排一次
                        while receive.recv_timeout(Duration::from_millis(300)).is_ok() {}
                        at = sync(&app, true, true);
                    }
                    Err(RecvTimeoutError::Timeout) => {
                        // 学期刚好在这时开始或结束：重新排一遍，界面也跟着换
                        let now = sync(&app, false, false);
                        if now != at {
                            at = sync(&app, false, true);
                            if let Some(dock) = app.try_state::<Arc<Dock>>() {
                                dock.notify();
                            }
                        }
                    }
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        });
        Notices(send)
    }

    /// 考试、作业或提醒设置改过了。
    pub fn changed(&self) {
        let _ = self.0.send(());
    }
}

/// 现在的学期，和学习、待办、作业用的那个。
type At = Option<(i64, Option<i64>)>;

/// `quiet`：已经过去的提醒不补，因为是刚刚才录入的。`again`：重新交给 Windows 一遍。
fn sync(app: &AppHandle, quiet: bool, again: bool) -> At {
    let now = chrono::Local::now().naive_local();
    let read = || {
        let store = app.state::<Store>();
        let db = store.db();
        let rule = |key: &str, default: &str| db.get(key).unwrap_or(default.into());
        let place = db.place(now)?;
        let assignments = place.active.map(|id| db.assignments(id)).transpose()?.unwrap_or_default();
        let plan = notify::plan(
            &db.exams(place.exams_in())?,
            &assignments,
            &db.memos()?,
            [
                &rule("notify_exam", notify::EXAM_STAGES),
                &rule("notify_assignment", notify::ASSIGNMENT_STAGES),
                &rule("notify_memo", notify::MEMO_STAGES),
            ],
            place.active().and_then(|s| s.ends_at),
        );
        Ok::<_, String>((plan, db.notified()?, (place.sem.id, place.active)))
    };
    let Ok((plan, done, at)) = read() else { return None };
    if !quiet {
        for r in notify::missed(&plan, &done, now) {
            if !toast::in_center(&r.tag) {
                let _ = toast::show(&r.tag, r.page, &r.title, &r.body(now));
            }
        }
    }
    let mut past = plan.iter().filter(|r| r.at <= now && !done.contains(&r.key)).map(|r| r.key.as_str()).peekable();
    if past.peek().is_some() {
        let _ = app.state::<Store>().db().mark_notified(past);
    }
    if again {
        // 太远的以后再排，Windows 对数量有限制
        if let Err(e) = toast::schedule(plan.iter().filter(|r| r.at > now).take(500)) {
            eprintln!("通知没能排好：{}", e.message());
        }
    }
    Some(at)
}

/// 在 Windows 设置里被关掉时返回真。
#[tauri::command(async)]
pub fn notify_status() -> bool {
    toast::blocked()
}

#[tauri::command(async)]
pub fn notify_test() -> Result<(), String> {
    toast::show("test", "exams", "GlassDesk 通知正常", "考试和作业快到时，会在这里提醒你").map_err(|e| format!("Windows 没有接受通知：{}", e.message()))
}
