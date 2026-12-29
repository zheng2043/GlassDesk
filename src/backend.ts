import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { open } from '@tauri-apps/plugin-dialog'
import { useEffect, useState } from 'react'
import type { Shape } from './goo'
import { phaseOf } from './week'

export interface Break {
  label: string
  start_date: string
  end_date: string
  counts_as_week: boolean
}
/** 一个学期怎么排。上课周不包括复习周和考试周 */
export interface Plan {
  start_date: string
  /** 从旧版本带过来、还没确认过周数的学期为空，这时用 end_date */
  weeks: number | null
  review: number
  exam: number
  end_date: string | null
  /** 不填周数，直接填日期：有 teach_to 就按日期算，上课从 start_date 开始 */
  teach_to: string | null
  review_from: string | null
  review_to: string | null
  exam_from: string | null
  exam_to: string | null
  breaks: Break[]
  /** 假期填周数，或者填开始和结束日期 */
  holiday_weeks: number | null
  holiday_from: string | null
  holiday_to: string | null
}
/** 按上面的安排算出来的日期，每一段都包括头尾两天 */
export interface Dates {
  start: string
  teach_end: string
  review: [string, string] | null
  exam: [string, string] | null
  /** 不知道哪天结束时，后一个为空 */
  holiday: [string, string | null]
  weeks: { monday: string; kind: 'teach' | 'review' | 'exam' | 'break'; n: number; label: string }[]
}
export interface Sem {
  id: number
  /** 按学年管理时才有 */
  year: number | null
  num: number | null
  /** 如 Year 2 · sem1 */
  label: string
  folder: string | null
  plan: Plan | null
  dates: Dates | null
  /** 考完试或考试周过完的那一刻，本地时间 */
  ends_at: string | null
}
/** 学校文件夹里现有的学年和学期，名字是文件夹原来的名字 */
export interface SchoolYear {
  n: number
  name: string
  sems: { n: number; name: string }[]
}
export interface School {
  root: string
  /** 每年有几个学期，长度就是读几年 */
  sems: number[]
}
/** 其他提醒 */
export interface Memo {
  id: number | null
  title: string
  date: string
  time: string | null
}
export interface Shortcut {
  id: 'toggle' | 'study' | 'games' | 'claude'
  keys: string
  ok: boolean
}
export type ExamKind = 'quiz' | 'test' | 'midterm' | 'final'
export interface Exam {
  id: number | null
  course: string
  kind: ExamKind
  date: string
  time: string | null
  location: string
  note: string
}
export interface Assignment {
  id: number | null
  course: string
  /** 早先录入的没有名字 */
  name: string
  due_date: string | null
  due_time: string | null
  kind: 'individual' | 'group'
  note: string
  submitted: boolean
}
/** 单位是 CSS 像素，r 是圆角 */
export interface AiFrame {
  x: number
  y: number
  w: number
  h: number
  r: number
  dark: boolean
}
export interface AiReport {
  ai: string
  /** google：点了 Google 或 Apple 登录，在面板里登录不了 */
  state: 'ready' | 'failed' | 'google'
  message: string
}
export type Role = 'chapter' | 'tutorial' | 'lab' | 'assignment' | 'note' | 'extra'
export interface Item {
  /** 能标已读的才有 */
  id: number | null
  name: string
  path: string
  role: Role
  folder: string
  dir: boolean
  read: boolean
  /** 只有 Tutorial 和 Lab 有：对应哪些课件 */
  link: Link | null
  /** 只有笔记有：是哪些课件的 */
  note_of: number[]
  /** 在 App 里写的那份，preview 是它的开头 */
  typed: boolean
  preview: string | null
  /** 只有 Tutorial 和 Lab 有：自己提交过的文件 */
  work: Entry[]
}
export interface Link {
  /** guess 是没把握，要用户确认；manual 且 chapters 为空是「不用等课件」 */
  how: 'auto' | 'manual' | 'guess' | 'none'
  chapters: number[]
}
export interface Note {
  text: string
  /** 存的时候带回去，用来发现文件有没有在别处改过 */
  stamp: string
}
export type Practice = 'tutorial' | 'lab'
export interface Course {
  id: number
  name: string
  path: string
  folders: [string, Role][]
  items: Item[]
  /** Tutorial 1 对应课件 1 + 这个数 */
  offsets: Record<Practice, number>
  /** 手动配的几个都错开同样多，问要不要整门课都这样 */
  offer: [Practice, number] | null
}
export type Area = 'questions' | 'work'
export type Homework = Record<Area, Entry[]>
export interface Study {
  courses: Course[]
}
export interface AppState {
  settings: Record<string, string>
  /** 现在的学期；假期里是刚结束的那个 */
  sem: Sem | null
  /** 已经添加、还没开学的 */
  next: Sem | null
  /** 学习、待办和作业用的是哪个学期，假期里为空 */
  active: number | null
  school: School | null
  /** 现在的学习文件夹看起来在一个学校文件夹里，可以改成按学年管理 */
  fit: { root: string; year: number; num: number } | null
  memos: Memo[]
  exams: Exam[]
  assignments: Assignment[]
  courses: string[]
  shortcuts: Shortcut[]
  autostart: boolean
  version: string
}
/** 一片背景里最亮和最暗的地方 */
export interface Light {
  brightest: number
  darkest: number
}
export interface Backdrop extends Light {
  image: string
  /** AI 在导航下面时面板那一块，和旁边那块 AI。考试气泡没有这两个 */
  wide: Light | null
  beside: Light | null
}
export interface Block {
  x: number
  y: number
  w: number
  h: number
}
/** 面板的窗口按最大的样子留好了，这里是每一块在窗口里的位置，单位是 CSS 像素 */
export interface Blocks {
  window: Block
  narrow: Block
  /** AI 在导航下面时的面板 */
  wide: Block
  /** 旁边的 AI；屏幕太窄放不下时为空 */
  beside: Block | null
  /** 挂件的圆气泡的中心，`rest` 是靠在屏幕边时的横坐标 */
  ball: { x: number; rest: number; y: number }
  /** 面板靠着左边，AI 往右弹 */
  left: boolean
  /** 按着图钉拖过，没挨着挂件 */
  free: boolean
}
export interface Opened {
  section: string | null
  backdrop: Backdrop | null
  blocks: Blocks
  /** 从挂件展开时，气泡那时是不是飘在外面；没看见挂件时为空 */
  floating: boolean | null
}
export interface Bubble {
  exam: Exam
  edge: 'left' | 'right'
  backdrop: Backdrop | null
}
export interface Entry {
  name: string
  path: string
  dir: boolean
  modified: number
}
export interface Game {
  id: number
  name: string
  path: string
  /** 用户指认的游戏进程 */
  exe: string | null
  /** 用户换过的图标，换一次变一次 */
  icon: string | null
  /** 都是秒 */
  total: number
  today: number
  last: number
  /** lost 是启动了但没认出进程，所以没计时 */
  state: 'off' | 'starting' | 'playing' | 'lost'
}
export interface Games {
  games: Game[]
  /** 今天全部游戏一共多少秒，同时开着两个时只算一份 */
  today: number
}
export interface App {
  id: number
  name: string
}
export interface Apps {
  /** 工作台上的 */
  work: App[]
  /** 生活页的分组 */
  groups: { id: number; name: string; apps: App[] }[]
  /** 有文件夹对不上时要说的话 */
  note: string | null
}
/** 已经从电脑里删了，或者所在的硬盘没接上 */
export type Gone = 'deleted' | 'unplugged'
/** 不在的那些；后一个为真是有的硬盘还没回音 */
export type GoneReport = [[number, Gone][], boolean]
/** 放完以后要说的话，和这次能不能撤销 */
export interface Put {
  said: string
  undo: boolean
}
/** 都是数量：放回原处的，和进了回收站的副本；failed 是没撤成的，带着原因 */
export interface Undone {
  back: number
  binned: number
  failed: string[]
  /** 没撤成的里有等一下能再试的 */
  again: boolean
}
export interface Workspace {
  entries: Entry[]
  /** 直接放在工作台文件夹里，不在 Files 和 Apps 里的 */
  loose: Entry[]
}
/** x、y 是网页坐标 */
export type FileDrag = { type: 'over' | 'drop'; x: number; y: number; paths: string[] } | { type: 'leave' }

