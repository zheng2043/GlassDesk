import { datesOf } from './dates'
import type { Plan, Sem, SchoolYear, AiReport, Entry, ExamKind, Game, Item, Link, Practice, Role, Study, AppState, Backend, Backdrop, Block, Blocks, FileDrag, Opened } from '../backend'

/** 和 db.rs 的 SETTING_KEYS 一样。写了这里没有的设置，真的应用里会存不进去 */
const KEYS =
  'sem_now sem_next school_root school_sems school_asked games_root workspace_root life_root home_root shelf_life shelf_work clarity hints edge pill_pos pill_monitor bubble glass theme onboarded notify_exam notify_assignment notify_memo notify_ready ai ai_edge folded shortcut.toggle shortcut.study shortcut.games shortcut.claude'.split(
    ' ',
  )

export function mock(): Backend {
  const q = new URLSearchParams(location.search)
  /** 学期的各种时候：holiday、over、waiting（已添加下学期）、review、exam；fit 是从旧版本更新上来 */
  const when = q.get('term') ?? ''
  const starts: Record<string, string> = { holiday: '2026-08-17', waiting: '2026-08-17', over: '2026-07-20', review: '2026-09-07', exam: '2026-08-31' }
  const plan = (start: string, more: Partial<Plan> = {}): Plan => ({ start_date: start, weeks: 14, review: 1, exam: 2, end_date: null, teach_to: null, review_from: null, review_to: null, exam_from: null, exam_to: null, breaks: [], holiday_weeks: 4, holiday_from: null, holiday_to: null, ...more })
  const semOf = (id: number, year: number | null, num: number | null, folder: string | null, p: Plan | null): Sem => {
    const dates = p && datesOf(p)
    return { id, year, num, label: year ? `Year ${year} · sem${num}` : (folder?.split('\\').pop() ?? '本学期'), folder, plan: p, dates, ends_at: dates && `${new Date(Date.parse(dates.exam?.[1] ?? dates.teach_end) + 86_400_000).toISOString().slice(0, 10)}T00:00:00` }
  }
  const recess = [{ label: 'Recess Week', start_date: '2027-01-04', end_date: '2027-01-10', counts_as_week: false }]
  const sems: Sem[] = [
    semOf(1, q.has('plain') || q.has('fit') ? null : 2, q.has('plain') || q.has('fit') ? null : 1, q.has('nostudy') ? null : q.has('plain') ? 'D:\\课程' : 'D:\\XMU\\Year 2\\sem1', q.has('fit') ? plan('2026-11-16', { weeks: null, end_date: '2027-03-12', breaks: recess, review: 0, exam: 0, holiday_weeks: null }) : plan(starts[when] ?? '2026-11-16', starts[when] ? {} : { breaks: recess })),
    semOf(2, 2, 2, 'D:\\XMU\\Year 2\\sem2', plan('2027-01-11')),
  ]
  const older = [semOf(12, 1, 2, 'D:\\XMU\\Year 1\\sem2', null), semOf(11, 1, 1, 'D:\\XMU\\Year 1\\sem1', null)]
  const state: AppState = {
    settings: q.has('new') ? {} : { onboarded: '1', edge: q.get('edge') ?? 'right', theme: q.get('theme') ?? 'auto' },
    sem: q.has('new') ? { id: 1, year: null, num: null, label: '本学期', folder: null, plan: null, dates: null, ends_at: null } : sems[when === 'next' ? 1 : 0],
    next: when === 'waiting' ? sems[1] : null,
    active: when === 'holiday' || when === 'over' ? null : when === 'waiting' ? 2 : 1,
    school: q.has('plain') || q.has('fit') || q.has('new') ? null : { root: 'D:\\XMU', sems: q.has('last') ? [2, 1] : [2, 2, 2, 2] },
    fit: q.has('fit') ? { root: 'D:\\XMU', year: 2, num: 1 } : null,
    memos: q.has('memo') || q.has('memos')
      ? [
          { id: 1, title: '交学费', date: '2026-12-28', time: null },
          ...(q.has('memos') ? [{ id: 2, title: '社团聚餐', date: '2026-12-30', time: '18:30' }, { id: 3, title: '换学生证', date: '2027-01-06', time: null }, { id: 4, title: '还书', date: '2026-12-20', time: null }] : []),
        ]
      : [],
    shortcuts: [
      { id: 'toggle', keys: 'Ctrl+Alt+Space', ok: true },
      { id: 'study', keys: 'Ctrl+Alt+S', ok: true },
      { id: 'games', keys: 'Ctrl+Alt+G', ok: !q.has('conflict') },
      { id: 'claude', keys: 'Ctrl+Alt+C', ok: true },
    ],
    autostart: false,
    exams: q.has('new') || q.has('noexam')
      ? []
      : [
          { id: 1, course: '概率论', kind: (q.get('kind') ?? 'quiz') as ExamKind, date: '2026-12-29', time: '10:00', location: '', note: '' },
          { id: 2, course: '数据结构', kind: 'midterm', date: '2027-01-08', time: '14:00', location: '阶梯教室 3', note: '第 1 到 6 章' },
          { id: 3, course: '线性代数', kind: 'final', date: '2027-01-20', time: null, location: '', note: '' },
          { id: 4, course: '概率论', kind: 'test', date: '2026-12-01', time: '10:00', location: '301', note: '' },
        ],
    assignments: q.has('new') || q.has('noass')
      ? []
      : [
          { id: 5, course: '操作系统', name: 'Assignment 1', due_date: '2026-11-20', due_time: null, kind: 'individual', note: '', submitted: true },
          { id: 1, course: '数据结构', name: 'Assignment 2', due_date: '2026-12-26', due_time: '18:00', kind: 'individual', note: '交到 Canvas，PDF 格式', submitted: false },
          { id: 2, course: '概率论', name: '', due_date: '2026-12-30', due_time: null, kind: 'group', note: '', submitted: false },
          { id: 3, course: '概率论', name: '', due_date: '2026-12-30', due_time: null, kind: 'individual', note: '', submitted: false },
          { id: 4, course: '线性代数', name: 'Problem Set 3', due_date: '2027-01-15', due_time: null, kind: 'individual', note: '', submitted: false },
          { id: 6, course: '操作系统', name: 'Project', due_date: null, due_time: null, kind: 'group', note: '', submitted: false },
        ],
    courses: q.has('new') ? [] : ['数据结构', '概率论', '操作系统', '线性代数'],
    version: '0.17.1',
  }
  if (when === 'holiday' || when === 'over' || when === 'waiting') state.exams = state.assignments = []
  const found: SchoolYear[] = [{ n: 1, name: 'Year 1', sems: [{ n: 1, name: 'sem1' }, { n: 2, name: 'sem2' }] }, { n: 2, name: 'Year 2', sems: [{ n: 1, name: 'sem1' }] }]
  if (!q.has('new') && !q.has('nows')) state.settings.workspace_root = 'D:\\code'
  const entries = [['贪吃蛇', true, 0.02], ['课程爬虫', true, 1], ['leetcode', true, 3], ['ascii_cat.py', false, 5], ['旧的小网站', true, 60]].map(([name, dir, days]) => ({ name: name as string, path: `D:\\code\\Files\\${name}`, dir: dir as boolean, modified: Date.now() - (days as number) * 86_400_000 }))
  const loose = q.has('loose') ? [{ name: '旧项目', path: 'D:\\code\\旧项目', dir: true, modified: Date.now() - 9e8 }, { name: 'todo.txt', path: 'D:\\code\\todo.txt', dir: false, modified: Date.now() - 9e7 }] : []
  const doc = (name: string, dir = false) => ({ name, path: `D:\\hw\\${name}`, dir, modified: 0 })
  let nextId = 1
  const item = (course: string, folder: string, name: string, role: Role, read = false, dir = false): Item => ({
    id: ['chapter', 'tutorial', 'lab', 'note'].includes(role) ? nextId++ : null, name, path: ['D:', course, folder, name].filter(Boolean).join('\\'), role, folder, dir, read, link: null, note_of: [], typed: false, preview: null, work: [],
  })
  const practice = (course: string, folder: string, name: string, role: Role, how: Link['how'], chapters: number[], read = false): Item => ({ ...item(course, folder, name, role, read), link: { how, chapters } })
  const none = { offsets: { tutorial: 0, lab: 0 }, offer: null }
  const lectures = (course: string, n: number, read: number, name = 'lecture') =>
    Array.from({ length: n }, (_, i) => item(course, 'Lectures', `${name}${i + 1}.pdf`, 'chapter', i < read))
  const study: Study = {
    courses: [
      { ...none, id: 1, name: '数据结构', path: 'D:\\数据结构', folders: [['Assignments', 'assignment'], ['Lectures', 'chapter'], ['Past papers', 'extra'], ['Tutorials', 'tutorial']],
        items: [...lectures('数据结构', 5, 3), practice('数据结构', 'Tutorials', 'Tut1.pdf', 'tutorial', 'auto', [1], true), practice('数据结构', 'Tutorials', 'Tut2.pdf', 'tutorial', 'auto', [2]), practice('数据结构', 'Tutorials', 'Tut3.pdf', 'tutorial', 'auto', [3]), practice('数据结构', 'Tutorials', 'Tut4.pdf', 'tutorial', 'auto', [4]), item('数据结构', 'Assignments', 'A2', 'assignment', false, true), item('数据结构', 'Past papers', '2025 final.pdf', 'extra'), item('数据结构', '', 'syllabus.pdf', 'extra')] },
      { ...none, id: 2, name: '概率论', path: 'D:\\概率论', folders: [['Lectures', 'chapter'], ['Tutorials', 'tutorial']], offsets: { tutorial: 0, lab: 0 }, offer: q.has('offer') ? ['tutorial', 1] : null, items: [...lectures('概率论', 6, 6, 'week'), practice('概率论', 'Tutorials', '6.pdf', 'tutorial', 'guess', [15]), practice('概率论', 'Tutorials', 'Probability revision problems.pdf', 'tutorial', 'none', [])] },
      { ...none, id: 3, name: '操作系统', path: 'D:\\操作系统', folders: [['Lectures', 'chapter'], ['Labs', 'lab'], ['Tutorials', 'tutorial']], items: [...lectures('操作系统', 8, 1, 'week'), practice('操作系统', 'Labs', 'Lab 1.pdf', 'lab', 'manual', []), practice('操作系统', 'Labs', 'Lab 2.pdf', 'lab', 'auto', [19, 20])] },
      { ...none, id: 4, name: '线性代数', path: 'D:\\线性代数', folders: [], items: [] },
    ],
  }
  const texts = new Map<number, { text: string; stamp: string }>()
  const course1 = study.courses[0]
  const addNote = (chapter: number, name: string, typed: boolean, preview: string | null = null) => {
    const c = study.courses.find((c) => c.items.some((i) => i.id === chapter)) ?? course1
    if (!c.folders.some(([, r]) => r === 'note')) c.folders.push(['Notes', 'note'])
    c.items.push({ ...item(c.name, 'Notes', name, 'note'), note_of: chapter ? [chapter] : [], typed, preview })
  }
  if (!q.has('nonotes')) {
    texts.set(1, { text: '复杂度：看最内层循环跑几次\n考试会让比较两个算法', stamp: '1' })
    addNote(1, 'lecture1 notes.txt', true, '复杂度：看最内层循环跑几次')
    addNote(1, '白板照片.jpg', false)
    addNote(2, '链表总结.docx', false)
    addNote(0, '公式表.pdf', false)
  }
  if (!q.has('nowork')) study.courses[0].items.find((i) => i.name === 'Tut1.pdf')!.work = [doc('answer.docx'), doc('linked-list', true)]
  const some = (...names: string[]) => (q.has('empty') ? [] : names.map((name) => ({ id: nextId++, name })))
  const apps = {
    note: q.has('lost') ? '找不到生活文件夹，可能被移动、改名，或硬盘没接上' : null,
    work: some('VS Code', 'Figma', 'Word', '终端', '老工具'),
    groups: [
      { id: 101, name: '社交', apps: some('微信', 'Discord', 'WhatsApp') },
      { id: 102, name: '音乐', apps: some('Spotify') },
      { id: 103, name: '影视', apps: some() },
    ],
  }
  const shelves = () => [apps.work, ...apps.groups.map((g) => g.apps)]
  const addApp = (name: string, group: number | null) => {
    const shelf = group === null ? apps.work : apps.groups.find((g) => g.id === group)!.apps
    if (shelf.some((a) => a.name === name)) return '它已经在里面了'
    shelf.push({ id: nextId++, name })
    return `已添加 ${name}`
  }
  const inner: Record<string, Entry[]> = {
    'D:\\code\\Files\\贪吃蛇': [['素材', true, 1], ['main.py', false, 0.02], ['说明.md', false, 2]].map(([name, dir, days]) => ({ name: name as string, path: `D:\\code\\Files\\贪吃蛇\\${name}`, dir: dir as boolean, modified: Date.now() - (days as number) * 86_400_000 })),
  }
  const homework: Record<number, { questions: ReturnType<typeof doc>[]; work: ReturnType<typeof doc>[] }> = {
    1: { questions: [doc('Assignment 2.pdf'), doc('starter code', true)], work: [doc('report.docx'), doc('solution.py')] },
  }
  const game = (id: number, name: string, total: number, more: Partial<Game> = {}): Game => ({ id, name, path: `D:\\Games\\${name}`, exe: null, icon: null, total, today: 0, last: 0, state: 'off', ...more })
  const games = q.has('empty') ? [] : [
    game(1, '雪线', 45_300, { last: 4200, today: 4200 }), game(2, '深渊回响', 162_000, { state: 'playing', today: 2640, last: 2640 }),
    game(3, 'Arena Five', 0, { state: 'lost' }), game(4, '方块岛', 360_000, { last: 900 }), game(5, '山谷农场', 86_400, { last: 5400 }), game(6, '老弹珠台', 1500), game(7, '网页小游戏', 0),
  ]
  if (!q.has('new') && !q.has('nogames')) state.settings.games_root = 'D:\\Games'
  let custom = ''
  let copyKey = false
  const put = (said: string) => ({ said, undo: true })
  const drags = new Set<(e: FileDrag) => void>()
  Object.assign(window, { drag: (e: FileDrag) => drags.forEach((f) => f(e)), ctrl: (on: boolean) => (copyKey = on) })
  const closed = new Set<() => void>()
  const ais = new Set<(e: AiReport) => void>()
  let aiPage: HTMLElement | null = null
  Object.assign(window, { google: () => ais.forEach((f) => f({ ai: state.settings.ai, state: 'google', message: '' })) })
  if (q.get('ai')) state.settings.ai = q.get('ai')!
  const listeners = new Set<() => void>()
  const sections = new Set<(s: string | null) => void>()
  Object.assign(window, { section: (s: string) => sections.forEach((f) => f(s)) })
  const opened = new Set<(e: Opened) => void>()
  const placed = new Set<(e: Blocks) => void>()
  const [outs, docks] = [new Set<() => void>(), new Set<() => void>()]
  const change = () => listeners.forEach((f) => f())
  const log = (...a: unknown[]) => ((window as unknown as { calls: unknown[] }).calls ??= []).push(a)
  document.documentElement.classList.add('preview')
  /** 和后台的 layout 一致；`&real` 时面板的高度也和真的一样，平时铺满，好看清整页 */
  /** 按着图钉拖到的地方，图钉按着没有，挂件多高 */
  let spot: number[] | null = null
  let pinned = false
  let ball: number | null = null
  const blocks = (): Blocks => {
    const [vw, vh, docked] = [innerWidth, innerHeight, state.settings.edge === 'left']
    const tall = (max: number) => (q.has('real') ? Math.min(max, vh - 40) : vh - 40)
    // `&small` 和 14 寸笔记本上一样窄
    const small = q.has('small')
    const free = spot
    const [nw, nh, ww, wh] = [Math.min(408, vw - 40), tall(720), Math.min(small ? 540 : 580, vw - 40), tall(940)]
    const narrow = { x: free ? 20 + free[0] * (vw - 40 - nw) : docked ? 20 : vw - 20 - nw, y: free ? 20 + free[1] * (vh - 40 - nh) : ball === null ? (vh - nh) / 2 : ball - nh / 2, w: nw, h: nh }
    const left = free ? narrow.x + nw / 2 < vw / 2 : docked
    const wide = { x: left ? Math.min(narrow.x, vw - 20 - ww) : Math.max(20, narrow.x + nw - ww), y: Math.min(Math.max(20, narrow.y + (nh - wh) / 2), vh - 20 - wh), w: ww, h: wh }
    const room = Math.min(small ? 440 : 600, left ? vw - 20 - narrow.x - nw - 14 : narrow.x - 14 - 20)
    const beside = room < 380 ? null : { ...narrow, x: left ? narrow.x + nw + 14 : narrow.x - 14 - room, w: room }
    return { window: { x: 0, y: 0, w: vw, h: vh }, narrow, wide, beside, left, free: !!free, ball: docked ? { x: 38, rest: 9.7, y: ball ?? 330 } : { x: vw - 38, rest: vw - 9.7, y: ball ?? 330 } }
  }
  const backdrop = (): Backdrop | null => {
    if (q.get('glass') === 'solid' || state.settings.glass === 'solid') return null
    const c = document.createElement('canvas')
    c.width = innerWidth / 6
    c.height = innerHeight / 6
    const g = c.getContext('2d')!
    const wall = document.getElementById('wall') as HTMLCanvasElement
    g.drawImage(wall, 0, 0, c.width, c.height)
    const s = document.createElement('canvas')
    s.width = Math.ceil(c.width / 10)
    s.height = Math.ceil(c.height / 10)
    const t = s.getContext('2d')!
    t.drawImage(c, 0, 0, s.width, s.height)
    const px = t.getImageData(0, 0, s.width, s.height).data
    const lum = Array.from({ length: px.length / 4 }, (_, i) => (px[i * 4] * 21 + px[i * 4 + 1] * 72 + px[i * 4 + 2] * 7) / 100)
    const light = (b: Block) => {
      const part = lum.filter((_, i) => {
        const [x, y] = [((i % s.width) + 0.5) * 60, (Math.floor(i / s.width) + 0.5) * 60]
        return x > b.x && x < b.x + b.w && y > b.y && y < b.y + b.h
      })
      return { brightest: Math.max(...part), darkest: Math.min(...part) }
    }
    const { narrow, wide, beside } = blocks()
    return { image: c.toDataURL(), ...light(narrow), wide: light(wide), beside: beside && light(beside) }
  }
  paintWall(q.get('wall') ?? 'ink')
  const show = () => ({ section: q.get('page'), backdrop: backdrop(), blocks: blocks(), floating: q.has('float') ? true : q.has('ball') ? false : null })
  Object.assign(window, { openPanel: () => opened.forEach((f) => f(show())), closePanel: () => closed.forEach((f) => f()), pillOut: () => outs.forEach((f) => f()), pillDock: () => docks.forEach((f) => f()) })
  return {
    view: (q.get('view') as Backend['view']) ?? 'panel',
    state: async () => structuredClone(state),
    set: async (k, v) => {
      log('set', k, v)
      if (!KEYS.includes(k)) throw `未知的设置项：${k}`
      state.settings[k] = v
      if (k === 'edge') placed.forEach((f) => f(blocks()))
      change()
    },
    semDates: async (p) => datesOf(p),
    semSave: async (id, p) => {
      log('semSave', id, p)
      for (const x of [state.sem, state.next]) if (x?.id === id) Object.assign(x, semOf(id, x.year, x.num, x.folder, p))
      change()
    },
    semAdd: async (at, p) => {
      log('semAdd', at, p)
      state.next = 'year' in at ? semOf(2, at.year, at.num, `D:\\XMU\\Year ${at.year}\\sem${at.num}`, p) : semOf(2, null, null, at.folder, p)
      state.active = 2
      change()
    },
    semCancel: async () => {
      log('semCancel')
      state.next = null
      state.active = when ? null : 1
      change()
    },
    semList: async () => [...(state.next ? [state.next] : []), state.sem!, ...older],
    schoolScan: async (root) => (log('schoolScan', root), /\\XMU$/.test(root) ? found : []),
    schoolMissing: async (root, counts) =>
      counts.flatMap((n, y) => {
        const year = /\\XMU$/.test(root) ? found.find((f) => f.n === y + 1) : undefined
        const need = Array.from({ length: n }, (_, i) => i + 1).filter((k) => !year?.sems.some((x) => x.n === k))
        return [...(year ? [] : [`Year ${y + 1}`]), ...need.map((k) => `Year ${y + 1}/sem${k}`)]
      }),
    schoolSave: async (root, counts, year, num) => {
      log('schoolSave', root, counts, year, num)
      state.school = { root, sems: counts }
      Object.assign(state.sem!, semOf(state.sem!.id, year, num, `${root}\\Year ${year}\\sem${num}`, state.sem!.plan))
      state.fit = null
      change()
    },
    homePlan: async (name, school) => {
      if (!name.trim()) throw '请填写名字'
      const bad = [...`${name}${school}`].find((c) => '\\/:*?"<>|'.includes(c))
      if (bad) throw `名字里不能有 ${bad}`
      return { path: `C:\\Users\\me\\Documents\\${name.trim()}`, exists: q.has('made') }
    },
    homeMake: async (name, school) => {
      log('homeMake', name, school)
      if (q.has('nomake')) throw '建不了 C:\\Users\\me\\Documents：拒绝访问。'
      const root = `C:\\Users\\me\\Documents\\${name.trim()}`
      Object.assign(state.settings, { home_root: root, life_root: `${root}\\APP`, games_root: `${root}\\Game`, workspace_root: `${root}\\WorkSpace` })
      change()
      return `${root}\\${school.trim()}`
    },
    homeReveal: async () => void log('homeReveal'),
    setStudyRoot: async (path) => {
      log('setStudyRoot', path)
      Object.assign(state.sem!, { folder: path, label: path.split('\\').pop() })
      change()
    },
    saveMemo: async (m) => {
      log('memo', m)
      state.memos = [...state.memos.filter((x) => x.id !== m.id), { ...m, id: m.id ?? 99 }].sort((a, b) => a.date.localeCompare(b.date))
      change()
    },
    deleteMemo: async (id) => {
      log('deleteMemo', id)
      state.memos = state.memos.filter((x) => x.id !== id)
      change()
    },
    saveExam: async (e) => {
      log('exam', e)
      state.exams = [...state.exams.filter((x) => x.id !== e.id), { ...e, id: e.id ?? 99 }].sort((a, b) => a.date.localeCompare(b.date))
      change()
    },
    deleteExam: async (id) => {
      state.exams = state.exams.filter((x) => x.id !== id)
      change()
    },
    saveAssignment: async (a) => {
      log('assignment', a)
      state.assignments = [...state.assignments.filter((x) => x.id !== a.id), { ...a, id: a.id ?? 99 }].sort((x, y) => (x.due_date ?? '9').localeCompare(y.due_date ?? '9'))
      change()
    },
    submitAssignment: async (id, on) => {
      state.assignments = state.assignments.map((a) => (a.id === id ? { ...a, submitted: on } : a))
      change()
    },
    deleteAssignment: async (id) => {
      state.assignments = state.assignments.filter((x) => x.id !== id)
      change()
    },
    press: (section) => log('press', section),
    bubble: async () => ({ exam: state.exams[Number(q.get('exam') ?? 1)], edge: q.get('edge') === 'left' ? 'left' : 'right', backdrop: backdrop() }),
    bubbleDone: (open) => log('bubbleDone', open),
    study: async (sem) => {
      if (sem) log('study', sem)
      return structuredClone(sem && sem > 10 ? { courses: study.courses.slice(2, 3) } : study)
    },
    studyOpen: async (p) => void log('studyOpen', p),
    studyReveal: async (p) => void log('studyReveal', p),
    studyRead: async (id, on) => {
      log('studyRead', id, on)
      for (const c of study.courses) for (const i of c.items) if (i.id === id) i.read = on
    },
    studyLink: async (id, chapters) => {
      log('studyLink', id, chapters)
      for (const c of study.courses) for (const i of c.items) if (i.id === id) i.link = chapters ? { how: 'manual', chapters } : { how: 'none', chapters: [] }
    },
    studyReject: async (id, chapters) => {
      log('studyReject', id, chapters)
      for (const c of study.courses) for (const i of c.items) if (i.id === id) i.link = { how: 'none', chapters: [] }
    },
    studyOffset: async (id, role: Practice, by, on) => {
      log('studyOffset', id, role, by, on)
      const c = study.courses.find((c) => c.id === id)!
      c.offer = null
      if (on) c.offsets[role] = by
    },
    studyCreate: async (name, tutorial, lab) => {
      log('studyCreate', name, tutorial, lab)
      if (name.includes(':')) throw '课程名里不能有 :'
      state.courses.push(name)
      change()
      study.courses.push({ ...none, id: 50, name, path: `D:\\${name}`, folders: [['Assignments', 'assignment'], ['Lectures', 'chapter'], ['Reference', 'extra'], ...(tutorial ? [['Tutorials', 'tutorial'] as [string, Role]] : []), ...(lab ? [['Labs', 'lab'] as [string, Role]] : [])], items: [] })
    },
    studyAddFolder: async (id, role) => {
      log('studyAddFolder', id, role)
      study.courses.find((c) => c.id === id)!.folders.push([role, role])
    },
    studyFolderRole: async (id, folder, role) => {
      log('studyFolderRole', id, folder, role)
      const c = study.courses.find((c) => c.id === id)!
      c.folders = c.folders.map(([f, r]) => [f, f === folder ? role : r])
      for (const i of c.items) if (i.folder === folder) i.role = role
    },
    studyDrop: async (paths, id, role, copy) => {
      log('studyDrop', paths, id, role, copy)
      return put('已移入 Lectures 1 项')
    },
    workspace: async () => ({ entries: q.has('empty') ? [] : entries, loose }),
    workspaceTidy: async () => {
      log('workspaceTidy')
      const n = loose.length
      entries.push(...loose.splice(0))
      return put(`已移入 Files ${n} 项`)
    },
    appsReveal: async (g) => void log('appsReveal', g),
    reveal: async (p) => void log('reveal', p),
    recycleBin: async () => void log('recycleBin'),
    drop: async (paths, folder, copy) => {
      log('drop', paths, folder, copy)
      if (paths[0].includes('same')) return { said: '1 项已经在里面，没有动', undo: false }
      return put(`已${copy ? '复制' : '移入'} ${paths.length === 1 ? paths[0].split('\\').pop() : `${paths.length} 项`}`)
    },
    workspaceFolder: async (p) => (log('workspaceFolder', p), inner[p] ?? []),
    dragOut: async (p) => {
      log('dragOut', p)
      await new Promise((done) => setTimeout(done, 300))
      entries.splice(0, entries.length, ...entries.filter((e) => e.path !== p))
      for (const c of study.courses) c.items = c.items.filter((i) => i.path !== p)
      for (const h of Object.values(homework)) for (const a of ['questions', 'work'] as const) h[a] = h[a].filter((e) => e.path !== p)
    },
    appDrag: async (id) => (log('appDrag', id), new Promise((done) => setTimeout(done, 200))),
    appsGone: async () => [q.has('gone') ? [[apps.work[3].id, 'deleted'], [apps.groups[1].apps[0].id, 'unplugged']] : [], false],
    gamesGone: async () => (log('gamesGone'), [q.has('gone') ? [[1, 'deleted'], [4, 'unplugged'], [2, 'deleted']] : [], q.has('slow')]),
    gameRemove: async (id) => {
      log('gameRemove', id)
      games.splice(0, games.length, ...games.filter((g) => g.id !== id))
    },
    gameDrag: async (id) => (log('gameDrag', id), new Promise((done) => setTimeout(done, 200))),
    undoDrop: async () => {
      log('undoDrop')
      if (q.has('stuck')) return { back: 0, binned: 0, failed: ['week3.pdf：正被别的程序使用，关掉后再撤'], again: true }
      return { back: 1, binned: 0, failed: [], again: false }
    },
    apps: async () => structuredClone(apps),
    appsInstalled: async () => {
      if (q.has('nolist')) throw '读不了应用列表：没有响应'
      return ['Blender', 'Discord', 'Figma', 'Microsoft Excel', 'Microsoft Word', 'Notion', 'Spotify', 'WhatsApp', '哔哩哔哩', '微信', '网易云音乐'].map((n) => [n, `id.${n}`] as [string, string])
    },
    appIcon: async (id) => {
      const name = shelves().flat().find((a) => a.id === id)!.name
      if (name === '老工具') throw '没有图标'
      return drawIcon(`app:${name}`, 128)
    },
    appAdd: async (paths, group) => {
      log('appAdd', paths, group)
      if (!/\.(lnk|exe|url)$/i.test(paths[0])) return `没加进去 ${paths[0].split('\\').pop()}：这里只能放应用，要快捷方式或 .exe`
      return addApp(paths[0].split('\\').pop()!.replace(/\.\w+$/, ''), group)
    },
    appAddListed: async (name, listed, group) => (log('appAddListed', name, listed, group), addApp(name, group)),
    pickApp: async () => 'C:\\Tools\\Paint.exe',
    appRemove: async (id) => {
      log('appRemove', id)
      for (const s of shelves()) s.splice(0, s.length, ...s.filter((a) => a.id !== id))
    },
    appStart: async (id) => {
      log('appStart', id)
      if (q.has('nostart')) throw '打不开 VS Code：找不到指定的文件'
    },
    groupSave: async (id, name) => {
      log('groupSave', id, name)
      if (apps.groups.some((g) => g.name === name.trim() && g.id !== id)) throw `已经有一个叫「${name.trim()}」的分组`
      if (id === null) apps.groups.push({ id: nextId++, name: name.trim(), apps: [] })
      else apps.groups.find((g) => g.id === id)!.name = name.trim()
    },
    groupRemove: async (id) => {
      log('groupRemove', id)
      apps.groups = apps.groups.filter((g) => g.id !== id)
    },
    noteRead: async (id) => structuredClone(texts.get(id) ?? null),
    noteSave: async (id, text, stamp) => {
      log('noteSave', id, text, stamp)
      if (q.has('full')) throw '没存上：磁盘空间不足'
      const next = `${Number(texts.get(id)?.stamp ?? 0) + 1}`
      const old = study.courses.flatMap((c) => c.items).find((i) => i.typed && i.note_of.includes(id))
      if (old) old.preview = text.split('\n')[0]
      else addNote(id, 'notes.txt', true, text.split('\n')[0])
      texts.set(id, { text, stamp: next })
      return { stamp: next, message: null }
    },
    noteClear: async (id) => {
      log('noteClear', id)
      texts.delete(id)
      for (const c of study.courses) c.items = c.items.filter((i) => !(i.typed && i.note_of.includes(id)))
    },
    noteDelete: async (file) => {
      log('noteDelete', file)
      for (const c of study.courses) c.items = c.items.filter((i) => i.id !== file)
    },
    noteDrop: async (paths, id, copy) => {
      log('noteDrop', paths, id, copy)
      for (const p of paths) addNote(id, p.split('\\').pop()!, false)
      return put(`已移入 笔记 ${paths.length} 项`)
    },
    workDrop: async (paths, id, copy) => {
      log('workDrop', paths, id, copy)
      for (const i of study.courses.flatMap((c) => c.items)) if (i.id === id) (i.work.push(...paths.map((p) => doc(p.split('\\').pop()!))), (i.read = true))
      return put(`已提交 ${paths.length === 1 ? paths[0].split('\\').pop() : `${paths.length} 个文件`}`)
    },
    pickWork: async () => ['C:\\dl\\tut2 answer.docx'],
    workRemove: async (id, path) => {
      log('workRemove', id, path)
      for (const i of study.courses.flatMap((c) => c.items)) if (i.id === id) i.work = i.work.filter((w) => w.path !== path)
    },
    studyFolder: async (path) => (log('studyFolder', path), path.endsWith('src') ? [doc('list.h')] : [doc('linked-list\\src', true), doc('main.py'), doc('README.md')].map((e) => ({ ...e, name: e.name.split('\\').pop()! }))),
    homework: async (id) => structuredClone(homework[id] ?? { questions: [], work: [] }),
    homeworkReveal: async (id) => void log('homeworkReveal', id),
    homeworkDrop: async (paths, id, area, copy) => {
      log('homeworkDrop', paths, id, area, copy)
      const list = ((homework[id] ??= { questions: [], work: [] })[area])
      for (const p of paths) list.push(doc(p.split('\\').pop()!))
      return put(`已移入 ${area === 'work' ? '我的作业' : '题目'} ${paths.length} 项`)
    },
    games: async () => ({ games: structuredClone(games), today: q.has('empty') ? 0 : 5040 }),
    pickPicture: async () => 'D:\\图\\cover.png',
    gamePicture: async () => drawIcon('封面', 300, 200),
    gameSetIcon: async (id, image) => {
      log('gameSetIcon', id, image && image.slice(0, 22))
      custom = image ?? ''
      games.find((g) => g.id === id)!.icon = image && 'x.png'
    },
    gameIcon: async (id) => {
      const g = games.find((g) => g.id === id)!
      if (g.icon) return custom
      if (id === 7) throw '没有图标'
      return drawIcon(g.name, id === 6 ? 32 : 128)
    },
    gameStart: async (id) => {
      log('gameStart', id)
      if (q.has('nostart')) throw '启动不了：找不到指定的文件'
      games.find((g) => g.id === id)!.state = 'starting'
    },
    gameAdd: async (paths, copy) => {
      log('gameAdd', paths, copy)
      games.push(game(20, 'New', 0))
      return put(`已添加 ${paths.length} 个游戏`)
    },
    pickGame: async () => 'D:\\Games\\New\\New.exe',
    gameReveal: async (id) => void log('gameReveal', id),
    gameWindows: async () => [['Arena Five Client', 'ArenaFive.exe'], ['Discord', 'Discord.exe']],
    gameExe: async (id, exe) => {
      log('gameExe', id, exe)
      Object.assign(games.find((g) => g.id === id)!, { exe, state: exe ? 'playing' : 'off' })
    },
    gameAdjust: async (id, minutes) => {
      log('gameAdjust', id, minutes)
      games.find((g) => g.id === id)!.total += minutes * 60
    },
    notifyBlocked: async () => q.has('blocked'),
    notifyTest: async () => void log('notifyTest'),
    aiShow: async (frame) => {
      log('aiShow', frame)
      if (!aiPage) setTimeout(() => ais.forEach((f) => f(q.has('offline') ? { ai: state.settings.ai, state: 'failed', message: '连不上 Claude，看看网络是不是断了' } : { ai: state.settings.ai, state: 'ready', message: '' })), 60)
      if (q.has('offline')) return
      aiPage ??= fakeChat()
      aiPage.style.cssText += `;display:block;left:${frame.x}px;top:${frame.y}px;width:${frame.w}px;height:${frame.h}px;border-radius:${frame.r}px`
    },
    aiHide: () => {
      log('aiHide')
      if (aiPage) aiPage.style.display = 'none'
    },
    aiReload: async () => {
      log('aiReload')
      aiPage?.remove()
      aiPage = null
    },
    aiWindow: async () => {
      log('aiWindow')
      if (q.has('noedge')) throw '这台电脑上没有找到 Microsoft Edge，ChatGPT 的小窗口要靠它打开'
    },
    shape: async (shape, moving) => void log('shape', shape, moving),
    onAi: (f) => (ais.add(f), () => ais.delete(f)),
    copyKeyDown: async () => copyKey,
    opened: async () => show(),
    folderExists: async (p) => !p.includes('missing'),
    setShortcut: async (id, keys) => {
      log('shortcut', id, keys)
      if (keys === 'Ctrl+Alt+KeyX') throw '这个组合被别的程序占用了，换一个试试'
      Object.assign(state.shortcuts.find((s) => s.id === id)!, { keys, ok: true })
      change()
    },
    setAutostart: async (on) => {
      state.autostart = on
      change()
    },
    pickFolder: async (title) => (title.includes('学校') ? 'D:\\XMU' : 'D:\\课程\\Year 1'),
    openPanel: (f) => log('open', f),
    closePanel: () => log('close'),
    hold: (on) => log('hold', on),
    pin: async (on) => {
      log('pin', on)
      pinned = on
    },
    onChange: (f) => (listeners.add(f), () => listeners.delete(f)),
    onOpened: (f) => (opened.add(f), () => opened.delete(f)),
    onSection: (f) => (sections.add(f), () => sections.delete(f)),
    onBackdrop: () => () => {},
    onBlocks: (f) => (placed.add(f), () => placed.delete(f)),
    onClosed: (f) => (closed.add(f), () => closed.delete(f)),
    drawn: async () => void log('drawn'),
    dragPanel: async () => void log('dragPanel'),
    dropPanel: async (x, y) => {
      log('dropPanel', x, y)
      const { window: w, narrow: n } = blocks()
      const part = (v: number, long: number) => (long > 0 ? Math.min(1, Math.max(0, (v - 20) / long)) : 0)
      spot = pinned ? [part(x, w.w - 40 - n.w), part(y, w.h - 40 - n.h)] : null
      if (!pinned) {
        state.settings.edge = x + n.w / 2 < w.w / 2 ? 'left' : 'right'
        ball = Math.min(Math.max(y, 20), w.h - 20 - n.h) + n.h / 2
      }
      change()
      return blocks()
    },
    settlePanel: () => log('settlePanel'),
    float: (on) => log('float', on),
    onPillOut: (f) => (outs.add(f), () => outs.delete(f)),
    onPillDock: (f) => (docks.add(f), () => docks.delete(f)),
    onFileDrag: (f) => (drags.add(f), () => drags.delete(f)),
  }
}

