import { backend, type AppState } from '../backend'
import { Folder } from '../icons'
import { activeSem } from '../school'

export type FolderSetting = 'study_root' | 'games_root' | 'workspace_root' | 'life_root'
const FOLDERS: Record<FolderSetting, string> = { study_root: '学习文件夹', games_root: '游戏文件夹', workspace_root: '工作台文件夹', life_root: '生活文件夹' }

export function FolderButton({ state, setting }: { state: AppState; setting: FolderSetting }) {
  const what = FOLDERS[setting]
  const path = setting === 'study_root' ? (activeSem(state) ?? state.sem)?.folder : state.settings[setting]
  const pick = async () => {
    const chosen = await backend.pickFolder(`选择${what}`)
    if (chosen) await (setting === 'study_root' ? backend.setStudyRoot(chosen) : backend.set(setting, chosen))
  }
  return (
    <button className="folder" onClick={pick} title={path ?? undefined}>
      <Folder width={18} height={18} />
      <span>{path || `选择${what}`}</span>
    </button>
  )
}