export interface Backend {
  view: 'pill' | 'panel' | 'bubble'
  state(): Promise<AppState>
  set(key: string, value: string): Promise<void>
  /** 不知道的日期不合理时会说明原因 */
  semDates(plan: Plan): Promise<Dates>
  semSave(id: number, plan: Plan | null): Promise<void>
  /** 按学年管理时给第几年第几个学期，否则给文件夹 */
  semAdd(at: { year: number; num: number } | { folder: string }, plan: Plan): Promise<void>
  /** 去掉已经添加、还没开学的 */
  semCancel(): Promise<void>
  /** 能查看课程的学期，新的在前 */
  semList(): Promise<Sem[]>
  schoolScan(root: string): Promise<SchoolYear[]>
  /** 会新建哪些文件夹 */
  schoolMissing(root: string, sems: number[]): Promise<string[]>
  schoolSave(root: string, sems: number[], year: number, num: number): Promise<void>
  /** 看看全部文件夹会建在哪里；名字不能用时说明原因 */
  homePlan(name: string, school: string): Promise<{ path: string; exists: boolean }>
  /** 在「文档」里建好全部文件夹并用上，返回学校文件夹 */
  homeMake(name: string, school: string): Promise<string>
  homeReveal(): Promise<void>
  /** 不再按学年管理，继续用一个普通文件夹 */
  setStudyRoot(path: string): Promise<void>
  saveMemo(memo: Memo): Promise<void>
  deleteMemo(id: number): Promise<void>
  saveExam(exam: Exam): Promise<void>
  deleteExam(id: number): Promise<void>
  saveAssignment(a: Assignment): Promise<void>
  submitAssignment(id: number, on: boolean): Promise<void>
  deleteAssignment(id: number): Promise<void>
  folderExists(path: string): Promise<boolean>
  setShortcut(id: string, keys: string): Promise<void>
  setAutostart(on: boolean): Promise<void>
  pickFolder(title: string): Promise<string | null>
  workspace(): Promise<Workspace>
  /** 工作台里的一个子文件夹 */
  workspaceFolder(path: string): Promise<Entry[]>
  /** 把工作台或课程里的文件拖出面板，松手后才完成 */
  dragOut(path: string): Promise<void>
  /** 拖出去的是快捷方式，面板上的留着 */
  appDrag(id: number): Promise<void>
  gameDrag(id: number): Promise<void>
  appsGone(): Promise<GoneReport>
  gamesGone(): Promise<GoneReport>
  /** 把没用的快捷方式放进回收站，时长留着 */
  gameRemove(id: number): Promise<void>
  reveal(path: string | null): Promise<void>
  /** 打开 Windows 的回收站 */
  recycleBin(): Promise<void>
  /** 把原来就在工作台文件夹里的移进 Files */
  workspaceTidy(): Promise<Put>
  drop(paths: string[], folder: string | null, copy: boolean): Promise<Put>
  undoDrop(): Promise<Undone>
  apps(): Promise<Apps>
  /** 打开生活文件夹，或其中一个分组的 */
  appsReveal(group: number | null): Promise<void>
  /** Windows 应用列表：[名字, 编号] */
  appsInstalled(): Promise<[string, string][]>
  appIcon(id: number): Promise<string>
  /** group 是生活页的分组，null 是工作台 */
  appAdd(paths: string[], group: number | null): Promise<string>
  appAddListed(name: string, listed: string, group: number | null): Promise<string>
  pickApp(): Promise<string | null>
  appRemove(id: number): Promise<void>
  appStart(id: number): Promise<void>
  /** id 为 null 时新建 */
  groupSave(id: number | null, name: string): Promise<void>
  groupRemove(id: number): Promise<void>
  /** 不给就是现在的学期 */
  study(sem?: number): Promise<Study>
  studyOpen(path: string): Promise<void>
  studyReveal(path: string | null): Promise<void>
  studyRead(id: number, on: boolean): Promise<void>
  /** chapters 为空列表是「不用等课件」，null 是恢复自动配对 */
  studyLink(id: number, chapters: number[] | null): Promise<void>
  studyReject(id: number, chapters: number[]): Promise<void>
  studyOffset(course: number, role: Practice, by: number, on: boolean): Promise<void>
  studyCreate(name: string, tutorial: boolean, lab: boolean): Promise<void>
  studyAddFolder(id: number, role: Role): Promise<void>
  studyFolderRole(id: number, folder: string, role: Role): Promise<void>
  /** 不指定 `role` 时按文件名分 */
  studyDrop(paths: string[], id: number, role: Role | null, copy: boolean): Promise<Put>
  /** 在 App 里写的笔记，id 是课件的 */
  noteRead(id: number): Promise<Note | null>
  noteSave(id: number, text: string, stamp: string | null): Promise<{ stamp: string; message: string | null }>
  noteClear(id: number): Promise<void>
  /** file 是笔记文件的编号，放进回收站 */
  noteDelete(file: number): Promise<void>
  noteDrop(paths: string[], id: number, copy: boolean): Promise<Put>
  /** 提交自己做好的 Tutorial 或 Lab，顺便勾成已完成 */
  workDrop(paths: string[], id: number, copy: boolean): Promise<Put>
  /** 可以一次选几个 */
  pickWork(): Promise<string[]>
  /** 学习文件夹里的一个子文件夹 */
  studyFolder(path: string): Promise<Entry[]>
  /** 把提交过的一个文件或文件夹放进回收站 */
  workRemove(id: number, path: string): Promise<void>
  homework(id: number): Promise<Homework>
  homeworkReveal(id: number): Promise<void>
  homeworkDrop(paths: string[], id: number, area: Area, copy: boolean): Promise<Put>
  games(): Promise<Games>
  gameIcon(id: number): Promise<string>
  pickPicture(): Promise<string | null>
  /** 读一张选好的图，返回 data: 地址 */
  gamePicture(path: string): Promise<string>
  /** null 是恢复游戏自己的图标 */
  gameSetIcon(id: number, image: string | null): Promise<void>
  gameStart(id: number): Promise<void>
  gameAdd(paths: string[], copy: boolean): Promise<Put>
  pickGame(): Promise<string | null>
  /** null 是游戏文件夹本身 */
  gameReveal(id: number | null): Promise<void>
  /** 开着的窗口：[标题, 程序名] */
  gameWindows(): Promise<[string, string][]>
  gameExe(id: number, exe: string | null): Promise<void>
  gameAdjust(id: number, minutes: number): Promise<void>
  /** 在 Windows 设置里被关掉时为真 */
  notifyBlocked(): Promise<boolean>
  notifyTest(): Promise<void>
  /** 把网页放到面板的这一块上；第一次调用才会创建它、才会联网 */
  aiShow(frame: AiFrame): Promise<void>
  aiHide(): void
  aiReload(): Promise<void>
  /** 用 Edge 小窗口打开选中的 AI */
  aiWindow(): Promise<void>
  /** AI 在哪里。moving 是正要开始动，这时整个窗口都能画；停稳后再叫一次，只留用到的那一块 */
  shape(shape: Shape, moving: boolean): Promise<void>
  copyKeyDown(): Promise<boolean>
  opened(): Promise<Opened | null>
  openPanel(focus: boolean): void
  /** 在挂件上按下鼠标：点击还是拖动由后台判断 */
  press(section: string | null): void
  bubble(): Promise<Bubble | null>
  bubbleDone(open: boolean): void
  closePanel(): void
  hold(on: boolean): void
  pin(on: boolean): Promise<void>
  onChange(f: () => void): () => void
  onOpened(f: (e: Opened) => void): () => void
  onSection(f: (section: string | null) => void): () => void
  onBackdrop(f: (b: Backdrop | null) => void): () => void
  /** 停靠的位置变了 */
  onBlocks(f: (b: Blocks) => void): () => void
  onClosed(f: () => void): () => void
  /** 展开时面板里画好了和挂件一样的气泡，挂件可以收走了 */
  drawn(): Promise<void>
  /** 开始拖动面板，窗口整个留出来 */
  dragPanel(): Promise<void>
  /** 松手时面板左上角在窗口里的位置。返回每一块的新位置：按着图钉就在原地，没按就靠到最近的一侧 */
  dropPanel(x: number, y: number): Promise<Blocks | null>
  /** 滑到新位置停稳了 */
  settlePanel(): void
  /** 气泡要飘出来，或者已经靠回去了 */
  float(on: boolean): void
  /** 面板正缩成飘在外面的气泡 */
  onPillOut(f: () => void): () => void
  /** 鼠标不在上面了，靠回屏幕边上 */
  onPillDock(f: () => void): () => void
  onAi(f: (e: AiReport) => void): () => void
  onFileDrag(f: (e: FileDrag) => void): () => void
}