/** 真的网页由后台放上去，预览里放一个样子差不多的 */
function fakeChat(): HTMLElement {
  const el = document.createElement('div')
  el.id = 'fake-chat'
  el.style.cssText = 'position:fixed;z-index:9;box-sizing:border-box;padding:18px;background:#fff;color:#222;font:14px sans-serif'
  el.innerHTML = '<textarea aria-label="假的对话" style="position:absolute;left:18px;right:18px;bottom:18px;height:70px;border:1px solid #ccc;border-radius:14px;padding:12px" placeholder="这里是网页自己的样子"></textarea><b>（示意）AI 网站的页面</b>'
  document.body.append(el)
  return el
}

/** 预览用的图标都是现画的，不是真实游戏的 */
function drawIcon(name: string, w: number, h = w): string {
  const c = document.createElement('canvas')
  c.width = w
  c.height = h
  const g = c.getContext('2d')!
  g.scale(w / 128, h / 128)
  const fill = (from: string, to: string) => {
    const l = g.createLinearGradient(0, 0, 0, 128)
    l.addColorStop(0, from)
    l.addColorStop(1, to)
    g.fillStyle = l
  }
  const shape = (...p: number[]) => {
    g.beginPath()
    for (let i = 0; i < p.length; i += 2) g.lineTo(p[i], p[i + 1])
    g.fill()
  }
  const disc = (x: number, y: number, r: number, colour: string) => {
    g.fillStyle = colour
    g.beginPath()
    g.arc(x, y, r, 0, 7)
    g.fill()
  }
  const tile = (from: string, to: string) => {
    fill(from, to)
    g.beginPath()
    g.roundRect(4, 4, 120, 120, 26)
    g.fill()
    g.clip()
  }
  if (name.startsWith('app:')) {
    // 随便一个颜色加首字，不画真实应用的标志
    const hue = [...name].reduce((n, c) => n + c.charCodeAt(0) * 47, 0) % 360
    tile(`hsl(${hue} 70% 62%)`, `hsl(${(hue + 30) % 360} 72% 42%)`)
    g.fillStyle = '#fff'
    g.font = '600 66px sans-serif'
    g.textAlign = 'center'
    g.textBaseline = 'middle'
    g.fillText([...name.slice(4)][0], 64, 68)
  } else if (name === '雪线') {
    tile('#1c2a5e', '#e88fb0')
    disc(92, 34, 11, '#fff3cf')
    fill('#6f86c9', '#2f3f7d')
    shape(-10, 128, 46, 44, 100, 128)
    fill('#4d63ab', '#202c60')
    shape(40, 128, 92, 62, 140, 128)
    g.fillStyle = '#f4f8ff'
    shape(46, 44, 31, 67, 41, 63, 48, 73, 56, 62, 63, 70)
    shape(92, 62, 79, 80, 89, 77, 95, 85, 105, 79)
  } else if (name === '深渊回响') {
    tile('#3a0d1f', '#0b0610')
    const glow = g.createRadialGradient(64, 70, 4, 64, 70, 60)
    glow.addColorStop(0, '#ff7a3c')
    glow.addColorStop(1, 'transparent')
    g.fillStyle = glow
    g.fillRect(0, 0, 128, 128)
    g.translate(64, 64)
    g.rotate(0.7)
    fill('#ffffff', '#b8c4d8')
    shape(0, -52, 8, -40, 8, 18, -8, 18, -8, -40)
    g.fillStyle = '#e9b94f'
    g.fillRect(-22, 18, 44, 8)
    g.fillStyle = '#6b3a1c'
    g.fillRect(-5, 26, 10, 20)
    disc(0, 49, 7, '#e9b94f')
  } else if (name === 'Arena Five') {
    fill('#f7d679', '#a8741f')
    shape(64, 4, 118, 24, 108, 88, 64, 124, 20, 88, 10, 24)
    fill('#1d4a78', '#0a1d38')
    shape(64, 15, 107, 31, 98, 82, 64, 111, 30, 82, 21, 31)
    fill('#fff0b8', '#d99b34')
    shape(...Array.from({ length: 10 }, (_, i) => [64 + Math.sin((i * Math.PI) / 5) * (i % 2 ? 12 : 30), 60 - Math.cos((i * Math.PI) / 5) * (i % 2 ? 12 : 30)]).flat())
  } else if (name === '方块岛') {
    fill('#8fdc5a', '#4fa62e')
    shape(64, 8, 118, 36, 64, 64, 10, 36)
    fill('#4a8fd0', '#2c5f96')
    shape(10, 36, 64, 64, 64, 122, 10, 94)
    fill('#86562c', '#4d2d15')
    shape(118, 36, 64, 64, 64, 122, 118, 94)
    g.fillStyle = '#a9e4ff'
    shape(10, 36, 64, 64, 118, 36, 118, 48, 100, 56, 92, 52, 78, 68, 64, 76, 50, 67, 38, 62, 28, 54, 10, 48)
  } else if (name === '山谷农场') {
    tile('#7cc9f5', '#ffe9a8')
    disc(98, 32, 14, '#ffd23f')
    g.fillStyle = '#5fb04a'
    g.fillRect(0, 88, 128, 40)
    g.fillStyle = '#8a5a30'
    for (const y of [98, 112]) g.fillRect(0, y, 128, 6)
    g.fillStyle = '#c9392f'
    shape(24, 92, 24, 58, 48, 38, 72, 58, 72, 92)
    g.fillStyle = '#fff'
    g.fillRect(40, 68, 16, 24)
    g.fillStyle = '#7a1f19'
    shape(18, 60, 48, 32, 78, 60, 72, 63, 48, 41, 24, 63)
  } else if (name === '老弹珠台') {
    g.fillStyle = '#c0c0c0'
    g.fillRect(8, 8, 112, 112)
    g.fillStyle = '#000080'
    g.fillRect(16, 16, 96, 96)
    disc(48, 44, 16, '#ff0000')
    disc(84, 60, 12, '#ffff00')
    disc(56, 86, 10, '#ffffff')
  } else {
    g.fillStyle = '#26324f'
    g.fillRect(0, 0, 128, 128)
    disc(64, 64, 34, '#f0a33c')
    disc(76, 56, 30, '#26324f')
  }
  return c.toDataURL()
}

