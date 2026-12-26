import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { backend } from './backend'
import { Bubble } from './Bubble'
import { Panel } from './Panel'
import { Pill } from './Pill'
import './style.css'

if (!import.meta.env.DEV) window.addEventListener('contextmenu', (e) => e.preventDefault())
document.body.dataset.view = backend.view

createRoot(document.getElementById('root')!).render(
  <StrictMode>{{ pill: <Pill />, panel: <Panel />, bubble: <Bubble /> }[backend.view]}</StrictMode>,
)