function on<T>(event: string, f: (payload: T) => void): () => void {
  const stop = listen<T>(event, (e) => f(e.payload))
  return () => void stop.then((off) => off())
}

/** 选文件的窗口会拿走焦点，这期间面板不能自动收起 */
async function pick(options: { title: string; directory?: boolean; multiple?: boolean; filters?: { name: string; extensions: string[] }[] }): Promise<string | null> {
  await invoke('panel_hold', { on: true })
  try {
    return (await open({ multiple: false, ...options })) as string | null
  } finally {
    await invoke('panel_hold', { on: false })
  }
}

let shaping: Promise<void> = Promise.resolve()

const tauri = (): Backend => ({
  view: getCurrentWindow().label as Backend['view'],
  state: () => invoke('app_state'),
  set: (key, value) => invoke('set_setting', { key, value }),
  semDates: (plan) => invoke('sem_dates', { plan }),
  semSave: (id, plan) => invoke('sem_save', { id, plan }),
  semAdd: (at, plan) => invoke('sem_add', { at, plan }),
  semCancel: () => invoke('sem_cancel'),
  semList: () => invoke('sem_list'),
  schoolScan: (root) => invoke('school_scan', { root }),
  schoolMissing: (root, sems) => invoke('school_missing', { root, sems }),
  schoolSave: (root, sems, year, num) => invoke('school_save', { root, sems, year, num }),
  homePlan: (name, school) => invoke('home_plan', { name, school }),
  homeMake: (name, school) => invoke('home_make', { name, school }),
  homeReveal: () => invoke('home_reveal'),
  setStudyRoot: (path) => invoke('set_study_root', { path }),
  saveMemo: (memo) => invoke('save_memo', { memo }),
  deleteMemo: (id) => invoke('delete_memo', { id }),
  saveExam: (exam) => invoke('save_exam', { exam }),
  deleteExam: (id) => invoke('delete_exam', { id }),
  saveAssignment: (assignment) => invoke('save_assignment', { assignment }),
  submitAssignment: (id, on) => invoke('submit_assignment', { id, on }),
  deleteAssignment: (id) => invoke('delete_assignment', { id }),
  folderExists: (path) => invoke('folder_exists', { path }),
  setShortcut: (id, keys) => invoke('set_shortcut', { id, keys }),
  setAutostart: (on) => invoke('set_autostart', { on }),
  pickFolder: (title) => pick({ directory: true, title }),
  games: () => invoke('games_list'),
  gameIcon: (id) => invoke('game_icon', { id }),
  pickPicture: () => pick({ title: '选择图标', filters: [{ name: '图片、图标或程序', extensions: ['png', 'jpg', 'jpeg', 'webp', 'bmp', 'gif', 'ico', 'exe'] }] }),
  gamePicture: (path) => invoke('game_picture', { path }),
  gameSetIcon: (id, image) => invoke('game_set_icon', { id, image }),
  gameStart: (id) => invoke('game_start', { id }),
  gameAdd: (paths, copy) => invoke('game_add', { paths, copy }),
  pickGame: () => pick({ title: '选择游戏程序', filters: [{ name: '程序', extensions: ['exe'] }] }),
  gameReveal: (id) => invoke('game_reveal', { id }),
  gameWindows: () => invoke('game_windows'),
  gameExe: (id, exe) => invoke('game_exe', { id, exe }),
  gameAdjust: (id, minutes) => invoke('game_adjust', { id, minutes }),
  notifyBlocked: () => invoke('notify_status'),
  notifyTest: () => invoke('notify_test'),
  workspace: () => invoke('workspace_list'),
  workspaceFolder: (path) => invoke('workspace_folder', { path }),
  dragOut: (path) => invoke('file_drag', { path }),
  appDrag: (id) => invoke('app_drag', { id }),
  gameDrag: (id) => invoke('game_drag', { id }),
  appsGone: () => invoke('apps_gone'),
  gamesGone: () => invoke('games_gone'),
  gameRemove: (id) => invoke('game_remove', { id }),
  reveal: (path) => invoke('workspace_reveal', { path }),
  recycleBin: () => invoke('recycle_bin'),
  drop: (paths, folder, copy) => invoke('workspace_drop', { paths, folder, copy }),
  undoDrop: () => invoke('undo_drop'),
  apps: () => invoke('apps_list'),
  appsReveal: (group) => invoke('apps_reveal', { group }),
  workspaceTidy: () => invoke('workspace_tidy'),
  appsInstalled: () => invoke('apps_installed'),
  appIcon: (id) => invoke('app_icon', { id }),
  appAdd: (paths, group) => invoke('app_add', { paths, group }),
  appAddListed: (name, listed, group) => invoke('app_add_listed', { name, listed, group }),
  pickApp: () => pick({ title: '选择应用', filters: [{ name: '程序或快捷方式', extensions: ['exe', 'lnk', 'url'] }] }),
  appRemove: (id) => invoke('app_remove', { id }),
  appStart: (id) => invoke('app_start', { id }),
  groupSave: (id, name) => invoke('app_group_save', { id, name }),
  groupRemove: (id) => invoke('app_group_remove', { id }),
  study: (sem) => invoke('study_list', { sem }),
  studyOpen: (path) => invoke('study_open', { path }),
  studyReveal: (path) => invoke('study_reveal', { path }),
  studyRead: (id, on) => invoke('study_read', { id, on }),
  studyLink: (id, chapters) => invoke('study_link', { id, chapters }),
  studyReject: (id, chapters) => invoke('study_reject', { id, chapters }),
  studyOffset: (id, role, by, on) => invoke('study_offset', { id, role, by, on }),
  studyCreate: (name, tutorial, lab) => invoke('study_create', { name, tutorial, lab }),
  studyAddFolder: (id, role) => invoke('study_add_folder', { id, role }),
  studyFolderRole: (id, folder, role) => invoke('study_folder_role', { id, folder, role }),
  studyDrop: (paths, id, role, copy) => invoke('study_drop', { paths, id, role, copy }),
  noteRead: (id) => invoke('note_read', { id }),
  noteSave: (id, text, stamp) => invoke('note_save', { id, text, stamp }),
  noteClear: (id) => invoke('note_clear', { id }),
  noteDelete: (file) => invoke('note_delete', { file }),
  noteDrop: (paths, id, copy) => invoke('note_drop', { paths, id, copy }),
  workDrop: (paths, id, copy) => invoke('work_drop', { paths, id, copy }),
  pickWork: async () => ((await pick({ title: '选择要提交的文件', multiple: true })) as unknown as string[] | null) ?? [],
  workRemove: (id, path) => invoke('work_remove', { id, path }),
  studyFolder: (path) => invoke('study_folder', { path }),
  homework: (id) => invoke('homework_list', { id }),
  homeworkReveal: (id) => invoke('homework_reveal', { id }),
  homeworkDrop: (paths, id, area, copy) => invoke('homework_drop', { paths, id, area, copy }),
  aiShow: (frame) => invoke('ai_show', { frame }),
  aiHide: () => void invoke('ai_hide'),
  aiReload: () => invoke('ai_reload'),
  aiWindow: () => invoke('ai_window'),
  // 一个接一个地发，快速切换页面时最后一次说了算
  shape: (shape, moving) => (shaping = shaping.then(() => invoke<void>('panel_shape', { shape, moving })).catch(() => {})),
  onAi: (f) => on('ai-state', f),
  copyKeyDown: () => invoke('copy_key_down'),
  opened: () => invoke('panel_opened'),
  openPanel: (focus) => void invoke('panel_open', { focus }),
  press: (section) => void invoke('pill_press', { section }),
  bubble: () => invoke('bubble_ready'),
  bubbleDone: (open) => void invoke('bubble_done', { open }),
  closePanel: () => void invoke('panel_close'),
  hold: (on) => void invoke('panel_hold', { on }),
  pin: (on) => invoke('panel_pin', { on }),
  onChange: (f) => on('state-changed', f),
  onOpened: (f) => on('panel-opened', f),
  onSection: (f) => on('panel-section', f),
  onBackdrop: (f) => on('panel-backdrop', f),
  onBlocks: (f) => on('panel-blocks', f),
  onClosed: (f) => on('panel-closed', f),
  drawn: () => invoke('panel_drawn'),
  dragPanel: () => invoke('panel_drag'),
  dropPanel: (x, y) => invoke('panel_drop', { x, y }),
  settlePanel: () => void invoke('panel_settled'),
  float: (on) => void invoke('pill_float', { on }),
  onPillOut: (f) => on('pill-out', f),
  onPillDock: (f) => on('pill-dock', f),
  onFileDrag: (f) => {
    let paths: string[] = []
    const stop = getCurrentWebview().onDragDropEvent(({ payload: p }) => {
      if (p.type === 'leave') return f({ type: 'leave' })
      if (p.type !== 'over') paths = p.paths
      const at = p.position.toLogical(devicePixelRatio)
      f({ type: p.type === 'drop' ? 'drop' : 'over', x: at.x, y: at.y, paths })
    })
    return () => void stop.then((off) => off())
  },
})

