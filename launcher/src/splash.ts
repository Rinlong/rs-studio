/**
 * PS5 Pro Ambient Boot Splash for R&S Studio by rinphetamin.
 * Smooth cosmic cobalt light-bar sweep + isometric RS logo (~1.5s).
 * Click or press any key to skip immediately.
 */

import { version as packageVersion } from '../package.json'

const SPLASH_VER = 'v' + packageVersion.replace(/\.0$/, '')

let cut: (() => void) | null = null
let played = false

export function playSignatureSplash(host: HTMLElement, logoUrl: string, backdropUrl?: string): void {
  if (played) return
  open(host, logoUrl, backdropUrl)
}

export function replaySignatureSplash(host: HTMLElement, logoUrl: string, backdropUrl?: string): void {
  cut?.()
  open(host, logoUrl, backdropUrl)
}

function open(host: HTMLElement, logoUrl: string, backdropUrl?: string): void {
  const root = document.documentElement
  if (root.dataset.gameRunning === 'true') return
  played = true

  const reduced = Boolean(window.matchMedia?.('(prefers-reduced-motion: reduce)').matches)
  const splash = document.createElement('div')
  splash.id = 'rs-splash'
  splash.className = 'teq-splash rs-splash'
  splash.dataset.mode = reduced ? 'still' : 'ps5pro'
  splash.setAttribute('role', 'presentation')

  const bg = backdropUrl
    ? `<div class="rs-splash-backdrop" style="background-image:url('${backdropUrl}')"></div>`
    : ''

  splash.innerHTML = `
    ${bg}
    <div class="rs-splash-vignette"></div>
    <div class="rs-splash-stage">
      <div class="rs-splash-orb" aria-hidden="true"></div>
      <div class="rs-splash-ring ring-outer" aria-hidden="true"></div>
      <div class="rs-splash-ring ring-inner" aria-hidden="true"></div>
      <div class="rs-splash-logo-wrap">
        <img class="rs-splash-logo" src="${logoUrl}" alt="R&amp;S Studio" draggable="false" />
        <div class="rs-splash-flare" aria-hidden="true"></div>
      </div>
      <div class="rs-splash-bar" aria-hidden="true"><span></span></div>
      <div class="rs-splash-caption" data-no-i18n>R&amp;S STUDIO · ${SPLASH_VER} LEGACY / GTX · BY RINPHETAMIN</div>
    </div>
    <div class="teq-splash-skip">Click anywhere to skip</div>`

  let timer = 0
  let leaving = false

  const onKey = (event: KeyboardEvent): void => {
    if (['Shift', 'Control', 'Alt', 'AltGraph', 'Meta'].includes(event.key)) return
    if (!event.ctrlKey && !event.altKey && !event.metaKey) event.preventDefault()
    event.stopImmediatePropagation()
    skip()
  }
  const onHidden = (): void => {
    if (document.hidden) remove()
  }
  const game = new MutationObserver(() => {
    if (root.dataset.gameRunning === 'true') remove()
  })

  function deafen(): void {
    window.removeEventListener('keydown', onKey, true)
    splash.removeEventListener('pointerdown', skip)
  }

  function remove(): void {
    window.clearTimeout(timer)
    leaving = true
    deafen()
    document.removeEventListener('visibilitychange', onHidden)
    game.disconnect()
    splash.remove()
    if (cut === remove) cut = null
  }

  function leave(look: 'is-skip' | 'is-leaving', after: number): void {
    if (leaving) return
    leaving = true
    deafen()
    window.clearTimeout(timer)
    splash.classList.add(look)
    timer = window.setTimeout(remove, after)
  }

  function skip(): void {
    leave('is-skip', 140)
  }

  window.addEventListener('keydown', onKey, true)
  splash.addEventListener('pointerdown', skip)
  document.addEventListener('visibilitychange', onHidden)
  game.observe(root, { attributes: true, attributeFilter: ['data-game-running'] })
  cut = remove
  host.appendChild(splash)

  timer = window.setTimeout(() => leave('is-leaving', 360), reduced ? 700 : 2450)
}
