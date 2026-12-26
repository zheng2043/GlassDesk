# GlassDesk

贴在屏幕边上的毛玻璃面板，把课件、作业、考试、常用应用和游戏收在一处，桌面上不用再堆文件夹。给大学生用，只支持 Windows，界面是中文。

<p>
  <img src="docs/study.jpg" width="32%" alt="学习：课件列表和已读圆圈">
  <img src="docs/todo.jpg" width="32%" alt="待办：读完课件后可以做的 Tutorial 和 Lab">
  <img src="docs/assignments.jpg" width="32%" alt="作业：按截止时间排列">
</p>
<p>
  <img src="docs/exams.jpg" width="32%" alt="考试倒计时">
  <img src="docs/workspace.jpg" width="32%" alt="工作台：上面是工作用的应用，下面是文件">
  <img src="docs/life.jpg" width="32%" alt="生活：社交、音乐和影视的应用">
</p>
<p>
  <img src="docs/games.jpg" width="32%" alt="游戏图标和时长">
  <img src="docs/ai.jpg" width="32%" alt="面板里的 AI 对话，中间的白色网页是示意">
  <img src="docs/term.jpg" width="32%" alt="添加新学期：上课、复习周、考试周和假期">
</p>
<p>
  <img src="docs/submit.jpg" width="32%" alt="学习：看回去自己提交过的 Tutorial">
  <img src="docs/holiday.jpg" width="32%" alt="假期快乐：课程收起来，可以翻以前的学期">
</p>

图里的课程、考试和游戏都是编的，应用图标是示意，实际显示应用自己的图标。AI 对话那张中间的白色部分是示意，实际显示的是 AI 网站自己的页面。

## 下载和安装

