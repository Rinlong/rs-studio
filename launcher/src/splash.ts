/**
 * Concept A: Full-Screen Cinema Stamp (3D Lock-In) Boot Intro
 * Ported directly from rs-studio-aaa-redesign.html.
 * Click or press any key to skip immediately.
 */

import { version as packageVersion } from '../package.json'
import { translateDom } from './i18n'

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
  const intro = document.createElement('div')
  intro.id = 'rs-splash'
  intro.className = 'rs-intro'
  intro.dataset.mode = reduced ? 'still' : 'cinema-stamp'
  intro.setAttribute('role', 'presentation')

  const bgStyle = backdropUrl ? ` style="background-image:url('${backdropUrl}')"` : ''

  intro.innerHTML = `
    <div class="rs-intro-bg"${bgStyle} aria-hidden="true"></div>
    <div class="rs-intro-vig" aria-hidden="true"></div>
    <div class="rs-intro-ray" aria-hidden="true"></div>
    <div class="rs-intro-flash" aria-hidden="true"></div>
    <div class="rs-intro-sweep" aria-hidden="true"></div>
    <div class="rs-intro-br" aria-hidden="true"><i class="tl"></i><i class="tr"></i><i class="bl"></i><i class="br"></i></div>
    <div class="rs-intro-stage">
      <div class="rs-intro-box">
        <img class="rs-intro-logo" src="${logoUrl}" alt="R&amp;S Studio" draggable="false" />
      </div>
      <div class="rs-intro-line" aria-hidden="true"></div>
      <div class="rs-intro-cap" data-no-i18n>R&amp;S STUDIO · ${SPLASH_VER} · BY RINPHETAMIN</div>
      <div class="rs-intro-prog" aria-hidden="true"><span></span></div>
    </div>
    <div class="rs-intro-skip">Click anywhere or press any key to skip</div>`

  translateDom(intro)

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
    intro.removeEventListener('pointerdown', skip)
  }

  function remove(): void {
    window.clearTimeout(timer)
    leaving = true
    deafen()
    document.removeEventListener('visibilitychange', onHidden)
    game.disconnect()
    intro.remove()
    if (cut === remove) cut = null
  }

  function leave(look: 'is-skip' | 'is-leaving', after: number): void {
    if (leaving) return
    leaving = true
    deafen()
    window.clearTimeout(timer)
    intro.classList.add(look)
    timer = window.setTimeout(remove, after)
  }

  function skip(): void {
    leave('is-skip', 140)
  }

  window.addEventListener('keydown', onKey, true)
  intro.addEventListener('pointerdown', skip)
  document.addEventListener('visibilitychange', onHidden)
  game.observe(root, { attributes: true, attributeFilter: ['data-game-running'] })
  cut = remove
  host.appendChild(intro)

  timer = window.setTimeout(() => leave('is-leaving', 400), reduced ? 700 : 2550)
}
