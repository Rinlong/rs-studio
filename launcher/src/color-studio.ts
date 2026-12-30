import { invoke } from '@tauri-apps/api/core'
import { open, save } from '@tauri-apps/plugin-dialog'

export interface ColorStudioProfile {
  enabled: boolean
  preset: string
  strength: number
  exposureEv: number
  contrast: number
  highlights: number
  shadows: number
  whites: number
  blacks: number
  temp: number
  tint: number
  vibrance: number
  saturation: number
  skinProtect: number
  lift: [number, number, number]
  gamma: [number, number, number]
  gain: [number, number, number]
  splitShadow: [number, number, number]
  splitShadowStrength: number
  splitHighlight: [number, number, number]
  splitHighlightStrength: number
  splitBalance: number
  pivot: number
  toe: number
  shoulder: number
  clarity: number
  halation: number
  vignette: number
  filmGrain: number
  wipe: number
}

interface SavedColorPreset {
  name: string
  profile: ColorStudioProfile
}

export const DEFAULT_COLOR_STUDIO: ColorStudioProfile = {
  enabled: false,
  preset: 'default',
  strength: 1.0,
  exposureEv: 0.0,
  contrast: 0.0,
  highlights: 0.0,
  shadows: 0.0,
  whites: 0.0,
  blacks: 0.0,
  temp: 0.0,
  tint: 0.0,
  vibrance: 0.0,
  saturation: 0.0,
  skinProtect: 0.65,
  lift: [0, 0, 0],
  gamma: [0, 0, 0],
  gain: [1, 1, 1],
  splitShadow: [0.5, 0.5, 0.5],
  splitShadowStrength: 0.0,
  splitHighlight: [0.5, 0.5, 0.5],
  splitHighlightStrength: 0.0,
  splitBalance: 0.0,
  pivot: 0.18,
  toe: 0.0,
  shoulder: 0.0,
  clarity: 0.0,
  halation: 0.0,
  vignette: 0.0,
  filmGrain: 0.0,
  wipe: 0.0,
}

const NCG_CLEAN_PROFILE: ColorStudioProfile = {
  enabled: true,
  preset: 'ncg_clean',
  strength: 1.0,
  exposureEv: 0.06,
  contrast: 0.08,
  highlights: -0.05,
  shadows: 0.06,
  whites: 0.05,
  blacks: -0.02,
  temp: -0.16,
  tint: -0.03,
  vibrance: 0.10,
  saturation: 0.04,
  skinProtect: 0.70,
  lift: [0, 0, 0],
  gamma: [0, 0, 0],
  gain: [1, 1, 1],
  splitShadow: [0.5, 0.5, 0.5],
  splitShadowStrength: 0.0,
  splitHighlight: [0.5, 0.5, 0.5],
  splitHighlightStrength: 0.0,
  splitBalance: 0.0,
  pivot: 0.18,
  toe: 0.0,
  shoulder: 0.0,
  clarity: 0.0,
  halation: 0.0,
  vignette: 0.0,
  filmGrain: 0.0,
  wipe: 0.0,
}