/** 画一张假桌面：ink 是黑白水墨，bright 是大片白，color 是彩色 */
function paintWall(kind: string) {
  const c = document.createElement('canvas')
  c.id = 'wall'
  c.width = innerWidth
  c.height = innerHeight
  c.style.cssText = 'position:fixed;inset:0;z-index:-1'
  const g = c.getContext('2d')!
  // 说明文档里的图用这两种：一个颜色，只有很淡的明暗
  const calm = { dusk: ['#39434f', '#232a33'], mist: ['#eef1f3', '#cfd7dd'] }[kind]
  if (calm) {
    const shade = g.createLinearGradient(0, 0, c.width * 0.5, c.height)
    calm.forEach((colour, n) => shade.addColorStop(n, colour))
    g.fillStyle = shade
    g.fillRect(0, 0, c.width, c.height)
    document.body.append(c)
    return
  }
  g.fillStyle = kind === 'bright' ? '#f4f6fa' : kind === 'spring' ? '#cfe6ff' : kind === 'color' ? '#1b2f6b' : '#050505'
  g.fillRect(0, 0, c.width, c.height)
  g.filter = 'blur(14px)'
  const colours = { ink: ['#e8e8e8', '#8c8c8c', '#c4c4c4'], bright: ['#dfe6f2', '#ffffff', '#c9d6ea'], spring: ['#ffb3a0', '#fff3c4', '#8fe0c8'], color: ['#f0803c', '#e2508f', '#3cb4d8'] }[kind]!
  for (let i = 0; i < 6; i++) {
    g.strokeStyle = colours[i % 3]
    g.lineWidth = 40 + ((i * 37) % 60)
    g.beginPath()
    g.moveTo(-60, i * 170 - 60)
    g.bezierCurveTo(c.width * 0.4, i * 120 + 200, c.width * 0.5, i * 190 - 160, c.width + 80, i * 150 + 40)
    g.stroke()
  }
  document.body.append(c)
}
