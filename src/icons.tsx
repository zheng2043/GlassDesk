import type { SVGProps } from 'react'

const icon = (paths: string) =>
  function Icon(props: SVGProps<SVGSVGElement>) {
    return (
      <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden {...props}>
        <path d={paths} />
      </svg>
    )
  }

export const Book = icon('M12 6.5C10.3 5 7.8 4.5 4 4.5v13.5c3.8 0 6.3.5 8 2 1.7-1.5 4.2-2 8-2V4.5c-3.8 0-6.3.5-8 2Zm0 0V20')
export const Check = icon('M9.5 6H20M9.5 12H20M9.5 18H20M3.5 6l1.3 1.3L7 5M3.5 12l1.3 1.3L7 11M3.5 18l1.3 1.3L7 17')
export const Paper = icon('M13.5 3.5H7a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V9l-5.5-5.5ZM13.5 3.5V9H19M8.5 13h7M8.5 16.5h4.5')
export const Code = icon('M8.5 8 4.5 12l4 4M15.5 8l4 4-4 4M13.2 5.5l-2.4 13')
export const File = icon('M13.5 3.5H7a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V9l-5.5-5.5ZM13.5 3.5V9H19')
export const Gamepad = icon('M7.5 7h9a4.5 4.5 0 0 1 4.4 3.7l.8 4.6a2.5 2.5 0 0 1-4.3 2.1L15.5 15.5h-7l-1.9 1.9a2.5 2.5 0 0 1-4.3-2.1l.8-4.6A4.5 4.5 0 0 1 7.5 7ZM8.5 9.8v3.4M6.8 11.5h3.4M15 10.5h.01M17.2 12.5h.01')
export const Gear = icon('M4 7h9M17 7h3M4 12h3M11 12h9M4 17h7M15 17h5M15 5v4M9 10v4M13 15v4')
export const Pin = icon('M9 4h6l-.7 5.5 3.2 3.5H6.5l3.2-3.5L9 4ZM12 13v7')
export const Pencil = icon('M4.5 19.5l1-4L16 5a2 2 0 0 1 3 3L8.5 18.5l-4 1ZM14 7l3 3')
export const Note = icon('M5 4.5h14v10L14 20H5v-15.5ZM19 14.5h-5V20M8.5 9h7M8.5 12.5h4')
export const Back = icon('M14.5 6 8.5 12l6 6')
export const Folder = icon('M3.5 7a2 2 0 0 1 2-2h4l2 2.5h7a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2V7Z')
export const Plus = icon('M12 5v14M5 12h14')
export const Trash = icon('M5 7h14M10 7V4.5h4V7M7 7l.8 12.5h8.4L17 7')
/** 回收站：桶里往上的箭头是拿回来，和删除的那个分开 */
export const Bin = icon('M5 7h14M10 7V4.5h4V7M7 7l.8 12.5h8.4L17 7M12 16.5V11M9.9 13l2.1-2.1 2.1 2.1')
export const Chat = icon('M12 4c4.7 0 8.5 3.1 8.5 7s-3.8 7-8.5 7c-1 0-2-.1-2.9-.4L4.5 20l1.2-3.7C4.3 15 3.5 13.1 3.5 11c0-3.9 3.8-7 8.5-7ZM8.5 11h.01M12 11h.01M15.5 11h.01')
export const Reload = icon('M19 12a7 7 0 1 1-2.1-5M17.5 3.5V7.5h-4')
export const Collapse = icon('M5 12h13M13 7l5 5-5 5')
export const Chevron = icon('M7 10l5 5 5-5')
export const Tick = icon('M5 12.5l4.5 4.5L19 7.5')
export const Undo = icon('M8.5 4.5 4.5 8.5l4 4M4.5 8.5h9.5a5.5 5.5 0 0 1 0 11H9')
export const Bell = icon('M6.5 16.5h11c-1-1.2-1.5-2.7-1.5-4.5v-1.5a4 4 0 0 0-8 0V12c0 1.8-.5 3.3-1.5 4.5ZM10 19.5h4M12 6.5V4.5')
export const Calendar = icon('M5 6.5h14v13H5v-13ZM5 10.5h14M8.5 4v4M15.5 4v4')
export const Minus = icon('M5 12h14')
export const Upload = icon('M12 15.5V4.5M7.5 9 12 4.5 16.5 9M5 15v2.5a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V15')
export const Cup = icon('M4.5 8.5h12v5.5a5 5 0 0 1-5 5h-2a5 5 0 0 1-5-5V8.5ZM16.5 10h1.2a2.4 2.4 0 0 1 0 4.8h-1.3M8.3 3.5v2M12.7 3.5v2')