const CURATED: { id: string; name: string; desc: string; swatch: string }[] = [
  { id: 'default', name: 'Mặc định game', desc: 'Giữ nguyên màu gốc', swatch: 'linear-gradient(135deg, #27272a 0%, #52525b 50%, #a1a1aa 100%)' },
  { id: 'ncg_clean', name: 'NCG Trắng Sáng', desc: 'Khử ám vàng 0%, trắng trong tự nhiên kiểu VODKA', swatch: 'linear-gradient(135deg, #1b2838 0%, #7da4bd 50%, #f4f7fa 100%)' },
  { id: 'natural', name: 'Natural', desc: 'Trong trẻo, cân bằng trắng', swatch: 'linear-gradient(135deg, #263849 0%, #5c8a7a 52%, #e6dfc8 100%)' },
  { id: 'photoreal_vip', name: 'Photoreal', desc: 'Điện ảnh, giữ màu da', swatch: 'linear-gradient(135deg, #161922 0%, #6b7280 48%, #f5cfa0 100%)' },
  { id: 'vice_sunset', name: 'Vice Sunset', desc: 'Hồng ấm & xanh hoàng hôn', swatch: 'linear-gradient(135deg, #262030 0%, #d9667a 52%, #e5b869 100%)' },
  { id: 'nve_crystal', name: 'NVE Crystal', desc: 'Mát lạnh, đen sâu', swatch: 'linear-gradient(135deg, #12202b 0%, #4d7894 52%, #cfe0ea 100%)' },
  { id: 'quantv_vivid', name: 'QuantV Vivid', desc: 'Rực rỡ, tương phản nét', swatch: 'linear-gradient(135deg, #18181b 0%, #b8843f 48%, #d4a373 100%)' },
  { id: 'cinema_kodak', name: 'Kodak 2383', desc: 'Phim 35mm teal & orange', swatch: 'linear-gradient(135deg, #0f2930 0%, #2a6f75 45%, #e5984b 100%)' },
  { id: 'cyber_night', name: 'Night Cinema', desc: 'Phố đêm tương phản sâu', swatch: 'linear-gradient(135deg, #0c0c10 0%, #3a4659 50%, #8ea4b8 100%)' },
  { id: 'golden_hour', name: 'Golden Hour', desc: 'Nắng chiều vàng dịu', swatch: 'linear-gradient(135deg, #2b1d14 0%, #c97b32 50%, #fde68a 100%)' },
  { id: 'noir_grit', name: 'Noir Grit', desc: 'Tương phản cao, ít màu', swatch: 'linear-gradient(135deg, #09090b 0%, #3f3f46 50%, #d4d4d8 100%)' },
]

function esc(s: string): string {
  return s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;')
}

function rgbToHex([r, g, b]: [number, number, number]): string {
  const c = (v: number) => Math.max(0, Math.min(255, Math.round(v * 255))).toString(16).padStart(2, '0')
  return `#${c(r)}${c(g)}${c(b)}`
}

function hexToRgb(hex: string): [number, number, number] {
  const h = hex.replace('#', '')
  if (h.length !== 6) return [0.5, 0.5, 0.5]
  return [parseInt(h.slice(0, 2), 16) / 255, parseInt(h.slice(2, 4), 16) / 255, parseInt(h.slice(4, 6), 16) / 255]
}

function wheelVectorToDot(rgb: [number, number, number], base: number, span: number): { x: number; y: number } {
  const dr = rgb[0] - base
  const dg = rgb[1] - base
  const db = rgb[2] - base
  const cx = (dr - 0.5 * dg - 0.5 * db) / Math.max(span, 1e-4)
  const cy = (0.866 * (dg - db)) / Math.max(span, 1e-4)
  const mag = Math.hypot(cx, cy)
  const clamped = mag > 1 ? 1 / mag : 1
  return { x: 50 + cx * clamped * 44, y: 50 - cy * clamped * 44 }
}

function dotToWheelRgb(nx: number, ny: number, base: number, span: number): [number, number, number] {
  const mag = Math.hypot(nx, ny)
  const k = mag > 1 ? 1 / mag : 1
  const x = nx * k
  const y = -ny * k
  const r = base + x * span
  const g = base + (-0.5 * x + 0.866 * y) * span
  const b = base + (-0.5 * x - 0.866 * y) * span
  return [Number(r.toFixed(3)), Number(g.toFixed(3)), Number(b.toFixed(3))]
}

function buildCurvePath(p: ColorStudioProfile): string {
  const pts: string[] = []
  const cPow = Math.max(1 + p.contrast * 0.55, 0.35)
  for (let i = 0; i <= 32; i++) {
    const x = i / 32
    let y = p.pivot * Math.pow(Math.max(x, 1e-5) / p.pivot, cPow)
    if (p.toe > 0.001 && y < p.pivot) {
      y = p.pivot * Math.pow(Math.max(y / p.pivot, 0), 1 + p.toe * 0.45)
    }
    if (p.shoulder > 0.001 && y > 0.65) {
      const sp = Math.max(0.38 - p.shoulder * 0.24, 0.12)
      y = 0.65 + 0.35 * (1 - Math.exp(-(y - 0.65) / sp))
    }
    y = Math.max(0, Math.min(1, y))
    pts.push(`${i === 0 ? 'M' : 'L'} ${(x * 200).toFixed(1)} ${(110 - y * 100).toFixed(1)}`)
  }
  return pts.join(' ')
}

