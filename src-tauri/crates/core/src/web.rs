//! AI 对话：有哪几个、嵌在面板里还是用 Edge 小窗口，以及网页里点了一个地址该在哪里打开。
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ai {
    Claude,
    ChatGpt,
    Doubao,
    DeepSeek,
}

impl Ai {
    pub const ALL: [Ai; 4] = [Ai::Claude, Ai::ChatGpt, Ai::Doubao, Ai::DeepSeek];

    /// 设置、命令行和存登录状态的文件夹都用这个名字，不能改
    pub fn id(self) -> &'static str {
        match self {
            Ai::Claude => "claude",
            Ai::ChatGpt => "chatgpt",
            Ai::Doubao => "doubao",
            Ai::DeepSeek => "deepseek",
        }
    }

    pub fn of(id: &str) -> Option<Ai> {
        Self::ALL.into_iter().find(|a| a.id() == id)
    }

    pub fn name(self) -> &'static str {
        match self {
            Ai::Claude => "Claude",
            Ai::ChatGpt => "ChatGPT",
            Ai::Doubao => "豆包",
            Ai::DeepSeek => "DeepSeek",
        }
    }

    pub fn home(self) -> &'static str {
        match self {
            Ai::Claude => "https://claude.ai/new",
            Ai::ChatGpt => "https://chatgpt.com/",
            Ai::Doubao => "https://www.doubao.com/chat/",
            Ai::DeepSeek => "https://chat.deepseek.com/",
        }
    }

    /// 留在窗口里打开的网站，包括它自己的登录页
    fn ours(self) -> &'static [&'static str] {
        match self {
            Ai::Claude => &["claude.ai", "claude.com", "anthropic.com"],
            Ai::ChatGpt => &["chatgpt.com", "openai.com", "login.live.com", "login.microsoftonline.com"],
            // 在国外打开豆包时，它会问要不要改用自家的海外版 Dola；抖音和微信只放行扫码登录那一页
            Ai::Doubao => &["doubao.com", "dola.com", "open.douyin.com"],
            Ai::DeepSeek => &["deepseek.com", "open.weixin.qq.com"],
        }
    }
}

/// 从设置里读出选了哪一个、是不是用 Edge 小窗口打开。`edge` 是逗号隔开的名单。
pub fn choice(ai: Option<&str>, edge: Option<&str>) -> (Ai, bool) {
    match ai.and_then(Ai::of) {
        Some(ai) => (ai, edge.unwrap_or("").split(',').any(|id| id == ai.id())),
        // 还没选，或者存着现在没有的：打开面板里的 AI 页，让用户选
        None => (Ai::Claude, false),
    }
}

/// Edge 装在哪里。Windows 11 自带，个别电脑会卸掉。
pub fn edge_exe() -> Option<PathBuf> {
    ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"]
        .iter()
        .filter_map(std::env::var_os)
        .map(|d| Path::new(&d).join(r"Microsoft\Edge\Application\msedge.exe"))
        .find(|p| p.is_file())
}