/** 用普通浏览器打开开发地址时换成假数据，方便只调界面。正式版不含这部分。 */
export const backend: Backend =
  import.meta.env.DEV && !('__TAURI_INTERNALS__' in window) ? (await import('./dev/mock')).mock() : tauri()

export function useAppState(now: Date): AppState | null {
  const [state, setState] = useState<AppState | null>(null)
  // 学期刚结束或刚开学，换成那个学期的课程、考试和作业
  const moved = !!state && phaseOf(now, state.sem, state.next).active !== state.active
  useEffect(() => {
    if (moved) void backend.state().then(setState)
  }, [moved])
  useEffect(() => {
    const load = () => void backend.state().then(setState)
    load()
    const stops = [backend.onChange(load), backend.onOpened(load)]
    return () => stops.forEach((stop) => stop())
  }, [])
  return state
}

/** 每到整分钟更新一次；电脑睡醒或面板重新展开时立刻更新。 */
export function useNow(): Date {
  const [now, setNow] = useState(() => new Date())
  useEffect(() => {
    let timer = 0
    const tick = () => {
      clearTimeout(timer)
      setNow(new Date())
      timer = window.setTimeout(tick, 60_000 - (Date.now() % 60_000) + 20)
    }
    tick()
    document.addEventListener('visibilitychange', tick)
    const stop = backend.onOpened(tick)
    return () => {
      clearTimeout(timer)
      document.removeEventListener('visibilitychange', tick)
      stop()
    }
  }, [])
  return now
}