export interface ColorStudioHost {
  dataDir: () => string
  activePreset: () => string
  onPresetSelected: (preset: string) => void
  onNotice: (msg: string, isError?: boolean) => void
  onRedraw: () => void
}

export function createColorStudio(host: ColorStudioHost) {
  let profile: ColorStudioProfile = structuredClone(DEFAULT_COLOR_STUDIO)
  let customPresets: SavedColorPreset[] = []
  let loadedFor = ''
  let saveTimer: number | null = null

  async function ensureLoaded(): Promise<void> {
    const dir = host.dataDir()
    if (!dir || loadedFor === dir) return
    loadedFor = dir
    try {
      const [p, list] = await Promise.all([
        invoke<ColorStudioProfile>('load_color_studio', { dataDir: dir }),
        invoke<SavedColorPreset[]>('list_color_presets', { dataDir: dir }),
      ])
      profile = { ...structuredClone(DEFAULT_COLOR_STUDIO), ...p }
      customPresets = list
      host.onRedraw()
    } catch {
      // Keep neutral defaults if not saved yet.
    }
  }

  function scheduleSave(): void {
    const dir = host.dataDir()
    if (!dir) return
    if (saveTimer !== null) window.clearTimeout(saveTimer)
    saveTimer = window.setTimeout(() => {
      saveTimer = null
      void invoke<ColorStudioProfile>('save_color_studio', { dataDir: dir, profile }).catch(e =>
        host.onNotice(String(e), true),
      )
    }, 90)
  }

  function sliderRow(key: keyof ColorStudioProfile, label: string, min: number, max: number, step: number, fmt: (v: number) => string, defVal: number): string {
    const v = Number(profile[key])
    return `
      <div class="cs-slider-row">
        <div class="cs-slider-head">
          <span class="cs-slider-label">${esc(label)}</span>
          <span class="cs-slider-val" id="cs-val-${String(key)}">${esc(fmt(v))}</span>
        </div>
        <input type="range" class="cs-range" data-cs-slider="${String(key)}" data-cs-default="${defVal}"
          min="${min}" max="${max}" step="${step}" value="${v}" title="Nhấp đúp để đặt lại">
      </div>`
  }

  function wheelCard(which: 'lift' | 'gamma' | 'gain', title: string, base: number, span: number): string {
    const rgb = profile[which]
    const dot = wheelVectorToDot(rgb, base, span)
    return `
      <div class="cs-wheel-card">
        <div class="cs-wheel-head">
          <span>${esc(title)}</span>
          <button type="button" class="btn sm ghost" data-cs-wheel-reset="${which}">Đặt lại</button>
        </div>
        <div class="cs-wheel" data-cs-wheel="${which}" data-cs-base="${base}" data-cs-span="${span}">
          <span class="cs-wheel-dot" style="left:${dot.x.toFixed(1)}%;top:${dot.y.toFixed(1)}%"></span>
        </div>
        <div class="cs-wheel-readout" id="cs-wheel-val-${which}">
          R ${rgb[0].toFixed(2)} · G ${rgb[1].toFixed(2)} · B ${rgb[2].toFixed(2)}
        </div>
      </div>`
  }

  function render(): string {
    void ensureLoaded()
    const curPreset = host.activePreset() || 'default'
    const pct = (v: number) => `${Math.round(v * 100)}%`
    const sgnPct = (v: number) => `${v >= 0 ? '+' : ''}${Math.round(v * 100)}%`
    const ev = (v: number) => `${v >= 0 ? '+' : ''}${v.toFixed(2)} EV`

    return `
      <div class="cs-root" id="rs-color-studio">
        <div class="cs-master">
          <div class="cs-master-left">
            <div>
              <h3 class="cs-title">R&amp;S Color Studio · Chỉnh màu điện ảnh trực tiếp</h3>
              <p class="cs-sub">Pipeline tuyến tính trước RenoDX HDR — không ám màu HUD, minimap, F9/F10. Tự động áp dụng ngay trong game.</p>
            </div>
            <button type="button" class="cs-toggle${profile.enabled ? ' is-on' : ''}" data-cs-toggle>
              ${profile.enabled ? 'Đang BẬT Color Studio' : 'Đang TẮT Color Studio'}
            </button>
          </div>
          <div class="cs-master-actions">
            <button type="button" class="btn sm" data-cs-action="import">Nhập JSON</button>
            <button type="button" class="btn sm" data-cs-action="export">Xuất JSON</button>
            <button type="button" class="btn sm ghost" data-cs-action="reset">Đặt lại tất cả</button>
          </div>
        </div>

        <div class="cs-section">
          <div class="cs-bar-row">
            ${sliderRow('strength', 'Cường độ tổng (Master Strength)', 0, 1.5, 0.01, pct, 1.0)}
            ${sliderRow('wipe', 'So sánh Trước / Sau (Split Wipe)', 0, 1.0, 0.01, v => (v <= 0.001 ? 'Tắt' : pct(v)), 0.0)}
          </div>
        </div>

        <div class="cs-section">
          <div class="cs-section-head">
            <h4 class="cs-section-title">11 Bộ màu gốc (Shader tích hợp 0 tụt FPS)</h4>
            <div class="cs-save-row">
              <input type="text" class="cs-save-input" id="cs-preset-name" placeholder="Tên preset mới…" maxlength="48">
              <button type="button" class="btn sm primary" data-cs-action="save-preset">Lưu Preset</button>
            </div>
          </div>
          <div class="cs-presets-grid">
            ${CURATED.map(
              c => {
                const ncgActive = profile.enabled && profile.preset === 'ncg_clean'
                const isActive = c.id === 'ncg_clean' ? ncgActive : (!ncgActive && curPreset === c.id)
                return `
                <button type="button" class="cs-preset-card${isActive ? ' is-active' : ''}" data-color-preset="${c.id}" aria-pressed="${isActive}">
                  <span class="cs-preset-swatch" style="background:${c.swatch}"></span>
                  <span class="cs-preset-meta">
                    <span class="cs-preset-name">${esc(c.name)}</span>
                    <span class="cs-preset-desc">${esc(c.desc)}</span>
                  </span>
                </button>`
              },
            ).join('')}
          </div>
          ${
            customPresets.length
              ? `<div class="cs-custom-list">${customPresets
                  .map(
                    p => `<span class="cs-custom-chip">
                      <button type="button" data-cs-load-preset="${esc(p.name)}">${esc(p.name)}</button>
                      <button type="button" class="cs-del" data-cs-del-preset="${esc(p.name)}" title="Xóa preset">×</button>
                    </span>`,
                  )
                  .join('')}</div>`
              : ''
          }
        </div>

        <div class="cs-section">
          <div class="cs-section-head"><h4 class="cs-section-title">Lightroom Basic · Phơi sáng &amp; Màu sắc</h4></div>
          <div class="cs-sliders-grid">
            ${sliderRow('exposureEv', 'Phơi sáng (Exposure)', -2, 2, 0.02, ev, 0)}
            ${sliderRow('contrast', 'Tương phản (Contrast)', -1, 1, 0.01, sgnPct, 0)}
            ${sliderRow('highlights', 'Vùng sáng (Highlights)', -1, 1, 0.01, sgnPct, 0)}
            ${sliderRow('shadows', 'Vùng tối (Shadows)', -1, 1, 0.01, sgnPct, 0)}
            ${sliderRow('whites', 'Điểm trắng (Whites)', -1, 1, 0.01, sgnPct, 0)}
            ${sliderRow('blacks', 'Điểm đen (Blacks)', -1, 1, 0.01, sgnPct, 0)}
            ${sliderRow('temp', 'Nhiệt độ màu (Temp)', -1, 1, 0.01, sgnPct, 0)}
            ${sliderRow('tint', 'Sắc thái xanh/tím (Tint)', -1, 1, 0.01, sgnPct, 0)}
            ${sliderRow('vibrance', 'Độ tươi màu (Vibrance)', -1, 1, 0.01, sgnPct, 0)}
            ${sliderRow('saturation', 'Bão hòa (Saturation)', -1, 1, 0.01, sgnPct, 0)}
            ${sliderRow('skinProtect', 'Bảo vệ màu da (Skin Protect)', 0, 1, 0.01, pct, 0.65)}
          </div>
        </div>

        <div class="cs-section">
          <div class="cs-section-head"><h4 class="cs-section-title">DaVinci 3-Way Color Wheels · Lift / Gamma / Gain</h4></div>
          <div class="cs-wheels-grid">
            ${wheelCard('lift', 'Lift (Vùng tối)', 0, 0.25)}
            ${wheelCard('gamma', 'Gamma (Trung tính)', 0, 0.5)}
            ${wheelCard('gain', 'Gain (Vùng sáng)', 1.0, 0.5)}
          </div>
        </div>

        <div class="cs-section">
          <div class="cs-section-head"><h4 class="cs-section-title">Split Toning &amp; Đường cong Filmic</h4></div>
          <div class="cs-split-grid">
            <div>
              <div class="cs-slider-head" style="margin-bottom:6px">
                <span class="cs-slider-label">Ám vùng tối</span>
                <input type="color" class="cs-color-input" data-cs-color="splitShadow" value="${rgbToHex(profile.splitShadow)}">
              </div>
              ${sliderRow('splitShadowStrength', 'Cường độ vùng tối', 0, 1, 0.01, pct, 0)}
              <div class="cs-slider-head" style="margin:10px 0 6px">
                <span class="cs-slider-label">Ám vùng sáng</span>
                <input type="color" class="cs-color-input" data-cs-color="splitHighlight" value="${rgbToHex(profile.splitHighlight)}">
              </div>
              ${sliderRow('splitHighlightStrength', 'Cường độ vùng sáng', 0, 1, 0.01, pct, 0)}
              <div style="margin-top:8px">${sliderRow('splitBalance', 'Cân bằng (Balance)', -1, 1, 0.01, sgnPct, 0)}</div>
            </div>
            <div>
              ${sliderRow('pivot', 'Điểm xoay (Pivot)', 0.05, 0.5, 0.01, v => v.toFixed(2), 0.18)}
              <div style="margin-top:8px">${sliderRow('toe', 'Nén vùng tối (Toe)', 0, 1, 0.01, pct, 0)}</div>
              <div style="margin-top:8px">${sliderRow('shoulder', 'Cuộn vùng sáng (Shoulder)', 0, 1, 0.01, pct, 0)}</div>
            </div>
            <div class="cs-curve-box">
              <svg viewBox="0 0 200 120" width="100%" height="120" aria-label="Biểu đồ đường cong Filmic">
                <line x1="0" y1="110" x2="200" y2="10" stroke="#2c2c31" stroke-width="1" stroke-dasharray="3 3"/>
                <path id="cs-curve-path" d="${buildCurvePath(profile)}" fill="none" stroke="#f4f4f2" stroke-width="1.8"/>
              </svg>
            </div>
          </div>
        </div>

        <div class="cs-section">
          <div class="cs-section-head"><h4 class="cs-section-title">Quang học điện ảnh (Cinema Optics)</h4></div>
          <div class="cs-optics-grid">
            ${sliderRow('clarity', 'Clarity (Độ khối)', -1, 1, 0.01, sgnPct, 0)}
            ${sliderRow('halation', 'Halation (Quầng đỏ phim)', 0, 1, 0.01, pct, 0)}
            ${sliderRow('filmGrain', 'Film Grain (Hạt phim)', 0, 1, 0.01, pct, 0)}
            ${sliderRow('vignette', 'Vignette (Tối góc)', 0, 1, 0.01, pct, 0)}
          </div>
        </div>
      </div>`
  }

  function updateReadout(key: keyof ColorStudioProfile, v: number): void {
    const out = document.getElementById(`cs-val-${String(key)}`)
    if (out) {
      if (key === 'exposureEv') out.textContent = `${v >= 0 ? '+' : ''}${v.toFixed(2)} EV`
      else if (key === 'pivot') out.textContent = v.toFixed(2)
      else if (key === 'wipe' && v <= 0.001) out.textContent = 'Tắt'
      else if (['strength', 'wipe', 'skinProtect', 'splitShadowStrength', 'splitHighlightStrength', 'toe', 'shoulder', 'halation', 'vignette', 'filmGrain'].includes(String(key))) {
        out.textContent = `${Math.round(v * 100)}%`
      } else {
        out.textContent = `${v >= 0 ? '+' : ''}${Math.round(v * 100)}%`
      }
    }
    if (key === 'contrast' || key === 'pivot' || key === 'toe' || key === 'shoulder') {
      document.getElementById('cs-curve-path')?.setAttribute('d', buildCurvePath(profile))
    }
  }

  function wire(root: HTMLElement): void {
    let dragWheel: HTMLElement | null = null

    const applyWheelPointer = (wheel: HTMLElement, clientX: number, clientY: number) => {
      const rect = wheel.getBoundingClientRect()
      const nx = ((clientX - rect.left) / Math.max(rect.width, 1) - 0.5) * 2
      const ny = ((clientY - rect.top) / Math.max(rect.height, 1) - 0.5) * 2
      const which = wheel.dataset.csWheel as 'lift' | 'gamma' | 'gain'
      const base = Number(wheel.dataset.csBase)
      const span = Number(wheel.dataset.csSpan)
      const rgb = dotToWheelRgb(nx, ny, base, span)
      profile[which] = rgb
      profile.enabled = true
      const dot = wheelVectorToDot(rgb, base, span)
      const dotEl = wheel.querySelector<HTMLElement>('.cs-wheel-dot')
      if (dotEl) {
        dotEl.style.left = `${dot.x.toFixed(1)}%`
        dotEl.style.top = `${dot.y.toFixed(1)}%`
      }
      const ro = document.getElementById(`cs-wheel-val-${which}`)
      if (ro) ro.textContent = `R ${rgb[0].toFixed(2)} · G ${rgb[1].toFixed(2)} · B ${rgb[2].toFixed(2)}`
      scheduleSave()
    }

    root.addEventListener('pointerdown', ev => {
      const wheel = (ev.target as Element).closest<HTMLElement>('[data-cs-wheel]')
      if (!wheel) return
      dragWheel = wheel
      wheel.setPointerCapture(ev.pointerId)
      applyWheelPointer(wheel, ev.clientX, ev.clientY)
    })
    root.addEventListener('pointermove', ev => {
      if (dragWheel) applyWheelPointer(dragWheel, ev.clientX, ev.clientY)
    })
    root.addEventListener('pointerup', () => { dragWheel = null })

    root.addEventListener('input', ev => {
      const t = ev.target as HTMLInputElement
      if (t.matches('[data-cs-slider]')) {
        const key = t.dataset.csSlider as keyof ColorStudioProfile
        const val = Number(t.value)
        ;(profile as unknown as Record<string, unknown>)[key] = val
        if (key !== 'wipe' && !profile.enabled) profile.enabled = true
        updateReadout(key, val)
        scheduleSave()
      } else if (t.matches('[data-cs-color]')) {
        const key = t.dataset.csColor as 'splitShadow' | 'splitHighlight'
        profile[key] = hexToRgb(t.value)
        profile.enabled = true
        scheduleSave()
      }
    })

    root.addEventListener('dblclick', ev => {
      const t = ev.target as HTMLInputElement
      if (!t.matches('[data-cs-slider]')) return
      const key = t.dataset.csSlider as keyof ColorStudioProfile
      const defVal = Number(t.dataset.csDefault ?? 0)
      t.value = String(defVal)
      ;(profile as unknown as Record<string, unknown>)[key] = defVal
      updateReadout(key, defVal)
      scheduleSave()
    })

    root.addEventListener('click', async ev => {
      const el = ev.target as Element
      const toggle = el.closest('[data-cs-toggle]')
      if (toggle) {
        profile.enabled = !profile.enabled
        scheduleSave()
        host.onRedraw()
        return
      }
      const wReset = el.closest<HTMLElement>('[data-cs-wheel-reset]')
      if (wReset) {
        const which = wReset.dataset.csWheelReset as 'lift' | 'gamma' | 'gain'
        profile[which] = which === 'gain' ? [1, 1, 1] : [0, 0, 0]
        scheduleSave()
        host.onRedraw()
        return
      }
      const loadP = el.closest<HTMLElement>('[data-cs-load-preset]')
      if (loadP) {
        const found = customPresets.find(p => p.name === loadP.dataset.csLoadPreset)
        if (found) {
          profile = structuredClone(found.profile)
          profile.enabled = true
          scheduleSave()
          host.onRedraw()
        }
        return
      }
      const delP = el.closest<HTMLElement>('[data-cs-del-preset]')
      if (delP) {
        const dir = host.dataDir()
        const name = delP.dataset.csDelPreset ?? ''
        if (!dir || !name) return
        try {
          customPresets = await invoke<SavedColorPreset[]>('delete_color_preset', { dataDir: dir, name })
          host.onRedraw()
        } catch (e) {
          host.onNotice(String(e), true)
        }
        return
      }
      const act = el.closest<HTMLElement>('[data-cs-action]')?.dataset.csAction
      if (!act) return
      const dir = host.dataDir()
      if (act === 'reset') {
        profile = structuredClone(DEFAULT_COLOR_STUDIO)
        host.onPresetSelected('default')
        scheduleSave()
        host.onRedraw()
      } else if (act === 'save-preset') {
        const input = document.getElementById('cs-preset-name') as HTMLInputElement | null
        const name = input?.value.trim() ?? ''
        if (!name || !dir) {
          host.onNotice('Vui lòng nhập tên preset trước khi lưu.', true)
          return
        }
        try {
          customPresets = await invoke<SavedColorPreset[]>('save_color_preset', { dataDir: dir, name, profile })
          if (input) input.value = ''
          host.onNotice(`Đã lưu preset "${name}".`)
          host.onRedraw()
        } catch (e) {
          host.onNotice(String(e), true)
        }
      } else if (act === 'export') {
        const dest = await save({ filters: [{ name: 'Color Studio JSON', extensions: ['json'] }], defaultPath: 'rs-color-preset.json' })
        if (!dest) return
        try {
          await invoke('export_color_preset', { path: dest, profile })
          host.onNotice('Đã xuất preset Color Studio.')
        } catch (e) {
          host.onNotice(String(e), true)
        }
      } else if (act === 'import') {
        const src = await open({ filters: [{ name: 'Color Studio JSON', extensions: ['json'] }], multiple: false })
        if (!src || typeof src !== 'string') return
        try {
          profile = { ...structuredClone(DEFAULT_COLOR_STUDIO), ...(await invoke<ColorStudioProfile>('import_color_preset', { path: src })) }
          profile.enabled = true
          scheduleSave()
          host.onNotice('Đã nhập preset Color Studio.')
          host.onRedraw()
        } catch (e) {
          host.onNotice(String(e), true)
        }
      }
    })
  }

  function applyQuickPreset(presetId: string): void {
    if (presetId === 'ncg_clean') {
      profile = structuredClone(NCG_CLEAN_PROFILE)
    } else if (presetId === 'default') {
      profile.enabled = false
      profile.preset = 'default'
    } else {
      profile.preset = presetId
    }
    scheduleSave()
    host.onRedraw()
  }

  return {
    render,
    wire,
    applyQuickPreset,
    isNcgCleanActive: () => profile.enabled && profile.preset === 'ncg_clean',
    resetCache: () => { loadedFor = '' },
  }
}