1. 打开[下载页面](https://github.com/zheng2043/GlassDesk/releases/latest)，在 **Assets** 下面点 [`GlassDesk.exe`](https://github.com/zheng2043/GlassDesk/releases/latest) 下载。
2. 把它放到一个固定的位置，比如 `文档\GlassDesk`，然后双击。不用安装，也不用解压。
3. 第一次打开时，选一下放学校课件的文件夹，填读几年、每年几个学期和这个学期的日期，也可以先跳过。

**Windows 提示「已保护你的电脑」：** 点「更多信息」，再点「仍要运行」。浏览器下载时如果也提醒，选「保留」。这个程序没有购买代码签名证书，Windows 不认识它，所以会提醒一次。不放心的话，可以[从源码自己编译](#从源码编译)。

**需要什么：** 64 位的 Windows 11。Windows 10 没有测试过。界面要用 Microsoft Edge WebView2 Runtime，Windows 11 自带；如果打开时提示缺少它，从[微软的下载页](https://developer.microsoft.com/microsoft-edge/webview2/)装 Evergreen Bootstrapper，再打开 GlassDesk。

**更新：** 在托盘图标上右键，选「退出 GlassDesk」，用新的 `GlassDesk.exe` 换掉旧的，再打开。设置和记录都会保留。从 0.15 或更早的版本更新时，会先在 `backups` 里留一份更新前的记录，再问你现在是第几年第几个学期。

**卸载：**

1. 在设置里关掉「随 Windows 启动」，把通知的提醒时间都取消，不然已经排好的提醒还会弹。
2. 从托盘退出，删掉 `GlassDesk.exe`。
3. 想把记录也清掉，再删 `%APPDATA%\com.glassdesk.desktop`（设置、考试、已读和游戏时长）和 `%LOCALAPPDATA%\com.glassdesk.desktop`（界面缓存和 AI 的登录状态）。

你的课程文件、笔记和游戏都在你自己的文件夹里，删掉 GlassDesk 不会动它们。注册表里会剩下通知用的名字和 `glassdesk:` 链接，在 `HKCU\Software\Classes`，留着没有影响。

## 有什么功能

| 模块 | 能做什么 |
| --- | --- |
| 挂件 | 平时只在屏幕边上留一小条，显示 Week X 和最近的考试；点一下，面板滑出来 |
| 学期 | 自动算第几周、复习周、考试周和假期，新学期换到新的文件夹 |
| 学习 | 每门课一张卡片，课件按编号排好，读完打勾，还能给每份课件写笔记 |
| 待办 | 课件打勾后，对应的 Tutorial 和 Lab 自动出现，做完可以把自己的文件交上来 |
| 作业 | 所有课的作业按截止时间排，题目和自己写的分开放 |
| 考试和提醒 | Quiz、Test、Midterm、Final 倒计时，临近时提醒；交学费这类别的事也能加提醒 |
| 工作台 | 上面放工作用的应用，下面是文件，能从面板直接拖出去；两块都能收起来 |
| 生活 | 社交、音乐、影视等应用，分组可以自己加、改名和删 |
| 游戏 | 图标网格，双击启动，自动记时长 |
| AI 对话 | 在面板里直接用 Claude 或 ChatGPT，登录你自己的账号 |

### 学期和假期

- **学校文件夹：** 选放全部学年的那一层，填读几年、每年几个学期，缺的文件夹会按 `Year 1\sem1` 的样子建好，建之前先列给你看。已有的文件夹直接用，`Year 2`、`year2`、`Sem 1` 这类写法都认得，不改名、不移动、不删除。不想按学年管理的，选一个普通的课程文件夹也行。
- **学期日期：** 可以按周数填（开学日期，上课、复习、考试各几周），也可以按日期填（各从哪天到哪天），下面马上显示每一段是哪几天。上课周数不包括复习周和考试周。中间的假期周可以另外加，后面的日期会跟着往后推；按日期填时不推。
- **什么时候放假：** 考试周里填过的考试全部考完，就换成「假期快乐」；一场都没填，就等考试周过完。平时的 Quiz 和期中不算。
- **假期里：** 课程、待办和作业都收起来，也不再提醒没交的作业。学习页可以翻上个学期或更早的课件，已读和笔记都在。其他提醒照常。
- **新学期：** 假期过完，上面会出现「添加新学期」，接着上一个学期往后排。也可以提前加，到开学那天自动换过去。最后一年读完了，还能再加一年。

### 学习

- **学习：** 学期文件夹里每个子文件夹是一门课。点圆圈标已读，双击文件打开。`lecture1`、`week1` 按数字排序，不同课程里重名也不会混。
- **原有的文件夹直接用：** 课程里已经有 `lecture`、`lab`、`tutorial`、`ass` 这类文件夹时直接读取，打开课程不会另建。往某一类里拖文件、而那类还没有文件夹时才会建。
- **新建课程：** 填课程名、选有没有 Tutorial 和 Lab，会建好 `Lectures`、`Tutorials`、`Labs`、`Assignments`、`Reference`。文件夹已经存在时只补上缺的。
- **拖入文件：** 拖到挂件上会展开面板。放在课程卡片上，按文件名自动分类；在卡片上停一下会打开课程，可以自己选放到哪一类。
- **待办：** 在学习页把课件勾成已读，编号对得上的 Tutorial 和 Lab 就出现在待办里。没把握的先问你，配不上的可以自己选课件。点带虚线的字能改对应关系。
- **提交 Tutorial 和 Lab：** 点右边的「提交」选文件或整个文件夹，也可以把文件直接拖到那一行上，代码、图片、Word 都行。放在课程原来的 Tutorial 文件夹里：`My work/题目名/`，第一次提交时才建；整个文件夹交进去，里面的结构不变。同名的会存成 `名字 (2)`，不盖掉旧的。交了就自动勾成做完，10 秒内撤销的话勾也会取消。在学习页点「已交 2」能看回去、再交或放进回收站。题目改了名，交过的东西仍跟着它。
- **笔记：** 把课件勾成已读后会问你要不要写笔记，之后也能点课件右边的图标加或改。可以直接打字，自动保存；也可以把 Word、PDF、照片拖进去。课程页的「我的笔记」列出这门课的全部笔记，复习时从那里看。笔记是课程 `Notes` 文件夹里的普通文件，写第一条时才建；课件改名或挪了位置，笔记仍跟着它。在记事本里改过同一份笔记时，App 会另存一份，不会盖掉。删除是放进回收站。

### 工作台和生活

- **应用：** 点「添加」从 Windows 的应用列表里挑，商店装的也在里面；也可以把桌面上的快捷方式或 `.exe` 拖进来。点一下就打开。原来的快捷方式和程序都不动，GlassDesk 自己另存一份，之后把桌面上的删掉也不影响。
- **拖出应用：** 按住图标往外拖，会在你放的地方多一个快捷方式，面板里的还在。应用不能直接从一组拖到另一组，要在另一组里再添加一次。
- **移除：** 点「整理」再点图标，只是从面板上拿掉，电脑里的软件不变。
- **已经删掉的：** 软件被卸载后图标变灰，写着「已删除」，点它会问你要不要从面板移除，不会自动拿掉。所在的硬盘没接上时写「硬盘没接上」。拿不准的照常显示。
- **文件：** 点一下在资源管理器里显示，点右边的箭头在面板里展开子文件夹。
- **拖出去：** 学习、作业、待办和工作台里的文件都行。按住一个文件往外拖，放到桌面、别的文件夹、聊天窗口或浏览器里都行。和在资源管理器里拖一样：同一个盘是移动，不同的盘是复制，按住 Ctrl 一定是复制。拖到一半按 Esc，或放回面板上，就当没拖。拖出去的由接收它的程序处理，所以 GlassDesk 的撤销管不到。课件拖走再拖回来，已读和笔记都还在。
- **撤销：** 拖文件进来后，底部会出现一条，10 秒内可以撤销。按钮下面的细线走完，它就消失，之后要自己把文件搬回去。
- **开合：** 点标题收起或展开，下次打开还是这样。

### 作业、考试和提醒

- **作业：** 点一份作业进去，上面是题目，下面是你写的作业，都可以把文件拖进去、双击打开。文件放在课程的 `Assignments/作业名/` 里，分 `Questions` 和 `My work` 两个子文件夹，第一次放东西时才建。
- **作业提醒：** 离截止不到 7 天，挂件上出现黄色感叹号；不到 24 小时变成红色。勾选「已提交」后消失。
- **考试提醒：** 导航上方每 5 秒往上翻一条，循环显示 14 天内的全部考试，不足 5 场时补到 5 场。鼠标放上去就停。
- **考试提醒的颜色：** 和导航一样的深色底、白字，聚光从下沿往上打：Quiz 和 Test 是白光，Midterm 和 Final 是黄光。提醒条、气泡、挂件和考试页都一样，深色和浅色面板上也一样。
- **其他提醒：** 考试以外的事，比如交学费，填名字和日期，时间可以不填。显示在考试提醒上面，前面有铃铛；没有时整条不出现，过了就自己收起来。
- **气泡：** 切回桌面时，提醒 7 天内的考试。每场一天最多一次，两次之间至少隔 30 分钟，全屏时不弹。可以在设置里关掉。
- **Windows 通知：** 考试提前 7 天、1 天、2 小时，作业提前 7 天、1 天，其他提醒提前 1 天、2 小时，可以在设置里改。按天的在早上 9 点弹。提醒提前交给了 Windows，没开 GlassDesk 也会弹；关机错过的下次打开时补上。点通知会打开对应的一页。

### 游戏

- **游戏：** 单击看时长，双击启动。最上面是今天所有游戏的总时长，同时开着两个时同一段时间只算一次，过了零点从头算。图标用游戏自己的，读不到时显示手柄，可以点「换图标」选一张图；换的图只存在 GlassDesk 的数据里，不动游戏。把快捷方式拖进来就能添加；拖 `.exe` 只建快捷方式，不挪动游戏。只统计从 GlassDesk 启动的时间，睡眠不算。按住图标往外拖，会在那里多一个快捷方式，面板里的游戏和时长都还在。Steam 和 Epic 的游戏按安装文件夹认；认不出的，游戏开着时点「指认窗口」选一次。玩的时候退出 GlassDesk，后面的时间就不计了。
- **游戏被删了：** 直接安装的、Steam 的和 Epic 的，卸载后图标变灰，写着「已删除」，点它会问你要不要从面板移除。移除时把没用的快捷方式放进回收站，时长留着，装回来同名的接着算。别的启动器看不出来，照常显示。只在打开这一页时看一次，不在后台检查。

### AI 对话

- **打开：** 点上面的对话气泡，直接在面板里打开。第一次先选 Claude 或 ChatGPT，再在网页里登录你自己的账号，之后点一下就是对话。面板停在这一页时会变宽变高；收起面板或去别的页，对话和没写完的字都还在。两个的登录分开保存，换来换去不用重新登录。
- **登录：** 在面板里用邮箱登录。如果你的账号只能用 Google 登录，可以在设置里打开「用 Edge 小窗口打开」，它会用一个单独的 Edge 小窗口，不在面板里。
- **费用：** 用的是你自己在 Claude 或 ChatGPT 网站上的账号，不需要 API key。

## 为什么没有 Gemini

GlassDesk 的 AI 对话是把网站嵌在面板里。Gemini 要登录 Google 账号才能保存对话和使用全部功能，而 Google 可能会拦下嵌在别的程序里的浏览器，不让登录。[Google 的帮助页](https://support.google.com/accounts/answer/7675428)写明了这一条。

伪装成普通浏览器去绕开它，等于躲 Google 的安全检查，这里不做。另开一个普通的浏览器窗口又不在面板里，和这个功能的本意不合。所以只放了 Claude 和 ChatGPT，它们可以在面板里用邮箱登录。想用 Gemini 的话，直接用浏览器打开它的网站就行。

## 快捷键

| 默认按键 | 作用 |
| --- | --- |
| `Ctrl+Alt+Space` | 展开或收起面板 |
| `Ctrl+Alt+S` | 打开学习 |
| `Ctrl+Alt+G` | 打开游戏 |
| `Ctrl+Alt+C` | 打开或收起 AI 对话 |

都可以在设置里改。被别的程序占用时，设置里会标出来。

## 你的数据和隐私

- **哪些会联网：** 只有 AI 对话。你选好并打开它之后，它才连接你选的那个网站，和用浏览器打开一样；不打开就不连。GlassDesk 没有服务器，也不收集任何数据，断网时其他功能照常用。
- **AI 网页和其他部分是分开的：** 面板里的网页是另外放上去的一个网页视图，数据文件夹和 GlassDesk 的界面分开，两边没有通道，所以网页调用不了 GlassDesk 的操作，也看不到你的课程和文件。文件只有你自己在网页里选了才会上传。
- **密码：** GlassDesk 不读取、不保存、不代填你的密码、验证码和网页内容。用 Edge 小窗口时，Edge 自己可能会问你要不要记住密码。你和 AI 说的内容按那个网站自己的隐私政策处理。
- **登录状态：** 存在 `%LOCALAPPDATA%\com.glassdesk.desktop`，每个 AI 各一个文件夹：面板里的以 `-web` 结尾，Edge 小窗口的以 `-edge` 结尾，和你平时用的 Edge 分开。想清掉，先在网页里退出登录，退出 GlassDesk，再删对应的文件夹。
- **设置和记录：** 存在 `%APPDATA%\com.glassdesk.desktop\glassdesk.db`，每天自动备份一份到旁边的 `backups`，保留 7 份。
- **学习文件夹：** 平时只读文件名，已读记录存在 GlassDesk 自己的数据里。只有新建课程、添加文件夹、拖入文件、提交或写笔记，以及填好学年后建缺的文件夹时，才会改动它。
- **游戏文件夹：** 只有拖入快捷方式、点「添加游戏」或把已删除的游戏从面板移除时才会改动它，游戏本身不动。计时时只看正在运行的程序名和位置。
- **工作台文件夹：** 只有把文件拖进来或拖出去时才会改动它。
- **移动文件：** 把东西拖进课程或工作台时会移动，按住 Ctrl 是复制。遇到同名文件会改名成 `名字 (2)`，不会覆盖；拖错了，10 秒内可以撤销。
- **玻璃背景：** 展开面板时截下一小张模糊的桌面，只留在内存里，不保存也不发送。换窗口时会更新，但背后播放视频时它不会跟着动。
- **注册表：** 为了能弹通知，每次启动会在当前用户下登记 GlassDesk 的名字、图标和 `glassdesk:` 链接（`HKCU\Software\Classes`）。

## 已知的限制

- 只支持 Windows，界面只有中文。
- 玻璃外观和面板里的 AI 对话在 Windows 11 上用过。Windows 通知、考试气泡、文件拖进拖出和撤销、从应用列表添加应用、认出已删除的游戏、游戏图标和计时，目前主要靠自动测试，在真机上还没有逐项确认。学期、假期、其他提醒和提交是 0.16.0 新加的，也一样。
- ChatGPT 的登录和 Edge 小窗口也还没有在真机上确认。遇到问题欢迎开 Issue。
- 游戏只统计从 GlassDesk 启动的时间。玩的时候退出 GlassDesk，后面的时间就不计了。
- 网站改版后，AI 对话可能要更新 GlassDesk 才能继续用。

## 从源码编译

需要三样东西：

- [Rust](https://rustup.rs) 1.92 或更高
- 微软 C++ 生成工具，安装时勾选「使用 C++ 的桌面开发」
- [Node.js](https://nodejs.org) LTS 版

刚装完的话，把终端或 VS Code 全部关掉再打开，它才能找到新装的工具。在有 `package.json` 的那个文件夹里运行：

```
npm ci
npm run tauri dev
```

第一次要下载并编译几百个依赖，会比较久。要生成正式的 exe：

```
npm run tauri build
```

`glassdesk.exe` 在 `src-tauri\target\release`，安装包在它下面的 `bundle\nsis`。

常见问题：

- **提示「禁止运行脚本」：** 换成 Command Prompt（cmd）再输入同样的命令。
- **提示找不到 `link.exe`：** C++ 生成工具里没勾「使用 C++ 的桌面开发」，打开 Visual Studio Installer 补上。
- **运行后没反应：** 可能已经有一个 GlassDesk 在运行，看看屏幕边缘和托盘。

跑测试：

```
npm test
cd src-tauri
cargo test -p glassdesk-core
```

只调界面时可以运行 `npm run dev`，再用浏览器打开 http://localhost:1420 ，用的是假数据。

## 代码在哪

| 位置 | 内容 |
| --- | --- |
| `src/SpotlightNav.tsx` | 聚光追踪导航 |
| `src/ExamStrip.tsx`、`src/MemoStrip.tsx` | 导航上方的考试提醒和其他提醒 |
| `src/Pill.tsx`、`src/Bubble.tsx` | 挂件和提醒气泡 |
| `src/glass.ts`、`src/style.css` | 玻璃的通透程度和外观 |
| `src/week.ts` | 现在是第几周、复习周、考试周还是假期 |
| `src-tauri/crates/core/src/term.rs`、`school.rs`、`sem.rs` | 学期的日期、学校文件夹、换学期 |
| `src-tauri/crates/core/src/work.rs`、`src/Submit.tsx` | 提交 Tutorial 和 Lab |
| `src/pages/` | 首次设置、设置、学习、考试、作业、工作台、生活和其他功能页 |
| `src-tauri/src/dock.rs` | 挂件、面板和气泡的位置、出现与收起，截取玻璃背景 |
| `src-tauri/crates/core/src/win32.rs` | 截图、摆放窗口、移动文件等 Windows 接口 |
| `src-tauri/crates/core/src/study.rs`、`names.rs` | 读取课程、认文件名、保留已读记录 |
| `src-tauri/crates/core/src/notify.rs`、`toast.rs` | 什么时候通知、写什么，以及交给 Windows |
| `src-tauri/crates/core/src/games.rs`、`shell.rs` | 游戏列表、认进程、计时，以及启动、快捷方式和读图标 |
| `src-tauri/crates/core/src/presence.rs`、`gone.rs`、`src/Gone.tsx` | 认出已经删掉的游戏和应用 |
| `src-tauri/src/ai.rs`、`crates/core/src/web.rs`、`src/pages/Ai.tsx` | AI 对话，以及哪些网址能在里面打开 |
| `src-tauri/crates/core/src/notes.rs`、`src/draft.ts` | 笔记的存放和自动保存 |
| `src-tauri/crates/core/src/matching.rs` | Tutorial 和 Lab 对应哪份课件 |
| `src-tauri/crates/core/src/homework.rs` | 每份作业的文件夹 |
| `src-tauri/crates/core/src/files.rs`、`drag_out.rs` | 拖入文件和撤销，把文件拖出面板 |
| `src-tauri/src/apps.rs`、`crates/core/src/apps.rs`、`src/Shelf.tsx` | 工作台和生活页上的应用 |
| `src-tauri/crates/core/src/db.rs` | SQLite 数据表和迁移 |

想改提醒的时间范围：提醒条在 `src/exams.ts` 和 `src/ExamStrip.tsx`，作业在 `src/assignments.ts`，气泡在 `src-tauri/crates/core/src/remind.rs`，都写在文件开头。

技术栈：Tauri 2、React、TypeScript、Tailwind CSS、SQLite。

## 致谢

聚光导航和玻璃质感参考了夏夏的AI灵感的两个开源项目：[xiaxia-motion-library](https://github.com/xiaxia-motion/xiaxia-motion-library) 和 [xiaxia-design-skill](https://github.com/xiaxia-motion/xiaxia-design-skill)，两者都是 MIT 许可。这里的代码是重新写的，没有直接复制。

## 许可证

[MIT](LICENSE)，© 2026 WJ。exe 里用到的开源组件和它们的许可证列在 [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt)。

GlassDesk 是个人项目，和 Anthropic、OpenAI、Google、Microsoft 都没有关系，也没有得到它们的认可。Claude、ChatGPT、Gemini、Windows 等名称属于各自的公司。