/// 就是普通的 Edge，只是不带标签栏和地址栏。数据放在 `dir`，和用户平时用的 Edge 分开。
/// 大小只在第一次给，之后 Edge 自己记得。
pub fn edge_args(ai: Ai, dir: &Path) -> Vec<OsString> {
    let mut data = OsString::from("--user-data-dir=");
    data.push(dir);
    let mut args = vec![
        format!("--app={}", ai.home()).into(),
        data,
        "--no-first-run".into(),
        "--no-default-browser-check".into(),
        // 关掉窗口就退出，不留在后台
        "--disable-background-mode".into(),
        // 不把 Windows 账号里的收藏和密码同步进来
        "--disable-sync".into(),
    ];
    if !dir.exists() {
        args.push("--window-size=480,760".into());
    }
    args
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Go {
    /// 就在窗口里打开
    Here,
    /// Google 或 Apple 登录，它们不允许在嵌进来的网页里进行
    NoEmbed,
    /// 别的网站，交给平时用的浏览器
    Browser,
    Nowhere,
}

const SIGN_IN: &[&str] = &["accounts.google.com", "appleid.apple.com"];

pub fn decide(ai: Ai, url: &str) -> Go {
    if url == "about:blank" {
        return Go::Here;
    }
    // 页面里生成的文件，用来下载
    let secure = url.strip_prefix("blob:").unwrap_or(url).strip_prefix("https://");
    let Some(rest) = secure.or_else(|| url.strip_prefix("http://")) else {
        return if url.starts_with("mailto:") { Go::Browser } else { Go::Nowhere };
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    // claude.ai@别处、反斜杠这类写法是用来骗人的
    if host.is_empty() || host.contains(['@', '\\']) || url.chars().any(char::is_control) {
        return Go::Nowhere;
    }
    let host = host.split(':').next().unwrap_or("").to_ascii_lowercase();
    let is = |all: &[&str]| all.iter().any(|d| host == *d || host.strip_suffix(d).is_some_and(|h| h.ends_with('.')));
    match secure.is_some() {
        true if is(ai.ours()) => Go::Here,
        true if is(SIGN_IN) => Go::NoEmbed,
        _ => Go::Browser,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_its_own_pages_open_inside() {
        let claude = |u| decide(Ai::Claude, u);
        for here in ["https://claude.ai/new", "https://CLAUDE.ai", "https://support.claude.com/en?x=1", "https://www.anthropic.com/#a", "about:blank", "blob:https://claude.ai/1-2"] {
            assert_eq!(claude(here), Go::Here, "{here}");
        }
        for no in ["https://accounts.google.com/o/oauth2/v2/auth?x", "https://accounts.google.com/gsi/select", "https://appleid.apple.com/auth"] {
            assert_eq!(claude(no), Go::NoEmbed, "{no}");
            assert_eq!(decide(Ai::ChatGpt, no), Go::NoEmbed, "{no}");
        }
        for out in ["https://github.com/claude.ai", "https://notclaude.ai/", "https://claude.ai.evil.com/", "http://claude.ai/", "mailto:a@b.c", "https://chatgpt.com/", "https://login.live.com/"] {
            assert_eq!(claude(out), Go::Browser, "{out}");
        }
        for bad in ["https://claude.ai@evil.com/", "https://claude.ai\\@evil.com", "file:///C:/a.txt", "javascript:1", "glassdesk:exams", "https://", "ms-settings:", "data:text/html,x", ""] {
            assert_eq!(claude(bad), Go::Nowhere, "{bad}");
        }
        for here in ["https://chatgpt.com/c/1", "https://auth.openai.com/log-in", "https://login.live.com/oauth20", "https://login.microsoftonline.com/common"] {
            assert_eq!(decide(Ai::ChatGpt, here), Go::Here, "{here}");
        }
        for out in ["https://claude.ai/", "https://chatgpt.com.evil.com/", "https://fakeopenai.com/"] {
            assert_eq!(decide(Ai::ChatGpt, out), Go::Browser, "{out}");
        }
        for here in ["https://www.doubao.com/chat/", "https://www.dola.com/chat", "https://open.douyin.com/platform/oauth/connect"] {
            assert_eq!(decide(Ai::Doubao, here), Go::Here, "{here}");
            assert_eq!(decide(Ai::DeepSeek, here), Go::Browser, "{here}");
        }
        for here in ["https://chat.deepseek.com/sign_in", "https://open.weixin.qq.com/connect/qrconnect"] {
            assert_eq!(decide(Ai::DeepSeek, here), Go::Here, "{here}");
            assert_eq!(decide(Ai::Doubao, here), Go::Browser, "{here}");
        }
        // 只放行登录那一页，抖音和微信别的地方照样交给浏览器
        for (ai, out) in [(Ai::Doubao, "https://www.douyin.com/"), (Ai::Doubao, "https://notdoubao.com/"), (Ai::DeepSeek, "https://mp.weixin.qq.com/s/1"), (Ai::DeepSeek, "https://deepseek.com.evil.com/")] {
            assert_eq!(decide(ai, out), Go::Browser, "{out}");
        }
        for ai in Ai::ALL {
            assert_eq!(decide(ai, ai.home()), Go::Here);
            assert_eq!(decide(ai, "https://accounts.google.com/gsi/select"), Go::NoEmbed);
            assert_eq!(Ai::of(ai.id()), Some(ai));
        }
    }

    #[test]
    fn remembers_which_one_and_which_window() {
        assert_eq!(choice(None, None), (Ai::Claude, false));
        assert_eq!(choice(Some("chatgpt"), Some("")), (Ai::ChatGpt, false));
        assert_eq!(choice(Some("chatgpt"), Some("claude,chatgpt")), (Ai::ChatGpt, true));
        assert_eq!(choice(Some("以前有过的"), Some("claude,chatgpt")), (Ai::Claude, false));
    }

    #[test]
    fn edge_gets_its_own_folder_and_a_size_only_once() {
        let dir = std::env::temp_dir().join(format!("gd 边-{}", std::process::id()));
        let args = edge_args(Ai::ChatGpt, &dir);
        assert_eq!(args[0], "--app=https://chatgpt.com/");
        assert_eq!(args[1].to_str().unwrap(), format!("--user-data-dir={}", dir.display()));
        assert!(args.iter().any(|a| a == "--window-size=480,760"));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!edge_args(Ai::ChatGpt, &dir).iter().any(|a| a.to_string_lossy().contains("window-size")));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
