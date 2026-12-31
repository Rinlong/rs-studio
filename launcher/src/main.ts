import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { open, save } from '@tauri-apps/plugin-dialog'
import rsLogoUrl from './assets/rs-logo.png'
import rsMarkUrl from './assets/rs-mark.png'
import heroBannerUrl from './assets/hero-banner.jpg'
import vietQrRinUrl from './assets/vietqr-rin.jpg'
import { version as packageVersion } from '../package.json'
import { LAUNCHER_LANGUAGES, getLanguagePreference, readLanguagePreference, setLanguage, translateDom, watchDom } from './i18n'
import { playSignatureSplash } from './splash'
import { createSettingsSearch, SETTING_ROWS } from './settings-search'
import { createColorStudio } from './color-studio'
import './color-studio.css'
import {
  advancedEngineFields,
  advancedGroup,
  advancedGroups,
  advancedOverrideFields,
  autoCenterOptions,
  cameraFields,
  friendlyDescriptions,
  frameGenFields,
  aspectRatios,
  gameTabLaunchFields,
  dualsenseFields,
  gameTabPathKeys,
  graphicsTabFields,
  hdrColorFields,
  icons,
  interfaceOverlayFields,
  isBinarySwitchDef,
  keybindGroups,
  launchFields,
  nativeNotes,
  neuralRenderingFields,
  pathFields,
  postfxFields,
  rayTracingCoreFields,
  rayTracingFallbackFields,
  rayTracingHwFields,
  rayTracingTabFields,
  soundTabFields,
  worldFields,
  promptStyleOptions,
  resolutionAspect,
  resolutionForAspect,
  runtimeHighlights,
  segmentedTitleControls,
  settingsTabs,
  sprintModeOptions,
  upscalingCoreFields,
  upscalingTabFields,
  type LaunchFieldMeta,
  type LaunchOptions,
  type SegmentedOption,
} from './controls'
import {
  applyThemeToDocument,
  buildThemeForPreset,
  contrastInkForHex,
  CORE_TOKEN_KEYS,
  detectActivePreset,
  formatCssTokensSnippet,
  getPreset,
  hasCustomTokenOverrides,
  isValidHex,
  normalizeHex,
  PALETTE_PRESETS,
  resolveEffectiveTokens,
  THEME_TOKENS,
} from './palette'
import type {
  AudioOutput,
  AutoCenterMode,
  Bindings,
  BindingsPayload,
  Bootstrap as BaseBootstrap,
  Config as BaseConfig,
  Definition,
  DiscordRpcConfig,
  DiscordRpcStatus,
  Hardware,
  HardwareProfileReply as BaseHardwareProfileReply,
  InstallPackageReport,
  LiveTelemetry,
  LogFilter,
  LogLine,
  LogReportPreview,
  MenyooStatus,
  MfgStatus,
  ModCoreRepairReport,
  ModList,
  GameFolderConflictInfo,
  AutoFixConflictReport,
  ModPackagePreview,
  ModRow,
  ProxyActionReport,
  NativeProgress,
  NativeState,
  OptiScalerStatus,
  OptimizeHeavyRtReply as BaseOptimizeHeavyRtReply,
  Package,
  PathCheckState,
  Paths,
  PlaySessionEnded,
  PresetId,
  ProcessKind,
  ProcessStatus,
  PromptStyle,
  RuntimeProgress,
  SaveSource,
  SendLogReportResult,
  SettingWarning,
  SetupCheck,
  SettingsTab,
  ShaderStats,
  SprintMode,
  StoredLogLine,
  Tab,
  UpdateInfo,
  UpdateProgress,
  Values,
  VietHoaStatus,
  VietHoaSyncResult,
  VodkaImportOptions,
  VodkaImportReport as BaseImportReport,
  VodkaProfilePreview,
  SupportBundle,
} from './types'
import './theme.css'
import './style.css'
import './shell.css'
import './rinphetamin-ui.css'
import './marketplace/marketplace.css'
import { createMarketPage } from './marketplace/marketplace'
import './trophies/trophies.css'
import { createTrophiesPage } from './trophies/trophies'
import './debug-tab.css'
import { createDebugTab } from './debug-tab'
import { askBeforeReset } from './reset-dialog'

type Config = Omit<BaseConfig, 'launch'> & { launch: LaunchOptions }
type Bootstrap = Omit<BaseBootstrap, 'config' | 'defaultLaunch'> & { config: Config; defaultLaunch: LaunchOptions }
type VodkaImportReport = Omit<BaseImportReport, 'config'> & { config: Config }
type HardwareProfileReply = Omit<BaseHardwareProfileReply, 'config'> & { config: Config }
type OptimizeHeavyRtReply = Omit<BaseOptimizeHeavyRtReply, 'config'> & { config: Config }

const TABS: { id: Tab; label: string; icon: string }[] = [
  { id: 'Play', label: 'Play', icon: icons.play },
  { id: 'Setup', label: 'PC Setup', icon: icons.setup },
  { id: 'Settings', label: 'Settings', icon: icons.settings },
  { id: 'Runtimes', label: 'Runtimes', icon: icons.runtimes },
  { id: 'Mods', label: 'Mods', icon: icons.mods },
  { id: 'Marketplace', label: 'Marketplace', icon: icons.market },
  { id: 'Trophies', label: 'Trophies', icon: icons.trophies },
  { id: 'Console', label: 'Console', icon: icons.console },
]

const TITLE_CASE: Values = {
  default: 'Auto',
  borderless: 'Borderless',
  windowed: 'Windowed',
  dlss: 'DLSS',
  fsr: 'FSR',
  xess: 'XeSS',
  rcas: 'RCAS',
  cas: 'CAS',
  off: 'Off',
  on: 'On',
  boost: 'Boost',
  hardware: 'Hardware',
  native: 'Native / DLAA (Experimental)',
  quality: 'Quality',
  balanced: 'Balanced',
  performance: 'Perf',
  'ultra quality': 'Ultra Quality (Experimental)',
  'ultra performance': 'Ultra Perf',
  '2x': '2×',
  '3x': '3×',
  '4x': '4×',
  low: 'Low',
  medium: 'Medium',
  high: 'High',
  ultra: 'Ultra',
  full: 'Full',
}

const MAX_LOG_LINES = 8000
const app = document.querySelector<HTMLDivElement>('#app')!

const VN_STAR_SVG = '<svg width="18" height="18" viewBox="0 0 24 24" fill="#ffdd00" aria-hidden="true"><path d="M12 2.4l2.9 6.2 6.8.7-5 4.6 1.4 6.7L12 17.2 5.9 20.6l1.4-6.7-5-4.6 6.8-.7L12 2.4z"/></svg>'
const VN_STAR_SM_SVG = '<svg width="10" height="10" viewBox="0 0 24 24" fill="#ffdd00" aria-hidden="true"><path d="M12 2.4l2.9 6.2 6.8.7-5 4.6 1.4 6.7L12 17.2 5.9 20.6l1.4-6.7-5-4.6 6.8-.7L12 2.4z"/></svg>'

let gameArtwork: { splash?: string | null; tile?: string | null } = {}
let moreMenuOpen = false

function applyGameArtwork(): void {
  const heroArt = el('ps5-hero-art')
  if (heroArt) {
    const src = gameArtwork.splash || heroBannerUrl
    heroArt.style.backgroundImage = `url("${src}")`
    heroArt.classList.toggle('is-keyart', Boolean(gameArtwork.splash))
  }
  const tileImg = el<HTMLImageElement>('ps5-tile-game-img')
  if (tileImg) {
    tileImg.src = gameArtwork.tile || rsMarkUrl
    tileImg.classList.toggle('is-fallback', !gameArtwork.tile)
  }
}

async function refreshGameArtwork(): Promise<void> {
  const gameDir = config?.paths?.gameDir ?? ''
  if (!gameDir) {
    gameArtwork = {}
    applyGameArtwork()
    return
  }
  try {
    const art = await invoke<{ splash?: string | null; tile?: string | null }>('load_game_artwork', { gameDir })
    gameArtwork = art || {}
  } catch {
    gameArtwork = {}
  }
  applyGameArtwork()
}

function updatePs5Clock(): void {
  const clock = el('ps5-clock')
  if (!clock) return
  const now = new Date()
  const pad = (n: number) => String(n).padStart(2, '0')
  clock.textContent = `${pad(now.getHours())}:${pad(now.getMinutes())}`
}

function setMoreMenuOpen(openState: boolean): void {
  moreMenuOpen = openState
  const menu = el('ps5-more-menu')
  const btn = el('ps5-more-btn')
  if (menu) menu.hidden = !openState
  if (btn) btn.setAttribute('aria-expanded', String(openState))
}

/* Application State */
let boot: Bootstrap
let config: Config
let tab: Tab = 'Play'
let hardware: Hardware | undefined
let values: Values = {}
let definitions = new Map<string, Definition>()
let process: ProcessStatus | undefined
let starting = false
let stopping = false
let runtimeBusy = false
let runtimeLoading = false
let runtimeProgress: RuntimeProgress | undefined
let updateInfo: UpdateInfo | undefined
let updateChecking = false
let updateInstalling = false
let updateProgress: UpdateProgress | undefined
let updateDismissed = false
let updateModalOpen = false
let updateModalShownFor: string | null = null
let logReportModalOpen = false
let logReportSession: PlaySessionEnded | null = null
let logReportSending = false
let logReportResult: SendLogReportResult | null = null
let logReportPreview: LogReportPreview | null = null
let logReportRating = ''
let logReportNote = ''

interface OptGuardWarning {
  settingLabel: string
  fromLabel: string
  toLabel: string
  reason: string
  title?: string
  kicker?: string
  revert: () => void
  keep?: () => void
  resolve?: () => void
  revertLabel?: string
  keepLabel?: string
  resolveLabel?: string
}
let optGuardWarning: OptGuardWarning | null = null
let optGuardSilent = false
let settingsLoadedOnce = false
let autoInitProfileRunning = false
let oneClickBusy = false
let oneClickStep = ''
let oneClickPct: number | null = null
let preGameStage = ''
let preGameStartedAt: number | null = null
let prePlayStepText = ''
let prePlayPct: number | null = null
let prePlayCancelled = false
let packages: Package[] = []
let runtimesChecked = false
let runtimeRequest = 0
let modList: ModList | undefined
let modsError: string | undefined
let modsBusy = false
let modsRequest = 0
/** A picked file that would replace an installed mod, waiting for confirmation. */
let modReplace: string | undefined
let pendingModPreview: { source: string; preview: ModPackagePreview } | undefined
let lastModInstallUndoId: string | undefined
let gameFolderConflict: GameFolderConflictInfo | null = null
let autoFixConflictBusy = false

function renderGameConflictBanner(): string {
  if (!gameFolderConflict) return ''
  return renderModsCallout(
    'Phát hiện xung đột thư mục game (game_scarlett_master.exe).',
    `${esc(gameFolderConflict.summary)} Đích xử lý: <code>${esc(gameFolderConflict.suggestedTarget)}</code>.`,
    `<button type="button" class="btn sm primary" data-action="auto-fix-game-conflict" ${autoFixConflictBusy ? 'disabled' : ''}>${autoFixConflictBusy ? 'Đang tự động sửa…' : 'Tự động sửa ngay (1 bấm)'}</button>`,
  )
}
let lastProxyUndoId: string | undefined
let vietHoaStatus: VietHoaStatus | undefined
let vietHoaBusy = false
let vietHoaAutoSynced = false
let menyooStatus: MenyooStatus | undefined
let menyooBusy = false
let activeProfileId: string | undefined
let profileBusy = false
let nrLockActive = false
let nativeHintDismissed = (() => {
  try {
    return localStorage.getItem('rsstudio.nativeHintDismissed') === '1'
  } catch {
    return false
  }
})()
let settingsRequest = 0
let hasSettingsBackup = false
let presetBusy = false
let ps5PresetValues: Values | null = null
let configQueue: Promise<void> = Promise.resolve()
let settingsQueue: Promise<boolean> = Promise.resolve(true)
let pendingSettingWrites: Values = {}
let settingFlushTimer: number | undefined
let savingCount = 0
let saveFlashText = ''
let saveFlashTimer: number | undefined
let ready = false
let pathStates: Record<keyof Paths, PathCheckState> = {
  gameDir: { state: 'missing', detail: 'Checking…' },
  larpExe: { state: 'missing', detail: 'Checking…' },
  dataDir: { state: 'missing', detail: 'Checking…' },
  cacheDir: { state: 'missing', detail: 'Checking…' },
  bindings: { state: 'optional', detail: 'Optional' },
  shaderReplace: { state: 'optional', detail: 'Auto' },
}
type NoticeAction = { label: string; action: string; primary?: boolean }
let notice: { text: string; error: boolean; actions?: NoticeAction[] } | undefined
let logLines: StoredLogLine[] = []
let logFilter: LogFilter = 'all'
let autoScroll = true
let search = ''
let settingsTab: SettingsTab = 'graphics'
let untestedOpen = false
let paletteOpen = false
let tokensOpen = false
let colorSaveTimer: number | undefined
let copyFeedbackTimer: number | undefined
let bindingsState: Bindings | undefined
let bindingsPath = ''
let bindingsExists = false
let bindingsLoading = false
let bindingsError: string | undefined
let bindingsSaveTimer: number | undefined
let capturingBind: { action: string; index: number | null } | null = null
let lookKeysOpen = false

let telemetry: LiveTelemetry = { startedAt: null, fps: null, frameMs: null }
let shaderStats: ShaderStats = { translated: null, total: null, cached: null, pipelines: null }
let shaderPipelineSum = 0
let discordStatus: DiscordRpcStatus | undefined
/** A game runs that this launcher did not start, or had started before it was closed and opened again. */
let outsideGame = false
/** Only a development build has a benchmark beside its launcher. */
let benchmarkAvailable = false
let benchmarkResult: string | null = null
/** Where the native engine would find MFGUnlocker.dll. Not looked for while the classic one is chosen. */
let mfgStatus: MfgStatus | undefined
let mfgRequest = 0
let optiStatus: OptiScalerStatus | null = null
let optiStatusBusy = false
let optiRequest = 0
let devModeEnabled: boolean | null = null
let heavyRtOptimizing = false

function isNrEnabled(val: string = settingValue('neural_rendering')): boolean {
  return val === 'on' || val === 'force on'
}

/* ============================================================================
 * Utilities
 * ============================================================================ */

function el<T extends HTMLElement = HTMLElement>(id: string): T | null {
  return document.getElementById(id) as T | null
}

function esc(value: unknown): string {
  return String(value ?? '').replace(/[&<>"']/g, ch => ({
    '&': '&amp;',
    '<': '&lt;',
    '>': '&gt;',
    '"': '&quot;',
    "'": '&#39;',
  })[ch]!)
}

function displayToken(value: string): string {
  return TITLE_CASE[value] ?? value
}

function baseName(path: string): string {
  const clean = path.replace(/[\\/]+$/, '')
  return clean.split(/[\\/]/).pop() || clean
}

function formatBytes(bytes: number): string {
  if (bytes >= 1024 ** 3) return (bytes / 1024 ** 3).toFixed(1).replace(/\.0$/, '') + ' GiB'
  if (bytes >= 1024 ** 2) return (bytes / 1024 ** 2).toFixed(1).replace(/\.0$/, '') + ' MiB'
  if (bytes >= 1024) return Math.round(bytes / 1024) + ' KiB'
  return bytes + ' B'
}

function formatDuration(ms: number): string {
  const totalSec = Math.max(0, Math.floor(ms / 1000))
  const hours = Math.floor(totalSec / 3600)
  const mins = Math.floor((totalSec % 3600) / 60)
  const secs = totalSec % 60
  const pad = (n: number) => String(n).padStart(2, '0')
  return hours > 0 ? `${pad(hours)}:${pad(mins)}:${pad(secs)}` : `${pad(mins)}:${pad(secs)}`
}

/** Of the milliseconds since 1970 given, or of now. */
function formatTimestamp(at?: number): string {
  const d = at ? new Date(at) : new Date()
  const pad = (n: number) => String(n).padStart(2, '0')
  return `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`
}

function compactGpuName(gpu: string | null | undefined): string {
  if (!gpu) return hardware ? 'No GPU reported' : 'Detecting…'
  return gpu
    .replace(/\bNVIDIA\s+GeForce\s+/i, '')
    .replace(/\bAMD\s+Radeon\s+/i, 'Radeon ')
    .replace(/\bIntel\(R\)\s+/i, 'Intel ')
    .replace(/\(TM\)|\(R\)/g, '')
    .replace(/\s+/g, ' ')
    .trim()
}

function isNvidiaGpu(): boolean {
  return !hardware?.gpu || /nvidia|geforce|rtx|gtx/i.test(hardware.gpu)
}

function isGtxGpu(gpu: string | null | undefined = hardware?.gpu): boolean {
  return /\bgtx\b/i.test((gpu ?? '').trim())
}

function nvidiaSupportsDlssFg(gpu: string | null | undefined = hardware?.gpu): boolean {
  if (!gpu) return true
  const lower = gpu.trim().toLowerCase()
  if (/ada generation|blackwell/.test(lower)) return true
  if (/\bgtx\b|quadro|titan|\brtx\s*a\d/.test(lower)) return false
  const m = lower.match(/rtx[\s_-]*(\d{4})/)
  if (m) return Number(m[1]) >= 4000
  return false
}

/** Strictly true for NVIDIA RTX 30 / RTX A-series (Ampere) only — SM86 INT8 wrapper is not for RTX 20/40/50 or GTX. */
function nvidiaSupportsSm86Int8(gpu: string | null | undefined = hardware?.gpu): boolean {
  if (!gpu) return false
  const lower = gpu.trim().toLowerCase()
  if (/\bgtx\b|ada generation|blackwell|titan|quadro/.test(lower)) return false
  if (/\brtx\s*a\d/.test(lower)) return true
  const m = lower.match(/rtx[\s_-]*(\d{4})/)
  if (m) {
    const num = Number(m[1])
    return num >= 3000 && num < 4000
  }
  return false
}

/** Strictly true for NVIDIA RTX 40 (Ada Lovelace) only — RTX 50 Blackwell has native 4× MFG in the driver. */
function nvidiaNeedsMfgUnlocker(gpu: string | null | undefined = hardware?.gpu): boolean {
  if (!gpu) return false
  const lower = gpu.trim().toLowerCase()
  if (/blackwell/.test(lower)) return false
  if (/ada generation/.test(lower)) return true
  if (/\bgtx\b|quadro|titan|\brtx\s*a\d/.test(lower)) return false
  const m = lower.match(/rtx[\s_-]*(\d{4})/)
  if (m) {
    const num = Number(m[1])
    return num >= 4000 && num < 5000
  }
  return false
}

function isIntelGpu(): boolean {
  return Boolean(hardware?.gpu && /\bintel\b|\barc\b/i.test(hardware.gpu))
}

/** What 3x and 4x of the native engine wait for on an RTX 40. */
type NativeMfg = 'found' | 'missing' | 'streamline' | 'off'

const nativeMfgTexts: Record<NativeMfg, string> = {
  found: 'MFGUnlocker.dll found: with the native engine, an RTX 40 can make 3× and 4×.',
  missing: 'MFGUnlocker.dll not found: with the native engine, an RTX 40 stays at 2×.',
  streamline: 'NVIDIA Streamline not found: MFGUnlocker.dll needs it.',
  off: 'MFG-Unlocker is off: with the native engine, an RTX 40 stays at 2×.',
}

/** That, or nothing where it is no question: the classic engine makes them without the file, an RTX 50 does by itself, and RTX 20/30 use XeSS FG instead. */
function nativeMfg(): NativeMfg | undefined {
  if (config.launch.engine !== 'native' || !mfgStatus) return undefined
  if (!isNvidiaGpu() || !nvidiaNeedsMfgUnlocker(hardware?.gpu)) return undefined
  if (['fsr', 'xess'].includes(settingValue('frame_generator'))) return undefined
  if (!mfgStatus.found) return 'missing'
  if (mfgStatus.streamline === false) return 'streamline'
  return config.launch.useMfgUnlocker ? 'found' : 'off'
}

function frameGenerationOptions(): SegmentedOption[] {
  const gen = settingValue('frame_generator')
  const above2x = (change: Partial<SegmentedOption>): SegmentedOption[] =>
    segmentedTitleControls.frame_generation.map(opt =>
      opt.value === '3x' || opt.value === '4x' ? { ...opt, ...change } : opt,
    )
  if (gen === 'fsr') return above2x({ disabled: true, title: 'FSR Frame Generation supports 2× only.' })
  if (gen === 'xess' && !isIntelGpu()) {
    if (config.launch.optiscalerXefg) {
      return above2x({ title: 'OptiScaler XeFG multiplier controls 2×–6× when enabled.' })
    }
    return above2x({ disabled: true, title: 'Intel XeSS Frame Generation runs at 2× on NVIDIA/AMD GPUs (3×/4× require Intel Arc).' })
  }
  const mfg = nativeMfg()
  return mfg ? above2x({ title: nativeMfgTexts[mfg] }) : segmentedTitleControls.frame_generation
}

function larpRootDir(): string {
  return config.paths.larpExe.replace(/[\\/][^\\/]+$/, '')
}

function isBusyProcess(): boolean {
  return starting || !!process?.active
}

function settingValue(key: string): string {
  return pendingSettingWrites[key] ?? values[key] ?? 'default'
}

function isTitleModified(key: string): boolean {
  return settingValue(key) !== 'default'
}

function isLaunchModified(key: keyof LaunchOptions): boolean {
  return config.launch[key] !== boot.defaultLaunch[key]
}

function isFieldModified(key: string): boolean {
  if (key === 'resolution') return config.launch.resolution !== boot.defaultLaunch.resolution
  const def = definitions.get(key)
  if (def && !def.launchOnly) return isTitleModified(key)
  return isLaunchModified(key as keyof LaunchOptions)
}

function dlssFgStackState(): {
  checked: boolean
  dlssReady: boolean
  streamlineReady: boolean
  mfgReady: boolean
  missingIds: string[]
} {
  if (!runtimesChecked || packages.length === 0) {
    return { checked: false, dlssReady: false, streamlineReady: false, mfgReady: false, missingIds: [] }
  }
  const ok = (id: string) => {
    const p = packages.find(pkg => pkg.id === id)
    return !!p && p.status !== 'Missing'
  }
  const dlssReady = ok('dlss')
  const streamlineReady = ok('streamline')
  const mfgReady = ok('mfg')
  const missingIds: string[] = []
  if (!dlssReady) missingIds.push('dlss')
  if (!streamlineReady) missingIds.push('streamline')
  if (!mfgReady) missingIds.push('mfg')
  return { checked: true, dlssReady, streamlineReady, mfgReady, missingIds }
}

type DimState = { disabled: boolean; offHint?: string }

/** Contextual dimming rules inspired by Downhill Revived (`when` + `offHint`). */
function getFieldDimState(key: string): DimState {
  // (First: with the native engine nothing else brings such a row to life.)
  if (config.launch.engine === 'native' && nativeNotes[key]) return { disabled: true, offHint: nativeNotes[key] }

  const up = settingValue('upscaler')
  const fg = settingValue('frame_generation')
  const fgOff = fg === 'default' || fg === 'off'
  const gen = settingValue('frame_generator')

  if (key === 'upscaler_mode' || key === 'upscaler_sharpening') {
    if (up === 'off') return { disabled: true, offHint: 'Only when Upscaler is enabled.' }
  }
  if (key === 'neural_rendering_scale' && !isNrEnabled()) {
    return { disabled: true, offHint: 'Turn on Neural Rendering to change its resolution.' }
  }
  if (key === 'frame_warp') {
    if (!fgOff && (gen === 'xess' || gen === 'fsr')) {
      return { disabled: true, offHint: 'Frame Warp only works with Frame Generation off or set to DLSS.' }
    }
  }
  if (key === 'frame_warp_reach') {
    if (!fgOff && (gen === 'xess' || gen === 'fsr')) {
      return { disabled: true, offHint: 'Frame Warp only works with Frame Generation off or set to DLSS.' }
    }
    if (settingValue('frame_warp') !== 'on') {
      return { disabled: true, offHint: 'Turn on Frame Warp to adjust its reach.' }
    }
  }
  if (key === 'dlssInt8') {
    if (hardware?.gpu && (!isNvidiaGpu() || !nvidiaSupportsSm86Int8(hardware.gpu))) {
      return {
        disabled: true,
        offHint: 'RTX 30 (Ampere) only: RTX 40/50 run native FP8/FP16 DLSS, and RTX 20 (Turing) lacks SM86 INT8 support.',
      }
    }
    if (up === 'off' || up === 'fsr' || up === 'xess') {
      return { disabled: true, offHint: 'Only when Upscaler is set to DLSS or Auto.' }
    }
  }
  if (key === 'dlssPreset' || key === 'ray_reconstruction') {
    if (up === 'off' || up === 'fsr' || up === 'xess') {
      return { disabled: true, offHint: 'Only when Upscaler is set to DLSS or Auto.' }
    }
  }
  if (key === 'beer_rr' && !isNvidiaGpu()) {
    return { disabled: true, offHint: 'Needs a GeForce RTX card: it runs on DLSS Ray Reconstruction.' }
  }
  if ((key === 'path_tracing' || key === 'standalone_rtao' || key === 'sharper_textures') && config.launch.engine !== 'native') {
    return { disabled: true, offHint: 'Requires the Native PC renderer.' }
  }
  if (key === 'path_tracing' && (!isNvidiaGpu() || settingValue('ray_reconstruction') === 'off')) {
    return { disabled: true, offHint: 'Requires Native PC, an RTX card, and DLSS Ray Reconstruction.' }
  }
  if ((key === 'rtFarObjects' || key === 'steadyLight') && config.launch.engine !== 'native') {
    return { disabled: true, offHint: 'Native PC renderer only.' }
  }
  if (key === 'amdFoliageFix' && config.launch.engine === 'native') {
    return { disabled: true, offHint: 'Classic AMD RX 6000 renderer only.' }
  }
  if (key === 'upscaler_sharpener') {
    if (up === 'off' || up === 'fsr' || up === 'xess') {
      return { disabled: true, offHint: 'Only when Upscaler is set to DLSS or Auto (FSR/XeSS handle sharpening).' }
    }
    const sharp = settingValue('upscaler_sharpening')
    if (sharp === 'off') {
      return { disabled: true, offHint: 'Turn on Upscaler Sharpening above to choose RCAS or CAS.' }
    }
  }
  if (key === 'frame_generator') {
    if (fgOff) return { disabled: true, offHint: 'Turn on Frame Generation above to choose DLSS, FSR, or XeSS.' }
  }
  if ((key === 'asyncCompute' || key === 'subrenderWorkers') && config.launch.cpuProfile !== 'custom') {
    return { disabled: true, offHint: 'Set by the CPU Profile. Choose Custom to change it.' }
  }
  if (key === 'useMfgUnlocker') {
    if (isNvidiaGpu() && hardware?.gpu && !nvidiaNeedsMfgUnlocker(hardware.gpu)) {
      return {
        disabled: true,
        offHint: nvidiaSupportsDlssFg(hardware.gpu)
          ? 'Not needed on GeForce RTX 50 (Blackwell): native 4× MFG is built into the NVIDIA driver.'
          : 'Only needed on GeForce RTX 40 (Ada). RTX 20/30 cards should use XeSS Frame Generation.',
      }
    }
    if (fgOff) return { disabled: true, offHint: 'Turn on Frame Generation above to use MFG-Unlocker.' }
    if (gen === 'fsr' || gen === 'xess') return { disabled: true, offHint: 'Only used with DLSS Frame Generation.' }
  }
  if (key === 'fgCamera') {
    if (fgOff) return { disabled: true, offHint: 'Turn on Frame Generation above to change its camera.' }
    if (gen === 'fsr' || gen === 'xess') return { disabled: true, offHint: 'Only used with DLSS Frame Generation.' }
  }
  if (key === 'rawShadows') {
    const rrOn = settingValue('ray_reconstruction') === 'on'
    if (up === 'off' || up === 'fsr' || up === 'xess' || !rrOn) {
      return { disabled: true, offHint: 'Requires DLSS and Ray Reconstruction.' }
    }
  }
  if (key === 'sunLeafShadows' && config.launch.rawShadows === 'off') {
    return { disabled: true, offHint: 'Only applies when Raw Shadows is enabled.' }
  }
  if (key === 'rcasTiled') {
    const sharp = settingValue('upscaler_sharpening')
    const sharpener = settingValue('upscaler_sharpener')
    if (up === 'off' || sharp === 'off' || sharpener === 'cas') {
      return { disabled: true, offHint: 'Only applies when Upscaler Sharpening uses RCAS.' }
    }
  }
  return { disabled: false }
}

/** Why a row is greyed out, for the mouse that rests on it. */
function dimTitle(dim: DimState): string {
  return dim.disabled && dim.offHint ? ` title="${esc(dim.offHint)}"` : ''
}

/* ============================================================================
 * While a Game Runs
 *
 * The processor, the disk and the graphics card are the game's. The page then has no clock running, the styles stop
 * every animation (`data-game-running` on <html>), and what can wait is done once the game has ended. The launcher's
 * own game is told of by `process-status`; only one it did not start has to be looked for.
 * ============================================================================ */

function gameRuns(): boolean {
  return outsideGame || (!!process?.active && process.kind === 'play')
}

/** What waits for the end of the game, by name: of two alike the later one is done. */
const postponed = new Map<string, () => void>()

function whenIdle(name: string, work: () => void): void {
  if (gameRuns()) postponed.set(name, work)
  else work()
}

const timers = new Map<string, number>()

/** Repeats `work` every `pace` milliseconds for as long as it is wanted, and has no timer otherwise. */
function keepTimer(name: string, wanted: boolean, work: () => void, pace: number): void {
  const timer = timers.get(name)
  if (wanted === (timer !== undefined)) return
  if (wanted) {
    timers.set(name, window.setInterval(work, pace))
  } else {
    window.clearInterval(timer)
    timers.delete(name)
  }
}

/** Follows each change of what runs. */
function syncGameRunning(): void {
  const running = gameRuns()
  document.documentElement.dataset.gameRunning = String(running && !nativeProgress)
  keepTimer('idle', !running, idleTick, 2500)
  keepTimer(
    'settings-live',
    running,
    () => {
      if (!document.hidden && (tab === 'Settings' || tab === 'Play')) void refreshSettings()
    },
    500,
  )
  keepTimer('ps5-clock', !running, updatePs5Clock, 30000)
  keepTimer('outside-game', outsideGame, () => void lookForGame(), 5000)
  keepTimer('shader-clock', !!process?.active && process.kind === 'shaders', updateShaderDrawer, 1000)
  keepTimer('pregame-clock', !!process?.active && process.kind === 'play' && telemetry.fps == null, updatePreGamePanel, 1000)
  if (running) return
  const waiting = [...postponed.values()]
  postponed.clear()
  for (const work of waiting) work()
}

let idleTicks = 0

/** settings.ini can change on the disk, and a game be started without the launcher. */
function idleTick(): void {
  if (document.hidden) return
  if (tab === 'Settings' || tab === 'Play') void refreshSettings()
  // (That game would be in front.)
  if (!document.hasFocus() && ++idleTicks % 4 === 0) void lookForGame()
}

async function lookForGame(): Promise<void> {
  if (process?.active) return
  const running = (await invoke<boolean>('game_running').catch(() => false)) === true
  if (process?.active || running === outsideGame) return
  outsideGame = running
  syncGameRunning()
  if (!running) void refreshSettings()
  updateChrome()
}

/* ============================================================================
 * Notices & Instant Auto-Save Persistence
 * ============================================================================ */

function setNotice(text?: unknown, error = false, actions?: NoticeAction[]): void {
  notice = text === undefined || text === '' ? undefined : { text: String(text), error, actions }
  renderNotice()
}

/** The game's folder is for the player to choose, and links (AMD notice, driver page) are no fixes: those have buttons of their own. */
function isOwnFix(check: SetupCheck): boolean {
  return !!check.fix && !['gpu', 'driver', 'gamefiles'].includes(check.id)
}

/** The folder the notice shown offers. */
let gameFolderNear = ''

function gameFolderActions(check: SetupCheck): NoticeAction[] {
  gameFolderNear = check.folder ?? ''
  const near: NoticeAction[] = check.folder ? [{ label: 'Use the folder found', action: 'game-folder-near', primary: true }] : []
  return [...near, { label: 'Choose game folder', action: 'game-folder-pick', primary: !near.length }]
}

function refineFailureNotice(raw: string): { text: string; actions: NoticeAction[] } {
  const isPagefileOom = /os error 1455|virtual memory \/ pagefile|paging file is too small/i.test(raw)
  const isGpuReset = /0x887a000[567]|gpu driver reset|device removed|dxgi_error_device_/i.test(raw)
  const isVramOrOom = !isPagefileOom && /out of vram/i.test(raw)
  const missingFixes = setupChecks.filter(isOwnFix)
  const warnings = setupChecks.filter(c => (c.status === 'bad' || c.status === 'warn') && (!c.fix || c.id === 'gamefiles'))

  // The game stops on a file it lacks: which folder it looked in helps more than the assertion.
  const game = setupChecks.find(c => c.id === 'gamefiles')
  if (game?.status === 'bad' && /ttdb_graphics\.ttpf|appdata0\.rpf|\.rpf archive/i.test(raw)) {
    return { text: game.detail, actions: [...gameFolderActions(game), { label: 'Open PC Setup', action: 'notice-open-setup' }] }
  }

  const actions: NoticeAction[] = []
  if (missingFixes.length > 0) {
    actions.push({ label: `Apply missing fixes (${missingFixes.length})`, action: 'setup-apply-all', primary: true })
    actions.push({ label: 'Open PC Setup', action: 'notice-open-setup' })
  }

  if (isPagefileOom) {
    const pf = setupChecks.find(c => c.id === 'pagefile')
    if (pf?.fix) {
      return {
        text: `Windows ran out of virtual memory / pagefile (os error 1455): ${pf.detail} Click below to set your pagefile to System Managed, then restart Windows.`,
        actions: [
          { label: 'Set Pagefile to System Managed', action: 'setup-apply-all', primary: true },
          { label: 'Open PC Setup', action: 'notice-open-setup' },
          { label: 'Open Logs Folder', action: 'open-logs' },
        ],
      }
    }
    const detail = pf?.status === 'warn' ? ` ${pf.detail}` : ' Free up 20+ GB on your Windows drive (or add a pagefile on another SSD) and close browsers/heavy apps.'
    return {
      text: `Windows ran out of virtual memory / pagefile (os error 1455): Commit limit was exhausted.${detail}`,
      actions: [
        { label: 'Open PC Setup', action: 'notice-open-setup' },
        { label: 'Open Logs Folder', action: 'open-logs' },
      ],
    }
  }

  if (isGpuReset || /0xc0000409/i.test(raw)) {
    if (/Out of VRAM/i.test(raw) && /0x887a000[567]/i.test(raw)) {
      return {
        text: raw,
        actions: [
          { label: 'Open Graphics Settings', action: 'notice-open-graphics', primary: true },
          { label: 'Open Mods', action: 'notice-open-mods' },
          { label: 'Open Logs Folder', action: 'open-logs' },
        ],
      }
    }
    // Never infer a removal HRESULT, or replace a panic with memory advice.
    return {
      text: raw,
      actions: [
        { label: 'Open Logs Folder', action: 'open-logs', primary: true },
        { label: 'Open Graphics Settings', action: 'notice-open-graphics' },
      ],
    }
  }
  if (isVramOrOom) {
    const prefix = 'Out of video memory'

    if (missingFixes.length > 0) {
      const names = missingFixes.map(c => c.title).join(', ')
      return {
        text: `${prefix}: ${missingFixes.length} PC Setup ${missingFixes.length === 1 ? 'fix is' : 'fixes are'} not applied yet (${names}). Apply them below and try again.`,
        actions: [...actions, { label: 'Open Logs Folder', action: 'open-logs' }],
      }
    }

    // All PC Setup fixes are already applied — only suggest settings not yet lowered.
    const tips: string[] = []
    const tex = String(settingValue('texture_detail') ?? 'default').toLowerCase()
    if (tex === 'default' || tex === 'full' || tex === '0') tips.push('lower Texture Detail (-1 or -2)')
    const fg = String(settingValue('frame_generation') ?? 'off').toLowerCase()
    if (fg !== 'off' && fg !== 'default' && fg !== '0') tips.push('try Frame Generation Off')
    const mode = String(settingValue('upscaler_mode') ?? '').toLowerCase()
    if (mode === 'native' || mode === 'ultra quality' || mode === 'quality') {
      tips.push('lower Upscaler Mode to Balanced or Performance')
    }
    if (config.launch.console === 'series-x') {
      tips.push('try Series S profile to cut VRAM usage')
    }
    if (warnings.length > 0) {
      tips.push(`check ${warnings.map(w => w.title).join(', ')} in PC Setup`)
    }
    tips.push('close browsers and overlays (Discord, GeForce Experience, RivaTuner)')

    const nextStep = tips.length > 0 ? `To reduce GPU memory pressure: ${tips.join('; ')}.` : ''
    return {
      text: `${prefix}: your PC Setup checks already pass. ${nextStep} If it keeps happening, share your logs from Open Logs Folder.`,
      actions: [
        { label: 'Open Graphics Settings', action: 'notice-open-graphics', primary: true },
        { label: 'Open Logs Folder', action: 'open-logs' },
      ],
    }
  }

  actions.push({ label: 'Open Logs Folder', action: 'open-logs' })
  return { text: raw, actions }
}

function renderNotice(): void {
  const host = el('notice')
  if (!host) return
  if (!notice) {
    host.hidden = true
    return
  }
  host.hidden = false
  host.classList.toggle('error', notice.error)
  const actionsHtml = notice.actions?.length
    ? `<div class="notice-actions">${notice.actions
        .map(a => `<button type="button" class="btn sm${a.primary ? ' primary' : ''}" data-action="${esc(a.action)}"><span>${esc(a.label)}</span></button>`)
        .join('')}</div>`
    : ''
  host.innerHTML = `<div class="notice-body"><span>${esc(notice.text)}</span>${actionsHtml}</div>
    <button type="button" class="notice-close" data-action="dismiss-notice" aria-label="Dismiss notice">${icons.close}</button>`
}

function flashSaved(label: string): void {
  saveFlashText = label
  window.clearTimeout(saveFlashTimer)
  updateSyncPill()
  saveFlashTimer = window.setTimeout(() => {
    saveFlashText = ''
    updateSyncPill()
  }, 2400)
}

function updateSyncPill(): void {
  const pill = el('settings-sync-pill')
  if (!pill) return
  if (savingCount > 0) {
    pill.classList.add('is-busy')
    pill.innerHTML = `<span class="dot live"></span><span>Saving…</span>`
  } else if (saveFlashText) {
    pill.classList.remove('is-busy')
    pill.innerHTML = `<span class="dot ok"></span><span>${esc(saveFlashText)}</span>`
  } else {
    pill.classList.remove('is-busy')
    pill.innerHTML = `<span class="dot ok"></span><span>Auto-saved</span>`
  }
  pill.classList.toggle('is-flash', savingCount === 0 && !!saveFlashText)
  pill.title = 'Changes save automatically'
}

function saveConfig(flashLabel?: string): Promise<void> {
  const snapshot = structuredClone(config)
  savingCount++
  updateSyncPill()
  const write = configQueue.then(() => invoke<void>('save_config', { config: snapshot }))
  configQueue = write
    .then(() => {
      if (flashLabel) flashSaved(`Saved · ${flashLabel}`)
    })
    .catch(error => setNotice(error, true))
    .finally(() => {
      savingCount = Math.max(0, savingCount - 1)
      updateSyncPill()
    })
  return write
}

// Carry failures through the current batch so a preset never replaces unsaved edits.
function queueSettingsWrite(write: (previousSaved: boolean) => Promise<void>): Promise<boolean> {
  savingCount++
  settingsRequest++
  updateSyncPill()
  const queued = settingsQueue
    .then(async previousSaved => {
      await write(previousSaved)
      return previousSaved
    })
    .catch(error => {
      setNotice(error, true)
      return false
    })
    .then(saved => {
      savingCount--
      updateSyncPill()
      if (settingsQueue === queued) {
        settingsQueue = Promise.resolve(true)
        if (!saved) void refreshSettings()
      }
      return saved
    })
  settingsQueue = queued
  return queued
}

function flushSettingWrites(flashLabel?: string): Promise<boolean> {
  window.clearTimeout(settingFlushTimer)
  settingFlushTimer = undefined
  const batch = { ...pendingSettingWrites }
  const keys = Object.keys(batch)
  if (!keys.length) return settingsQueue
  pendingSettingWrites = {}

  if (!config.paths.dataDir) {
    setNotice('Configure Data Directory in Settings → Game & Paths to save settings.ini.', true)
    return Promise.resolve(false)
  }

  const dataDir = config.paths.dataDir
  return queueSettingsWrite(async () => {
    values = await invoke<Values>('save_settings', { dataDir, changes: batch })
    if (flashLabel) flashSaved(`Saved · ${flashLabel}`)
  })
}

function saveTitleSetting(key: string, nextValue: string, label?: string, debounceMs = 0): void {
  const prevValue = settingValue(key)
  if (nextValue === 'default') delete values[key]
  else values[key] = nextValue
  pendingSettingWrites[key] = nextValue

  // Beer RR runs on DLSS Ray Reconstruction: one click turns on all three. Without either of
  // the two it does nothing, so turning one off turns Beer RR off as well.
  if (key === 'beer_rr' && nextValue === 'on') {
    const up = settingValue('upscaler')
    if (up !== 'default' && up !== 'dlss') values.upscaler = pendingSettingWrites.upscaler = 'dlss'
    values.ray_reconstruction = pendingSettingWrites.ray_reconstruction = 'on'
  } else if (
    settingValue('beer_rr') === 'on' &&
    ((key === 'ray_reconstruction' && nextValue !== 'on') ||
      (key === 'upscaler' && nextValue !== 'default' && nextValue !== 'dlss'))
  ) {
    values.beer_rr = pendingSettingWrites.beer_rr = 'off'
  }

  // Clamp 3x/4x down to 2x when switching to a generator that caps this GPU at 2x.
  if (
    key === 'frame_generator' &&
    (nextValue === 'fsr' || (nextValue === 'xess' && !isIntelGpu() && !config.launch.optiscalerXefg))
  ) {
    const fg = settingValue('frame_generation')
    if (fg === '3x' || fg === '4x') {
      values.frame_generation = '2x'
      pendingSettingWrites.frame_generation = '2x'
    }
  }

  // Frame Warp conflicts with Frame Generation pacing: disable frame_warp automatically when FG turns ON.
  let autoDisabledFrameWarp = false
  if (key === 'frame_generation' && ['2x', '3x', '4x'].includes(nextValue) && settingValue('frame_warp') === 'on') {
    values.frame_warp = 'off'
    pendingSettingWrites.frame_warp = 'off'
    autoDisabledFrameWarp = true
  }

  const readable = label ?? definitions.get(key)?.label ?? key
  const valLabel = nextValue === 'default' ? 'Auto' : formatChoiceLabel(nextValue)
  const flashMsg = autoDisabledFrameWarp
    ? 'Turned off Reflex 2 Frame Warp while Frame Generation is enabled to avoid pacing conflicts.'
    : `${readable}: ${valLabel}`

  if (debounceMs > 0) {
    window.clearTimeout(settingFlushTimer)
    settingFlushTimer = window.setTimeout(() => {
      void flushSettingWrites(flashMsg)
    }, debounceMs)
  } else {
    void flushSettingWrites(flashMsg)
  }

  if (!optGuardSilent && prevValue !== nextValue) {
    const warning = evaluateTitleDowngrade(key, prevValue, nextValue, readable)
    if (warning) openOptGuardModal(warning)
  }
  if (tab === 'Play' && currentHomeMode() === 'easy' && ['resolution', 'upscaler_mode', 'upscaler', 'frame_generation', 'frame_generator', 'ray_reconstruction', 'neural_rendering'].includes(key)) {
    void refreshEstimatedVram()
  }
}

function scheduleColorSave(): void {
  window.clearTimeout(colorSaveTimer)
  colorSaveTimer = window.setTimeout(() => {
    void saveConfig().catch(() => undefined)
  }, 220)
}

/* ============================================================================
 * Live Process Log Parsing (FPS & Shader Prep Counters)
 * ============================================================================ */

// Only show paths observed in the current game session. A queue can be
// available while the title submits no work to it.
const runtime = { told: false, workers: 0, async: 'waiting', direct: false, ahead: false, cpuDetile: false }
/** Whether the line says any of it. (Those of the native engine do not.) */
function observeRuntime(text: string): boolean {
  if (!/(?:R&S Studio|rinphetamin) runtime |on larp-submit-ahead|LARP_(?:REBAR_FAST_PATH|(?:HEAP|OBJECT)_DIRECT)/.test(text)) return false
  if (/(?:R&S Studio|rinphetamin) runtime /.test(text)) runtime.told = true
  const workers = text.match(/(?:R&S Studio|rinphetamin) runtime workers=([5-8])\b/)
  if (workers) runtime.workers = Number(workers[1])
  if (/(?:R&S Studio|rinphetamin) runtime async_work=disabled/.test(text)) runtime.async = 'off'
  if (/(?:R&S Studio|rinphetamin) runtime async_work=observed/.test(text)) runtime.async = 'active'
  if (text.includes('title queue calls run in order on larp-submit-ahead')) runtime.ahead = true
  if (/LARP_REBAR_FAST_PATH:.*cpu_detile=true/.test(text)) runtime.cpuDetile = true
  if (/LARP_(HEAP|OBJECT)_DIRECT=1.*?\b(?!0+(?:\.0+)? %)[0-9.]+ % in place/.test(text)) runtime.direct = true
  return true
}

function resetLiveMetrics(kind: ProcessKind): void {
  Object.assign(runtime, { told: false, workers: 0, async: 'waiting', direct: false, ahead: false, cpuDetile: false })
  telemetry = { startedAt: Date.now(), fps: null, frameMs: null }
  nativePreparation = null
  if (kind === 'shaders') {
    shaderStats = { translated: null, total: null, cached: null, pipelines: null }
    shaderPipelineSum = 0
  }
}

/** How far a native start is with what it makes before play (apps/larp/src/native/window.rs). */
let nativePreparation: { step: string; steps: string; percent: number } | null = null
let nativeProgress: NativeProgress | null = null
let nativeActionSent: 'play' | 'quit' | null = null

/** That, while there is no game yet; nothing once all of it is made. */
function preparationNow(): typeof nativePreparation {
  const now = process?.active && process.message === NATIVE_STARTING ? nativePreparation : null
  return now && (now.percent < 100 || now.step !== now.steps) ? now : null
}

/** Takes from a line what the page shows of it, and says whether there was any. */
function ingestLogMetrics(line: LogLine): boolean {
  const text = line.text
  if (process?.active && process.kind === 'play') {
    const step = text.match(/^PROGRESS \d+\/\d+ .*\(step (\d+) of (\d+)\), (\d+) %/)
    if (step) {
      nativePreparation = { step: step[1], steps: step[2], percent: Number(step[3]) }
      return true
    }
    let stageChanged = false
    if (telemetry.fps == null) {
      let nextStage = preGameStage
      if (/the game's PC version|loading: startup thread/i.test(text)) {
        nextStage = 'Loading Native PC engine & checking shader cache…'
      } else if (/DLSS: ready|Ray Reconstruction:|FSR: ready|XeSS frame generation:/i.test(text)) {
        nextStage = 'Initializing GPU, DLSS & Ray Reconstruction…'
      } else if (/compiled pipelines|loading: renderer setup|PC renderer: it is in the engine/i.test(text)) {
        nextStage = 'Loading game world & compiling shaders…'
      } else if (/loading: first world frame/i.test(text)) {
        nextStage = 'Launching game window…'
      }
      if (nextStage && nextStage !== preGameStage) {
        preGameStage = nextStage
        stageChanged = true
      }
    }
    const told = observeRuntime(text)
    const fpsMatch = text.match(/\b(\d+(?:\.\d+)?)\s*fps(?:,\s*(\d+(?:\.\d+)?)\s*ms\/frame)?/i)
    if (fpsMatch) {
      const fps = Number.parseFloat(fpsMatch[1])
      if (Number.isFinite(fps)) {
        telemetry.fps = fps
        preGameStage = ''
        syncGameRunning()
      }
      if (fpsMatch[2]) {
        const ms = Number.parseFloat(fpsMatch[2])
        if (Number.isFinite(ms)) telemetry.frameMs = ms
      }
    }
    return told || !!fpsMatch || stageChanged
  }

  if (process?.active && process.kind === 'shaders') {
    let changed = false
    const prog = text.match(/PROGRESS\s+(\d+)\/(\d+)/i)
    if (prog) {
      shaderStats.translated = Number.parseInt(prog[1], 10)
      shaderStats.total = Number.parseInt(prog[2], 10)
      changed = true
    }
    const progs = text.match(/programs\s+(\d+)\s+translated\s+of\s+(\d+)/i)
    if (progs) {
      shaderStats.translated = Number.parseInt(progs[1], 10)
      shaderStats.total = Number.parseInt(progs[2], 10)
      changed = true
    }
    const cachedKv = text.match(/(?:cached|cache\s*hits?)[=:\s]+(\d+)/i)
    if (cachedKv) {
      shaderStats.cached = Number.parseInt(cachedKv[1], 10)
      changed = true
    } else {
      const dups = text.match(/containers\s+\d+\s+\((\d+)\s+duplicates?\s+skipped\)/i)
      if (dups) {
        shaderStats.cached = Number.parseInt(dups[1], 10)
        changed = true
      }
    }
    const pipeKv = text.match(/pipelines[=:\s]+(\d+)/i)
    if (pipeKv) {
      shaderStats.pipelines = Number.parseInt(pipeKv[1], 10)
      changed = true
    } else {
      const dxilPipe = text.match(/(\d+)\s+pipelines\b/i)
      if (dxilPipe) {
        shaderPipelineSum += Number.parseInt(dxilPipe[1], 10)
        shaderStats.pipelines = shaderPipelineSum
        changed = true
      }
    }
    return changed
  }
  return false
}

/** Draws what new lines have changed: once, however many came. */
function updateLiveFigures(): void {
  updateTopbarLiveChip()
  updateHeroLiveReadout()
  updatePreGamePanel()
  updateShaderDrawer()
  updateNativePrepDrawer()
}

/** Behind a game the page gets no new lines (src-tauri/src/process.rs): the last frame rate would stay there for hours. */
function dropFrameRate(): void {
  telemetry.fps = telemetry.frameMs = null
}

/** The time of day in the player's own way of writing it. */
function clockTime(at: number): string {
  return new Date(at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
}

/** When this game began. (How long it has run would need a clock that runs beside it.) */
function playingSince(): string {
  return telemetry.startedAt ? `Playing since ${clockTime(telemetry.startedAt)}` : 'Game running'
}

/* ============================================================================
 * Chrome, Navigation & Live Indicator Updates
 * ============================================================================ */

/** What the runner says of a native Play (src-tauri/src/process.rs). */
const NATIVE_STARTING = 'Starting the native version'
const NATIVE_FELL_BACK = 'The native version did not start: playing the classic one'

const PREPARE_SHADERS_HINT = 'Translate and cache the game\'s shaders ahead of play'

function getPageTitleHtml(): string {
  if (tab === 'Setup') return 'PC Setup'
  if (tab !== 'Play') return esc(tab)
  if (gameRuns()) return 'Playing'
  if (process?.active && process.kind === 'shaders') return 'Preparing shaders'
  if (!ready) return 'Set up R&amp;S Studio'
  return 'Grand Theft Auto VI'
}

function shortVer(raw: string): string {
  return (raw || packageVersion).replace(/\.0$/, '')
}

function getTopbarSubtitle(): string {
  switch (tab) {
    case 'Play':
      return ready
        ? `R&S Studio by rinphetamin v${shortVer(boot?.appVersion || packageVersion)} · Quick settings save automatically and apply when the game starts.`
        : 'Two steps: point R&S Studio at the game and at rinphetamin.exe. Everything else is set up for you.'
    case 'Setup':
      return 'Checks your PC for the usual causes of crashes and low FPS, and fixes them in one click.'
    case 'Settings':
      return 'Synced with settings.ini and the launcher config. Changes save automatically and apply the next time the game starts.'
    case 'Runtimes': {
      const verified = standardRuntimes().filter(p => p.status === 'Verified').length
      return runtimesChecked
        ? `${verified} / ${standardRuntimes().length} verified · SHA-256`
        : 'Standard and optional runtimes'
    }
    case 'Mods':
      return 'Add, order and switch off the mods loaded with the game.'
    case 'Marketplace':
      return 'Browse, install and update mods from your configured sources.'
    case 'Trophies':
      return 'Track all 54 in-game trophies recorded in achievements.json.'
    case 'Console':
      return `${logLines.length.toLocaleString()} lines captured`
  }
}

function updateTopbarLiveChip(): void {
  const chip = el('topbar-live-chip')
  if (!chip) return
  if (process?.active) {
    chip.hidden = false
    const label = el('topbar-live-label')
    if (label) {
      if (process.kind === 'play') {
        const fpsPart = telemetry.fps != null ? ` · ${telemetry.fps.toFixed(0)} FPS` : ''
        // (The first native start makes its files for some time before there is a game.)
        const making = preparationNow()
        label.textContent = nativeProgress
          ? `${nativeProgress.title} · ${nativeProgress.indeterminate ? '…' : `${nativeProgress.percent}%`}`
          : making
            ? `Preparing the native version: step ${making.step} of ${making.steps}, ${making.percent}%`
            : process.message === NATIVE_STARTING ? NATIVE_STARTING : `${playingSince()}${fpsPart}`
      } else if (process.kind === 'shaders') {
        const pct =
          process.done != null && process.total != null && process.total > 0
            ? ` ${Math.round((Math.min(process.done, process.total) / process.total) * 100)}%`
            : ''
        label.textContent = `Shaders${pct}`
      } else {
        label.textContent = 'NV Profile…'
      }
    }
  } else if (runtimeBusy) {
    chip.hidden = false
    const label = el('topbar-live-label')
    if (label) label.textContent = runtimeProgress?.message ? `Installing · ${runtimeProgress.message}` : 'Installing runtimes…'
  } else {
    chip.hidden = true
  }
}

function updatePaletteTrigger(): void {
  const active = detectActivePreset(config.theme)
  const custom = hasCustomTokenOverrides(config.theme)
  const preset = getPreset(active)
  const resolved = resolveEffectiveTokens(config.theme)
  const nameEl = el('palette-trigger-name')
  const swatchesEl = el('palette-trigger-swatches')
  if (nameEl) nameEl.textContent = custom ? `${preset.name} (Custom)` : preset.name
  if (swatchesEl) {
    swatchesEl.innerHTML = [resolved.bg, resolved.surface, resolved.accent]
      .map(c => `<span class="swatch-dot" style="background:${c}"></span>`)
      .join('')
  }
  for (const btn of document.querySelectorAll<HTMLButtonElement>('.theme-chip[data-preset]')) {
    btn.setAttribute('aria-pressed', String(btn.dataset.preset === active && !custom))
  }
}

function updateChrome(): void {
  el('app-frame')?.setAttribute('data-tab', tab)
  updateBenchmark()
  for (const btn of document.querySelectorAll<HTMLButtonElement>('.ps5-squircle-bar [data-tab], .top-tabs [data-tab], .rs-side-nav [data-tab]')) {
    const selected = btn.dataset.tab === tab
    btn.setAttribute('aria-selected', String(selected))
    btn.tabIndex = selected ? 0 : -1
  }
  const sysGames = el('ps5-sys-games')
  const sysTools = el('ps5-sys-tools')
  if (sysGames) sysGames.setAttribute('aria-pressed', String(tab === 'Play'))
  if (sysTools) sysTools.setAttribute('aria-pressed', String(tab !== 'Play'))

  const runtimesBadge = el('nav-badge-runtimes')
  const missingStandard = standardRuntimes().filter(p => p.status !== 'Verified').length
  if (runtimesBadge) {
    if (!runtimesChecked || packages.length === 0 || missingStandard === 0) {
      runtimesBadge.hidden = true
    } else {
      runtimesBadge.hidden = false
      runtimesBadge.textContent = String(missingStandard)
    }
  }
  updateOneClickButton()
  updatePreGamePanel()
  updateOneClickPanel()

  const setupBadge = el('nav-badge-setup')
  if (setupBadge) {
    const count = setupChecks.filter(c => c.status === 'bad' || c.status === 'warn').length
    if (!setupChecks.length || count === 0) {
      setupBadge.hidden = true
    } else {
      setupBadge.hidden = false
      setupBadge.textContent = String(count)
    }
  }

  const modsBadge = el('nav-badge-mods')
  if (modsBadge) {
    const missingCore = modList?.modCoreMissing?.length ?? 0
    if (missingCore === 0) {
      modsBadge.hidden = true
    } else {
      modsBadge.hidden = false
      modsBadge.textContent = String(missingCore)
    }
  }

  const consoleDot = el('nav-dot-console')
  if (consoleDot) consoleDot.hidden = !process?.active

  const statusDot = el('rail-status-dot')
  const statusText = el('rail-status-text')
  if (statusDot && statusText) {
    statusDot.className = 'dot'
    if (stopping) {
      statusDot.classList.add('warn')
      statusText.textContent = 'Stopping…'
    } else if (process?.active) {
      statusDot.classList.add('live')
      if (process.kind === 'play') {
        const making = preparationNow()
        statusText.textContent = nativeProgress
          ? `Preparing · ${nativeProgress.indeterminate ? '…' : `${nativeProgress.percent}%`}`
          : making ? `Preparing · ${making.percent}%` : playingSince()
      } else if (process.kind === 'shaders') {
        const pct =
          process.done != null && process.total != null && process.total > 0
            ? ` · ${Math.round((Math.min(process.done, process.total) / process.total) * 100)}%`
            : ''
        statusText.textContent = `Shaders${pct}`
      } else {
        statusText.textContent = 'NV Profile…'
      }
    } else if (starting) {
      statusDot.classList.add('live')
      statusText.textContent = 'Starting…'
    } else if (updateInstalling) {
      statusDot.classList.add('live')
      statusText.textContent = 'Updating…'
    } else if (runtimeBusy) {
      statusDot.classList.add('live')
      statusText.textContent = 'Installing…'
    } else if (outsideGame) {
      statusDot.classList.add('live')
      statusText.textContent = 'Game running'
    } else if (process?.failed) {
      statusDot.classList.add('danger')
      statusText.textContent = 'Last run failed'
    } else if (ready) {
      statusDot.classList.add('ok')
      statusText.textContent = 'Ready to play'
    } else {
      statusDot.classList.add('warn')
      statusText.textContent = 'Setup required'
    }
  }

  const titleEl = el('topbar-title')
  const subTitleEl = el('ps5-sub-title')
  const metaEl = el('topbar-meta')
  if (titleEl && tab === 'Play') titleEl.innerHTML = getPageTitleHtml()
  if (subTitleEl && tab !== 'Play') subTitleEl.innerHTML = getPageTitleHtml()
  if (metaEl) metaEl.textContent = getTopbarSubtitle()
  updateTopbarLiveChip()
  updatePaletteTrigger()

  const isRunning = !!process?.active
  const launchLabel = isRunning
    ? stopping
      ? process?.kind === 'play' ? 'Stopping…' : 'Canceling…'
      : process?.kind === 'play' ? 'Stop' : 'Cancel'
    : starting
      ? 'Starting…'
      : 'Play game'
  const launchDisabled = stopping || starting || runtimeBusy || updateInstalling || (!isRunning && !ready)
  const launchTitle = !isRunning && !ready ? 'Finish setup on the Play page first' : ''
  for (const btnId of ['topbar-launch', 'ps5-quick-play']) {
    const launchBtn = el<HTMLButtonElement>(btnId)
    if (!launchBtn) continue
    launchBtn.innerHTML = `${isRunning ? icons.stop : icons.play}<span>${launchLabel}</span>`
    launchBtn.classList.toggle('is-running', isRunning)
    launchBtn.disabled = launchDisabled
    launchBtn.title = launchTitle
  }

  updateHeroButtons()
  updateShaderDrawer()
  updateNativePrepDrawer()
  updateSyncPill()
  drawUpdateUi()

  for (const btn of document.querySelectorAll<HTMLButtonElement>('[data-process]')) {
    btn.disabled = isBusyProcess() || runtimeBusy || updateInstalling || !config.paths.larpExe
    if (btn.dataset.process === 'shaders') {
      const isNative = config.launch.engine === 'native'
      const span = btn.querySelector('span')
      if (span) span.textContent = isNative ? 'Shader Toolkit' : 'Prepare Shaders'
      btn.title = isNative
        ? 'Open Shader Toolkit (Rebuild, Fix, or Overwrite Native/Classic shaders)'
        : PREPARE_SHADERS_HINT
    }
  }
  for (const btn of document.querySelectorAll<HTMLButtonElement>('[data-runtime]')) {
    btn.disabled = isBusyProcess() || runtimeBusy || updateInstalling || btn.dataset.unavailable === 'true'
  }
  for (const btn of document.querySelectorAll<HTMLButtonElement>('[data-action="install-dlss-fg"]')) {
    btn.disabled = isBusyProcess() || runtimeBusy || updateInstalling || !config.paths.larpExe
  }
  for (const btn of document.querySelectorAll<HTMLButtonElement>('.share-settings button, .ps5-pill, .ps5-undo')) {
    btn.disabled = presetDisabled()
  }
  for (const btn of document.querySelectorAll<HTMLButtonElement>('[data-action="replay-intro"]')) {
    btn.disabled = gameRuns()
  }
}

/* ============================================================================
 * Shared Control Renderers (Clean Flat Hairline Rows)
 * ============================================================================ */

function formatChoiceLabel(value: string): string {
  if (TITLE_CASE[value]) return TITLE_CASE[value]
  if (/^\d+x\d+$/.test(value)) return value.replace('x', '×')
  return value.charAt(0).toUpperCase() + value.slice(1)
}

function isWideSeg(options: SegmentedOption[]): boolean {
  return options.length >= 5 || options.reduce((sum, opt) => sum + opt.label.length, 0) >= 26
}

function renderSegmentedHtml(
  kind: 'setting' | 'option',
  key: string,
  current: string,
  options: SegmentedOption[],
  disabled = false,
): string {
  return `<div class="segmented" role="radiogroup" aria-label="${esc(key)}">${options
    .map(opt => {
      const pressed = opt.matches ? opt.matches.includes(current) : current === opt.value
      const isDisabled = disabled || Boolean(opt.disabled)
      const titleAttr = opt.title ? ` title="${esc(opt.title)}"` : ''
      return `<button type="button" class="seg-btn" data-seg-kind="${kind}" data-seg-key="${esc(key)}" data-seg-value="${esc(opt.value)}" aria-pressed="${pressed}"${titleAttr}${isDisabled ? ' disabled' : ''}>${esc(opt.label)}</button>`
    })
    .join('')}</div>`
}

function formatSliderReadout(
  key: string,
  val: string,
): { text: string; isDefault: boolean; index: number; min: number; max: number; pct: number } {
  if (key === 'upscaler_sharpening') {
    const steps = ['off', '0.1', '0.2', '0.3', '0.4', '0.5', '0.6', '0.7', '0.8', '0.9', '1']
    if (val === 'default') return { text: 'Auto (0.2)', isDefault: true, index: 2, min: 0, max: 10, pct: 20 }
    if (val === 'off') return { text: 'Off', isDefault: false, index: 0, min: 0, max: 10, pct: 0 }
    const idx = Math.max(0, steps.indexOf(val))
    const numeric = Number.parseFloat(val)
    return {
      text: Number.isFinite(numeric) ? numeric.toFixed(1) : val,
      isDefault: false,
      index: idx,
      min: 0,
      max: 10,
      pct: (idx / 10) * 100,
    }
  }
  if (val === 'default') {
    return { text: 'Auto (2.40)', isDefault: true, index: 15, min: 0, max: 30, pct: 50 }
  }
  const num = Number.parseInt(val, 10)
  const clamped = Number.isFinite(num) ? Math.min(30, Math.max(0, num)) : 15
  const gammaVal = (clamped * 0.0533 + 1.6).toFixed(2)
  return {
    text: `${clamped} · ${gammaVal}γ`,
    isDefault: false,
    index: clamped,
    min: 0,
    max: 30,
    pct: (clamped / 30) * 100,
  }
}

function renderResolutionSelectHtml(id: string): string {
  const current = config.launch.resolution
  return `
    <div class="select-wrap">
      <select id="${id}" class="select-native" data-option="resolution">
        <option value="default"${current === 'default' ? ' selected' : ''}>Auto (Desktop)</option>
        ${resolutionOptionsHtml(resolutionChoices(), current)}
      </select>
      <span class="select-chevron">${icons.chevron}</span>
    </div>`
}

/** Sizes under their shape, that of the chosen one first. */
function resolutionOptionsHtml(choices: readonly string[], current: string): string {
  const option = (size: string) => `<option value="${esc(size)}"${current === size ? ' selected' : ''}>${esc(formatChoiceLabel(size))}</option>`
  const chosen = resolutionAspect(current)
  const order = chosen ? [chosen, ...aspectRatios.filter(a => a !== chosen)] : aspectRatios
  return order
    .map(aspect => ({ aspect, sizes: choices.filter(size => resolutionAspect(size) === aspect) }))
    .filter(group => group.sizes.length)
    .map(group => `<optgroup label="${group.aspect}">${group.sizes.map(option).join('')}</optgroup>`)
    .join('')
}

function resolutionChoices(): readonly string[] {
  return definitions.get('resolution')?.choices ?? ['1920x1080', '1280x720']
}

/** Picks a Resolution by its shape; only the Resolution is saved. */
function renderAspectRatioRow(): string {
  const current = resolutionAspect(config.launch.resolution) ?? 'default'
  return `
    <div class="setting-row" data-row-key="aspectRatio">
      <div class="setting-info">
        <div class="setting-label-row">
          <label class="setting-label" for="option-aspectRatio">Aspect ratio</label>
        </div>
        <p class="setting-desc">Shape of the picture. Sets Resolution to the largest size of that shape that fits your screen. For ultrawide in a window, also set Window mode to Windowed.</p>
      </div>
      <div class="setting-control-cell wide">
        <div class="select-wrap">
          <select id="option-aspectRatio" class="select-native" data-option="aspectRatio">
            ${['default', ...aspectRatios].map(a => `<option value="${a}"${current === a ? ' selected' : ''}>${a === 'default' ? 'Auto' : a}</option>`).join('')}
          </select>
          <span class="select-chevron">${icons.chevron}</span>
        </div>
      </div>
    </div>`
}

/** The game asserts at a native render size on Series S, so Native / DLAA is Series X only. */
function isSeriesS(): boolean {
  return config.launch.console === 'series-s'
}

/** A setting's choices as this console can take them. */
function choicesFor(key: string, choices: string[]): string[] {
  return key === 'upscaler_mode' && isSeriesS() ? choices.filter(c => c !== 'native') : choices
}

/** On Series S a saved Native / DLAA becomes Quality. */
function dropNativeOnSeriesS(): void {
  if (isSeriesS() && settingValue('upscaler_mode') === 'native') {
    saveTitleSetting('upscaler_mode', 'quality', 'Upscaler Mode (Native is Series X only)')
  }
}

function renderUpscalerModeSelectHtml(id: string, disabled = false): string {
  const def = definitions.get('upscaler_mode')
  const choices = choicesFor('upscaler_mode', def?.choices ?? ['native', 'ultra quality', 'quality', 'balanced', 'performance', 'ultra performance'])
  const current = settingValue('upscaler_mode')
  const opts: [string, string][] = [
    ['default', 'Auto'],
    ...choices.map(c => [c, formatChoiceLabel(c)] as [string, string]),
  ]
  return `
    <div class="select-wrap">
      <select id="${id}" class="select-native" data-setting="upscaler_mode"${disabled ? ' disabled' : ''}>
        ${opts.map(([v, l]) => `<option value="${esc(v)}"${current === v ? ' selected' : ''}>${esc(l)}</option>`).join('')}
      </select>
      <span class="select-chevron">${icons.chevron}</span>
    </div>`
}

/* ============================================================================
 * PLAY VIEW (First-Run 2-Step Setup OR Ready Quick-Launch + Quick Graphics)
 * ============================================================================ */

// The Play/Stop button lives in the footer (updateChrome); the Play page only shows live stats.
function updateHeroButtons(): void {
  updateHeroLiveReadout()
}

function updateHeroLiveReadout(): void {
  const box = el('hero-telemetry')
  if (!box) return
  const show = !!process?.active && process.kind === 'play'
  box.hidden = !show
  if (!show) return

  const effective = el('telemetry-runtime')
  if (effective) {
    effective.hidden = !runtime.told
    const asyncState = runtime.workers > 5 ? 'off (worker limit)' : runtime.async
    effective.textContent = [
      'Workers ' + (runtime.workers || '…'),
      'Game async ' + asyncState,
      ...(runtime.direct ? ['ReBAR writes active'] : []),
      ...(runtime.ahead ? ['Submit ahead active'] : []),
      ...(runtime.cpuDetile ? ['CPU detiling requested'] : []),
    ].join(' · ')
  }
  const sinceEl = el('telemetry-since')
  const fpsEl = el('telemetry-fps')
  const msEl = el('telemetry-ms')
  if (sinceEl) sinceEl.textContent = telemetry.startedAt ? clockTime(telemetry.startedAt) : '—'
  if (fpsEl) {
    fpsEl.innerHTML = telemetry.fps != null ? `${telemetry.fps.toFixed(1)}<small>fps</small>` : '—'
  }
  if (msEl) {
    msEl.innerHTML = telemetry.frameMs != null ? `${telemetry.frameMs.toFixed(1)}<small>ms</small>` : '—'
  }
}

function updatePreGamePanel(): void {
  const panel = el('pregame-panel')
  if (!panel) return
  const show =
    ((!!process?.active && process.kind === 'play') || starting) &&
    !nativeProgress &&
    telemetry.fps == null
  panel.hidden = !show
  if (!show) return

  const msgEl = el('pregame-stage-msg')
  const timerEl = el('pregame-timer')
  const track = el('pregame-track')
  const fill = el('pregame-fill')
  const cancelBtn = el<HTMLButtonElement>('pregame-cancel')

  const prep = preparationNow()
  let effectivePct: number | null = prePlayPct
  if (msgEl) {
    if (runtimeBusy && runtimeProgress && starting) {
      const hasTotal = runtimeProgress.total != null && runtimeProgress.total > 0
      const dlPct = hasTotal ? Math.min(100, Math.round((runtimeProgress.bytes / runtimeProgress.total!) * 100)) : null
      msgEl.textContent = runtimeProgress.message || prePlayStepText || 'Step 1/3 · Installing missing core runtimes…'
      if (dlPct != null) effectivePct = Math.round(8 + dlPct * 0.62)
    } else if (prePlayStepText && starting) {
      msgEl.textContent = prePlayStepText
    } else if (prep) {
      msgEl.textContent = `Step ${prep.step}/${prep.steps} · ${prep.percent}%`
      effectivePct = prep.percent
    } else {
      msgEl.textContent =
        preGameStage ||
        (config.launch.engine === 'native'
          ? 'Loading Native PC engine & checking shader cache…'
          : 'Launching game window…')
    }
  } else if (prep) {
    effectivePct = prep.percent
  }
  if (timerEl) {
    const started = preGameStartedAt ?? telemetry.startedAt
    timerEl.textContent = started ? formatDuration(Date.now() - started) : '00:00'
  }
  if (track && fill) {
    const det = effectivePct != null
    track.classList.toggle('indeterminate', !det)
    fill.style.width = det ? `${Math.min(100, Math.max(4, effectivePct!))}%` : '38%'
  }
  if (cancelBtn) {
    cancelBtn.disabled = stopping || (!process?.active && !starting)
  }
}

function updateOneClickPanel(): void {
  const panel = el('oneclick-progress-panel')
  if (!panel) return
  panel.hidden = !oneClickBusy
  if (!oneClickBusy) return
  const stepEl = el('oneclick-stage-msg')
  const pctEl = el('oneclick-pct')
  const track = el('oneclick-track')
  const fill = el('oneclick-fill')

  let text = oneClickStep || 'Step 1/3: Checking & installing missing core runtimes…'
  let pct = oneClickPct
  if (runtimeBusy && runtimeProgress) {
    const hasTotal = runtimeProgress.total != null && runtimeProgress.total > 0
    const dlPct = hasTotal ? Math.min(100, Math.round((runtimeProgress.bytes / runtimeProgress.total!) * 100)) : null
    text = runtimeProgress.message || text
    if (dlPct != null) pct = Math.round(dlPct * 0.65)
  }
  if (stepEl) stepEl.textContent = text
  if (pctEl) pctEl.textContent = pct != null ? `${pct}%` : '…'
  if (track && fill) {
    track.classList.toggle('indeterminate', pct == null)
    fill.style.width = pct != null ? `${Math.min(100, Math.max(4, pct))}%` : '38%'
  }
}

function updateOneClickButton(): void {
  const btn = el<HTMLButtonElement>('rs-oneclick-btn')
  if (!btn) return
  const busy = oneClickBusy || runtimeBusy || profileBusy || isBusyProcess() || updateInstalling
  btn.disabled = busy || !config.paths.larpExe
  const missingStandard = standardRuntimes().filter(p => p.status !== 'Verified').length
  const labelEl = el('rs-oneclick-label')
  const badgeEl = el('rs-oneclick-badge')
  if (labelEl) {
    labelEl.textContent = oneClickBusy ? 'Optimizing…' : '1-Click Optimize & Core'
  }
  if (badgeEl) {
    if (oneClickBusy) {
      badgeEl.hidden = true
    } else if (!runtimesChecked || packages.length === 0) {
      badgeEl.hidden = true
    } else if (missingStandard > 0) {
      badgeEl.hidden = false
      badgeEl.className = 'ps5-oneclick-badge is-warn'
      badgeEl.textContent = `${missingStandard} missing`
    } else {
      badgeEl.hidden = false
      badgeEl.className = 'ps5-oneclick-badge'
      badgeEl.textContent = 'Core Ready'
    }
  }
}

async function runOneClickOptimizeAndInstall(): Promise<void> {
  if (oneClickBusy || runtimeBusy || profileBusy || isBusyProcess() || updateInstalling) return
  if (!config.paths.larpExe) {
    setNotice('Set your R&S Studio path first before running 1-Click Optimize.', true)
    return
  }
  oneClickBusy = true
  oneClickStep = 'Step 1/3: Checking & installing missing core runtimes…'
  oneClickPct = null
  setNotice()
  updateChrome()

  try {
    if (!hardware) await detectHardware()
    await refreshRuntimes(false)

    // Step 1/3: Install all missing core runtimes (plus MFG-Unlocker on RTX 40 Ada only).
    const missingStd = standardRuntimes().filter(p => p.status !== 'Verified')
    const wantMfg = isNvidiaGpu() && nvidiaNeedsMfgUnlocker()
    const mfgPkg = packages.find(p => p.id === 'mfg-unlocker')
    const missingMfg = wantMfg && mfgPkg && mfgPkg.status !== 'Verified'

    if (missingStd.length > 0 || missingMfg) {
      runtimeBusy = true
      runtimeRequest++
      runtimeLoading = false
      updateChrome()
      try {
        if (missingStd.length > 0) {
          runtimeProgress = { id: '', message: 'Step 1/3: Checking & installing missing core runtimes…', bytes: 0, total: null }
          updateOneClickPanel()
          packages = await invoke<Package[]>('install_runtimes', { larpExe: config.paths.larpExe, id: null })
        }
        if (missingMfg) {
          runtimeProgress = { id: 'mfg-unlocker', message: 'Installing MFG-Unlocker…', bytes: 0, total: null }
          updateOneClickPanel()
          packages = await invoke<Package[]>('install_runtimes', { larpExe: config.paths.larpExe, id: 'mfg-unlocker' })
        }
        runtimesChecked = true
      } finally {
        runtimeBusy = false
        runtimeProgress = undefined
      }
    }

    // Step 2/3: Enable Native PC + all verified performance/visual optimizations + optimal hardware profile.
    oneClickStep = 'Step 2/3: Applying optimal Native PC & hardware profile…'
    oneClickPct = 75
    updateOneClickPanel()

    const profileId: HardwareProfileCard['id'] = recommendedProfileId() ?? 'ps5_pro'
    const reply = await invoke<HardwareProfileReply>('apply_hardware_profile', { config, profileId })
    values = reply.values
    config = reply.config
    hasSettingsBackup = true
    activeProfileId = reply.config.hardwareProfile || profileId

    config.launch.engine = 'native'
    config.launch.anisoAll = true
    config.launch.rcasTiled = true
    config.launch.sunLeafShadows = true
    config.launch.lightingSplit = 'on'
    config.launch.asyncBvhBuilds = 'on'
    config.launch.keepModJobHooks = true
    config.launch.cpuProfile = 'auto'
    config.launch.useMfgUnlocker = wantMfg
    await saveConfig()

    // Step 3/3: Clear stale DLSS 5 lock if present & apply safe auto-fixes.
    oneClickStep = 'Step 3/3: Running PC setup auto-fixes & syncing settings…'
    oneClickPct = 92
    updateOneClickPanel()
    if (nrLockActive) {
      await invoke<boolean>('clear_nr_session_lock').catch(() => false)
      nrLockActive = false
    }
    await Promise.all([refreshReady(), refreshMfgStatus(), refreshSetup()])
    oneClickPct = 100
    updateOneClickPanel()
    setNotice('All core runtimes installed & optimal Native PC settings applied!')
  } catch (error) {
    setNotice(error, true)
  } finally {
    oneClickBusy = false
    oneClickStep = ''
    oneClickPct = null
    updateFactsBar()
    if (tab === 'Play') renderPane()
    else if (tab === 'Settings') drawSettingsTabContent()
    updateChrome()
  }
}

function updateShaderDrawer(): void {
  const drawer = el('shader-drawer')
  if (!drawer) return
  const show = !!process?.active && process.kind === 'shaders' && !nativeProgress
  drawer.hidden = !show
  if (!show || !process) return

  const msgEl = el('shader-msg')
  const pctEl = el('shader-pct')
  const track = el('shader-track')
  const fill = el('shader-fill')
  const cTrans = el('shader-c-translated')
  const cCached = el('shader-c-cached')
  const cPipes = el('shader-c-pipelines')
  const cElapsed = el('shader-c-elapsed')
  const cancelBtn = el<HTMLButtonElement>('shader-cancel')

  const done = process.done ?? shaderStats.translated
  const total = process.total ?? shaderStats.total
  const hasDeterminate = done != null && total != null && total > 0
  const pct = hasDeterminate ? Math.min(100, Math.round((Math.min(done, total) / total) * 100)) : null

  if (msgEl) {
    if (hasDeterminate) {
      msgEl.textContent = `Translating shaders · ${done.toLocaleString()} / ${total.toLocaleString()}`
    } else if (!process.message || /^preparing shaders$/i.test(process.message.trim()) || /^starting/i.test(process.message.trim())) {
      msgEl.textContent = 'Scanning game shader archives (~1–2 min on first pass)…'
    } else {
      msgEl.textContent = process.message
    }
  }
  if (cancelBtn) cancelBtn.disabled = stopping

  if (pctEl) pctEl.textContent = pct != null ? `${pct}%` : '…'
  if (track && fill) {
    track.classList.toggle('indeterminate', !hasDeterminate)
    fill.style.width = pct != null ? `${pct}%` : '34%'
  }

  if (cTrans) {
    cTrans.textContent =
      done != null && total != null ? `${done.toLocaleString()} / ${total.toLocaleString()}` : done != null ? done.toLocaleString() : '—'
  }
  if (cCached) cCached.textContent = shaderStats.cached != null ? shaderStats.cached.toLocaleString() : '—'
  if (cPipes) cPipes.textContent = shaderStats.pipelines != null ? shaderStats.pipelines.toLocaleString() : '—'
  if (cElapsed) {
    cElapsed.textContent = telemetry.startedAt ? formatDuration(Date.now() - telemetry.startedAt) : '00:00'
  }
}

function updateNativePrepDrawer(): void {
  const drawer = el('native-prep-drawer')
  if (!drawer) return
  const np = nativeProgress
  const show = !!np && !!process?.active && (process.kind === 'play' || process.kind === 'shaders')
  drawer.hidden = !show
  if (!show || !np) return

  const titleEl = el('native-prep-title')
  const stepEl = el('native-prep-step')
  const aboutEl = el('native-prep-about')
  const pctEl = el('native-prep-pct')
  const track = el('native-prep-track')
  const fill = el('native-prep-fill')
  const countEl = el('native-prep-count')
  const doingEl = el('native-prep-doing')
  const playAboutEl = el('native-prep-play-about')
  const playBtn = el<HTMLButtonElement>('native-prep-play')
  const cancelBtn = el<HTMLButtonElement>('native-prep-cancel')

  if (titleEl) titleEl.textContent = np.title || 'Preparing the native version'
  if (stepEl) stepEl.textContent = np.stepLine || ''
  if (aboutEl) {
    aboutEl.textContent = np.about || ''
    aboutEl.hidden = !np.about
  }
  if (pctEl) pctEl.textContent = np.indeterminate ? '…' : `${np.percent}%`
  if (track && fill) {
    track.classList.toggle('indeterminate', np.indeterminate)
    fill.style.width = np.indeterminate ? '34%' : `${Math.min(100, Math.max(0, np.percent))}%`
  }
  if (countEl) countEl.textContent = np.countLine || ''
  if (doingEl) {
    doingEl.textContent = np.doingLine || ''
    doingEl.hidden = !np.doingLine
  }
  if (playBtn) {
    playBtn.hidden = !np.canPlayNow
    playBtn.textContent = nativeActionSent === 'play' ? 'Starting…' : np.playLabel || 'Play now'
    playBtn.disabled = nativeActionSent !== null || stopping
  }
  if (playAboutEl) {
    playAboutEl.textContent = np.playAbout || ''
    playAboutEl.hidden = !np.playAbout || np.begins
  }
  if (cancelBtn) {
    cancelBtn.hidden = np.begins
    cancelBtn.disabled = nativeActionSent === 'quit' || stopping
  }
}

function renderFirstRunSetup(): string {
  const step1Done = pathStates.gameDir.state === 'ok'
  const step2Done = pathStates.larpExe.state === 'ok'
  const extraIssue =
    pathStates.dataDir.state !== 'ok'
      ? `Data directory: ${pathStates.dataDir.detail}`
      : pathStates.cacheDir.state !== 'ok'
        ? `Cache directory: ${pathStates.cacheDir.detail}`
        : ''

  return `
    <section class="onboarding-card" aria-label="First-time setup">
      <ol class="setup-steps">
        <li class="setup-step ${step1Done ? 'done' : 'now'}">
          <span class="step-num">${step1Done ? icons.check : '1'}</span>
          <div class="step-copy">
            <strong>Choose your game folder</strong>
            <small class="${pathStates.gameDir.state === 'error' ? 'bad' : ''}">${esc(
              step1Done ? config.paths.gameDir : pathStates.gameDir.state === 'error' ? pathStates.gameDir.detail : 'Folder containing game_scarlett_master.exe',
            )}</small>
          </div>
          <button type="button" class="btn ${step1Done ? 'sm' : 'primary sm'}" data-pick="gameDir">
            ${icons.folder}<span>${step1Done ? 'Change' : 'Choose Folder'}</span>
          </button>
        </li>
        <li class="setup-step ${step2Done ? 'done' : step1Done ? 'now' : ''}">
          <span class="step-num">${step2Done ? icons.check : '2'}</span>
          <div class="step-copy">
            <strong>Locate rinphetamin.exe</strong>
            <small class="${pathStates.larpExe.state === 'error' ? 'bad' : ''}">${esc(
              step2Done ? config.paths.larpExe : pathStates.larpExe.state === 'error' ? pathStates.larpExe.detail : 'Found automatically when placed beside the launcher',
            )}</small>
          </div>
          <button type="button" class="btn ${step2Done ? 'sm' : step1Done ? 'primary sm' : 'sm'}" data-pick="larpExe">
            ${icons.folder}<span>${step2Done ? 'Change' : 'Browse'}</span>
          </button>
        </li>
      </ol>
      ${
        extraIssue
          ? `<div class="setup-extra-issue">
              <span class="dot warn"></span>
              <span>${esc(extraIssue)}</span>
              <button type="button" class="link-btn" data-jump-settings="game">Fix in Game &amp; Paths</button>
            </div>`
          : ''
      }
    </section>`
}

function renderMfgBannerOnPlay(): string {
  if (!isNvidiaGpu() || !nvidiaNeedsMfgUnlocker()) return ''
  const stack = dlssFgStackState()
  const fgVal = settingValue('frame_generation')
  const fgActive = fgVal !== 'default' && fgVal !== 'off'
  const genVal = settingValue('frame_generator')
  const usingDlssFg = fgActive && genVal !== 'fsr' && genVal !== 'xess'

  if (!stack.checked) return ''

  if (stack.streamlineReady && stack.mfgReady) {
    const enabled = config.launch.useMfgUnlocker
    return `
      <div class="mfg-inline-bar">
        <div class="mfg-inline-info">
          <span class="dot ${enabled ? 'ok' : 'hollow'}"></span>
          <span>
            <strong>MFG-Unlocker v1.7.3</strong>
            <span class="mfg-inline-sub">${
              enabled
                ? usingDlssFg
                  ? 'Active · DLSS Frame Gen unlocked for RTX 20/30/40'
                  : 'Ready · unlocks DLSS Frame Gen (2×–4×) on RTX 20/30/40'
                : 'Installed but turned off'
            }</span>
          </span>
        </div>
        <div class="mfg-inline-actions">
          ${
            !usingDlssFg
              ? `<button type="button" class="btn sm" data-action="apply-best-preset">Enable DLSS FG 2×</button>`
              : ''
          }
          <label class="switch" title="Toggle built-in MFG-Unlocker">
            <input type="checkbox" data-option="useMfgUnlocker"${enabled ? ' checked' : ''}>
            <span class="switch-track"></span>
          </label>
        </div>
      </div>`
  }

  return `
    <div class="mfg-inline-bar is-missing">
      <div class="mfg-inline-info">
        <span class="dot warn"></span>
        <span>
          <strong>Unlock Native DLSS Frame Generation</strong>
          <span class="mfg-inline-sub">Install Streamline + built-in MFG-Unlocker (RTX 20/30/40) — much cleaner than FSR FG.</span>
        </span>
      </div>
      <div class="mfg-inline-actions">
        <button type="button" class="btn sm primary" data-action="install-dlss-fg">
          ${icons.download}<span>Install &amp; Unlock</span>
        </button>
      </div>
    </div>`
}

function renderXessBannerOnPlay(): string {
  if (!runtimesChecked) return ''
  const up = settingValue('upscaler')
  const fg = settingValue('frame_generation')
  const fgActive = fg !== 'default' && fg !== 'off'
  const gen = settingValue('frame_generator')
  const wantsXess = up === 'xess' || (fgActive && gen === 'xess')
  if (!wantsXess) return ''
  const missing = packages.some(pkg => pkg.id === 'xess' && pkg.status === 'Missing')
  if (!missing) return ''
  const unavailable = !config.paths.larpExe
  const disabled = unavailable || runtimeBusy || isBusyProcess() || updateInstalling
  return `
    <div class="mfg-inline-bar is-missing">
      <div class="mfg-inline-info">
        <span class="dot warn"></span>
        <span>
          <strong>Intel XeSS 3.0.2 Runtime Required</strong>
          <span class="mfg-inline-sub">Download verified Intel XeSS SR + Frame Gen + XeLL DLLs in one click.</span>
        </span>
      </div>
      <div class="mfg-inline-actions">
        <button type="button" class="btn sm primary" data-runtime="xess" data-unavailable="${unavailable}"${disabled ? ' disabled' : ''}>
          ${icons.download}<span>Install XeSS</span>
        </button>
      </div>
    </div>`
}

function renderQuickGraphicsInner(): string {
  const up = settingValue('upscaler')
  const fg = settingValue('frame_generation')
  const fgOff = fg === 'default' || fg === 'off'
  const gen = settingValue('frame_generator')
  const native = config.launch.engine === 'native'
  const mfg = fg === '3x' || fg === '4x' ? nativeMfg() : undefined

  const row = (label: string, hint: string, control: string): string => `
      <div class="quick-item">
        <div class="quick-copy">
          <span class="quick-label">${label}</span>
          <small class="quick-hint">${hint}</small>
        </div>
        <div class="quick-pair">${control}</div>
      </div>`

  return `
    <div class="quick-grid">
      <div class="quick-item native-switch" data-engine="${native ? 'native' : 'classic'}">
        <div class="quick-copy">
          <label class="quick-label" for="quick-engine">Experimental: Native PC renderer</label>
          <small class="quick-hint">A Windows program made from your own copy of the game. Its first start can take half an hour or more.</small>
        </div>
        <div class="quick-pair">
          <label class="switch">
            <input id="quick-engine" type="checkbox" data-option="engine"${native ? ' checked' : ''}>
            <span class="switch-track"></span>
          </label>
          <small class="quick-hint engine-state">${native ? 'Native' : 'Classic'}</small>
        </div>
      </div>
      ${row(
        'Console profile',
        'Which Xbox the game runs as. Series S asks less of the GPU. PS5 Pro applies a tuned 60 FPS RTX preset. With 12 GB of VRAM or more it turns on Max Ray Tracing.',
        renderSegmentedHtml('option', 'console', config.launch.console, [
          { value: 'series-s', label: 'Series S' },
          { value: 'series-x', label: 'Series X' },
        ]) + renderPs5ProPill(),
      )}
      ${row('Resolution', 'Size of the game window.', renderResolutionSelectHtml('quick-resolution'))}
      ${row(
        'Upscaler',
        'Draws at a lower resolution and upscales the picture.',
        renderSegmentedHtml('setting', 'upscaler', up, segmentedTitleControls.upscaler) +
          renderUpscalerModeSelectHtml('quick-upscaler-mode', up === 'off'),
      )}
      ${row(
        'Frame generation',
        !fgOff && gen === 'xess' && !isIntelGpu()
          ? 'Intel XeSS runs at 2× on NVIDIA/AMD (3×/4× require Intel Arc).'
          : !fgOff && gen === 'fsr'
            ? 'AMD FSR inserts 1 generated frame (2×) on any GPU.'
            : mfg
              ? nativeMfgTexts[mfg]
              : 'Inserts generated frames between rendered ones.',
        renderSegmentedHtml('setting', 'frame_generation', fg, frameGenerationOptions()) +
          renderSegmentedHtml('setting', 'frame_generator', gen, segmentedTitleControls.frame_generator, fgOff),
      )}
      ${row(
        'FPS cap',
        'Highest frame rate the game runs at.',
        renderSegmentedHtml('setting', 'frame_rate', settingValue('frame_rate'), segmentedTitleControls.frame_rate),
      )}
      <div class="quick-item quick-item-engine">
        <div class="quick-copy">
          <span class="quick-label">R&amp;S Studio Core Optimizations · by rinphetamin</span>
          <small class="quick-hint">Hybrid P/E-core scheduling · Zero-freeze RR · RAM PSO cache · Native 3D mouse-look fix</small>
        </div>
        <div class="quick-pair">
          <span class="studio-engine-badge"><span class="dot ok"></span>Active</span>
          <button type="button" class="btn sm" data-jump-settings="advanced">Configure</button>
        </div>
      </div>
    </div>
    ${renderXessBannerOnPlay()}
    ${renderMfgBannerOnPlay()}`
}

function renderNrVramWarningOnPlay(): string {
  if (!isNrEnabled()) return ''
  const vramGb = hardware?.vramBytes != null ? hardware.vramBytes / 1024 ** 3 : null
  if (vramGb == null || vramGb >= 15.5) return ''
  return `
    <div class="play-banner is-warn" role="status">
      <div class="play-banner-copy">
        <strong>High VRAM usage detected (${vramGb.toFixed(1)} GiB VRAM)</strong>
        <p>DLSS 5 Neural Rendering uses ~2 GB extra VRAM and causes severe lag (8–12 FPS) or DXGI_ERROR_DEVICE_HUNG (0x887A0006) on 6–12 GB GPUs.</p>
      </div>
      <div class="play-banner-actions">
        <button type="button" class="btn sm primary" data-action="disable-neural-rendering"><span>Turn off Neural Rendering</span></button>
      </div>
    </div>`
}

function renderHeavyRtBannerOnPlay(): string {
  if (!config?.paths?.dataDir || !settingsLoadedOnce) return ''
  const vramGb = gpuVramGb()
  if (vramGb <= 0 || vramGb > 12.5) return ''
  const triggers: string[] = []
  if (settingValue('full_reflections') === 'on') triggers.push('Full-detail reflections')
  if (config.launch.rtFarObjects) triggers.push('RT far objects')
  const upMode = settingValue('upscaler_mode')
  if (isHighResActive() && (upMode === 'ultra quality' || upMode === 'native')) {
    triggers.push(`Upscaler (${formatChoiceLabel(upMode)})`)
  }
  const streamQ = settingValue('texture_streaming_quality')
  if (vramGb <= 8.5 && (streamQ === 'high' || streamQ === 'ultra')) {
    triggers.push(`Texture Streaming (${formatChoiceLabel(streamQ)})`)
  }
  if (!triggers.length) return ''
  return `
    <div class="callout" role="status">
      <div class="callout-body">
        <span class="callout-icon">${icons.info}</span>
        <p class="callout-text"><strong>Heavy RT / Upscale detected (${vramGb.toFixed(1)} GiB VRAM):</strong> <code data-no-i18n>${esc(triggers.join(' · '))}</code> can cut base FPS sharply on ≤12 GB GPUs.</p>
      </div>
      <div class="callout-actions">
        <button type="button" class="btn sm primary" data-action="optimize-heavy-rt"${heavyRtOptimizing ? ' disabled' : ''}>
          <span>${heavyRtOptimizing ? 'Optimizing…' : 'Optimize heavy RT/Upscale (1-click)'}</span>
        </button>
      </div>
    </div>`
}

function renderLowVramWarningOnPlay(): string {
  const vramGb = hardware?.vramBytes != null ? hardware.vramBytes / 1024 ** 3 : null
  if (vramGb == null || vramGb <= 0 || vramGb >= 9.3) return ''
  const is6g = vramGb < 7
  const risks: string[] = []
  if (settingValue('ray_reconstruction') === 'on') risks.push('Ray Reconstruction')
  const streamQ = settingValue('texture_streaming_quality')
  if (streamQ === 'high' || streamQ === 'ultra') risks.push(`Texture Streaming (${streamQ})`)
  if (is6g && config.launch.console === 'series-x') risks.push('Series X 6.09 GiB pool')
  const maxSafeStream = is6g ? 2400 : 3800
  if (config.launch.streamBudget != null && config.launch.streamBudget > maxSafeStream) {
    risks.push(`Stream Budget ${config.launch.streamBudget} MiB`)
  }
  if (config.launch.keptMipsMb != null && config.launch.keptMipsMb >= 1024) {
    risks.push(`Kept Mips ${config.launch.keptMipsMb} MiB`)
  }
  if (!risks.length) return ''
  return `
    <div class="play-banner is-warn" role="status">
      <div class="play-banner-copy">
        <strong>VRAM overflow risk (${vramGb.toFixed(1)} GiB VRAM)</strong>
        <p><span>Settings above safe ${is6g ? '6 GB' : '8 GB'} VRAM limits</span> (<code data-no-i18n>${esc(risks.join(', '))}</code>) <span>can spill into shared RAM and drop FPS below 15. Apply the recommended low-VRAM preset for smooth frame pacing.</span></p>
      </div>
      <div class="play-banner-actions">
        <button type="button" class="btn sm primary" data-action="apply-safe-vram-preset"><span>Apply safe VRAM preset</span></button>
      </div>
    </div>`
}

function updateQuickGraphics(): void {
  const host = el('quick-graphics-body')
  if (host) host.innerHTML = renderQuickGraphicsInner()
  const actHost = el('ps5-activity-host')
  if (actHost) actHost.innerHTML = renderPlayActivityCards()
  const heavyHost = el('heavy-rt-banner-host')
  if (heavyHost) heavyHost.innerHTML = renderHeavyRtBannerOnPlay()
  updateEasyHome()
  syncNrLockCallout()
  updateChrome()
}

function renderFactsBarInner(): string {
  if (!config?.paths) return ''
  const gpuShort = compactGpuName(hardware?.gpu)
  const vram = hardware?.vramBytes != null ? formatBytes(hardware.vramBytes) : ''
  const gpuLine = vram ? `${gpuShort} · ${vram}` : gpuShort
  const cpuRaw = hardware?.cpu?.name
    ? hardware.cpu.name
        .replace(/\(R\)|\(TM\)|Processor|CPU|@.*/gi, '')
        .replace(/^\d+(?:st|nd|rd|th)\s+Gen\s+/i, '')
        .replace(/\bIntel\s+/i, '')
        .replace(/\s+/g, ' ')
        .trim()
    : ''
  const cpuThreads = hardware?.cpu?.logicalCores ? `${hardware.cpu.logicalCores}T` : ''
  const cpuShort = cpuRaw ? (cpuThreads ? `${cpuRaw.slice(0, 22)} · ${cpuThreads}` : cpuRaw.slice(0, 26)) : '—'
  const ramGb = hardware?.ramBytes ? `${Math.round(hardware.ramBytes / 1024 ** 3)} GB` : '—'
  const dispText =
    hardware?.displayWidth && hardware?.displayHeight
      ? `${hardware.displayWidth}×${hardware.displayHeight}`
      : '—'
  const up = displayToken(settingValue('upscaler'))
  const fg = settingValue('frame_generation')
  const gen = displayToken(settingValue('frame_generator'))
  const optiTag =
    optiStatus?.blockedByFile
      ? ' (blocked)'
      : optiStatus && optiStatus.missingRuntimes.length > 0
        ? ' (missing core)'
        : ''
  const pipeText =
    fg === 'off' || fg === 'default'
      ? up
      : config.launch.optiscalerXefg
        ? `${up} · OptiScaler XeFG ${config.launch.optiscalerXefgMultiplier ?? 2}×${optiTag}`
        : gen.toLowerCase() === 'xess' && (fg === '3x' || fg === '4x') && !isIntelGpu()
          ? `${up} · ${gen} ${formatChoiceLabel(fg)} (expected 2×)`
          : `${up} · ${gen} ${formatChoiceLabel(fg)}`
  const verifiedCount = standardRuntimes().filter(p => p.status === 'Verified').length
  const totalCount = standardRuntimes().length || 10
  const missingCount = Math.max(0, totalCount - verifiedCount)
  const rtOk = runtimesChecked && missingCount === 0
  const rtLabel = !runtimesChecked
    ? 'Checking…'
    : rtOk
      ? 'All runtimes ready'
      : `${missingCount} missing`

  return `
    <div class="rs-hud-top">
      <span class="rs-hud-kicker">System</span>
      <button type="button" class="rs-hud-rt${rtOk ? ' is-ok' : runtimesChecked ? ' is-warn' : ''}" data-tab="Runtimes">
        <span class="dot ${!runtimesChecked ? 'hollow' : rtOk ? 'ok' : 'warn'}"></span>
        <span>${esc(rtLabel)}</span>
      </button>
    </div>
    <div class="rs-hud-gpu" title="${esc(hardware?.gpu ?? '')}" data-no-i18n>${esc(gpuLine)}</div>
    <div class="rs-hud-specs">
      <div class="rs-hud-spec" title="${esc(hardware?.cpu?.name ?? '')}">
        <span class="ps5-tm-k">CPU</span>
        <strong class="rs-hud-val" data-no-i18n>${esc(cpuShort)}</strong>
      </div>
      <div class="rs-hud-spec">
        <span class="ps5-tm-k">RAM</span>
        <strong class="rs-hud-val" data-no-i18n>${esc(ramGb)}</strong>
      </div>
      <div class="rs-hud-spec">
        <span class="ps5-tm-k">Display</span>
        <strong class="rs-hud-val" data-no-i18n>${esc(dispText)}</strong>
      </div>
    </div>
    <button type="button" class="rs-hud-pipe" data-tab="Settings">
      <span class="ps5-tm-k">Pipeline</span>
      <span class="rs-hud-pipe-val" data-no-i18n>${esc(pipeText)}</span>
    </button>`
}

function updateFactsBar(): void {
  const bar = el('play-facts')
  if (bar) bar.innerHTML = renderFactsBarInner()
}

interface HardwareProfileCard {
  id: 'low' | 'medium' | 'ps5_pro' | 'ultra'
  name: string
  vram: string
  desc: string
  meta: string
}

const HARDWARE_PROFILES: readonly HardwareProfileCard[] = [
  {
    id: 'low',
    name: 'Low · Smooth',
    vram: '6–8 GB VRAM',
    desc: 'High FPS on entry GPUs while preserving crisp textures & clean lighting.',
    meta: 'Performance · 60 FPS target · Zero heavy RT',
  },
  {
    id: 'medium',
    name: 'Medium · Balanced',
    vram: '8–11 GB VRAM',
    desc: 'Best beauty-to-FPS balance for 1080p–1440p mid-range graphics cards.',
    meta: 'Balanced · Crisp reflections · Tuned LOD',
  },
  {
    id: 'ps5_pro',
    name: 'High · Tuned',
    vram: '12–16 GB VRAM',
    desc: 'Tuned 60 FPS RTX preset with clean RCAS sharpening & minimal ghosting.',
    meta: 'Quality · 1440p–3440×1440 · Recommended',
  },
  {
    id: 'ultra',
    name: 'Ultra · Extreme',
    vram: '16–24+ GB VRAM',
    desc: 'Maximum draw distance, lighting, ray tracing & Reflex Boost for flagship GPUs.',
    meta: 'Max fidelity · Full RTX · High streaming',
  },
]

function recommendedProfileId(): HardwareProfileCard['id'] | null {
  if (hardware?.vramBytes == null) return null
  const gb = hardware.vramBytes / 1024 ** 3
  if (gb >= 20) return 'ultra'
  if (gb >= 11) return 'ps5_pro'
  if (gb >= 7) return 'medium'
  return 'low'
}

function vramTierLabel(vramBytes: number | null | undefined): string {
  if (!vramBytes || vramBytes <= 0) return 'Auto VRAM'
  const gb = vramBytes / 1024 ** 3
  if (gb < 7) return '6 GB VRAM'
  if (gb < 9.3) return '8 GB VRAM'
  if (gb < 11) return '10 GB VRAM'
  if (gb < 14) return '12 GB VRAM'
  if (gb < 20) return '16 GB VRAM'
  return '24+ GB VRAM'
}

function currentHomeMode(): 'easy' | 'advanced' {
  return config?.homeMode === 'advanced' ? 'advanced' : 'easy'
}

function syncAppHomeMode(): void {
  const mode = currentHomeMode()
  const frame = el('app-frame')
  if (frame) frame.dataset.homeMode = mode
  document.querySelectorAll<HTMLButtonElement>('.ps5-mode-btn[data-home-mode]').forEach(btn => {
    const active = btn.dataset.homeMode === mode
    btn.classList.toggle('is-active', active)
    btn.setAttribute('aria-selected', String(active))
  })
  if (mode === 'easy' && (tab === 'Setup' || tab === 'Settings' || tab === 'Runtimes')) {
    selectTab('Play')
  }
}

let settingWarnings: SettingWarning[] = []
let settingsWarnReq = 0

function friendlySettingName(key: string): string {
  const map: Record<string, string> = {
    path_tracing: 'Path Tracing',
    standalone_rtao: 'Standalone RTAO',
    ray_reconstruction: 'Ray Reconstruction',
    neural_rendering: 'DLSS 5 Neural Rendering',
    upscaler_mode: 'Mức Upscaler',
    texture_quality: 'Chất lượng Texture',
    texture_detail: 'Độ chi tiết Texture',
    texture_streaming_quality: 'Streaming Texture',
    frame_generation: 'Tạo khung hình (FG)',
    frame_generator: 'Bộ tạo khung hình',
    bvh_quality: 'Chất lượng BVH',
    full_reflections: 'Phản chiếu RT đầy đủ',
    rtFarObjects: 'Vật thể động RT xa',
    optiscalerXefg: 'OptiScaler XeFG',
    optiscalerXefgMultiplier: 'Hệ số nhân OptiScaler XeFG',
  }
  return map[key] ?? definitions.get(key)?.label ?? key
}

function renderSettingsWarningsBannerHtml(list: SettingWarning[] = settingWarnings): string {
  if (!list.length) return ''
  const hasDanger = list.some(w => w.severity === 'danger')
  return `
    <div class="rs-setting-warn-banner${hasDanger ? ' has-danger' : ''}" id="rs-setting-warn-banner" role="status">
      <div class="rs-setting-warn-banner-title"><span>Khuyến nghị</span> · ${list.length} <span>tùy chỉnh vượt ngưỡng (không khóa)</span></div>
      ${list
        .map(w => {
          const cls = w.severity === 'danger' ? ' is-danger' : w.severity === 'info' ? ' is-info' : ''
          return `<div class="rs-setting-warn-item"><span class="rs-setting-warn-badge${cls}">${esc(friendlySettingName(w.key))}</span><span>${esc(w.message)}</span></div>`
        })
        .join('')}
    </div>`
}

function syncSettingsWarningsDom(): void {
  const html = renderSettingsWarningsBannerHtml()
  for (const id of ['easy-warnings-slot', 'settings-warnings-slot']) {
    const slot = el(id)
    if (slot) slot.innerHTML = html
  }
}

async function refreshSettingsWarnings(): Promise<void> {
  if (!config?.paths?.dataDir) return
  const req = ++settingsWarnReq
  try {
    const list = await invoke<SettingWarning[]>('audit_settings_warnings', {
      dataDir: config.paths.dataDir,
      resolution: config.launch.resolution || '1920x1080',
      optiscalerXefg: Boolean(config.launch.optiscalerXefg),
      optiscalerMult: Number(config.launch.optiscalerXefgMultiplier ?? 2),
      ramBytes: Number(hardware?.ramBytes ?? 0),
    })
    if (req !== settingsWarnReq) return
    settingWarnings = Array.isArray(list) ? list : []
    syncSettingsWarningsDom()
  } catch {
    // Non-fatal: keep previous warnings.
  }
}

let vramEstimateReq = 0
async function refreshEstimatedVram(): Promise<void> {
  if (!hardware || !config?.paths) return
  const req = ++vramEstimateReq
  void refreshSettingsWarnings()
  try {
    const est = await invoke<number>('estimate_vram', { config, values })
    if (req !== vramEstimateReq || !hardware) return
    hardware.estimatedVramMib = est
    syncEasyVramMeter()
  } catch {
    // Non-fatal: keep previous estimate.
  }
}

function syncEasyVramMeter(): void {
  const fill = el('easy-vram-bar')
  const text = el('easy-vram-text')
  const pill = el('easy-vram-pill')
  const ps5Fill = el('ps5-vram-bar')
  const ps5Text = el('ps5-vram-label')
  if (!fill && !text && !pill && !ps5Fill && !ps5Text) return
  const estMib = hardware?.estimatedVramMib
  const totalBytes = hardware?.vramBudgetBytes || hardware?.vramBytes || 0
  const budgetMib = totalBytes > 0 ? Math.round(totalBytes / 1048576) : 0
  if (estMib == null || budgetMib <= 0) {
    if (text) text.textContent = 'Calculating…'
    if (fill) fill.style.width = '0%'
    if (ps5Text) ps5Text.textContent = 'Calculating…'
    if (ps5Fill) ps5Fill.style.width = '0%'
    return
  }
  const pct = Math.max(4, Math.min(100, Math.round((estMib / budgetMib) * 100)))
  const tone = pct >= 95 ? 'bad' : pct >= 82 ? 'warn' : 'ok'
  const label = `${(estMib / 1024).toFixed(1)} / ${(budgetMib / 1024).toFixed(1)} GiB`
  if (fill) {
    fill.style.width = `${pct}%`
    fill.className = `easy-vram-fill is-${tone}`
  }
  if (text) {
    text.textContent = label
  }
  if (ps5Fill) {
    ps5Fill.style.width = `${pct}%`
  }
  if (ps5Text) {
    ps5Text.textContent = label
  }
  if (pill) {
    pill.className = `easy-vram-pill is-${tone}`
    pill.textContent = tone === 'ok' ? 'VRAM headroom' : tone === 'warn' ? 'Near budget' : 'Over budget'
  }
}

function updateEasyHome(): void {
  const host = el('easy-home-host')
  if (host) host.innerHTML = renderEasyHome()
}

function updateHardwareProfiles(): void {
  const host = el('rs-profiles-host')
  if (host) host.innerHTML = renderHardwareProfilesCard()
  const actHost = el('ps5-activity-host')
  if (actHost) actHost.innerHTML = renderPlayActivityCards()
  updateEasyHome()
}

function renderHardwareProfilesCard(): string {
  const rec = recommendedProfileId()
  const tiles = HARDWARE_PROFILES.map(p => {
    const isActive = activeProfileId === p.id
    const isRec = rec === p.id
    const badge = isActive
      ? '<span class="rs-profile-badge is-rec">Active</span>'
      : isRec
        ? '<span class="rs-profile-badge is-rec">Recommended</span>'
        : ''
    return `
      <button type="button" class="rs-profile-tile${isActive ? ' is-active' : ''}" data-hw-profile="${p.id}"${profileBusy ? ' disabled' : ''}>
        <div class="rs-profile-top">
          <span class="rs-profile-name">${p.name}</span>
          ${badge}
        </div>
        <span class="rs-profile-vram">${p.vram}</span>
        <span class="rs-profile-desc">${p.desc}</span>
        <span class="rs-profile-meta">${p.meta}</span>
      </button>`
  }).join('')
  const undoBtn = hasSettingsBackup
    ? `<button type="button" class="btn sm ghost" data-action="restore-settings-backup" title="Restore previous settings">↺ Restore previous</button>`
    : ''
  return `
      <section class="rs-profile-card" aria-label="Hardware graphics profiles">
        <div class="section-head">
          <h2 class="section-title">Hardware Graphics Profiles</h2>
          <div class="rs-viethoa-actions">
            ${undoBtn}
            <button type="button" class="link-btn" data-jump-settings="graphics"><span>Fine-tune</span>${icons.arrowRight}</button>
          </div>
        </div>
        <div class="rs-profile-grid">${tiles}</div>
      </section>`
}

function vietHoaLabel(vh?: VietHoaStatus): string {
  if (vh?.updateAvailable) return `VietHoa · Có bản mới ${vh.versionLabel}`
  if (vh?.repair) return 'VietHoa · Repair'
  if (!vh?.installed) return 'Install VietHoa'
  if (!vh.enabled) return 'VietHoa: Off'
  return 'VietHoa · Enabled'
}

function renderVietHoaCard(): string {
  const vh = vietHoaStatus
  const countText = (vh?.stringCount ?? 579495).toLocaleString('en-US')
  let pill = '<span class="readiness-pill"><span class="dot hollow"></span><span>Checking…</span></span>'
  let sub = `Community Vietnamese pack · ${countText} lines with unified Jason & Lucia pronouns.`
  let actions = ''
  if (vh) {
    if (vh.updateAvailable) {
      const fromVer = vh.installedVersion ? `${vh.installedVersion} → ${vh.versionLabel}` : vh.reason
      pill = `<span class="readiness-pill"><span class="dot live"></span><span>${vietHoaBusy ? 'Đang cập nhật…' : 'Có bản mới'}</span></span>`
      sub = `${fromVer} · ${vh.dtxCount} DTX + font`
      actions = `<button type="button" class="btn sm primary" data-action="viethoa-install"${vietHoaBusy ? ' disabled' : ''}>${icons.download}<span>${vietHoaBusy ? 'Updating VietHoa…' : 'Update VietHoa'}</span></button>`
      if (vh.installed) {
        actions += `
        <button type="button" class="btn sm" data-action="viethoa-toggle"${vietHoaBusy || (vh.dllEnabled && !vh.enabled) ? ' disabled' : ''}>${vh.dllEnabled ? 'Disable' : 'Enable'}</button>
        <button type="button" class="btn sm ghost" data-action="viethoa-remove"${vietHoaBusy ? ' disabled' : ''}>Remove</button>`
      }
    } else if (vh.repair) {
      pill = '<span class="readiness-pill"><span class="dot warn"></span><span>Repair needed</span></span>'
      sub = vh.reason
      actions = `<button type="button" class="btn sm primary" data-action="viethoa-install"${vietHoaBusy ? ' disabled' : ''}>Repair VietHoa</button>`
    } else if (vh.installed && vh.enabled) {
      pill = '<span class="readiness-pill"><span class="dot ok"></span><span>Enabled for launch</span></span>'
      sub = `${vh.versionLabel} · ${vh.dtxCount} DTX + font`
      actions = `
        <button type="button" class="btn sm" data-action="viethoa-toggle"${vietHoaBusy ? ' disabled' : ''}>Disable</button>
        <button type="button" class="btn sm ghost" data-action="viethoa-remove"${vietHoaBusy ? ' disabled' : ''}>Remove</button>`
    } else if (vh.installed && !vh.enabled) {
      pill = '<span class="readiness-pill"><span class="dot warn"></span><span>Installed · Off</span></span>'
      sub = `${vh.versionLabel} · ${vh.reason}`
      actions = `
        <button type="button" class="btn sm primary" data-action="viethoa-toggle"${vietHoaBusy || vh.dllEnabled ? ' disabled' : ''}>Enable</button>
        <button type="button" class="btn sm ghost" data-action="viethoa-remove"${vietHoaBusy ? ' disabled' : ''}>Remove</button>`
    } else if (vh.packageAvailable) {
      pill = '<span class="readiness-pill"><span class="dot live"></span><span>Ready · 1-Click</span></span>'
      sub = `Bundled RSStudio-VietHoa ${vh.versionLabel} (GenZ/Đường phố · ${countText} lines, unified Jason & Lucia pronouns).`
      actions = `<button type="button" class="btn sm primary" data-action="viethoa-install"${vietHoaBusy ? ' disabled' : ''}>${icons.download}<span>${vietHoaBusy ? 'Installing…' : 'Install VietHoa'}</span></button>`
    } else {
      pill = '<span class="readiness-pill"><span class="dot live"></span><span>Online · 1-Click</span></span>'
      sub = `Downloads and installs RSStudio-VietHoa ${vh.versionLabel} (GenZ/Đường phố · ${countText} lines, SHA-256 verified) automatically in 1 click.`
      actions = `<button type="button" class="btn sm primary" data-action="viethoa-install"${vietHoaBusy ? ' disabled' : ''}>${icons.download}<span>${vietHoaBusy ? 'Downloading…' : 'Download & Install'}</span></button>`
    }
  }
  if (vh?.enabled) {
    const result = { confirmed: 'Text & font confirmed', unknown: 'Not confirmed', error: 'Load failed', partial: 'Partial evidence', ambiguous: 'Multiple loaders', missing: 'Data missing', disabled: 'Disabled' }
    sub += ` · Last session: ${result[vh.sessionState] ?? result.unknown}`
  }
  if (vh?.alternate) sub += ' · CNF VietHoa detected. Enable only one translation in Mods.'
  return `
      ${renderGameConflictBanner()}
      <section class="rs-viethoa-card ps5-vn-spotlight" aria-label="Vietnamese Localization">
        <div class="rs-viethoa-left">
          <div class="rs-viethoa-flag ps5-vn-flag-xl" aria-hidden="true">${VN_STAR_SVG}</div>
          <div class="rs-viethoa-copy">
            <div class="rs-viethoa-title-row">
              <span class="rs-viethoa-title">Community VietHoa Pack</span>
              ${pill}
            </div>
            <span class="rs-viethoa-sub">${esc(sub)}</span>
          </div>
        </div>
        <div class="rs-viethoa-actions">${actions}</div>
      </section>`
}

function updateTopVietHoaPill(): void {
  const pill = el('top-viethoa-pill')
  if (!pill) return
  const vh = vietHoaStatus
  const active = Boolean(vh?.installed && vh?.enabled)
  const off = Boolean(vh?.installed && !vh?.enabled)
  pill.classList.toggle('is-active', active)
  const full = vietHoaLabel(vh)
  pill.title = full
  pill.setAttribute('aria-label', full)
  const dot = pill.querySelector<HTMLElement>('.ps5-vn-dot')
  if (dot) {
    dot.className = `ps5-vn-dot ${active ? 'is-ok' : off ? 'is-warn' : ''}`
    dot.hidden = !vh?.installed
  }
}

async function autoSyncVietHoaOnce(): Promise<void> {
  if (vietHoaAutoSynced || vietHoaBusy || !vietHoaStatus?.updateAvailable) return
  vietHoaAutoSynced = true
  vietHoaBusy = true
  if (tab === 'Play' || tab === 'Mods') renderPane()
  try {
    const res = await invoke<VietHoaSyncResult>('sync_viethoa_if_outdated', { config })
    vietHoaStatus = res.status
    updateTopVietHoaPill()
    if (res.updated) {
      await refreshMods()
      setNotice(`Đã tự động cập nhật Việt hóa lên ${res.status.versionLabel}.`)
    }
  } catch {
    // Silent offline fallback: user still sees the manual "Update VietHoa" button.
  } finally {
    vietHoaBusy = false
    if (tab === 'Play' || tab === 'Mods') renderPane()
  }
}

async function refreshVietHoa(): Promise<void> {
  try {
    vietHoaStatus = await invoke<VietHoaStatus>('viethoa_status', { config })
    updateTopVietHoaPill()
    if (tab === 'Play' || tab === 'Mods') renderPane()
    if (vietHoaStatus?.updateAvailable && !vietHoaAutoSynced) {
      void autoSyncVietHoaOnce()
    }
  } catch {
    vietHoaStatus = undefined
    updateTopVietHoaPill()
  }
}

async function installVietHoa(): Promise<void> {
  if (vietHoaBusy) return
  vietHoaBusy = true
  renderPane()
  try {
    vietHoaStatus = await invoke<VietHoaStatus>('install_viethoa', { config })
    updateTopVietHoaPill()
    await refreshMods()
    setNotice(vietHoaStatus.enabled ? 'VietHoa installed. Restart to verify text and font.' : vietHoaStatus.reason, !vietHoaStatus.enabled)
  } catch (error) {
    setNotice(error, true)
  } finally {
    vietHoaBusy = false
    renderPane()
  }
}

async function toggleVietHoa(): Promise<void> {
  if (vietHoaBusy || !vietHoaStatus) return
  vietHoaBusy = true
  renderPane()
  try {
    const next = !vietHoaStatus.dllEnabled
    vietHoaStatus = await invoke<VietHoaStatus>('toggle_viethoa', { config, enabled: next })
    updateTopVietHoaPill()
    await refreshMods()
    setNotice(vietHoaStatus.enabled ? 'VietHoa enabled for next launch.' : vietHoaStatus.reason, next && !vietHoaStatus.enabled)
  } catch (error) {
    setNotice(error, true)
  } finally {
    vietHoaBusy = false
    renderPane()
  }
}

async function removeVietHoa(): Promise<void> {
  if (vietHoaBusy) return
  vietHoaBusy = true
  renderPane()
  try {
    vietHoaStatus = await invoke<VietHoaStatus>('remove_viethoa', { config })
    updateTopVietHoaPill()
    await refreshMods()
    setNotice('RSStudio-VietHoa removed.')
  } catch (error) {
    setNotice(error, true)
  } finally {
    vietHoaBusy = false
    renderPane()
  }
}

function menyooLabel(mn?: MenyooStatus): string {
  if (mn?.repair) return 'Menyoo · Repair'
  if (mn?.legacyDxgi) return 'Menyoo · Migrate'
  if (!mn?.installed) return 'Install Menyoo'
  if (!mn.enabled) return 'Menyoo: Off'
  return 'Menyoo · Enabled'
}

function renderMenyooCard(): string {
  const mn = menyooStatus
  let pill = '<span class="readiness-pill"><span class="dot hollow"></span><span>Checking…</span></span>'
  let sub = 'Menyoo DX12 trainer (Insert menu, Home waypoint, End freecam, Spooner, Outfits & Vietnamese UI — conflict-free with F3/F5–F12).'
  let actions = ''
  if (mn) {
    if (mn.legacyDxgi) {
      pill = '<span class="readiness-pill"><span class="dot warn"></span><span>Legacy dxgi.dll</span></span>'
      sub = 'Detected legacy mods\\dxgi.dll (conflicts with Streamline/DLSS-G). Click Migrate to switch cleanly to mods\\MenyooDX12.dll.'
      actions = `<button type="button" class="btn sm primary" data-action="menyoo-install"${menyooBusy ? ' disabled' : ''}>${menyooBusy ? 'Migrating…' : 'Migrate to MenyooDX12'}</button>`
    } else if (mn.repair) {
      pill = '<span class="readiness-pill"><span class="dot warn"></span><span>Repair needed</span></span>'
      sub = mn.reason || 'Menyoo files are incomplete.'
      actions = `<button type="button" class="btn sm primary" data-action="menyoo-install"${menyooBusy ? ' disabled' : ''}>Repair Menyoo</button>`
    } else if (mn.installed && mn.enabled) {
      pill = '<span class="readiness-pill"><span class="dot ok"></span><span>Enabled · Press Insert</span></span>'
      sub = `${mn.versionLabel} · ${mn.cardCount} preview cards · Conflict-free MenyooDX12.dll (Insert / Home / End)${mn.hasViLocale ? ' · vi-VN' : ''}`
      actions = `
        <button type="button" class="btn sm" data-action="menyoo-toggle"${menyooBusy ? ' disabled' : ''}>Disable</button>
        <button type="button" class="btn sm ghost" data-action="menyoo-remove"${menyooBusy ? ' disabled' : ''}>Remove</button>`
    } else if (mn.installed && !mn.enabled) {
      pill = '<span class="readiness-pill"><span class="dot warn"></span><span>Installed · Off</span></span>'
      sub = `${mn.versionLabel} · ${mn.reason || 'Disabled in Mods'}`
      actions = `
        <button type="button" class="btn sm primary" data-action="menyoo-toggle"${menyooBusy ? ' disabled' : ''}>Enable</button>
        <button type="button" class="btn sm ghost" data-action="menyoo-remove"${menyooBusy ? ' disabled' : ''}>Remove</button>`
    } else if (mn.packageAvailable) {
      pill = '<span class="readiness-pill"><span class="dot live"></span><span>Ready · 1-Click</span></span>'
      sub = `Bundled Menyoo DX12 ${mn.versionLabel} (Insert menu, Home waypoint, End freecam, 807 preview cards, Vietnamese UI).`
      actions = `<button type="button" class="btn sm primary" data-action="menyoo-install"${menyooBusy ? ' disabled' : ''}>${icons.download}<span>${menyooBusy ? 'Installing…' : 'Install Menyoo'}</span></button>`
    } else {
      pill = '<span class="readiness-pill"><span class="dot live"></span><span>Online · 1-Click</span></span>'
      sub = `Downloads and installs Menyoo DX12 ${mn.versionLabel} (SHA-256 verified, Insert menu, Home waypoint, End freecam, Vietnamese UI) automatically in 1 click.`
      actions = `<button type="button" class="btn sm primary" data-action="menyoo-install"${menyooBusy ? ' disabled' : ''}>${icons.download}<span>${menyooBusy ? 'Downloading…' : 'Download & Install'}</span></button>`
    }
  }
  return `
      <section class="rs-viethoa-card rs-menyoo-card" aria-label="Menyoo DX12 Trainer">
        <div class="rs-viethoa-left">
          <div class="rs-menyoo-badge" aria-hidden="true">M</div>
          <div class="rs-viethoa-copy">
            <div class="rs-viethoa-title-row">
              <span class="rs-viethoa-title">Menyoo DX12 Trainer (Insert)</span>
              ${pill}
            </div>
            <span class="rs-viethoa-sub">${esc(sub)}</span>
          </div>
        </div>
        <div class="rs-viethoa-actions">${actions}</div>
      </section>`
}

function updateTopMenyooPill(): void {
  const pill = el('top-menyoo-pill')
  if (!pill) return
  const mn = menyooStatus
  const active = Boolean(mn?.installed && mn?.enabled)
  const warn = Boolean(mn?.legacyDxgi || mn?.repair || (mn?.installed && !mn?.enabled))
  pill.classList.toggle('is-active', active)
  const full = menyooLabel(mn)
  pill.title = full
  pill.setAttribute('aria-label', full)
  const dot = pill.querySelector<HTMLElement>('.ps5-vn-dot')
  if (dot) {
    dot.className = `ps5-vn-dot ${active ? 'is-ok' : warn ? 'is-warn' : ''}`
    dot.hidden = !mn?.installed && !mn?.legacyDxgi
  }
}

async function refreshMenyoo(): Promise<void> {
  try {
    menyooStatus = await invoke<MenyooStatus>('menyoo_status', { config })
    updateTopMenyooPill()
    if (tab === 'Play' || tab === 'Mods') renderPane()
  } catch {
    menyooStatus = undefined
    updateTopMenyooPill()
  }
}

async function installMenyoo(): Promise<void> {
  if (menyooBusy) return
  menyooBusy = true
  renderPane()
  try {
    const language = getLanguagePreference()
    menyooStatus = await invoke<MenyooStatus>('install_menyoo', { config, language })
    updateTopMenyooPill()
    await refreshMods()
    setNotice(menyooStatus.enabled ? 'Menyoo DX12 installed. Press F8 in-game to open.' : menyooStatus.reason, !menyooStatus.enabled)
  } catch (error) {
    setNotice(error, true)
  } finally {
    menyooBusy = false
    renderPane()
  }
}

async function toggleMenyoo(): Promise<void> {
  if (menyooBusy || !menyooStatus) return
  menyooBusy = true
  renderPane()
  try {
    const next = !menyooStatus.dllEnabled
    menyooStatus = await invoke<MenyooStatus>('toggle_menyoo', { config, enabled: next })
    updateTopMenyooPill()
    await refreshMods()
    setNotice(menyooStatus.enabled ? 'Menyoo DX12 enabled (F8 in-game).' : 'Menyoo DX12 disabled.')
  } catch (error) {
    setNotice(error, true)
  } finally {
    menyooBusy = false
    renderPane()
  }
}

async function removeMenyoo(): Promise<void> {
  if (menyooBusy) return
  menyooBusy = true
  renderPane()
  try {
    menyooStatus = await invoke<MenyooStatus>('remove_menyoo', { config })
    updateTopMenyooPill()
    await refreshMods()
    setNotice('Menyoo DX12 removed (user outfits/vehicles/maps kept safely).')
  } catch (error) {
    setNotice(error, true)
  } finally {
    menyooBusy = false
    renderPane()
  }
}

const COLOR_PRESETS: { id: string; name: string; desc: string; swatch: string; vip?: boolean }[] = [
  { id: 'default', name: 'Mặc định game', desc: 'Tắt ReShade · giữ nguyên màu gốc', swatch: 'linear-gradient(135deg, #272b35 0%, #525969 50%, #98a2b3 100%)' },
  { id: 'ncg_clean', name: 'NCG Trắng Sáng', desc: 'Khử ám vàng 0%, trắng trong tự nhiên kiểu VODKA', swatch: 'linear-gradient(135deg, #1b2838 0%, #7da4bd 50%, #f4f7fa 100%)', vip: true },
  { id: 'natural', name: 'Natural', desc: 'Cân bằng trắng tự nhiên, trong trẻo', swatch: 'linear-gradient(135deg, #263849 0%, #5c8a7a 52%, #e6dfc8 100%)' },
  { id: 'photoreal_vip', name: 'Photoreal VIP', desc: 'Tương phản điện ảnh, màu da chuẩn', swatch: 'linear-gradient(135deg, #161922 0%, #6b7280 48%, #f5cfa0 100%)', vip: true },
  { id: 'vice_sunset', name: 'Vice Sunset', desc: 'Hoàng hôn Vice City hồng – xanh ngọc', swatch: 'linear-gradient(135deg, #1b1742 0%, #ff5fa2 52%, #38bdf8 100%)', vip: true },
  { id: 'nve_crystal', name: 'NVE Crystal', desc: 'Mát lạnh sắc nét kiểu NaturalVision', swatch: 'linear-gradient(135deg, #0d2238 0%, #3b82f6 52%, #bae6fd 100%)', vip: true },
  { id: 'quantv_vivid', name: 'QuantV Vivid', desc: 'Rực rỡ bão hòa cao, bóng sâu', swatch: 'linear-gradient(135deg, #141a2b 0%, #f59e0b 48%, #ec4899 100%)', vip: true },
  { id: 'cinema_kodak', name: 'Cinema Kodak', desc: 'Chất phim 35mm teal & orange', swatch: 'linear-gradient(135deg, #0f2930 0%, #2a6f75 45%, #e5984b 100%)', vip: true },
  { id: 'cyber_night', name: 'Cyber Night', desc: 'Phố đêm neon tím – cyan sắc lạnh', swatch: 'linear-gradient(135deg, #0b0920 0%, #7c3aed 50%, #22d3ee 100%)', vip: true },
  { id: 'golden_hour', name: 'Golden Hour', desc: 'Nắng chiều vàng ấm dịu mắt', swatch: 'linear-gradient(135deg, #2b1d14 0%, #c97b32 50%, #fde68a 100%)' },
  { id: 'noir_grit', name: 'Noir Grit', desc: 'Tương phản mạnh, lạnh sâu, giảm màu', swatch: 'linear-gradient(135deg, #09090b 0%, #3f3f46 50%, #d4d4d8 100%)' },
]

function renderColorPresetSection(): string {
  const curRaw = settingValue('color_preset')
  const cur = !curRaw || curRaw === 'default' ? 'default' : curRaw
  const strRaw = settingValue('color_preset_strength')
  const curStr = !strRaw || strRaw === 'default' ? '100%' : strRaw
  const strengths = ['25%', '50%', '75%', '100%', '125%']
  const ncgActive = colorStudio.isNcgCleanActive()
  const cards = COLOR_PRESETS.map(p => {
    const active = p.id === 'ncg_clean' ? ncgActive : (!ncgActive && cur === p.id)
    return `
      <button type="button" class="rs-color-card${active ? ' is-active' : ''}" data-color-preset="${p.id}" aria-pressed="${active}">
        <span class="rs-color-swatch" style="background:${p.swatch}"></span>
        <span class="rs-color-meta">
          <span class="rs-color-name">${esc(p.name)}${p.vip ? ' <span class="rs-color-vip">VIP</span>' : ''}</span>
          <span class="rs-color-desc">${esc(p.desc)}</span>
        </span>
      </button>`
  }).join('')
  const strPills = strengths
    .map(v => `<button type="button" class="easy-mini-pill${curStr === v ? ' is-active' : ''}" data-color-strength="${v}">${v}</button>`)
    .join('')
  return `
      <div class="adv-section rs-color-section">
        <div class="rs-color-head">
          <div>
            <h3 class="adv-section-title">Bộ màu game ReShade tích hợp (0 tụt FPS)</h3>
            <p class="rs-color-sub">Chỉnh màu trực tiếp trong shader trước khi vẽ HUD — không ám màu minimap, F9/F10 hay Menyoo. Hỗ trợ SDR &amp; HDR10/RenoDX.</p>
          </div>
          <div class="easy-fps-row">
            <span class="easy-fps-label">Cường độ</span>
            <div class="easy-mini-group" role="group" aria-label="Color preset strength">${strPills}</div>
          </div>
        </div>
        <div class="rs-color-grid" role="group" aria-label="In-game color presets">${cards}</div>
      </div>`
}

async function applyHardwareProfile(profileId: HardwareProfileCard['id']): Promise<void> {
  if (profileBusy) return
  profileBusy = true
  if (tab === 'Play') renderPane()
  try {
    const reply = await invoke<HardwareProfileReply>('apply_hardware_profile', { config, profileId })
    values = reply.values
    config = reply.config
    hasSettingsBackup = true
    activeProfileId = reply.config.hardwareProfile || profileId
    const label = HARDWARE_PROFILES.find(p => p.id === profileId)?.name ?? profileId
    setNotice(`Applied hardware profile: ${label} (${reply.console}). Previous settings backed up.`)
    await refreshEstimatedVram()
    if (tab === 'Play') renderPane()
    else if (tab === 'Settings') drawSettingsTabContent()
  } catch (error) {
    setNotice(error, true)
  } finally {
    profileBusy = false
    if (tab === 'Play') renderPane()
  }
}

function renderPlayActivityCards(): string {
  const rec = recommendedProfileId()
  const chosenId = (activeProfileId as HardwareProfileCard['id'] | undefined) || rec || 'ps5_pro'
  const chosen = HARDWARE_PROFILES.find(p => p.id === chosenId) ?? HARDWARE_PROFILES[2]
  const totalBytes = hardware?.vramBudgetBytes || hardware?.vramBytes || 0
  const budgetGb = totalBytes > 0 ? totalBytes / 1024 ** 3 : 0
  const estMib = hardware?.estimatedVramMib
  const estVramGb = estMib != null ? estMib / 1024 : null
  const vramPct =
    estVramGb != null && budgetGb > 0
      ? Math.max(4, Math.min(100, Math.round((estVramGb / budgetGb) * 100)))
      : 0
  const vramLabel =
    estVramGb != null && budgetGb > 0
      ? `${estVramGb.toFixed(1)} / ${budgetGb.toFixed(1)} GiB`
      : 'Calculating…'
  const resText = config.launch.resolution === 'default' ? 'Auto' : config.launch.resolution.replace('x', ' × ')
  const resAsp = resolutionAspect(config.launch.resolution)
  const hdrOn = settingValue('hdr') === 'on'
  const capVal = settingValue('frame_rate')
  const capText = capVal === 'default' || capVal === 'off' ? 'Auto' : `${capVal} FPS`

  const shortLabels: Record<HardwareProfileCard['id'], string> = {
    low: 'Low',
    medium: 'Balanced',
    ps5_pro: 'High',
    ultra: 'Ultra',
  }
  const tierPills = HARDWARE_PROFILES.map(p => {
    const isAct = p.id === chosenId
    return `<button type="button" class="ps5-tpill${isAct ? ' is-active' : ''}" data-hw-profile="${p.id}"${profileBusy ? ' disabled' : ''}>${shortLabels[p.id]}</button>`
  }).join('')

  return `
    <section class="ps5-activity-section" aria-label="Activities & Quick Setup">
      <div class="ps5-act-bar">
        <div class="ps5-act-left">
          <h2 class="ps5-act-title">Activities &amp; Quick Setup</h2>
          <div class="ps5-tier-pills" role="group" aria-label="Graphics profile">${tierPills}</div>
        </div>
        <button type="button" class="ps5-act-link" data-jump-settings="graphics">
          <span>All settings</span>${icons.arrowRight}
        </button>
      </div>

      <div class="ps5-activity-grid">
        <!-- Card 1: Active / Recommended Graphics Profile -->
        <article class="ps5-acard-wrap is-focused">
          <div class="ps5-acard is-pro">
            <div class="ps5-acard-top">
              <span class="ps5-acard-kicker">Graphics profile</span>
              <span class="ps5-badge-white">${activeProfileId === chosen.id ? 'Active' : 'Recommended'}</span>
            </div>
            <div class="ps5-acard-body">
              <strong>${esc(chosen.name)}</strong>
              <span>${esc(chosen.desc)}</span>
            </div>
            <div class="ps5-acard-foot">
              <div class="ps5-bar-meta">
                <span>Estimated VRAM / Windows Budget</span>
                <span id="ps5-vram-label" data-no-i18n>${vramLabel}</span>
              </div>
              <div class="ps5-pbar"><i id="ps5-vram-bar" style="width:${vramPct}%"></i></div>
            </div>
          </div>
        </article>

        <!-- Card 2: Display & F10 Sync -->
        <article class="ps5-acard-wrap">
          <div class="ps5-acard is-disp">
            <div class="ps5-acard-top">
              <span class="ps5-acard-kicker">Display &amp; F10</span>
              <span class="ps5-card-accent">${hdrOn ? 'HDR10' : 'SDR'}</span>
            </div>
            <div class="ps5-acard-body">
              <strong data-no-i18n>${esc(resText)}${resAsp ? ` (${resAsp})` : ''}</strong>
              <span><span>FPS cap</span>: <span>${esc(capText)}</span> · <span>Vietnamese F10 menu sync</span></span>
            </div>
            <div class="ps5-acard-foot">
              <div class="ps5-switch-row">
                <button type="button" class="ps5-pill-action" data-jump-settings="keybinds"><span>Keybinds</span></button>
                <button type="button" class="ps5-pill-action" data-jump-settings="graphics"><span>Customize</span><span aria-hidden="true">→</span></button>
              </div>
            </div>
          </div>
        </article>
      </div>
    </section>`
}

function renderNrLockCallout(): string {
  if (!nrLockActive || !isNrEnabled()) return ''
  return `
    <div class="callout" role="note">
      <div class="callout-body">
        <span class="callout-icon">${icons.info}</span>
        <p class="callout-text"><strong>DLSS 5 paused after previous exit:</strong> A stale nr-session.lock file will turn DLSS 5 off on the next launch. Clear it now so DLSS 5 starts immediately.</p>
      </div>
      <div class="callout-actions">
        <button type="button" class="btn sm primary" data-action="unlock-dlss5">Unlock DLSS 5</button>
      </div>
    </div>`
}

function renderModConflictCallout(): string {
  const conflicts = modList && !modList.allOff && !modList.envOff ? (modList.conflictingMods ?? []) : []
  const proxies = modList?.proxyLocations ?? []
  if (!conflicts.length && !proxies.length && !lastProxyUndoId) return ''
  if (!conflicts.length && !proxies.length && lastProxyUndoId) {
    return `
      <div class="callout" role="note">
        <div class="callout-body">
          <span class="callout-icon">${icons.info}</span>
          <p class="callout-text"><strong>Graphics proxy DLLs disabled.</strong> Files were moved safely to <code>mods\\disabled-proxies</code>.</p>
        </div>
        <div class="callout-actions">
          <button type="button" class="btn sm" data-action="restore-proxy-files"${modsBusy ? ' disabled' : ''}>Undo proxy disable</button>
        </div>
      </div>`
  }
  const items = Array.from(new Set([...proxies, ...conflicts]))
  return `
    <div class="callout" role="note">
      <div class="callout-body">
        <span class="callout-icon">${icons.info}</span>
        <p class="callout-text"><strong>Possible graphics proxy conflict:</strong> <code>${esc(items.join(', '))}</code> may interfere with Streamline, DLSS 5 or DXGI. Move safely aside to compare (1-click Undo).</p>
      </div>
      <div class="callout-actions">
        <button type="button" class="btn sm primary" data-action="disable-conflicting-mods"${modsBusy ? ' disabled' : ''}>Disable proxy DLLs</button>
        ${lastProxyUndoId ? `<button type="button" class="btn sm" data-action="restore-proxy-files"${modsBusy ? ' disabled' : ''}>Undo proxy disable</button>` : ''}
      </div>
    </div>`
}

function renderGtxLegacyCallout(): string {
  if (!isGtxGpu()) return ''
  return `
    <div class="callout" role="note">
      <div class="callout-body">
        <span class="callout-icon">${icons.info}</span>
        <p class="callout-text"><strong>GTX GPU detected (no DXR 1.1 / Mesh Shaders):</strong> This main edition routes GTX cards to Classic, which must compile ~87k pipelines slowly. Switch to <strong>R&amp;S Studio Legacy (GTX Edition)</strong> for Pascal shaders and much faster startup.</p>
      </div>
      <div class="callout-actions">
        <button type="button" class="btn sm primary" data-action="open-link" data-link="rs-legacy-releases">Download Legacy (GTX)</button>
      </div>
    </div>`
}

function renderNativeRecommendCallout(): string {
  if (
    config.launch.engine !== 'classic' ||
    config.launch.console !== 'series-x' ||
    nativeHintDismissed ||
    (hardware?.vramBytes ?? 0) < 11 * 1024 ** 3
  ) {
    return ''
  }
  return `
    <div class="callout" role="note">
      <div class="callout-body">
        <span class="callout-icon">${icons.spark}</span>
        <p class="callout-text"><strong>Native PC Engine recommended:</strong> Your GPU has 12 GB+ VRAM. Native PC avoids Classic CPU bottlenecks (especially with mods) and runs much smoother after one-time shader preparation.</p>
      </div>
      <div class="callout-actions">
        <button type="button" class="btn sm primary" data-action="switch-to-native">Switch to Native</button>
        <button type="button" class="btn sm ghost" data-action="dismiss-native-hint">Dismiss</button>
      </div>
    </div>`
}

function syncNrLockCallout(): void {
  const host = el('nr-lock-callout-host')
  if (host) {
    const html = renderNrLockCallout()
    host.innerHTML = html
    host.hidden = !html
  } else if (tab === 'Settings' && settingsTab === 'upscaling') {
    drawSettingsTabContent()
  }
}

async function refreshNrLock(): Promise<void> {
  const next = (await invoke<boolean>('nr_lock_status').catch(() => false)) === true
  if (next === nrLockActive) return
  nrLockActive = next
  syncNrLockCallout()
}

function renderEasyHome(): string {
  const rec = recommendedProfileId()
  const chosenId = (activeProfileId as HardwareProfileCard['id'] | undefined) || rec || 'ps5_pro'
  const chosen = HARDWARE_PROFILES.find(p => p.id === chosenId) ?? HARDWARE_PROFILES[2]
  const gpuShort = compactGpuName(hardware?.gpu)
  const tierLabel = vramTierLabel(hardware?.vramBytes)
  const cpuShort = hardware?.cpu?.name
    ? hardware.cpu.name.replace(/\(R\)|\(TM\)|Processor|CPU|@.*/gi, '').trim().slice(0, 26)
    : `${hardware?.logicalCores ?? '—'} threads`
  const ramGb = hardware?.ramBytes ? `${Math.round(hardware.ramBytes / 1024 ** 3)} GB` : '—'
  const dispText =
    hardware?.displayWidth && hardware?.displayHeight
      ? `${hardware.displayWidth}×${hardware.displayHeight}`
      : '—'
  const estMib = hardware?.estimatedVramMib
  const totalBytes = hardware?.vramBudgetBytes || hardware?.vramBytes || 0
  const budgetMib = totalBytes > 0 ? Math.round(totalBytes / 1048576) : 0
  const vramPct = estMib != null && budgetMib > 0 ? Math.max(4, Math.min(100, Math.round((estMib / budgetMib) * 100))) : 0
  const vramTone = vramPct >= 95 ? 'bad' : vramPct >= 82 ? 'warn' : 'ok'
  const vramText = estMib != null && budgetMib > 0 ? `${(estMib / 1024).toFixed(1)} / ${(budgetMib / 1024).toFixed(1)} GiB` : 'Calculating…'
  const vramPillLabel = vramTone === 'ok' ? 'Safe headroom' : vramTone === 'warn' ? 'Near budget' : 'Over budget'

  const shortLabels: Record<HardwareProfileCard['id'], string> = {
    low: 'Low',
    medium: 'Balanced',
    ps5_pro: 'High',
    ultra: 'Ultra',
  }
  const presetPills = HARDWARE_PROFILES.map(p => {
    const isAct = p.id === chosenId
    const isRec = p.id === rec
    return `<button type="button" class="easy-pill${isAct ? ' is-active' : ''}" data-hw-profile="${p.id}"${profileBusy ? ' disabled' : ''}>
      <span>${shortLabels[p.id]}</span>${isRec && !isAct ? '<i class="easy-rec-dot" title="Recommended"></i>' : ''}
    </button>`
  }).join('')

  const curAspect = resolutionAspect(config.launch.resolution) ?? 'default'
  const aspects: { value: string; label: string }[] = [
    { value: 'default', label: 'Auto' },
    { value: '16:9', label: '16:9' },
    { value: '21:9', label: '21:9' },
    { value: '32:9', label: '32:9' },
    { value: '16:10', label: '16:10' },
  ]
  const aspectPills = aspects
    .map(a => `<button type="button" class="easy-pill${curAspect === a.value ? ' is-active' : ''}" data-easy-aspect="${a.value}">${a.label}</button>`)
    .join('')

  const upBackend = settingValue('upscaler')
  const upChip =
    upBackend === 'default'
      ? isNvidiaGpu()
        ? 'DLSS'
        : isIntelGpu()
          ? 'XeSS'
          : 'FSR'
      : upBackend.toUpperCase()
  const upModeRaw = settingValue('upscaler_mode')
  const upMode = upModeRaw === 'default' ? 'quality' : upModeRaw
  const nativeBlocked = isSeriesS() || ((hardware?.vramBytes ?? 0) > 0 && (hardware?.vramBytes ?? 0) < 11 * 1024 ** 3)
  const qualityChoices: { value: string; label: string; disabled?: boolean; title?: string }[] = [
    { value: 'performance', label: 'Max FPS' },
    { value: 'balanced', label: 'Balanced' },
    { value: 'quality', label: 'Sharp' },
    {
      value: 'native',
      label: 'Native',
      title: nativeBlocked
        ? 'High VRAM demand (12 GB+ recommended) — allowed with live warning.'
        : 'Full native resolution (DLAA / Native AA).',
    },
  ]
  const qualityPills = qualityChoices
    .map(
      q => `<button type="button" class="easy-pill${upMode === q.value ? ' is-active' : ''}" data-easy-upscale-mode="${q.value}"${q.disabled ? ' disabled' : ''}${q.title ? ` title="${esc(q.title)}"` : ''}>${q.label}</button>`,
    )
    .join('')

  const fgVal = settingValue('frame_generation')
  const fgCur = fgVal === 'default' ? 'off' : fgVal
  const fgGen = settingValue('frame_generator')
  const fgChip =
    fgGen === 'default'
      ? isNvidiaGpu() && nvidiaSupportsDlssFg(hardware?.gpu)
        ? 'DLSS FG'
        : isNvidiaGpu() || isIntelGpu()
          ? 'XeSS FG'
          : 'FSR FG'
      : `${fgGen.toUpperCase()} FG`
  const fgAllowed = new Map(frameGenerationOptions().map(o => [o.value, o]))
  const fgPills = (['off', '2x', '3x', '4x'] as const)
    .map(v => {
      const opt = fgAllowed.get(v)
      const label = v === 'off' ? 'Off' : v.replace('x', '×')
      const dis = Boolean(opt?.disabled)
      return `<button type="button" class="easy-pill${fgCur === v ? ' is-active' : ''}" data-easy-fg="${v}"${dis ? ' disabled' : ''}${opt?.title ? ` title="${esc(opt.title)}"` : ''}>${label}</button>`
    })
    .join('')

  const fpsVal = settingValue('frame_rate')
  const fpsCur = fpsVal === 'default' ? '60' : fpsVal
  const fpsPills = (['60', '120', 'unlimited'] as const)
    .map(v => `<button type="button" class="easy-mini-pill${fpsCur === v ? ' is-active' : ''}" data-easy-fps="${v}">${v === 'unlimited' ? 'Auto' : `${v}`}</button>`)
    .join('')

  const enabledMods = modList ? modList.mods.filter(m => m.enabled).length : 0
  const modLabel =
    !modList
      ? 'Ready to mod'
      : enabledMods === 0
        ? 'No active mods'
        : `${enabledMods} active mod${enabledMods === 1 ? '' : 's'}`
  const vh = vietHoaStatus
  const vhActive = Boolean(vh?.installed && vh?.enabled)
  const vhBtnLabel = vietHoaLabel(vh)
  const vhAction = vh?.installed ? 'viethoa-toggle' : 'viethoa-install'
  const locked = config.launch.coreLock !== false

  return `
    <div id="easy-warnings-slot">${renderSettingsWarningsBannerHtml()}</div>
    <div class="easy-dashboard">
      <div class="easy-grid-top">
        <article class="easy-card easy-card-pc">
          <div class="easy-card-head">
            <span class="easy-kicker">System &amp; VRAM</span>
            <span class="easy-chip is-accent" data-no-i18n>${esc(tierLabel)}</span>
          </div>
          <div class="easy-gpu-title" data-no-i18n>${esc(gpuShort)}</div>
          <div class="easy-spec-strip">
            <div class="easy-spec"><span>CPU</span><strong data-no-i18n>${esc(cpuShort)}</strong></div>
            <div class="easy-spec"><span>RAM</span><strong data-no-i18n>${esc(ramGb)}</strong></div>
            <div class="easy-spec"><span>Display</span><strong data-no-i18n>${esc(dispText)}</strong></div>
          </div>
          <div class="easy-vram-meter">
            <div class="easy-vram-meta">
              <span class="easy-vram-label">
                <span class="dot ${locked ? 'ok' : 'warn'}"></span>
                <span>${locked ? 'Core Lock ON' : 'Core Lock OFF'}</span>
              </span>
              <span class="easy-vram-stats">
                <span id="easy-vram-pill" class="easy-vram-pill is-${vramTone}">${vramPillLabel}</span>
                <span id="easy-vram-text" data-no-i18n>${esc(vramText)}</span>
              </span>
            </div>
            <div class="easy-vram-track">
              <div id="easy-vram-bar" class="easy-vram-fill is-${vramTone}" style="width:${vramPct}%"></div>
            </div>
          </div>
        </article>

        <article class="easy-card easy-card-preset">
          <div class="easy-card-head">
            <span class="easy-kicker">Ready Presets</span>
            ${hasSettingsBackup ? `<button type="button" class="easy-undo-link" data-action="restore-settings-backup">↺ Restore previous</button>` : `<span class="easy-chip is-soft">Auto-tuned</span>`}
          </div>
          <div class="easy-preset-title">${esc(chosen.name)}</div>
          <p class="easy-card-desc">${esc(chosen.desc)}</p>
          <div class="easy-pill-group is-4" role="group" aria-label="Preset settings">${presetPills}</div>
        </article>
      </div>

      <div class="easy-grid-controls">
        <article class="easy-card">
          <div class="easy-card-head">
            <span class="easy-kicker">Screen Size &amp; Aspect Ratio</span>
            <span class="easy-chip" data-no-i18n>${esc(curAspect === 'default' ? 'AUTO' : curAspect)}</span>
          </div>
          <div class="easy-pill-group is-5" role="group" aria-label="Aspect ratio">${aspectPills}</div>
          <div class="easy-select-slot">${renderResolutionSelectHtml('easy-resolution')}</div>
        </article>

        <article class="easy-card">
          <div class="easy-card-head">
            <span class="easy-kicker">Graphics Quality</span>
            <span class="easy-chip is-accent" data-no-i18n>${esc(upChip)}</span>
          </div>
          <p class="easy-card-sub">Balances sharpness and real GPU performance via upscaling.</p>
          <div class="easy-pill-group is-4" role="group" aria-label="Upscale quality">${qualityPills}</div>
        </article>

        <article class="easy-card">
          <div class="easy-card-head">
            <span class="easy-kicker">Smoothness &amp; FPS</span>
            <span class="easy-chip is-accent" data-no-i18n>${esc(fgChip)}</span>
          </div>
          <div class="easy-pill-group is-4" role="group" aria-label="Frame generation">${fgPills}</div>
          <div class="easy-fps-row">
            <span class="easy-fps-label">FPS Cap</span>
            <div class="easy-mini-group" role="group" aria-label="FPS cap">${fpsPills}</div>
          </div>
        </article>
      </div>

      <div class="easy-mod-strip">
        <div class="easy-mod-info">
          <span class="easy-mod-icon">${icons.mods}</span>
          <div class="easy-mod-copy">
            <strong>Mods &amp; VietHoa</strong>
            <span>${esc(modLabel)} · ${vhActive ? 'Vietnamese enabled' : vh?.installed ? 'Vietnamese installed (off)' : 'Supports .zip, .dll, .asi, .lua'}</span>
          </div>
        </div>
        <div class="easy-mod-actions">
          <button type="button" class="btn sm" data-action="open-migrate-modal">
            ${icons.download}<span>Transfer Data &amp; Mods</span>
          </button>
          <button type="button" class="btn sm" data-action="${vhAction}"${vietHoaBusy || (vh?.installed && vh.dllEnabled && !vh.enabled) ? ' disabled' : ''}>
            <span>${esc(vhBtnLabel)}</span>
          </button>
          <button type="button" class="btn sm" data-action="${menyooStatus?.installed ? 'menyoo-toggle' : 'menyoo-install'}"${menyooBusy ? ' disabled' : ''}>
            <span>${esc(menyooLabel(menyooStatus))}</span>
          </button>
          <button type="button" class="btn sm primary" data-action="mods-add">
            ${icons.upload}<span>Install Mod</span>
          </button>
          <button type="button" class="btn sm ghost" data-tab="Mods">
            <span>Manage Mods</span>${icons.arrowRight}
          </button>
        </div>
      </div>
    </div>`
}

function renderPlayModeBarRemoved(): string {
  return ''
}

function renderPlay(): string {
  if (!ready) {
    return `
      <div class="play-stack">
        ${renderFirstRunSetup()}
      </div>`
  }

  const nrCallout = renderNrLockCallout()
  const mode = currentHomeMode()
  const bodyHtml =
    mode === 'easy'
      ? `<div id="easy-home-host">${renderEasyHome()}</div>`
      : `
        <div id="ps5-activity-host">${renderPlayActivityCards()}</div>
        <section class="quick-card" aria-label="Quick graphics settings">
          <div class="section-head">
            <h2 class="section-title">Quick settings</h2>
            <button type="button" class="link-btn" data-jump-settings="graphics">
              <span>All settings</span>${icons.arrowRight}
            </button>
          </div>
          <div id="quick-graphics-body">${renderQuickGraphicsInner()}</div>
        </section>
        <div id="rs-profiles-host">${renderHardwareProfilesCard()}</div>`

  return `
    <div class="play-stack">
      <div class="rs-stage-banner" id="pregame-panel" aria-label="Starting Game & Pre-Game Preparation" hidden>
        <div class="rs-stage-top">
          <div class="rs-stage-left">
            <span class="rs-stage-spinner" aria-hidden="true"></span>
            <div class="rs-stage-titles">
              <strong>Starting Game &amp; Pre-Game Preparation</strong>
              <span id="pregame-stage-msg">Loading Native PC engine &amp; checking shader cache…</span>
            </div>
          </div>
          <div class="rs-stage-right">
            <span class="rs-stage-timer" id="pregame-timer" data-no-i18n>00:00</span>
            <button type="button" class="btn sm" id="pregame-cancel" data-action="stop-process">Cancel</button>
          </div>
        </div>
        <div class="rs-stage-track indeterminate" id="pregame-track" role="progressbar" aria-label="Pre-game loading progress">
          <div class="rs-stage-fill" id="pregame-fill"></div>
        </div>
        <p class="rs-stage-reassure">Game is loading &amp; preparing shaders — the app is running normally (not frozen), please wait a moment.</p>
      </div>

      <div class="shader-drawer native-prep-drawer" id="native-prep-drawer" aria-label="Native preparation" hidden>
        <div class="shader-drawer-top">
          <div class="shader-drawer-title">
            <span class="rs-stage-spinner" aria-hidden="true"></span>
            <span id="native-prep-title">Preparing the native version</span>
            <span class="shader-drawer-msg" id="native-prep-step">Starting…</span>
          </div>
          <div class="shader-drawer-right">
            <span class="shader-pct" id="native-prep-pct">…</span>
            <button type="button" class="btn sm primary" id="native-prep-play" data-action="native-play-now">Play now</button>
            <button type="button" class="btn sm" id="native-prep-cancel" data-action="native-cancel">Cancel</button>
          </div>
        </div>
        <p class="native-prep-about" id="native-prep-about" hidden></p>
        <div class="progress-track indeterminate" id="native-prep-track" role="progressbar" aria-label="Native preparation progress">
          <div class="progress-fill" id="native-prep-fill"></div>
        </div>
        <div class="native-prep-meta">
          <span class="native-prep-count" id="native-prep-count"></span>
          <span class="native-prep-doing" id="native-prep-doing" hidden></span>
        </div>
        <p class="native-prep-hint" id="native-prep-play-about" hidden></p>
        <p class="rs-stage-reassure">Game is loading &amp; preparing shaders — the app is running normally (not frozen), please wait a moment.</p>
      </div>

      <div class="shader-drawer" id="shader-drawer" aria-label="Shader preparation" hidden>
        <div class="shader-drawer-top">
          <div class="shader-drawer-title">
            <span class="rs-stage-spinner" aria-hidden="true"></span>
            <span>Preparing Shaders</span>
            <span class="shader-drawer-msg" id="shader-msg">Starting…</span>
          </div>
          <div class="shader-drawer-right">
            <span class="shader-pct" id="shader-pct">…</span>
            <button type="button" class="btn sm" id="shader-cancel" data-action="stop-process">Cancel</button>
          </div>
        </div>
        <div class="progress-track indeterminate" id="shader-track" role="progressbar" aria-label="Shader preparation progress">
          <div class="progress-fill" id="shader-fill"></div>
        </div>
        <dl class="shader-counters">
          <div class="shader-counter"><dt>Translated</dt><dd id="shader-c-translated">—</dd></div>
          <div class="shader-counter"><dt>Cached</dt><dd id="shader-c-cached">—</dd></div>
          <div class="shader-counter"><dt>Pipelines</dt><dd id="shader-c-pipelines">—</dd></div>
          <div class="shader-counter"><dt>Elapsed</dt><dd id="shader-c-elapsed">00:00</dd></div>
        </dl>
        <p class="rs-stage-reassure">Game is loading &amp; preparing shaders — the app is running normally (not frozen), please wait a moment.</p>
      </div>

      <div id="nr-lock-callout-host"${nrCallout ? '' : ' hidden'}>${nrCallout}</div>
      ${renderModConflictCallout()}
      ${renderGtxLegacyCallout()}
      <div id="heavy-rt-banner-host">${renderHeavyRtBannerOnPlay()}</div>
      <section class="live-panel" id="hero-telemetry" aria-label="Live game stats" hidden>
        <div class="live-stat">
          <span class="live-stat-label">Frame rate</span>
          <span class="live-stat-val" id="telemetry-fps">—</span>
        </div>
        <div class="live-stat">
          <span class="live-stat-label">Frame time</span>
          <span class="live-stat-val" id="telemetry-ms">—</span>
        </div>
        <div class="live-stat">
          <span class="live-stat-label">Playing since</span>
          <span class="live-stat-val" id="telemetry-since">—</span>
        </div>
        <div class="live-runtime" id="telemetry-runtime" hidden></div>
      </section>
      ${renderPlayModeBarRemoved()}
      ${bodyHtml}
    </div>`
}

/* ============================================================================
 * SETTINGS VIEW (Downhill Revived Style: Clean Tabs, Flat Rows, Auto-Save)
 * ============================================================================ */

function renderTitleSettingRow(def: Definition): string {
  const isRes = def.launchOnly && def.key === 'resolution'
  const current = isRes ? config.launch.resolution : settingValue(def.key)
  const modified = isRes ? isLaunchModified('resolution') : isTitleModified(def.key)
  const dim = getFieldDimState(def.key)
  const id = 'setting-' + def.key
  const desc = dim.disabled && dim.offHint ? dim.offHint : friendlyDescriptions[def.key] ?? def.description

  let controlHtml = ''
  let cellClass = 'setting-control-cell'
  let stacked = false

  if (!isRes && (def.key === 'upscaler_sharpening' || def.key === 'gamma')) {
    const sl = formatSliderReadout(def.key, current)
    controlHtml = `
      <div class="slider-control">
        <input type="range" id="${id}" class="slider-input ${sl.isDefault ? 'is-default' : ''}"
          data-slider="${esc(def.key)}" min="${sl.min}" max="${sl.max}" step="1" value="${sl.index}"
          style="--fill:${sl.pct}%" aria-label="${esc(def.label)}"${dim.disabled ? ' disabled' : ''}>
        <span class="slider-readout ${sl.isDefault ? 'is-default' : ''}" id="slider-readout-${esc(def.key)}">${esc(sl.text)}</span>
      </div>`
  } else if (!isRes && segmentedTitleControls[def.key]) {
    const segOptions = def.key === 'frame_generation' ? frameGenerationOptions() : segmentedTitleControls[def.key]
    stacked = isWideSeg(segOptions)
    controlHtml = renderSegmentedHtml('setting', def.key, current, segOptions, dim.disabled)
  } else if (!isRes && isBinarySwitchDef(def)) {
    controlHtml = renderSegmentedHtml(
      'setting',
      def.key,
      current,
      [
        { value: 'default', label: 'Auto' },
        { value: 'off', label: 'Off' },
        { value: 'on', label: 'On' },
      ],
      dim.disabled,
    )
  } else {
    cellClass += ' wide'
    const defaultLabel = isRes
      ? 'Auto (Desktop)'
      : def.defaultDetail
        ? `Auto (${formatChoiceLabel(def.defaultDetail)})`
        : 'Auto'
    const opts: [string, string][] = [
      ['default', defaultLabel],
      ...choicesFor(def.key, def.choices).map(choice => [choice, formatChoiceLabel(choice)] as [string, string]),
    ]
    const attr = isRes ? 'data-option="resolution"' : `data-setting="${esc(def.key)}"`
    const option = ([v, l]: [string, string]) => `<option value="${esc(v)}"${current === v ? ' selected' : ''}>${esc(l)}</option>`
    controlHtml = `
      <div class="select-wrap">
        <select id="${id}" class="select-native" ${attr}${dim.disabled ? ' disabled' : ''}>
          ${isRes ? option(opts[0]) + resolutionOptionsHtml(def.choices, current) : opts.map(option).join('')}
        </select>
        <span class="select-chevron">${icons.chevron}</span>
      </div>`
  }

  return `
    <div class="setting-row ${modified ? 'is-modified' : ''} ${dim.disabled ? 'is-dimmed' : ''}${stacked ? ' is-stacked' : ''}" data-row-key="${esc(def.key)}"${dimTitle(dim)}>
      <div class="setting-info">
        <div class="setting-label-row">
          <label class="setting-label" for="${id}">${esc(def.label)}</label>${def.key === 'path_tracing' ? ' <span class="badge warn" style="font-size:10px;padding:1px 6px">Experimental Path Tracing</span>' : ''}
          <span class="mod-dot" title="Modified from default"></span>
        </div>
        <p class="setting-desc">${esc(desc)}</p>
      </div>
      <div class="${cellClass}">
        <button type="button" class="btn sm icon-only ghost revert-btn"
          data-revert-kind="${isRes ? 'option' : 'setting'}" data-revert-key="${esc(def.key)}"
          title="Reset ${esc(def.label)}" aria-label="Reset ${esc(def.label)}"${dim.disabled ? ' disabled' : ''}>${icons.revert}</button>
        ${controlHtml}
      </div>
    </div>`
}

function describeCpuValues(workers: number, asyncCompute: boolean): string {
  const w = workers === 0 ? 'engine Auto workers' : `${workers} workers`
  return `${w}, async compute ${asyncCompute ? 'on' : 'off'}`
}

/** Whether 3x and 4x are to be had, while the native engine is chosen. */
function nativeMfgNote(): string {
  const mfg = nativeMfg()
  return mfg ? `<p class="setting-desc mfg-status" data-state="${mfg}">${esc(nativeMfgTexts[mfg])}</p>` : ''
}

/** Warning line + plain-English summary of what the CPU Profile will apply. */
function cpuProfileNotes(): string {
  const id = config.launch.cpuProfile
  let detail: string
  if (id === 'custom') {
    detail = 'Uses your manual Subrender Workers and Async Compute settings.'
  } else if (id === 'auto') {
    detail = hardware
      ? hardware.cpuAuto.reason
      : 'Detecting your CPU…'
  } else {
    const p = hardware?.cpuProfiles.find(profile => profile.id === id)
    detail = p ? `Applies ${describeCpuValues(p.workers, p.asyncCompute)}.` : ''
  }
  return `
        <p class="setting-desc exp-note">Experimental — values are still being tuned with tester feedback. Switch back to Custom if anything gets worse.</p>
        ${detail ? `<p class="setting-desc cpu-detect">${esc(detail)}</p>` : ''}`
}

function renderOptiScalerStatusCallout(): string {
  if (!config.launch.optiscalerXefg && !optiStatus?.backupExists) return ''
  if (optiStatus?.blockedByFile) {
    return `
      <div class="callout" role="note">
        <div class="callout-body">
          <span class="callout-icon">${icons.info}</span>
          <p class="callout-text"><strong>OptiScaler bị chặn bởi file lạ:</strong> <code data-no-i18n>${esc(optiStatus.blockedByFile)}</code> chưa rõ nguồn gốc nên chưa thể kích hoạt XeFG 2×–6×.</p>
        </div>
        <div class="callout-actions">
          <button type="button" class="btn sm primary" data-action="optiscaler-backup-install"${optiStatusBusy ? ' disabled' : ''}><span>Sao lưu dxgi.dll cũ &amp; kích hoạt OptiScaler</span></button>
        </div>
      </div>`
  }
  if (config.launch.optiscalerXefg && optiStatus && optiStatus.missingRuntimes.length > 0) {
    return `
      <div class="callout" role="note">
        <div class="callout-body">
          <span class="callout-icon">${icons.info}</span>
          <p class="callout-text"><strong>Thiếu gói lõi OptiScaler:</strong> <code data-no-i18n>${esc(optiStatus.missingRuntimes.join(', '))}</code>. Hãy cài đủ 3 gói trong tab Lõi.</p>
        </div>
        <div class="callout-actions">
          <button type="button" class="btn sm primary" data-tab="Runtimes"><span>Mở tab Lõi</span></button>
        </div>
      </div>`
  }
  if (optiStatus?.ready && config.launch.optiscalerXefg) {
    return `
      <div class="callout" role="status">
        <div class="callout-body">
          <span class="callout-icon">${icons.check}</span>
          <p class="callout-text">OptiScaler XeFG <strong data-no-i18n>${optiStatus.multiplier}×</strong> sẵn sàng tại <code data-no-i18n>${esc(optiStatus.activeDir)}</code>.</p>
        </div>
        ${
          optiStatus.backupExists
            ? `<div class="callout-actions"><button type="button" class="btn sm" data-action="optiscaler-restore-backup"${optiStatusBusy ? ' disabled' : ''}><span>Khôi phục dxgi.dll cũ</span></button></div>`
            : ''
        }
      </div>`
  }
  if (optiStatus?.backupExists) {
    return `
      <div class="callout" role="note">
        <div class="callout-body">
          <span class="callout-icon">${icons.info}</span>
          <p class="callout-text">Đang có bản sao lưu <code data-no-i18n>dxgi.dll.rs-backup</code> cũ tại <code data-no-i18n>${esc(optiStatus.activeDir)}</code>.</p>
        </div>
        <div class="callout-actions">
          <button type="button" class="btn sm" data-action="optiscaler-restore-backup"${optiStatusBusy ? ' disabled' : ''}><span>Khôi phục dxgi.dll cũ</span></button>
        </div>
      </div>`
  }
  return ''
}

function renderLaunchFieldRow(field: LaunchFieldMeta): string {
  const id = field.control === 'dll' ? 'path-mfgUnlocker' : 'option-' + field.key
  const val = config.launch[field.key]
  const modified = isLaunchModified(field.key)
  const dim = getFieldDimState(field.key)

  let desc = dim.disabled && dim.offHint ? dim.offHint : field.description
  let extraAction = ''
  if (field.key === 'asyncCompute' && !dim.disabled && config.launch.asyncCompute && config.launch.subrenderWorkers > 5) {
    desc = 'Inactive with the selected worker count. Select Auto or 5 in Subrender Workers to enable game async compute.'
  }

  if (field.key === 'useMfgUnlocker' && !dim.disabled) {
    const stack = dlssFgStackState()
    if (stack.checked) {
      if (stack.streamlineReady && stack.mfgReady) {
        desc = 'MFG-Unlocker v1.7.3 verified — unlocks native DLSS Frame Gen (2×–4×) on RTX 20/30/40.'
      } else {
        desc = 'Requires NVIDIA Streamline + MFG-Unlocker runtimes to unlock DLSS Frame Gen on RTX 20/30/40.'
        extraAction = `<button type="button" class="btn sm primary" data-action="install-dlss-fg">${icons.download}<span>Install</span></button>`
      }
    }
  }

  if (field.control === 'dll') {
    const strVal = String(val ?? '')
    return `
      <div class="setting-row is-path-row ${modified ? 'is-modified' : ''}" data-row-key="${esc(field.key)}">
        <div class="setting-path-head">
          <div class="setting-info">
            <div class="setting-label-row">
              <label class="setting-label" for="${id}">${esc(field.label)}</label>
              <span class="mod-dot" title="Modified from default"></span>
            </div>
            <p class="setting-desc">${esc(desc)}</p>
          </div>
          <button type="button" class="btn sm icon-only ghost revert-btn"
            data-revert-kind="option" data-revert-key="${esc(field.key)}"
            title="Clear ${esc(field.label)}" aria-label="Clear ${esc(field.label)}">${icons.revert}</button>
        </div>
        <div class="path-input-group">
          <input class="input" id="${id}" data-path="mfgUnlocker" spellcheck="false"
            value="${esc(strVal)}" placeholder="Auto · uses built-in mfg/MFGUnlocker.dll" title="${esc(strVal)}">
          ${strVal ? `<button type="button" class="btn sm icon-only ghost" data-clear-path="mfgUnlocker" title="Clear override" aria-label="Clear override">${icons.close}</button>` : ''}
          <button type="button" class="btn sm" data-pick="mfgUnlocker">${icons.folder}<span>Browse</span></button>
        </div>
      </div>`
  }

  let controlHtml = ''
  let cellClass = 'setting-control-cell'
  let stacked = false

  if (field.control === 'segmented' && field.choices) {
    const segOpts = field.choices.map(([v, l]) => ({ value: v, label: l }))
    stacked = field.key !== 'console' && isWideSeg(segOpts)
    controlHtml = renderSegmentedHtml(
      'option',
      field.key,
      String(val),
      segOpts,
      dim.disabled,
    )
    if (field.key === 'console') controlHtml = `<div class="console-pair">${controlHtml}${renderPs5ProPill()}</div>`
  } else if (field.control === 'select' && field.choices) {
    cellClass += ' wide'
    controlHtml = `
      <div class="select-wrap">
        <select id="${id}" class="select-native" data-option="${esc(field.key)}"${dim.disabled ? ' disabled' : ''}>
          ${field.choices.map(([v, l]) => `<option value="${esc(v)}"${(val == null ? v === '' : String(val) === v) ? ' selected' : ''}>${esc(l)}</option>`).join('')}
        </select>
        <span class="select-chevron">${icons.chevron}</span>
      </div>`
  } else if (field.control === 'bias') {
    controlHtml = `
      <input id="${id}" class="input" data-option="mipBias" list="bias-modes" spellcheck="false"
        value="${esc(val)}" placeholder="stable" aria-label="Mip bias mode or numeric offset">
      <datalist id="bias-modes">${field.choices?.map(([v]) => `<option value="${esc(v)}"></option>`).join('')}</datalist>`
  } else if (field.control === 'toggle') {
    const on = field.words ? val === field.words[1] : !!val
    controlHtml = `
      ${extraAction}
      <label class="switch">
        <input id="${id}" type="checkbox" data-option="${esc(field.key)}"${on ? ' checked' : ''}${dim.disabled ? ' disabled' : ''}>
        <span class="switch-track"></span>
      </label>`
  } else {
    cellClass += ' num-cell'
    controlHtml = `
      <div class="num-wrap ${field.unit ? 'has-unit' : ''}">
        <input id="${id}" class="input" type="number" data-option="${esc(field.key)}"
          value="${val == null ? '' : esc(val)}"
          ${field.min != null ? `min="${field.min}"` : ''}
          ${field.max != null ? `max="${field.max}"` : ''}
          step="${field.control === 'integer' ? '1' : 'any'}"
          placeholder="${esc(field.placeholder ?? '')}"${dim.disabled ? ' disabled' : ''}>
        ${field.unit ? `<span class="num-unit">${esc(field.unit)}</span>` : ''}
      </div>`
  }

  const engine = field.key === 'engine'
  return `
    <div class="setting-row ${modified ? 'is-modified' : ''} ${dim.disabled ? 'is-dimmed' : ''}${stacked ? ' is-stacked' : ''}${engine ? ' native-switch' : ''}" data-row-key="${esc(field.key)}"${engine ? ` data-engine="${esc(val)}"` : ''}${dimTitle(dim)}>
      <div class="setting-info">
        <div class="setting-label-row">
          <label class="setting-label" for="${id}">${esc(field.label)}</label>
          ${field.key === 'cpuProfile' ? '<span class="exp-badge">Experimental</span>' : ''}
          <span class="mod-dot" title="Modified from default"></span>
        </div>
        <p class="setting-desc">${esc(desc)}</p>
        ${field.notes?.map(note => `<p class="setting-desc engine-note">${esc(note)}</p>`).join('') ?? ''}
        ${field.key === 'cpuProfile' ? cpuProfileNotes() : ''}
        ${field.key === 'useMfgUnlocker' ? nativeMfgNote() : ''}
        ${field.key === 'optiscalerXefg' ? renderOptiScalerStatusCallout() : ''}
      </div>
      <div class="${cellClass}">
        <button type="button" class="btn sm icon-only ghost revert-btn"
          data-revert-kind="option" data-revert-key="${esc(field.key)}"
          title="Reset ${esc(field.label)}" aria-label="Reset ${esc(field.label)}"${dim.disabled ? ' disabled' : ''}>${icons.revert}</button>
        ${controlHtml}
      </div>
    </div>`
}

function renderPathSettingRow(key: keyof Paths): string {
  const field = pathFields.find(f => f.key === key)!
  const val = config.paths[key]
  const st = pathStates[key]
  const dotCls = st.state === 'ok' ? 'ok' : st.state === 'optional' ? 'hollow' : 'warn'
  const stateCls = st.state === 'ok' ? 'ok' : st.state === 'optional' ? '' : 'warn'
  const dim = getFieldDimState(key)
  const off = dim.disabled ? ' disabled' : ''
  const clearBtn =
    field.optional && val
      ? `<button type="button" class="btn sm icon-only ghost" data-clear-path="${field.key}" title="Clear ${esc(field.label)}" aria-label="Clear ${esc(field.label)}"${off}>${icons.close}</button>`
      : ''

  return `
    <div class="setting-row is-path-row${dim.disabled ? ' is-dimmed' : ''}" data-path-row="${field.key}"${dimTitle(dim)}>
      <div class="setting-path-head">
        <div class="setting-info">
          <div class="setting-label-row">
            <span class="dot ${dotCls}" id="path-dot-${field.key}"></span>
            <label class="setting-label" for="path-${field.key}">${esc(field.label)}</label>
            <span class="path-state-inline ${stateCls}" id="path-state-${field.key}">${esc(st.detail)}</span>
          </div>
          <p class="setting-desc">${esc(dim.offHint ?? field.help)}</p>
        </div>
      </div>
      <div class="path-input-group">
        <input class="input" id="path-${field.key}" data-path="${field.key}" spellcheck="false"
          value="${esc(val)}" placeholder="${esc(field.help)}" title="${esc(val)}"${off}>
        ${clearBtn}
        <button type="button" class="btn sm" data-pick="${field.key}"${off}>${icons.folder}<span>Browse</span></button>
      </div>
    </div>`
}

let audioOutputs: AudioOutput[] = []
let audioOutputsLoaded = false

async function refreshAudioOutputs(): Promise<void> {
  if (audioOutputsLoaded) return
  audioOutputsLoaded = true
  try {
    audioOutputs = await invoke<AudioOutput[]>('audio_outputs')
    if (tab === 'Settings' && settingsTab === 'sound') drawSettingsTabContent()
  } catch {
    audioOutputs = []
  }
}

function renderAudioDeviceRow(): string {
  const curId = values['audio_device'] ?? 'default'
  const curName = values['audio_device_name'] ?? ''
  const options = audioOutputs.map(
    o => `<option value="${esc(o.id)}" data-device-name="${esc(o.name)}"${o.id === curId ? ' selected' : ''}>${esc(o.name)}</option>`,
  )
  if (curId !== 'default' && !audioOutputs.some(o => o.id === curId)) {
    options.unshift(`<option value="${esc(curId)}" data-device-name="${esc(curName)}" selected>${esc(curName || curId)} (disconnected)</option>`)
  }
  return `
    <div class="setting-row${curId !== 'default' ? ' is-modified' : ''}" data-row-key="audio_device">
      <div class="setting-info">
        <div class="setting-label-row">
          <span class="setting-label">Output device</span>
          <span class="badge-native">Native</span>
        </div>
        <p class="setting-desc">Where the sound plays. If it is unplugged, the Windows default takes over.</p>
      </div>
      <div class="setting-control-cell">
        <select class="select-native" id="audio-device-select" data-audio-device aria-label="Output device">
          <option value="default"${curId === 'default' ? ' selected' : ''}>Windows default</option>
          ${options.join('')}
        </select>
      </div>
    </div>`
}

function renderFieldByKey(key: string): string {
  if (key === 'aspectRatio') return renderAspectRatioRow()
  if (key === 'audio_device') return renderAudioDeviceRow()
  const def = definitions.get(key)
  if (def) return renderTitleSettingRow(def)
  const lf = launchFields.find(f => f.key === key)
  if (lf) return renderLaunchFieldRow(lf)
  return ''
}

function presetDisabled(): boolean {
  return !config.paths.dataDir || isBusyProcess() || presetBusy
}

function presetActive(presetValues: Values | null): boolean {
  if (!presetValues) return false
  const preset = Object.entries(presetValues)
  // A PS5 Pro file from before Beer RR has no line for it: that is off.
  return preset.length > 0 && preset.every(([key, value]) =>
    values[key] === value || (key === 'beer_rr' && value === 'off' && (values[key] ?? 'default') === 'default'))
}

function renderPs5ProPill(): string {
  const disabled = presetDisabled() ? ' disabled' : ''
  const active = presetActive(ps5PresetValues)
  const undo = hasSettingsBackup
    ? `<button type="button" class="ps5-undo" data-action="restore-settings-backup" title="Restore previous settings" aria-label="Restore previous settings"${disabled}>${icons.revert}</button>`
    : ''
  return `<span class="ps5-sep" aria-hidden="true"></span><button type="button" class="ps5-pill" data-action="apply-ps5-pro-preset" aria-pressed="${active}" title="Preset đồ họa 60 FPS (chạy trên nền Series X). Chỉnh tay mục bên dưới sẽ tắt dấu ✓ để báo đang dùng cấu hình tùy chỉnh."${disabled}>${active ? `<span class="ps5-pill-glyph">${icons.check}</span>` : ''}<span class="ps5-pill-text">Preset PS5 Pro</span></button>${undo}`
}

function renderShareSettings(): string {
  const disabled = presetDisabled() ? ' disabled' : ''
  return `
    <div class="ps5-share-card share-settings" role="note">
      <strong>Share settings</strong>
      <p>Save your graphics and launch options to one file, or load a friend's. Resolution, HDR and folders stay on each PC. Your current settings are backed up before an import.</p>
      <div class="ps5-share-btns">
        <button type="button" class="btn sm" data-action="export-settings"${disabled}>${icons.upload}<span>Export</span></button>
        <button type="button" class="btn sm primary" data-action="import-settings"${disabled}>${icons.download}<span>Import</span></button>
      </div>
    </div>`
}

function renderUpscalingCallout(): string {
  const nvidia = isNvidiaGpu()
  const dlssFgCapable = nvidia && nvidiaSupportsDlssFg(hardware?.gpu)
  const stack = dlssFgStackState()

  if (!nvidia) {
    return `
      <div class="callout" role="note">
        <div class="callout-body">
          <span class="callout-icon">${icons.info}</span>
          <p class="callout-text">
            <strong>Recommended Setup:</strong> Enable <strong>FSR Quality</strong> and <strong>FSR 2× Frame Generation</strong> for smooth 60+ FPS on AMD and Intel GPUs.
          </p>
        </div>
        <div class="callout-actions">
          <button type="button" class="btn sm primary" data-action="apply-best-preset">Apply FSR 2× Setup</button>
        </div>
      </div>`
  }

  if (!dlssFgCapable) {
    const xessMissing = runtimesChecked && packages.some(pkg => pkg.id === 'xess' && pkg.status === 'Missing')
    return `
      <div class="callout" role="note">
        <div class="callout-body">
          <span class="callout-icon">${icons.spark}</span>
          <p class="callout-text">
            <strong>RTX 20/30 Optimal Setup:</strong> Pair DLSS Quality with Intel XeSS 2× Frame Generation + Reflex (keeps MFG-Unlocker off to avoid Present stalls and +1.3 GiB VRAM overhead).
          </p>
        </div>
        <div class="callout-actions">
          ${
            xessMissing
              ? `<button type="button" class="btn sm primary" data-runtime="xess">${icons.download}<span>Install Intel XeSS 3.0.2</span></button>`
              : ''
          }
          <button type="button" class="btn sm ${xessMissing ? '' : 'primary'}" data-action="apply-best-preset">Apply Best RTX Setup</button>
        </div>
      </div>`
  }

  const needsInstall = stack.checked && (!stack.streamlineReady || !stack.mfgReady)
  return `
    <div class="callout" role="note">
      <div class="callout-body">
        <span class="callout-icon">${icons.spark}</span>
        <p class="callout-text">
          <strong>Native DLSS Frame Gen (RTX 40/50):</strong> Built-in MFG-Unlocker v1.7.3 unlocks NVIDIA Streamline DLSS Frame Generation (2×–4×) + Reflex on RTX 40/50 GPUs.
        </p>
      </div>
      <div class="callout-actions">
        ${
          needsInstall
            ? `<button type="button" class="btn sm primary" data-action="install-dlss-fg">${icons.download}<span>Install DLSS FG + MFG</span></button>`
            : ''
        }
        <button type="button" class="btn sm ${needsInstall ? '' : 'primary'}" data-action="apply-best-preset">Apply Best RTX Setup</button>
      </div>
    </div>`
}

function renderDlssRuntimeCallouts(): string {
  if (!runtimesChecked) return ''
  const dlssAvailable = !getFieldDimState('dlssPreset').disabled
  const dlssInt8Available = !getFieldDimState('dlssInt8').disabled
  const fg = settingValue('frame_generation')
  const fgActive = fg !== 'default' && fg !== 'off'
  const wantsXess = settingValue('upscaler') === 'xess' || (fgActive && settingValue('frame_generator') === 'xess')
  const nr = isNrEnabled()
  const gpu = hardware?.gpu ?? ''
  const features = [
    { enabled: settingValue('frame_warp') === 'on', id: 'dlss-latewarp', label: 'Reflex 2 Frame Warp' },
    { enabled: nr && /RTX\s*50\d\d/i.test(gpu), id: 'dlss-nr', label: 'signed DLSS 5 Neural Rendering' },
    { enabled: nr && /RTX\s*[234]0\d\d/i.test(gpu), id: 'dlss-nr-compat', label: 'unsigned openNR for DLSS 5' },
    { enabled: wantsXess, id: 'xess', label: 'Intel XeSS 3.0.2' },
    { enabled: dlssAvailable && settingValue('ray_reconstruction') === 'on', id: 'dlss-rr', label: 'DLSS Ray Reconstruction' },
    { enabled: dlssInt8Available && config.launch.dlssInt8 !== 'off', id: 'dlss-int8', label: 'DLSS INT8 Accelerator' },
  ]
  const unavailable = !config.paths.larpExe
  const disabled = unavailable || runtimeBusy || isBusyProcess() || updateInstalling
  return features
    .filter(({ enabled, id }) => enabled && packages.some(pkg => pkg.id === id && pkg.status === 'Missing'))
    .map(({ id, label }) => `
      <div class="callout" role="note">
        <div class="callout-body">
          <span class="callout-icon">${icons.info}</span>
          <p class="callout-text">Install the <strong>${esc(label)}</strong> runtime to use this setting.</p>
        </div>
        <div class="callout-actions">
          <button type="button" class="btn sm primary" data-runtime="${esc(id)}" data-unavailable="${unavailable}"${disabled ? ' disabled' : ''}>
            ${icons.download}<span>Install ${esc(label)}</span>
          </button>
        </div>
      </div>`)
    .join('')
}

function formatKeyLabel(token: string): string {
  const map: Record<string, string> = {
    Mouse1: 'LMB',
    Mouse2: 'RMB',
    Mouse3: 'MMB',
    Mouse4: 'MB4',
    Mouse5: 'MB5',
    WheelUp: 'Wheel ↑',
    WheelDown: 'Wheel ↓',
    CapsLock: 'Caps',
    Backspace: 'Bksp',
    Left: '←',
    Up: '↑',
    Right: '→',
    Down: '↓',
  }
  if (map[token]) return map[token]
  if (/^0x[0-9a-f]{2}$/i.test(token)) {
    const code = Number.parseInt(token.slice(2), 16)
    if (code >= 0x70 && code <= 0x7b) return `F${code - 0x6f}`
    if (code >= 0x60 && code <= 0x69) return `Num${code - 0x60}`
    const vkNames: Record<number, string> = {
      0x14: 'Caps',
      0x21: 'PgUp',
      0x22: 'PgDn',
      0x23: 'End',
      0x24: 'Home',
      0x2d: 'Ins',
      0x2e: 'Del',
      0xa0: 'LShift',
      0xa1: 'RShift',
      0xa2: 'LCtrl',
      0xa3: 'RCtrl',
      0xa4: 'LAlt',
      0xa5: 'RAlt',
      0xba: ';',
      0xbb: '=',
      0xbc: ',',
      0xbd: '-',
      0xbe: '.',
      0xbf: '/',
      0xc0: '`',
      0xdb: '[',
      0xdc: '\\',
      0xdd: ']',
      0xde: "'",
    }
    if (vkNames[code]) return vkNames[code]
  }
  return token
}

function domKeyToToken(event: KeyboardEvent): string | null {
  const { code, key } = event
  if (/^Key([A-Z])$/.test(code)) return code.slice(3)
  if (/^Digit([0-9])$/.test(code)) return code.slice(5)
  if (key.length === 1 && /^[a-z0-9]$/i.test(key)) return key.toUpperCase()
  const named: Record<string, string> = {
    Backspace: 'Backspace',
    Tab: 'Tab',
    Enter: 'Enter',
    NumpadEnter: 'Enter',
    ShiftLeft: 'Shift',
    ShiftRight: 'Shift',
    ControlLeft: 'Ctrl',
    ControlRight: 'Ctrl',
    AltLeft: 'Alt',
    AltRight: 'Alt',
    CapsLock: 'CapsLock',
    Space: 'Space',
    ArrowLeft: 'Left',
    ArrowUp: 'Up',
    ArrowRight: 'Right',
    ArrowDown: 'Down',
  }
  if (named[code]) return named[code]
  if (/^F([1-9]|1[0-2])$/.test(code)) {
    return code
  }
  if (/^Numpad([0-9])$/.test(code)) {
    return 'Num' + code.slice(6)
  }
  const extraVk: Record<string, number> = {
    CapsLock: 0x14,
    PageUp: 0x21,
    PageDown: 0x22,
    End: 0x23,
    Home: 0x24,
    Insert: 0x2d,
    Delete: 0x2e,
    Semicolon: 0xba,
    Equal: 0xbb,
    Comma: 0xbc,
    Minus: 0xbd,
    Period: 0xbe,
    Slash: 0xbf,
    Backquote: 0xc0,
    BracketLeft: 0xdb,
    Backslash: 0xdc,
    BracketRight: 0xdd,
    Quote: 0xde,
  }
  if (extraVk[code] != null) {
    return '0x' + extraVk[code].toString(16).toUpperCase().padStart(2, '0')
  }
  return null
}

function mouseButtonToToken(button: number): string | null {
  switch (button) {
    case 0:
      return 'Mouse1'
    case 2:
      return 'Mouse2'
    case 1:
      return 'Mouse3'
    case 3:
      return 'Mouse4'
    case 4:
      return 'Mouse5'
    default:
      return null
  }
}

async function refreshBindings(notify = false): Promise<void> {
  bindingsLoading = true
  bindingsError = undefined
  try {
    const payload = await invoke<BindingsPayload>('load_bindings', {
      bindingsPath: config.paths.bindings,
      gameDir: config.paths.gameDir,
    })
    bindingsState = payload.bindings
    bindingsPath = payload.path
    bindingsExists = payload.exists
    if (notify) setNotice('Reloaded bindings.ini from disk.')
  } catch (error) {
    bindingsError = error instanceof Error ? error.message : String(error)
    if (notify) setNotice(error, true)
  } finally {
    bindingsLoading = false
    if (tab === 'Settings' && settingsTab === 'keybinds') drawSettingsTabContent()
  }
}

async function persistBindings(label = 'Saved'): Promise<void> {
  if (!bindingsState) return
  savingCount++
  updateSyncPill()
  try {
    const payload = await invoke<BindingsPayload>('save_bindings', {
      bindingsPath: config.paths.bindings,
      gameDir: config.paths.gameDir,
      bindings: bindingsState,
    })
    bindingsState = payload.bindings
    bindingsPath = payload.path
    bindingsExists = payload.exists
    bindingsError = undefined
    if (!config.paths.bindings && payload.path) {
      config.paths.bindings = payload.path
      await invoke<void>('save_config', { config })
    }
    flashSaved(label)
  } catch (error) {
    setNotice(error, true)
  } finally {
    savingCount = Math.max(0, savingCount - 1)
    updateSyncPill()
  }
}

function scheduleBindingsSave(label = 'Saved', delay = 180): void {
  window.clearTimeout(bindingsSaveTimer)
  bindingsSaveTimer = window.setTimeout(() => {
    void persistBindings(label)
  }, delay)
}

function commitCapturedKey(token: string): void {
  if (!capturingBind || !bindingsState) return
  const { action, index } = capturingBind
  capturingBind = null
  const current = [...(bindingsState.keys[action] ?? [])]
  const existingIdx = current.findIndex(k => k.toLowerCase() === token.toLowerCase())
  if (index === null) {
    if (existingIdx === -1) current.push(token)
  } else {
    if (existingIdx !== -1 && existingIdx !== index) {
      current.splice(existingIdx, 1)
    }
    const targetIdx = Math.min(index, current.length)
    if (targetIdx < current.length) current[targetIdx] = token
    else current.push(token)
  }
  bindingsState.keys[action] = current
  drawSettingsTabContent()
  void persistBindings('Keybind saved')
}

function getDiscordConfig(): DiscordRpcConfig {
  if (!config.discord) {
    config.discord = { enabled: true, clientId: '', showActivity: true }
  }
  return config.discord
}

function renderDiscordRpcStatusText(status?: DiscordRpcStatus): string {
  if (!status) return 'Starting…'
  const parts: string[] = [status.message]
  if (status.details) {
    parts.push(status.activityState ? `${status.details} — ${status.activityState}` : status.details)
  }
  if (status.gameRunning && status.telemetryAvailable) {
    const bits: string[] = []
    if (status.onMission) bits.push('Mission active')
    if (status.region) bits.push(status.region)
    if (status.coords) bits.push(`(${status.coords[0]}, ${status.coords[1]}, ${status.coords[2]})`)
    if (bits.length) parts.push(`Live: ${bits.join(' · ')}`)
  }
  return parts.join(' • ')
}

function renderDiscordRpcSection(): string {
  const dc = getDiscordConfig()
  const st = discordStatus
  return `
      <div class="adv-section" id="discord-rpc-section">
        <h3 class="adv-section-title">Discord Rich Presence</h3>
        <div class="flat-rows">
          <div class="setting-row">
            <div class="setting-info">
              <div class="setting-label-row">
                <span class="setting-label">Enable Discord Rich Presence</span>
              </div>
              <p class="setting-desc" id="discord-rpc-status-line">${esc(renderDiscordRpcStatusText(st))}</p>
            </div>
            <div class="setting-control-cell">
              <label class="switch">
                <input id="dc-enabled" type="checkbox" data-discord="enabled"${dc.enabled ? ' checked' : ''}>
                <span class="switch-track"></span>
              </label>
            </div>
          </div>
          <div class="setting-row">
            <div class="setting-info">
              <div class="setting-label-row">
                <span class="setting-label">Show Activity &amp; Map Area</span>
              </div>
              <p class="setting-desc">Reads live game state (read-only) to show mission status, driving/flying/boating, and sub-areas from <code>discord-regions.json</code>.</p>
            </div>
            <div class="setting-control-cell">
              <label class="switch">
                <input id="dc-show-activity" type="checkbox" data-discord="showActivity"${dc.showActivity ? ' checked' : ''}>
                <span class="switch-track"></span>
              </label>
            </div>
          </div>
          <div class="setting-row">
            <div class="setting-info">
              <div class="setting-label-row">
                <span class="setting-label">Discord Application ID (optional override)</span>
              </div>
              <p class="setting-desc">Automatically fetched from the server config (<code>discord-rpc.json</code>) or build-time default. Leave blank unless you want to use your own Discord Developer app.</p>
            </div>
            <div class="setting-control-cell" style="display:flex;gap:8px;align-items:center;">
              <input id="dc-client-id" class="input" type="text" data-discord="clientId" value="${esc(dc.clientId)}" placeholder="Server default" spellcheck="false" style="width:200px;">
              <button type="button" class="btn sm" data-action="open-link" data-link="discord-dev">Portal</button>
            </div>
          </div>
          <div class="setting-row">
            <div class="setting-info">
              <div class="setting-label-row">
                <span class="setting-label">Map Sub-Areas File</span>
              </div>
              <p class="setting-desc">Customize <code>rect</code> or <code>polygon</code> zones for neighborhoods and districts in <code>discord-regions.json</code> (auto-reloads live).</p>
            </div>
            <div class="setting-control-cell">
              <button type="button" class="btn sm" data-action="open-discord-regions">Edit Zones</button>
            </div>
          </div>
        </div>
      </div>`
}

async function refreshDiscordStatus(): Promise<void> {
  const status = await invoke<DiscordRpcStatus>('discord_rpc_status').catch(() => undefined)
  if (!status) return
  discordStatus = status
  updateDiscordStatusLine()
}

function updateDiscordStatusLine(): void {
  const line = el('discord-rpc-status-line')
  if (line) {
    line.textContent = renderDiscordRpcStatusText(discordStatus)
  }
  const pill = el('rs-discord-pill')
  if (pill) {
    const st = discordStatus?.state ?? 'starting'
    const connected = st === 'connected'
    const dot = pill.querySelector('.dot')
    if (dot) dot.className = connected ? 'dot ok' : st === 'disabled' ? 'dot hollow' : 'dot warn'
    const label = connected
      ? 'Discord Community · Rich Presence active'
      : 'Discord Community'
    pill.title = label
    pill.setAttribute('aria-label', label)
    pill.classList.toggle('is-active', connected)
  }
}

function renderAppearanceSection(): string {
  const active = detectActivePreset(config.theme)
  const custom = hasCustomTokenOverrides(config.theme)
  const preset = getPreset(active)
  const resolved = resolveEffectiveTokens(config.theme)
  const chips = PALETTE_PRESETS.map(p => {
    const pressed = p.id === active && !custom
    return `<button type="button" class="theme-chip" data-preset="${p.id}" aria-pressed="${pressed}" title="${esc(p.tagline)}">
      <span class="theme-chip-dots" aria-hidden="true">
        <span style="background:${p.tokens.bg}"></span>
        <span style="background:${p.tokens.surface}"></span>
        <span style="background:${p.tokens.accent}"></span>
      </span>
      <span>${esc(p.name)}</span>
    </button>`
  }).join('')

  return `
    <div class="adv-section">
      <h3 class="adv-section-title">Appearance &amp; Theme</h3>
      <div class="flat-rows">
        <div class="setting-row">
          <div class="setting-info">
            <div class="setting-label-row">
              <span class="setting-label">Interface size</span>
            </div>
            <p class="setting-desc">Auto grows the launcher with its window, so a maximized window on a big screen gets bigger text and controls.</p>
          </div>
          <div class="setting-control-cell">${renderUiScaleControl()}</div>
        </div>
        <div class="setting-row">
          <div class="setting-info">
            <div class="setting-label-row">
              <span class="setting-label">Language</span>
            </div>
            <p class="setting-desc">Language of the launcher. The game keeps its own language setting.</p>
          </div>
          <div class="setting-control-cell">${renderLanguageControl()}</div>
        </div>
        <div class="setting-row">
          <div class="setting-info">
            <div class="setting-label-row">
              <span class="setting-label">Color Theme</span>
            </div>
            <p class="setting-desc">Applies to the R&amp;S Studio launcher and all in-game overlays (F9 performance HUD, F10 menu, pipeline progress). Default: R&amp;S Chrome.</p>
          </div>
          <div class="setting-control-cell">
            <div class="theme-presets-inline">${chips}</div>
          </div>
        </div>
        <div class="setting-row">
          <div class="setting-info">
            <div class="setting-label-row">
              <span class="setting-label">Palette Studio</span>
            </div>
            <p class="setting-desc">Fine-tune individual background, surface, text, and accent colors for both launcher and overlays.</p>
          </div>
          <div class="setting-control-cell">
            <button type="button" class="palette-trigger" id="palette-trigger"
              data-action="open-palette" aria-haspopup="dialog" aria-expanded="${paletteOpen}" aria-controls="palette-drawer">
              <span class="swatch-trio" id="palette-trigger-swatches" aria-hidden="true">
                ${[resolved.bg, resolved.surface, resolved.accent].map(c => `<span class="swatch-dot" style="background:${c}"></span>`).join('')}
              </span>
              <span id="palette-trigger-name">${esc(custom ? `${preset.name} (Custom)` : preset.name)}</span>
            </button>
          </div>
        </div>
      </div>
    </div>`
}

function renderKeybindsTab(): string {
  if (bindingsLoading && !bindingsState) {
    return `<div class="empty-state">Loading bindings.ini…</div>`
  }
  if (!bindingsState) {
    return `<div class="empty-state">${esc(bindingsError || 'Could not load bindings.ini.')}
      <div style="margin-top:10px"><button type="button" class="btn sm" data-action="reload-bindings">${icons.refresh}<span>Retry</span></button></div>
    </div>`
  }
  const b = bindingsState
  const aimSliderPct = Math.max(0, Math.min(100, ((b.aimSensitivity - 0.0001) / (0.01 - 0.0001)) * 100))
  const stickSliderPct = Math.max(0, Math.min(100, ((b.sensitivity - 0.01) / (0.5 - 0.01)) * 100))

  const groupsHtml = keybindGroups
    .map(group => {
      const rowsHtml = group.actions
        .map(action => {
          const bound = b.keys[action.key] ?? []
          const isCapturingHere = capturingBind?.action === action.key
          const pillsHtml = bound
            .map((token, idx) => {
              if (isCapturingHere && capturingBind?.index === idx) {
                return `<span class="kb-capture-box">
                  <span class="kb-capture-prompt">Press key / mouse…</span>
                  <button type="button" class="btn sm ghost" data-kb-bind-esc="1" title="Bind Escape key">Esc</button>
                  <button type="button" class="btn sm ghost" data-kb-cancel="1">Cancel</button>
                </span>`
              }
              return `<span class="kb-pill">
                <button type="button" class="kb-pill-key" data-kb-capture="${esc(action.key)}" data-kb-index="${idx}" title="Click to rebind (${esc(token)})">${esc(formatKeyLabel(token))}</button>
                <button type="button" class="kb-pill-remove" data-kb-remove="${esc(action.key)}" data-kb-index="${idx}" aria-label="Remove ${esc(token)} from ${esc(action.label)}">${icons.close}</button>
              </span>`
            })
            .join('')

          const addCaptureHtml =
            isCapturingHere && capturingBind?.index === null
              ? `<span class="kb-capture-box">
                  <span class="kb-capture-prompt">Press key / mouse…</span>
                  <button type="button" class="btn sm ghost" data-kb-bind-esc="1" title="Bind Escape key">Esc</button>
                  <button type="button" class="btn sm ghost" data-kb-cancel="1">Cancel</button>
                </span>`
              : `<button type="button" class="kb-add-btn" data-kb-capture="${esc(action.key)}">${bound.length ? '+ Add' : '+ Bind'}</button>`

          return `
            <div class="setting-row">
              <div class="setting-info">
                <div class="setting-label-row">
                  <span class="setting-label">${esc(action.label)}</span>
                  <span class="kb-pad-tag">${esc(action.pad)}</span>
                </div>
                <p class="setting-desc">${esc(action.description)}</p>
              </div>
              <div class="setting-control-cell">
                <div class="kb-pills">${pillsHtml}${addCaptureHtml}</div>
              </div>
            </div>`
        })
        .join('')

      if (group.collapsible) {
        return `
          <details class="card adv-disclosure" id="kb-look-disclosure"${lookKeysOpen ? ' open' : ''}>
            <summary>
              <span class="card-head-left">
                <span class="card-title">${esc(group.title)}</span>
                <span class="card-subtitle">Hold Alt + mouse or use I/J/K/L for 360° minigames (hotwiring, lockpicking, fishing)</span>
              </span>
              <span class="chevron">${icons.chevron}</span>
            </summary>
            <div class="flat-rows inset">${rowsHtml}</div>
          </details>`
      }

      return `
        <div class="adv-section">
          <h3 class="adv-section-title">${esc(group.title)}</h3>
          <div class="flat-rows">${rowsHtml}</div>
        </div>`
    })
    .join('')

  return `
    <div class="kb-toolbar">
      <div class="kb-toolbar-meta">
        <span class="kb-toolbar-path" title="${esc(bindingsPath)}">${esc(bindingsPath || 'bindings.ini')}${bindingsExists ? '' : ' (will be created on edit)'}</span>
        <span class="kb-toolbar-hint">Click any binding to rebind with keyboard, mouse buttons (LMB–MB5), or scroll wheel. Esc cancels capture.</span>
      </div>
      <button type="button" class="btn sm ghost" data-action="reload-bindings" title="Reload bindings.ini from disk">
        ${icons.refresh}<span>Reload</span>
      </button>
    </div>

    <div class="callout">
      <div class="callout-body">
        <span class="callout-icon">${icons.info}</span>
        <span class="callout-text"><strong>In-game preset: Classic.</strong> Make sure the game's in-game controller scheme (<strong>Pause → Settings → Controls</strong>) is set to <strong>Classic</strong> so <strong>Shift</strong> sprints, <strong>Ctrl</strong> crouches, <strong>Space</strong> jumps, and PC key prompts match your bindings.</span>
      </div>
    </div>

    <div class="adv-section">
      <h3 class="adv-section-title">General</h3>
      <div class="flat-rows">${renderFieldByKey('keyboardMouse')}</div>
    </div>

    <div class="adv-section">
      <h3 class="adv-section-title">DualSense Controller</h3>
      <div class="flat-rows">${dualsenseFields.map(renderFieldByKey).join('')}</div>
    </div>

    <div class="adv-section">
      <h3 class="adv-section-title">Mouse, Aim &amp; Sprint</h3>
      <div class="flat-rows">
        <div class="setting-row">
          <div class="setting-info">
            <div class="setting-label-row"><span class="setting-label">Native 1:1 Mouse Aim</span></div>
            <p class="setting-desc">Hooks the game camera for raw 1:1 mouse input without stick acceleration.</p>
          </div>
          <div class="setting-control-cell">
            <label class="switch">
              <input type="checkbox" data-kb-bool="nativeAim"${b.nativeAim ? ' checked' : ''}>
              <span class="switch-track"></span>
            </label>
          </div>
        </div>

        <div class="setting-row">
          <div class="setting-info">
            <div class="setting-label-row"><span class="setting-label">1:1 Aim Sensitivity</span></div>
            <p class="setting-desc">Radians per mouse count when Native 1:1 Aim is enabled (default 0.0015).</p>
          </div>
          <div class="setting-control-cell">
            <div class="kb-sens-control">
              <input type="range" class="range" data-kb-range="aimSensitivity" min="0.0001" max="0.01" step="0.0001"
                value="${Math.min(0.01, Math.max(0.0001, b.aimSensitivity))}" style="--fill:${aimSliderPct}%">
              <input type="number" class="input num" data-kb-num="aimSensitivity" min="0.00005" max="0.05" step="0.0001"
                value="${b.aimSensitivity}">
            </div>
          </div>
        </div>

        <div class="setting-row">
          <div class="setting-info">
            <div class="setting-label-row"><span class="setting-label">Stick Look Sensitivity</span></div>
            <p class="setting-desc">Fallback right-stick deflection per pixel when Native Aim is off or in weapon wheel (default 0.135).</p>
          </div>
          <div class="setting-control-cell">
            <div class="kb-sens-control">
              <input type="range" class="range" data-kb-range="sensitivity" min="0.01" max="0.5" step="0.005"
                value="${Math.min(0.5, Math.max(0.01, b.sensitivity))}" style="--fill:${stickSliderPct}%">
              <input type="number" class="input num" data-kb-num="sensitivity" min="0.005" max="5" step="0.005"
                value="${b.sensitivity}">
            </div>
          </div>
        </div>

        <div class="setting-row">
          <div class="setting-info">
            <div class="setting-label-row"><span class="setting-label">Invert Y-Axis</span></div>
            <p class="setting-desc">Swaps vertical up and down look direction for 1:1 mouse aim.</p>
          </div>
          <div class="setting-control-cell">
            <label class="switch">
              <input type="checkbox" data-kb-bool="invertY"${b.invertY ? ' checked' : ''}>
              <span class="switch-track"></span>
            </label>
          </div>
        </div>

        <div class="setting-row">
          <div class="setting-info">
            <div class="setting-label-row"><span class="setting-label">Menu &amp; Map Mouse Cursor</span></div>
            <p class="setting-desc">Enables hover selection, left/right click, wheel scroll, and map dragging with the mouse.</p>
          </div>
          <div class="setting-control-cell">
            <label class="switch">
              <input type="checkbox" data-kb-bool="menuMouse"${b.menuMouse ? ' checked' : ''}>
              <span class="switch-track"></span>
            </label>
          </div>
        </div>

        <div class="setting-row">
          <div class="setting-info">
            <div class="setting-label-row"><span class="setting-label">On-Screen Button Prompts</span></div>
            <p class="setting-desc">Shows PC keyboard key caps matching your bindings.ini, PlayStation symbols, or Xbox icons (applies on next launch).</p>
          </div>
          <div class="setting-control-cell">
            <div class="segmented" role="radiogroup" aria-label="Button Prompts">${promptStyleOptions
              .map(
                opt =>
                  `<button type="button" class="seg-btn" data-kb-prompts="${esc(opt.value)}" aria-pressed="${b.prompts === opt.value}">${esc(opt.label)}</button>`,
              )
              .join('')}</div>
          </div>
        </div>

        <div class="setting-row">
          <div class="setting-info">
            <div class="setting-label-row"><span class="setting-label">Native PC Actions</span></div>
            <p class="setting-desc">Hooks the title's native control system for H headlights, G quick-throw, X shoulder swap, Ctrl dive, RMB drive-by aim, and 0 ms minigame detection.</p>
          </div>
          <div class="setting-control-cell">
            <label class="switch">
              <input type="checkbox" data-kb-bool="nativeActions"${b.nativeActions ? ' checked' : ''}>
              <span class="switch-track"></span>
            </label>
          </div>
        </div>

        <div class="setting-row">
          <div class="setting-info">
            <div class="setting-label-row"><span class="setting-label">Scroll-Wheel Weapon Switch</span></div>
            <p class="setting-desc">Scroll wheel cycles weapons on foot and items inside the Weapon Wheel (Map zoom and Menus unaffected).</p>
          </div>
          <div class="setting-control-cell">
            <label class="switch">
              <input type="checkbox" data-kb-bool="wheelWeaponSwitch"${b.wheelWeaponSwitch ? ' checked' : ''}>
              <span class="switch-track"></span>
            </label>
          </div>
        </div>

        <div class="setting-row">
          <div class="setting-info">
            <div class="setting-label-row"><span class="setting-label">Per-Seat Keyboard Driving &amp; Aircraft</span></div>
            <p class="setting-desc">W/S gas &amp; brake, Space handbrake (cars) / boat jump (boats) / Auto Drive (Cinematic), Q/E aircraft yaw. F5 toggles off live.</p>
          </div>
          <div class="setting-control-cell">
            <label class="switch">
              <input type="checkbox" data-kb-bool="keyboardDriving"${b.keyboardDriving ? ' checked' : ''}>
              <span class="switch-track"></span>
            </label>
          </div>
        </div>

        <div class="setting-row">
          <div class="setting-info">
            <div class="setting-label-row"><span class="setting-label">Vehicle Camera Auto-Center</span></div>
            <p class="setting-desc">Auto holds the camera free for 1.5s after mouse motion (classic PC feel). F8 cycles live in-game.</p>
          </div>
          <div class="setting-control-cell">
            <div class="segmented" role="radiogroup" aria-label="Vehicle Camera Auto-Center">${autoCenterOptions
              .map(
                opt =>
                  `<button type="button" class="seg-btn" data-kb-autocenter="${esc(opt.value)}" aria-pressed="${b.vehicleAutoCenter === opt.value}">${esc(opt.label)}</button>`,
              )
              .join('')}</div>
          </div>
        </div>

        <div class="setting-row">
          <div class="setting-info">
            <div class="setting-label-row"><span class="setting-label">Sprint Mode</span></div>
            <p class="setting-desc">Only used if you bind an extra Auto-Sprint key (Shift already sprints on Classic via A).</p>
          </div>
          <div class="setting-control-cell">
            <div class="segmented" role="radiogroup" aria-label="Sprint Mode">${sprintModeOptions
              .map(
                opt =>
                  `<button type="button" class="seg-btn" data-kb-sprint="${esc(opt.value)}" aria-pressed="${b.sprintMode === opt.value}">${esc(opt.label)}</button>`,
              )
              .join('')}</div>
          </div>
        </div>
      </div>
    </div>

    ${groupsHtml}`
}

/** Attribution kept concise in accordance with GPL-3.0. */
const CREDITS: [string, string][] = [
  ['R&S Studio', 'rinphetamin (UI, PS5 Pro Design, VietHoa Overhaul, Profiles & Vodka Mod Core)'],
  ['Base, shader translator and launcher', 'VODKA (skuza-oss, ≤ v0.9.2)'],
  ['Stability, Max Ray Tracing, DualSense audio', 'larp-more-better (≤ v0.8.1)'],
  ['Native PC renderer', 'Hustler (CoinTosser) · Darner (TrustNo1, v2026.12.23.01–24.04) · LarpSandwich Native (MochaMishu)'],
  ['Benchmark and test flights', 'VIrage (VIrage-bench)'],
  ['Mod loader and pipeline list', 'LarpCity (gamingwithhomie69, deebsy, SASKOMANDO, wh0am-i)'],
  ['Controller lights', 'PadLights (WaterFB)'],
  ['Ultrawide', 'VI-Ultrawide (outcome) · moistman7'],
  ['Performance, shadows, weather and fixes', 'Whiskey (nerofrizzy) · NEAT (clemthohere) · larp-weather-fix (sov87) · Beer (readmet3xt-lab) · DarlingLucia'],
  ['DualSense, Photo Mode, Discord, mod order', 'Ememas07'],
  ['FPS caps, shader progress, launcher', 'CubanLegend · Katkat95'],
]

function renderAbout(): string {
  const credits = CREDITS.map(
    ([part, names]) => `<p class="about-credit"><strong>${part}</strong> · <span data-no-i18n>${esc(names)}</span></p>`,
  ).join('')
  return `
      <div class="adv-section about-section" id="about-rsstudio">
        <h3 class="adv-section-title">About</h3>
        <p class="about-line"><span data-no-i18n>R&amp;S Studio by rinphetamin v${esc(shortVer(boot?.appVersion || packageVersion))}</span>
          <button type="button" class="link-btn about-replay" data-action="replay-intro">Replay intro</button></p>
        <div class="about-credits">${credits}</div>
        <p class="about-credit">Licensed under GPL-3.0-or-later. ATTRIBUTION.md lists every author, version and library.</p>
      </div>`
}

function applyColorPresetSelection(presetId: string): void {
  if (presetId === 'ncg_clean') {
    saveTitleSetting('color_preset', 'nve_crystal', 'Color Preset')
    saveTitleSetting('yellow_filter', '0%', 'Yellow filter')
    colorStudio.applyQuickPreset('ncg_clean')
    setNotice('Đã bật NCG Trắng Sáng + tự đưa Ám vàng gốc về 0%.')
  } else if (presetId === 'nve_crystal' || presetId === 'natural') {
    saveTitleSetting('color_preset', presetId, 'Color Preset')
    saveTitleSetting('yellow_filter', '0%', 'Yellow filter')
    colorStudio.applyQuickPreset(presetId)
    setNotice('Đã áp dụng bộ màu + tự đưa Ám vàng gốc về 0% để tránh ám vàng.')
  } else if (presetId === 'default') {
    saveTitleSetting('color_preset', 'default', 'Color Preset')
    saveTitleSetting('yellow_filter', 'default', 'Yellow filter')
    colorStudio.applyQuickPreset('default')
  } else {
    saveTitleSetting('color_preset', presetId, 'Color Preset')
    colorStudio.applyQuickPreset(presetId)
  }
  if (tab === 'Settings' && settingsTab === 'color') drawSettingsTabContent()
  void refreshSettingsWarnings()
}

const colorStudio = createColorStudio({
  dataDir: () => config.paths.dataDir,
  activePreset: () => settingValue('color_preset') || 'default',
  onPresetSelected: preset => {
    applyColorPresetSelection(preset)
  },
  onNotice: (msg, isError) => setNotice(msg, isError),
  onRedraw: () => {
    if (tab === 'Settings' && settingsTab === 'color') drawSettingsTabContent()
  },
})

function buildSettingsTabHtml(which: SettingsTab): string {
  if (which === 'debug') return debugTab.render()

  if (which === 'graphics') {
    return `<div class="flat-rows">${graphicsTabFields.map(renderFieldByKey).join('')}</div>`
  }

  if (which === 'upscaling') {
    return `
      ${renderNrLockCallout()}
      ${renderUpscalingCallout()}
      ${renderDlssRuntimeCallouts()}
      <div class="adv-section">
        <h3 class="adv-section-title">Upscaling &amp; Sharpening</h3>
        <div class="flat-rows">${upscalingCoreFields.map(renderFieldByKey).join('')}</div>
      </div>
      <div class="adv-section">
        <h3 class="adv-section-title">Frame Generation &amp; Latency</h3>
        <div class="flat-rows">${frameGenFields.map(renderFieldByKey).join('')}</div>
      </div>
      <div class="adv-section">
        <h3 class="adv-section-title">DLSS 5 Neural Rendering</h3>
        <div class="flat-rows">${neuralRenderingFields.map(renderFieldByKey).join('')}</div>
      </div>`
  }

  if (which === 'raytracing') {
    return `
      <div class="adv-section">
        <h3 class="adv-section-title">Ray Tracing &amp; Lighting</h3>
        <div class="flat-rows">${rayTracingCoreFields.map(renderFieldByKey).join('')}</div>
      </div>
      <div class="adv-section">
        <h3 class="adv-section-title">Hardware Acceleration</h3>
        <div class="flat-rows">${rayTracingHwFields.map(renderFieldByKey).join('')}</div>
      </div>
      <div class="adv-section">
        <h3 class="adv-section-title">Fallback &amp; Shadow Tuning</h3>
        <div class="flat-rows">${rayTracingFallbackFields.map(renderFieldByKey).join('')}</div>
      </div>`
  }

  if (which === 'hdrfx') {
    return `
      <div class="adv-section">
        <h3 class="adv-section-title">HDR, Exposure &amp; White Balance</h3>
        <div class="flat-rows">${hdrColorFields.map(renderFieldByKey).join('')}</div>
      </div>
      <div class="adv-section">
        <h3 class="adv-section-title">Post-Processing &amp; Screen Effects</h3>
        <div class="flat-rows">${postfxFields.map(renderFieldByKey).join('')}</div>
      </div>`
  }

  if (which === 'color') {
    return colorStudio.render()
  }

  if (which === 'world') {
    return `
      <div class="adv-section">
        <h3 class="adv-section-title">World Detail, Density &amp; Streaming</h3>
        <div class="flat-rows">${worldFields.map(renderFieldByKey).join('')}</div>
      </div>`
  }

  if (which === 'interface') {
    return `
      <div class="adv-section">
        <h3 class="adv-section-title">Camera</h3>
        <div class="flat-rows">${cameraFields.map(renderFieldByKey).join('')}</div>
      </div>
      <div class="adv-section">
        <h3 class="adv-section-title">F9 Overlay &amp; HUD</h3>
        <div class="flat-rows">${interfaceOverlayFields.map(renderFieldByKey).join('')}</div>
      </div>`
  }

  if (which === 'sound') {
    return `
      <div class="adv-section">
        <h3 class="adv-section-title">Audio Output &amp; Mixing</h3>
        <div class="flat-rows">${soundTabFields.map(renderFieldByKey).join('')}</div>
      </div>`
  }

  if (which === 'keybinds') {
    return renderKeybindsTab()
  }

  if (which === 'game') {
    return `
      <div class="flat-rows">
        ${gameTabLaunchFields.map(renderFieldByKey).join('')}
      </div>
      ${renderAppearanceSection()}
      ${renderDiscordRpcSection()}
      <div class="adv-section">
        <h3 class="adv-section-title">Paths &amp; Driver Profile</h3>
        <div class="flat-rows">
          ${gameTabPathKeys.map(renderPathSettingRow).join('')}
          <div class="setting-row">
            <div class="setting-info">
              <div class="setting-label-row">
                <span class="setting-label">NVIDIA Driver Shader Profile</span>
              </div>
              <p class="setting-desc">Applies NVIDIA driver profile tweaks via <code>rinphetamin nvprofile</code> (may ask for admin rights).</p>
            </div>
            <div class="setting-control-cell">
              <button type="button" class="btn sm" data-process="profile">${icons.spark}<span>Apply NV Profile</span></button>
            </div>
          </div>
          <div class="setting-row">
            <div class="setting-info">
              <div class="setting-label-row">
                <span class="setting-label">Import profile</span>
              </div>
              <p class="setting-desc">Bring your saves, settings, keybinds &amp; mods from VODKA or LMB (copy-only, automatic backup).</p>
            </div>
            <div class="setting-control-cell">
              <button type="button" class="btn sm primary" data-action="open-vodka-migrate">${icons.download}<span>Import from VODKA</span></button>
              <button type="button" class="btn sm" data-action="open-lmb-migrate">${icons.download}<span>Import from LMB</span></button>
            </div>
          </div>
        </div>
      </div>
      ${renderAbout()}
      ${renderCoreLockSection()}`
  }

  // Advanced tab: search bar + Engine Tuning + Overrides + Untested engine fields
  const words = search.toLowerCase().trim().split(/\s+/).filter(Boolean)
  const matches = (...parts: string[]): boolean => {
    if (!words.length) return true
    const hay = parts.join(' ').toLowerCase()
    return words.every(w => hay.includes(w))
  }

  const filterKeys = (keys: string[], groupLabel: string): string =>
    keys
      .map(key => {
        const def = definitions.get(key)
        if (def && matches(groupLabel, key, def.label, def.description, ...def.choices)) {
          return renderTitleSettingRow(def)
        }
        const lf = launchFields.find(f => f.key === key)
        if (lf && matches(groupLabel, key, lf.label, lf.description, ...(lf.choices?.map(c => c[1]) ?? []))) {
          return renderLaunchFieldRow(lf)
        }
        return ''
      })
      .join('')

  const engineHtml = filterKeys(advancedEngineFields, 'engine performance tuning')
  const overridesHtml =
    filterKeys(advancedOverrideFields, 'overrides entitlements mfg unlocker') +
    (matches('shader replacements folder override', 'shaderReplace') ? renderPathSettingRow('shaderReplace') : '')

  const advancedDefs = [...definitions.values()].filter(def => def.advanced)
  let untestedCount = 0
  const untestedGroupsHtml = advancedGroups
    .map(group => {
      const defs = advancedDefs.filter(
        def =>
          advancedGroup(def) === group &&
          matches('untested engine graphics', group, def.key, def.label, def.description, ...def.choices),
      )
      if (!defs.length) return ''
      untestedCount += defs.length
      return `<div class="adv-group-title">${esc(group)} · ${defs.length}</div>
        <div class="flat-rows inset">${defs.map(renderTitleSettingRow).join('')}</div>`
    })
    .join('')

  let sections = ''
  if (engineHtml) {
    sections += `
      <div class="adv-section">
        <h3 class="adv-section-title">Engine &amp; Performance Tuning</h3>
        <div class="flat-rows">${engineHtml}</div>
      </div>`
  }
  if (overridesHtml) {
    sections += `
      <div class="adv-section">
        <h3 class="adv-section-title">Overrides &amp; Entitlements</h3>
        <div class="flat-rows">${overridesHtml}</div>
      </div>`
  }
  if (untestedGroupsHtml) {
    const isOpen = words.length > 0 || untestedOpen
    sections += `
      <details class="card adv-disclosure" id="advanced-disclosure"${isOpen ? ' open' : ''}>
        <summary>
          <span class="card-head-left">
            <span class="card-title">Untested Title Graphics</span>
            <span class="card-subtitle">${untestedCount} raw engine settings · host effect untested</span>
          </span>
          <span class="chevron">${icons.chevron}</span>
        </summary>
        ${untestedGroupsHtml}
      </details>`
  }

  return `
    <div class="adv-search-row">
      <div class="search-wrap">
        <span class="search-icon">${icons.search}</span>
        <input type="text" class="input" id="setting-search" value="${esc(search)}"
          placeholder="Filter advanced &amp; engine settings…" autocomplete="off" spellcheck="false" aria-label="Filter advanced settings">
        <button type="button" class="search-clear" id="search-clear" data-action="clear-search" aria-label="Clear search"${search ? '' : ' hidden'}>${icons.close}</button>
      </div>
      <button type="button" class="btn sm ghost" data-action="reload-settings" title="Reload settings.ini from disk">
        ${icons.refresh}<span>Reload INI</span>
      </button>
    </div>
    ${sections || `<div class="empty-state">No advanced settings match “${esc(search.trim())}”.</div>`}
    ${renderCoreLockSection()}`
}

const settingsSearch = createSettingsSearch({
  html: which => buildSettingsTabHtml(which),
  about: key => {
    const def = definitions.get(key)
    const lf = launchFields.find(f => f.key === key)
    const out: string[] = []
    if (friendlyDescriptions[key]) out.push(friendlyDescriptions[key])
    if (def?.description) out.push(def.description)
    if (lf?.description) out.push(lf.description)
    if (nativeNotes[key]) out.push(nativeNotes[key])
    return out
  },
  go: (targetTab, rowIndex) => {
    settingsTab = targetTab
    if (tab !== 'Settings') selectTab('Settings')
    else drawSettingsTabContent()
    requestAnimationFrame(() => {
      const root = el('settings-content')
      const rows = root?.querySelectorAll<HTMLElement>(SETTING_ROWS)
      const target = rows?.[rowIndex]
      if (!target) return
      const disclosure = target.closest<HTMLDetailsElement>('#advanced-disclosure')
      if (disclosure && !disclosure.open) disclosure.open = true
      target.scrollIntoView({ block: 'center', behavior: 'smooth' })
      target.classList.add('is-search-flash')
      window.setTimeout(() => target.classList.remove('is-search-flash'), 1400)
    })
  },
})

function drawSettingsTabContent(): void {
  const host = el('settings-content')
  if (!host) return

  for (const btn of document.querySelectorAll<HTMLButtonElement>('[data-settings-tab]')) {
    const active = btn.dataset.settingsTab === settingsTab
    btn.setAttribute('aria-selected', String(active))
  }

  const resetBtn = el<HTMLButtonElement>('reset-tab-btn')
  if (resetBtn) {
    resetBtn.hidden = settingsTab === 'game' || settingsTab === 'debug' || settingsTab === 'color'
  }
  updateResetButtons()

  if (settingsTab === 'keybinds' && !bindingsState && !bindingsLoading && !bindingsError) {
    void refreshBindings()
  }
  if (settingsTab === 'sound' && !audioOutputsLoaded) {
    void refreshAudioOutputs()
  }

  host.innerHTML = buildSettingsTabHtml(settingsTab)
  settingsSearch.stale()

  if (settingsTab === 'debug') debugTab.drawn()
  if (settingsTab === 'game') updateChrome()
}

function renderCoreLockSection(): string {
  const locked = config.launch.coreLock !== false
  return `
    <div class="adv-section" id="core-lock-card">
      <div class="setting-row">
        <div class="setting-info">
          <div class="setting-label-row">
            <span class="setting-label">Core Optimization Lock</span>
            <span class="pill ${locked ? 'ok' : 'warn'}">${locked ? 'DEFAULTS + GUARDS ON' : 'UNLOCKED'}</span>
          </div>
          <p class="setting-desc">Applies hardware-tuned startup defaults, blocks only hard-crash mismatches (e.g. DLSS on non-RTX, Frame Warp + FG), and shows live non-blocking warnings when you raise quality above your GPU tier. RTX 30 SM86 INT8 FG is allowed.</p>
        </div>
        <div class="setting-control-cell">
          ${
            locked
              ? `<button type="button" class="btn sm ghost" data-action="core-lock-unlock">Advanced Unlock (Dev / Pro)</button>`
              : `<button type="button" class="btn sm primary" data-action="core-lock-enable">Re-enable Core Lock</button>`
          }
        </div>
      </div>
    </div>`
}

function renderSettings(): string {
  const catIcons: Record<SettingsTab, string> = {
    graphics: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><rect x="2" y="3" width="20" height="14" rx="2"/><path d="M8 21h8M12 17v4"/></svg>',
    upscaling: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M13 2L3 14h9l-1 8 10-12h-9l1-8z"/></svg>',
    raytracing: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><circle cx="12" cy="12" r="4"/><path d="M12 2v3M12 19v3M2 12h3M19 12h3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M19.1 4.9 17 7M7 17l-2.1 2.1"/></svg>',
    hdrfx: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M12 3l1.9 5.8H20l-4.9 3.6 1.9 5.8L12 14.6 7 18.2l1.9-5.8L4 8.8h6.1z"/></svg>',
    color: icons.palette,
    world: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18"/></svg>',
    interface: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><rect x="3" y="4" width="18" height="16"/><path d="M3 9h18M8 9v11"/></svg>',
    sound: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M11 5L6 9H2v6h4l5 4V5z"/><path d="M15.5 8.5a5 5 0 0 1 0 7M19 5a10 10 0 0 1 0 14"/></svg>',
    keybinds: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><rect x="2" y="6" width="20" height="12" rx="2"/><path d="M6 10h.01M10 10h.01M14 10h.01M18 10h.01M8 14h8"/></svg>',
    game: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/></svg>',
    advanced: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M12 20V10M18 20V4M6 20v-4"/></svg>',
    debug: icons.console,
  }
  return `
    <div class="ps5-settings-grid">
      <aside class="ps5-settings-rail">
        <nav class="ps5-cat-list" role="tablist" aria-orientation="vertical" aria-label="Settings categories">
          ${settingsTabs
            .map(
              t => `<button type="button" class="ps5-cat-item" role="tab" data-settings-tab="${t.id}" aria-selected="${settingsTab === t.id}">${catIcons[t.id]}<span>${esc(t.label)}</span></button>`,
            )
            .join('')}
        </nav>
        ${renderShareSettings()}
      </aside>
      <div class="ps5-settings-panel">
        <div id="settings-warnings-slot">${renderSettingsWarningsBannerHtml()}</div>
        <div class="ps5-settings-head">
          ${settingsSearch.render()}
          <span class="sync-pill" id="settings-sync-pill"><span class="dot ok"></span><span>Auto-saved</span></span>
          <div class="settings-header-right">
            <button type="button" class="link-btn quiet" id="undo-reset-btn" data-action="undo-reset" hidden>
              ${icons.revert}<span>Undo reset</span>
            </button>
            <button type="button" class="link-btn quiet" id="reset-tab-btn" data-action="reset-tab">
              ${icons.revert}<span>Reset tab</span>
            </button>
            <button type="button" class="link-btn quiet" id="reset-all-btn" data-action="reset-all">
              ${icons.revert}<span>Reset all</span>
            </button>
          </div>
        </div>
        <div class="settings-content" id="settings-content"></div>
      </div>
    </div>`
}

function syncSliderInPlace(key: string): void {
  const current = settingValue(key)
  const slider = document.querySelector<HTMLInputElement>(`input[data-slider="${CSS.escape(key)}"]`)
  if (!slider) return
  const sl = formatSliderReadout(key, current)
  slider.value = String(sl.index)
  slider.style.setProperty('--fill', `${sl.pct}%`)
  slider.classList.toggle('is-default', sl.isDefault)
  const readout = el('slider-readout-' + key)
  if (readout) {
    readout.textContent = sl.text
    readout.classList.toggle('is-default', sl.isDefault)
  }
  const row = slider.closest<HTMLElement>('.setting-row')
  if (row) row.classList.toggle('is-modified', isTitleModified(key))
}

function refreshSettingsViewPreservingFocus(): void {
  if (tab !== 'Play' && tab !== 'Settings') return
  const activeEl = document.activeElement
  const activeKey =
    activeEl instanceof HTMLElement
      ? activeEl.id || activeEl.dataset.segKey || activeEl.dataset.option || activeEl.dataset.setting
      : undefined
  const activeSegVal = activeEl instanceof HTMLElement ? activeEl.dataset.segValue : undefined
  if (tab === 'Play') updateQuickGraphics()
  else drawSettingsTabContent()
  if (activeKey) {
    const nextFocus = activeSegVal
      ? document.querySelector<HTMLElement>(
          `button[data-seg-key="${CSS.escape(activeKey)}"][data-seg-value="${CSS.escape(activeSegVal)}"]`,
        )
      : el(activeKey)
    nextFocus?.focus({ preventScroll: true })
  }
}

/* ============================================================================
 * RUNTIMES VIEW
 * ============================================================================ */

function runtimeFolderFor(pkg: Package): string {
  const root = larpRootDir()
  if (!root) return ''
  return pkg.folder ? `${root}\\${pkg.folder}` : root
}

function renderRuntimeBadgeHtml(status: string): string {
  if (status === 'Verified') return `${icons.shieldCheck}<span>SHA-256 Verified</span>`
  if (status === 'Downloading') return `<span class="dot live"></span><span>Downloading</span>`
  if (status === 'Installed') return `<span class="dot warn"></span><span>Hash Mismatch</span>`
  return `<span class="dot hollow"></span><span>Missing</span>`
}

// Both NR variants, VIrage, OptiScaler, and dlssg-to-xefg are optional installs.
function standardRuntimes(): Package[] {
  return packages.filter(
    pkg => !['dlss-nr', 'dlss-nr-compat', 'virage', 'optiscaler', 'dlssg-to-xefg'].includes(pkg.id),
  )
}

function renderRuntimes(): string {
  const root = larpRootDir()
  const stdList = standardRuntimes()
  const totalStd = stdList.length || 10
  const missingCount = stdList.filter(p => p.status === 'Missing').length
  const verifiedCount = stdList.filter(p => p.status === 'Verified').length
  const pct = Math.min(100, Math.round((verifiedCount / Math.max(1, totalStd)) * 100))
  const canInstallAll = missingCount > 0 && !!config.paths.larpExe

  const sorted = [...packages].sort((a, b) => {
    const rank = (s: string) => (s === 'Missing' ? 0 : s === 'Installed' ? 1 : 2)
    return rank(a.status) - rank(b.status)
  })

  const listHtml = sorted.length
    ? sorted
        .map(pkg => {
          const isDownloading = runtimeBusy && runtimeProgress?.id === pkg.id
          const status = isDownloading ? 'Downloading' : pkg.status
          const installLabel = pkg.status === 'Installed' ? 'Repair' : 'Install'
          const highlight = runtimeHighlights[pkg.id]
          const folderDisp = pkg.folder ? `${pkg.folder}\\` : '.\\'
          const isMiss = status !== 'Verified'
          const dotCls =
            status === 'Verified'
              ? 'ok'
              : status === 'Downloading'
                ? 'live'
                : status === 'Installed'
                  ? 'warn'
                  : 'hollow'
          const missingNote = pkg.missing.length ? `Missing: ${pkg.missing.join(', ')}` : ''
          const mismatchNote = pkg.mismatched.length ? `SHA-256 differs: ${pkg.mismatched.join(', ')}` : ''

          return `
            <article class="ps5-pkg-card${isMiss ? ' is-missing' : ''}">
              <div class="ps5-pkg-top-row">
                <div class="runtime-info">
                  <div class="runtime-title-line">
                    <span class="dot ${dotCls}" id="rt-dot-${esc(pkg.id)}"></span>
                    <h2 class="runtime-title">${esc(pkg.title)}</h2>
                    ${highlight ? `<span class="runtime-tag">${esc(highlight)}</span>` : ''}
                    <span class="runtime-folder-tag" data-no-i18n>${esc(folderDisp)}</span>
                  </div>
                  <p class="runtime-detail">${esc(pkg.detail)}</p>
                  ${missingNote ? `<p class="runtime-files-note">${esc(missingNote)}</p>` : ''}
                  ${mismatchNote ? `<p class="runtime-files-note">${esc(mismatchNote)}</p>` : ''}
                </div>
                <div class="runtime-actions">
                  ${
                    pkg.status === 'Verified'
                      ? `<span class="verify-badge" id="badge-${esc(pkg.id)}" data-status="${esc(status)}">${renderRuntimeBadgeHtml(status)}</span>`
                      : `<span class="verify-badge" id="badge-${esc(pkg.id)}" data-status="${esc(status)}" hidden>${renderRuntimeBadgeHtml(status)}</span>
                         <button type="button" class="btn sm primary ps5-pkg-install" data-runtime="${esc(pkg.id)}" data-unavailable="${!config.paths.larpExe}">${icons.download}<span>${installLabel}</span></button>`
                  }
                  <button type="button" class="btn sm" data-runtime="import" data-package="${esc(pkg.id)}" data-unavailable="${!config.paths.larpExe}" title="Import local verified files">
                    ${icons.upload}<span>Import</span>
                  </button>
                  <button type="button" class="btn sm ghost" data-open-runtime-folder="${esc(pkg.id)}" ${!root ? 'disabled' : ''} title="Open ${esc(runtimeFolderFor(pkg) || 'runtime folder')}">
                    ${icons.folder}<span>Folder</span>
                  </button>
                </div>
              </div>
              <div class="runtime-progress-slot" id="progress-${esc(pkg.id)}" hidden>
                <div class="runtime-progress-meta">
                  <span id="progress-label-${esc(pkg.id)}"></span>
                  <span id="progress-pct-${esc(pkg.id)}"></span>
                </div>
                <div class="progress-track indeterminate" id="progress-track-${esc(pkg.id)}">
                  <div class="progress-fill" id="progress-fill-${esc(pkg.id)}"></div>
                </div>
              </div>
            </article>`
        })
        .join('')
    : `<div class="empty-state">${runtimeLoading ? 'Verifying local runtime SHA-256 digests…' : 'Configure rinphetamin.exe first to inspect runtimes.'}</div>`

  return `
    <div class="runtimes-stack">
      <section class="ps5-rt-summary">
        <div class="runtimes-summary">
          <div class="runtimes-summary-top">
            <span class="card-title">Runtimes &amp; MFG-Unlocker</span>
            <span class="readiness-pill">
              <span class="dot ${verifiedCount === totalStd && packages.length > 0 ? 'ok' : 'warn'}"></span>
              <span>${verifiedCount}/${totalStd} Verified</span>
            </span>
          </div>
          <div class="ps5-rt-pbar-wrap">
            <div class="ps5-pbar is-rt"><i style="width:${pct}%"></i></div>
            <span class="ps5-rt-pct" data-no-i18n>${pct}%</span>
          </div>
          <div class="runtimes-dir">
            <span class="runtimes-dir-text" data-no-i18n title="${esc(root || 'Not configured')}">${esc(root || 'Configure rinphetamin.exe to set runtime directory')}</span>
            ${root ? `<button type="button" class="btn sm icon-only ghost" data-action="copy-runtime-dir" title="Copy runtime folder path" aria-label="Copy runtime folder path">${icons.copy}</button>` : ''}
          </div>
        </div>
        <div class="runtimes-top-actions">
          <button type="button" class="btn primary" data-runtime="all" data-unavailable="${!canInstallAll}">
            ${icons.download}<span>${missingCount > 0 ? `Install Standard Runtimes (${missingCount})` : 'No Missing Standard Runtimes'}</span>
          </button>
          <button type="button" class="btn sm" data-action="refresh-runtimes"${runtimeLoading ? ' disabled' : ''}>
            ${icons.refresh}<span>Recheck</span>
          </button>
          <button type="button" class="btn sm" data-open-runtime-folder="" ${!root ? 'disabled' : ''}>
            ${icons.folder}<span>Open Folder</span>
          </button>
        </div>
      </section>

      <section class="ps5-runtimes-grid" id="runtime-list" aria-label="Runtime packages">
        ${listHtml}
      </section>
    </div>`
}

function drawRuntimeProgress(): void {
  for (const pkg of packages) {
    const slot = el('progress-' + pkg.id)
    const badge = el('badge-' + pkg.id)
    const dot = el('rt-dot-' + pkg.id)
    if (!slot || !badge) continue

    const update = runtimeProgress
    if (runtimeBusy && update?.id === pkg.id) {
      slot.hidden = false
      badge.dataset.status = 'Downloading'
      badge.innerHTML = renderRuntimeBadgeHtml('Downloading')
      if (dot) dot.className = 'dot live'

      const labelEl = el('progress-label-' + pkg.id)
      const pctEl = el('progress-pct-' + pkg.id)
      const track = el('progress-track-' + pkg.id)
      const fill = el('progress-fill-' + pkg.id)

      const sizeText = update.total
        ? `${formatBytes(update.bytes)} / ${formatBytes(update.total)}`
        : update.bytes > 0
          ? formatBytes(update.bytes)
          : ''
      if (labelEl) labelEl.textContent = sizeText ? `${update.message} · ${sizeText}` : update.message

      const hasTotal = update.total != null && update.total > 0
      const pct = hasTotal ? Math.min(100, Math.round((Math.min(update.bytes, update.total!) / update.total!) * 100)) : null
      if (pctEl) pctEl.textContent = pct != null ? `${pct}%` : '…'
      if (track && fill) {
        track.classList.toggle('indeterminate', !hasTotal)
        fill.style.width = pct != null ? `${pct}%` : '34%'
      }
    } else {
      slot.hidden = true
      badge.dataset.status = pkg.status
      badge.innerHTML = renderRuntimeBadgeHtml(pkg.status)
      if (dot) {
        dot.className = 'dot ' + (pkg.status === 'Verified' ? 'ok' : pkg.status === 'Installed' ? 'warn' : 'hollow')
      }
    }
  }
}

/* ============================================================================
 * CONSOLE VIEW
 * ============================================================================ */

function filteredLogs(): StoredLogLine[] {
  if (logFilter === 'all') return logLines
  return logLines.filter(line => line.category === logFilter)
}

function logFilterCounts(): { all: number; game: number; shaders: number } {
  let game = 0
  let shaders = 0
  for (const line of logLines) {
    if (line.category === 'shaders') shaders++
    else game++
  }
  return { all: logLines.length, game, shaders }
}

function formatPlainLog(line: StoredLogLine): string {
  return `[${line.timestamp}] [${line.source}] ${line.text}\n`
}

function createLogRowElement(line: StoredLogLine): HTMLDivElement {
  const row = document.createElement('div')
  row.className = 'log-row'
  row.dataset.source = line.source

  const time = document.createElement('span')
  time.className = 'log-time'
  time.textContent = line.timestamp

  const src = document.createElement('span')
  src.className = 'log-src'
  src.textContent = line.source === 'stdout' ? 'OUT' : line.source === 'stderr' ? 'ERR' : 'SYS'

  const msg = document.createElement('span')
  msg.className = 'log-msg'
  msg.textContent = line.text

  row.append(time, src, msg)
  return row
}

function updateConsoleFilterCounts(): void {
  const counts = logFilterCounts()
  const cAll = el('log-count-all')
  const cGame = el('log-count-game')
  const cShaders = el('log-count-shaders')
  if (cAll) cAll.textContent = String(counts.all)
  if (cGame) cGame.textContent = String(counts.game)
  if (cShaders) cShaders.textContent = String(counts.shaders)
  if (tab === 'Console') {
    const meta = el('topbar-meta')
    if (meta) meta.textContent = getTopbarSubtitle()
  }
}

function renderConsole(): string {
  const counts = logFilterCounts()
  return `
    <div class="console-shell">${renderBenchmark()}
      <div class="console-toolbar">
        <div class="pill-bar" role="group" aria-label="Console output filter">
          <button type="button" class="filter-pill" data-log-filter="all" aria-pressed="${logFilter === 'all'}">
            <span>All</span><span class="filter-pill-count" id="log-count-all">${counts.all}</span>
          </button>
          <button type="button" class="filter-pill" data-log-filter="game" aria-pressed="${logFilter === 'game'}">
            <span>Game</span><span class="filter-pill-count" id="log-count-game">${counts.game}</span>
          </button>
          <button type="button" class="filter-pill" data-log-filter="shaders" aria-pressed="${logFilter === 'shaders'}">
            <span>Shaders</span><span class="filter-pill-count" id="log-count-shaders">${counts.shaders}</span>
          </button>
        </div>
        <div class="console-actions">
          <button type="button" class="filter-pill" id="toggle-autoscroll" data-action="toggle-autoscroll" aria-pressed="${autoScroll}">
            <span>Auto-scroll</span>
          </button>
          <button type="button" class="btn sm" id="copy-logs-btn" data-action="copy-logs">${icons.copy}<span>Copy</span></button>
          <button type="button" class="btn sm primary" data-action="open-log-report"><svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="17 8 12 3 7 8"/><line x1="12" y1="3" x2="12" y2="15"/></svg><span>Send Logs to Dev</span></button>
          <button type="button" class="btn sm" data-action="clear-logs">Clear</button>
          <button type="button" class="btn sm" data-action="open-logs">${icons.folder}<span>Open Logs Folder</span></button>
          <button type="button" class="btn sm" data-action="support-bundle" title="Anonymized report to paste when asking for help: versions, hardware, settings, LARP_* values, and the last game session (key lines, every warning and error with its count, last 300 log lines)">${icons.copy}<span>Copy Support Bundle</span><span class="exp-badge">Experimental</span></button>
        </div>
      </div>
      <div class="console-surface">
        <div class="console-output" id="log-console" role="log" aria-label="Process output" tabindex="0"></div>
        <button type="button" class="btn sm primary jump-latest" id="jump-latest" data-action="jump-latest" hidden>Jump to latest</button>
        <div class="ps5-console-foot">
          <span class="ps5-live-dot"><i></i><span>Live stream active</span></span>
          <span><span data-no-i18n>${counts.all}</span> <span>lines</span> · <span>Clean buffer</span></span>
        </div>
      </div>
    </div>`
}

/** The benchmark of a development build: nothing at all where it is not installed. */
function renderBenchmark(): string {
  if (!benchmarkAvailable) return ''
  return `
      <div class="card benchmark-bar" role="group" aria-label="Benchmark">
        <span class="benchmark-status" id="benchmark-status"></span>
        <div class="console-actions">
          <button type="button" class="btn sm primary" id="start-benchmark" data-action="start-benchmark">Benchmark</button>
          <button type="button" class="btn sm" data-action="benchmark-results">Results</button>
        </div>
      </div>`
}

function updateBenchmark(): void {
  const start = el<HTMLButtonElement>('start-benchmark')
  if (start) start.disabled = !ready || isBusyProcess() || gameRuns() || runtimeBusy || updateInstalling
  const status = el('benchmark-status')
  if (!status) return
  const text = benchmarkResult ?? 'No benchmark result yet'
  // Compared with what was asked for: the page translates the text and the title after this.
  if (status.dataset.text !== text) {
    status.dataset.text = text
    status.textContent = text
    status.title = text
  }
}

async function refreshBenchmark(): Promise<void> {
  if (!benchmarkAvailable) return
  benchmarkResult = await invoke<string | null>('latest_benchmark_result').catch(() => null)
  updateBenchmark()
}

function appendConsoleLines(lines: StoredLogLine[], reset = false): void {
  const output = el('log-console')
  if (!output) return

  const matching = logFilter === 'all' ? lines : lines.filter(l => l.category === logFilter)

  if (reset) {
    output.replaceChildren()
    if (!matching.length) {
      output.innerHTML = `<div class="console-empty">No ${logFilter === 'all' ? '' : logFilter + ' '}output yet. Launch the game or prepare shaders to stream live logs.</div>`
      return
    }
  } else {
    if (!matching.length) return
    const empty = output.querySelector('.console-empty')
    if (empty) empty.remove()
  }

  const fragment = document.createDocumentFragment()
  for (const line of matching) fragment.append(createLogRowElement(line))
  output.append(fragment)

  while (output.childElementCount > MAX_LOG_LINES) {
    output.firstElementChild?.remove()
  }

  if (autoScroll) {
    output.scrollTop = output.scrollHeight
    const jump = el('jump-latest')
    if (jump) jump.hidden = true
  }
}

/* ============================================================================
 * PALETTE STUDIO (Slide-over Drawer)
 * ============================================================================ */

function setPaletteOpen(next: boolean): void {
  paletteOpen = next
  const drawer = el('palette-drawer')
  const backdrop = el('drawer-backdrop')
  const trigger = el('palette-trigger')
  if (drawer) {
    drawer.classList.toggle('open', next)
    drawer.setAttribute('aria-hidden', String(!next))
  }
  if (backdrop) backdrop.classList.toggle('open', next)
  if (trigger) trigger.setAttribute('aria-expanded', String(next))

  if (next) {
    drawPaletteDrawer()
    window.setTimeout(() => {
      drawer?.querySelector<HTMLElement>('button, input')?.focus()
    }, 50)
  } else {
    trigger?.focus()
  }
}

function drawPaletteDrawer(): void {
  const body = el('palette-drawer-body')
  const resetBtn = el<HTMLButtonElement>('palette-reset-btn')
  if (!body) return

  const activePreset = detectActivePreset(config.theme)
  const custom = hasCustomTokenOverrides(config.theme)
  const resolved = resolveEffectiveTokens(config.theme)

  const presetsHtml = PALETTE_PRESETS.map(preset => {
    const isPressed = preset.id === activePreset && !custom
    return `
      <button type="button" class="preset-card" data-preset="${preset.id}" aria-pressed="${isPressed}">
        <span class="preset-card-left">
          <span class="preset-chip" aria-hidden="true">
            <span style="background:${preset.tokens.bg}"></span>
            <span style="background:${preset.tokens.surface}"></span>
            <span style="background:${preset.tokens.accent}"></span>
          </span>
          <span>
            <span class="preset-name">${esc(preset.name)}</span><br>
            <span class="preset-tagline">${esc(preset.tagline)}</span>
          </span>
        </span>
        <span class="preset-check">${icons.check}</span>
      </button>`
  }).join('')

  const coreHtml = CORE_TOKEN_KEYS.map(key => {
    const meta = THEME_TOKENS.find(t => t.key === key)!
    const val = resolved[key]
    return `
      <div class="swatch-field">
        <span class="swatch-field-label">${esc(meta.label)}</span>
        <div class="swatch-input-row">
          <input type="color" class="swatch-picker" data-swatch-picker="${key}" value="${val}" aria-label="${esc(meta.label)} color picker">
          <input type="text" class="swatch-hex" data-swatch-hex="${key}" value="${val}" maxlength="7" spellcheck="false" aria-label="${esc(meta.label)} hex">
        </div>
      </div>`
  }).join('')

  const allTokensHtml = THEME_TOKENS.map(meta => {
    const val = resolved[meta.key]
    return `
      <div class="token-row">
        <span class="token-row-label" title="--${meta.key}">${esc(meta.label)}</span>
        <input type="color" class="swatch-picker" data-swatch-picker="${meta.key}" value="${val}" aria-label="${esc(meta.label)} picker">
        <input type="text" class="swatch-hex" data-swatch-hex="${meta.key}" value="${val}" maxlength="7" spellcheck="false" aria-label="${esc(meta.label)} hex">
      </div>`
  }).join('')

  body.innerHTML = `
    <div>
      <div class="drawer-section-label">Color Presets</div>
      <div class="preset-list">${presetsHtml}</div>
    </div>
    <div>
      <div class="drawer-section-label">Quick Swatches</div>
      <div class="swatch-grid">${coreHtml}</div>
    </div>
    <details class="tokens-disclosure" id="palette-tokens-disclosure"${tokensOpen ? ' open' : ''}>
      <summary>
        <span>All 14 CSS Tokens</span>
        <span class="chevron">${icons.chevron}</span>
      </summary>
      <div class="token-list">${allTokensHtml}</div>
    </details>`

  if (resetBtn) {
    resetBtn.textContent = custom ? 'Reset Overrides' : 'Reset Default'
    resetBtn.disabled = !custom && activePreset === 'ps5pro'
  }
}

function applyTokenColorChange(tokenKey: string, hexValue: string, fromCoreAccent = false): void {
  const normalized = normalizeHex(hexValue)
  if (!isValidHex(normalized)) return

  if (detectActivePreset(config.theme) === 'ink') {
    const inkTokens = getPreset('ink').tokens
    config.theme.colors = { ...inkTokens, ...config.theme.colors }
  }

  config.theme.colors[tokenKey] = normalized

  if (fromCoreAccent && tokenKey === 'accent') {
    const autoInk = contrastInkForHex(normalized)
    config.theme.colors['accent-fg'] = autoInk
    for (const input of document.querySelectorAll<HTMLInputElement>(
      `[data-swatch-picker="accent-fg"], [data-swatch-hex="accent-fg"]`,
    )) {
      input.value = autoInk
      input.removeAttribute('aria-invalid')
    }
  }

  for (const input of document.querySelectorAll<HTMLInputElement>(
    `[data-swatch-picker="${CSS.escape(tokenKey)}"], [data-swatch-hex="${CSS.escape(tokenKey)}"]`,
  )) {
    if (document.activeElement !== input) input.value = normalized
    input.removeAttribute('aria-invalid')
  }

  applyThemeToDocument(config.theme)
  updatePaletteTrigger()

  const activePreset = detectActivePreset(config.theme)
  const custom = hasCustomTokenOverrides(config.theme)
  for (const btn of document.querySelectorAll<HTMLButtonElement>('.preset-card[data-preset]')) {
    btn.setAttribute('aria-pressed', String(btn.dataset.preset === activePreset && !custom))
  }
  const resetBtn = el<HTMLButtonElement>('palette-reset-btn')
  if (resetBtn) {
    resetBtn.textContent = custom ? 'Reset Overrides' : 'Reset Default'
    resetBtn.disabled = !custom && activePreset === 'ps5pro'
  }

  scheduleColorSave()
}

/* ============================================================================
 * Mods
 * ============================================================================ */

function renderModRow(mod: ModRow, enabledCount: number, locked: boolean): string {
  const name = esc(mod.name)
  const lock = locked ? 'disabled' : ''
  const position = mod.position ?? 0
  const detail = mod.enabled ? `Loads ${position} of ${enabledCount}` : 'Disabled · not loaded'
  const order = mod.enabled
    ? `<button type="button" class="btn sm icon-only ghost" data-mod-move="${name}" data-mod-position="${position - 1}"
         title="Load earlier" aria-label="Load ${name} earlier" ${locked || position <= 1 ? 'disabled' : ''}>${icons.chevronUp}</button>
       <button type="button" class="btn sm icon-only ghost" data-mod-move="${name}" data-mod-position="${position + 1}"
         title="Load later" aria-label="Load ${name} later" ${locked || position >= enabledCount ? 'disabled' : ''}>${icons.chevron}</button>`
    : ''

  return `
    <article class="runtime-row">
      <div class="runtime-info">
        <div class="runtime-title-line">
          <span class="dot ${mod.enabled ? 'ok' : 'hollow'}"></span>
          <h2 class="runtime-title" title="${esc(mod.path)}">${name}</h2>
          <span class="runtime-folder-tag">${esc(mod.kind.toUpperCase())}</span>
        </div>
        <p class="runtime-detail">${detail} · ${formatBytes(mod.size)}</p>
      </div>
      <div class="runtime-actions">
        ${order}
        <button type="button" class="btn sm ghost" data-mod-remove="${name}" ${lock}>Remove</button>
        <label class="switch">
          <input type="checkbox" data-mod-toggle="${name}" aria-label="Enable ${name}" ${mod.enabled ? 'checked' : ''} ${lock}>
          <span class="switch-track"></span>
        </label>
      </div>
    </article>`
}

function renderModsCallout(title: string, text: string, actions = ''): string {
  return `
    <div class="callout" role="note">
      <div class="callout-body">
        <span class="callout-icon">${icons.info}</span>
        <p class="callout-text"><strong>${title}</strong> ${text}</p>
      </div>
      ${actions ? `<div class="callout-actions">${actions}</div>` : ''}
    </div>`
}

function renderModCoreMissingCallout(list: ModList | undefined, locked: boolean): string {
  const missing = list?.modCoreMissing ?? []
  if (!list || missing.length === 0) return ''
  const preview =
    missing.length <= 2
      ? missing.join(', ')
      : `${missing.slice(0, 2).join(', ')} (+${missing.length - 2})`
  const pills = missing
    .map(file => `<code class="rs-missing-file-pill" data-no-i18n>${esc(file)}</code>`)
    .join('')
  const rootPath = list.installRoot || list.dir.replace(/[\\/]mods$/i, '')
  return `
    <div class="callout rs-defender-callout" role="alert">
      <div class="callout-body">
        <span class="callout-icon">${icons.info}</span>
        <div class="callout-text rs-defender-copy">
          <p class="rs-defender-title"><strong>Missing ${esc(preview)} — check Windows Defender</strong></p>
          <p class="rs-defender-desc">Windows Defender or antivirus software often quarantines unsigned mod-loader DLLs when extracting. Add your R&amp;S Studio folder to Windows Security Exclusions and restore from Protection History, or click Restore mod core below.</p>
          <div class="rs-missing-file-list" aria-label="Missing files">${pills}</div>
          <p class="rs-defender-path"><span>Install folder:</span> <code data-no-i18n>${esc(rootPath)}</code></p>
        </div>
      </div>
      <div class="callout-actions">
        <button type="button" class="btn sm primary" data-action="mods-repair-core" ${locked ? 'disabled' : ''}><span>${list.canSelfRepairModCore ? 'Restore missing files' : 'Download & restore mod core'}</span></button>
        <button type="button" class="btn sm" data-action="mods-open-defender"><span>Open Windows Security</span></button>
        <button type="button" class="btn sm" data-action="mods-copy-root"><span>Copy exclusion path</span></button>
        <button type="button" class="btn sm ghost" data-action="mods-open-root"><span>Open install folder</span></button>
      </div>
    </div>`
}

function renderModCoreBar(list: ModList): string {
  const viseMissing = list.viseMissing ?? []
  const viseVal = list.viseReady
    ? `<span class="dot ok"></span><span>Ready</span>`
    : viseMissing.length === 1
      ? `<span class="dot warn"></span><span>Missing ${esc(viseMissing[0])}</span>`
      : `<span class="dot warn"></span><span>Missing ${viseMissing.length} files</span>`
  const viseTitle = list.viseReady
    ? 'vise_core.dll, xinput1_4.dll, profiles, plugins'
    : `Missing: ${viseMissing.join(', ')}`

  const asiModsCount = list.mods.filter(m => m.enabled && m.kind === 'asi').length
  const totalPlugins = list.visePlugins.length + asiModsCount
  const vhVal = list.viceHookReady
    ? `<span class="dot ok"></span><span>Ready · ${totalPlugins} plugins</span>`
    : list.viceHookDisabled
      ? `<span class="dot hollow"></span><span>Disabled</span>`
      : `<span class="dot warn"></span><span>Missing ViceHook.dll</span>`
  const vhTitle = list.viceHookReady
    ? `mods\\ViceHook.dll (${totalPlugins} ASI plugins)`
    : list.viceHookDisabled
      ? 'mods\\disabled\\ViceHook.dll'
      : 'Missing: mods\\ViceHook.dll'

  return `
      <section class="rs-mod-core-bar" aria-label="Vodka-compatible mod loader core">
        <div class="rs-core-chip" title="${esc(viseTitle)}"><span class="rs-core-chip-label">VISE Core</span><span class="rs-core-chip-val${list.viseReady ? '' : ' is-warn'}">${viseVal}</span></div>
        <div class="rs-core-chip" title="${esc(vhTitle)}"><span class="rs-core-chip-label">ViceHook ASI/DLL</span><span class="rs-core-chip-val${list.viceHookReady || list.viceHookDisabled ? '' : ' is-warn'}">${vhVal}</span></div>
        <div class="rs-core-chip"><span class="rs-core-chip-label">Lua/Luau Scripts</span><span class="rs-core-chip-val"><span class="dot ok"></span><span>${list.scriptsCount} files</span></span></div>
        <div class="rs-core-chip"><span class="rs-core-chip-label">Textures (.dgtex)</span><span class="rs-core-chip-val"><span class="dot ok"></span><span>${list.texturesCount} files</span></span></div>
        <div class="rs-core-chip"><span class="rs-core-chip-label">PE SizeOfImage</span><span class="rs-core-chip-val"><span class="dot ok"></span><span>Auto-Patch</span></span></div>
      </section>`
}

function renderMods(): string {
  const list = modList
  const locked = modsBusy || !list || !!list.gameFolder
  const enabledCount = list ? list.mods.filter(mod => mod.enabled).length : 0
  const off = !!list && (list.allOff || list.envOff)

  let summary = modsError ? 'Mods unavailable' : 'Reading the mods folder…'
  if (list) {
    if (off) summary = 'All mods are off'
    else if (list.mods.length === 0) summary = 'No mods installed'
    else summary = `${enabledCount} of ${list.mods.length} enabled`
  }

  let rows = `<div class="empty-state">${esc(modsError ?? 'Reading the mods folder…')}</div>`
  if (list) {
    rows = list.mods.length
      ? list.mods.map(mod => renderModRow(mod, enabledCount, locked)).join('')
      : '<div class="empty-state">No mods yet. Use “Add mod…” to install a .dll, .asi, .lua, .luau, .dgtex, or VODKA-compatible .zip pack.</div>'
  }

  return `
    <div class="runtimes-stack">
      <section class="runtimes-header-bar">
        <div class="runtimes-summary">
          <div class="runtimes-summary-top">
            <span class="card-title">Mods</span>
            <span class="readiness-pill"><span class="dot ${list && !off ? 'ok' : 'warn'}"></span><span>${summary}</span></span>
          </div>
          ${list ? `<div class="runtimes-dir"><span class="runtimes-dir-text" title="${esc(list.dir)}">${esc(list.dir)}</span></div>` : ''}
        </div>
        <div class="runtimes-top-actions">
          <button type="button" class="btn sm primary" data-action="mods-add" ${locked ? 'disabled' : ''}>${icons.upload}<span>Add mod…</span></button>
          <button type="button" class="btn sm" data-action="mods-folder" ${list ? '' : 'disabled'}>${icons.folder}<span>Open folder</span></button>
          <button type="button" class="btn sm" data-action="mods-refresh">${icons.refresh}<span>Refresh</span></button>
          <button type="button" class="btn sm" data-action="${list?.allOff ? 'mods-all-on' : 'mods-all-off'}" ${locked ? 'disabled' : ''}>${list?.allOff ? 'Turn mods back on' : 'Turn all mods off'}</button>
        </div>
      </section>
      ${renderModCoreMissingCallout(list, locked)}
      ${renderVietHoaCard()}
      ${renderMenyooCard()}
      ${renderModConflictCallout()}
      <section class="card" aria-label="Keep CPU Optimizations with Mods">
        <article class="runtime-row">
          <div class="runtime-info">
            <div class="runtime-title-line">
              <span id="mod-job-hooks-dot" class="dot ${config.launch.keepModJobHooks ? 'ok' : 'hollow'}"></span>
              <h2 class="runtime-title">Keep CPU Optimizations with Mods</h2>
              <span class="runtime-folder-tag">LARP_MODS_KEEP_JOB_HOOKS</span>
            </div>
            <p class="runtime-detail">Keep engine CPU job-system hooks active even when third-party mods are enabled (VietHoa alone already keeps them on). Turn this off if a mod causes crashes.</p>
          </div>
          <div class="runtime-actions">
            <label class="switch" title="Keep CPU Optimizations with Mods">
              <input type="checkbox" data-option="keepModJobHooks" aria-label="Keep CPU Optimizations with Mods"${config.launch.keepModJobHooks ? ' checked' : ''}>
              <span class="switch-track"></span>
            </label>
          </div>
        </article>
      </section>
      ${list ? renderModCoreBar(list) : ''}
      ${renderModsCallout(
        'Mods are native code with full access to your PC.',
        'Supports .dll, .asi, .lua/.luau, .dgtex & VODKA .zip packs with automatic Classic+Native ASI compatibility patching.',
      )}
      ${list?.hostLocations?.length ? renderModsCallout('Mod folders', list.hostLocations.map((path,n) =>
        `<button type="button" class="btn sm ghost" data-action="open-host-${n}">${esc(path)}</button>`).join(' ')) : ''}
      ${lastModInstallUndoId ? renderModsCallout(
        'Last mod install can be undone.',
        'Restores backed-up files and removes newly added files from that package.',
        `<button type="button" class="btn sm" data-action="mods-undo-install" ${locked ? 'disabled' : ''}>Undo last install</button>`,
      ) : ''}
      ${list?.envOff ? renderModsCallout('LARP_NO_MODS=1 is set.', 'No mod loads until you remove that environment variable and restart the launcher.') : ''}
      ${list?.gameFolder ? (gameFolderConflict ? renderGameConflictBanner() : renderModsCallout('Read only.', 'rinphetamin.exe is inside the game folder, where R&S Studio never writes. Move the entire launcher folder outside the game directory.')) : ''}
      ${pendingModPreview ? (() => {
        const pv = pendingModPreview.preview
        const deps = pv.dependencies.length ? ` · Requires: ${esc(pv.dependencies.join(', '))}` : ''
        const skip = pv.skipped.length ? ` · Skipped: ${pv.skipped.length}` : ''
        const conflict = pv.conflicts.length ? ` · Duplicates: ${esc(pv.conflicts.slice(0, 4).join(', '))}` : ''
        const dests = pv.items.slice(0, 8).map(i => `<code>${esc(i.destination)}</code> (${esc(i.action)})`).join(', ')
        const more = pv.items.length > 8 ? ` (+${pv.items.length - 8} more)` : ''
        return renderModsCallout(
          `Preview install: ${esc(pv.sourceName)} (${esc(pv.targetMode)})`,
          `${pv.items.length} file(s): ${dests}${more}${deps}${skip}${conflict}`,
          `<button type="button" class="btn sm primary" data-action="mods-preview-install" ${locked ? 'disabled' : ''}>Install (keep existing)</button>
           ${pv.conflicts.length ? `<button type="button" class="btn sm" data-action="mods-preview-replace" ${locked ? 'disabled' : ''}>Install &amp; replace</button>` : ''}
           <button type="button" class="btn sm ghost" data-action="mods-preview-cancel">Cancel</button>`,
        )
      })() : ''}
      ${modReplace ? renderModsCallout(
        `${esc(baseName(modReplace))} is already installed.`,
        'Replace it? The old copy is moved to mods\\removed.',
        `<button type="button" class="btn sm primary" data-action="mods-replace" ${locked ? 'disabled' : ''}>Replace</button>
         <button type="button" class="btn sm ghost" data-action="mods-replace-cancel">Cancel</button>`,
      ) : ''}
      <section class="card" aria-label="Installed mods">${rows}</section>
      <div class="ps5-dropzone" data-action="mods-add" role="button" tabindex="0">
        <strong>Drop .zip / .dll / .asi files here to install</strong>
        <span>Or click “Add mod…” above to choose a mod package from your PC</span>
      </div>
    </div>`
}

async function refreshMods(): Promise<void> {
  const prevConflicts = JSON.stringify(modList?.conflictingMods ?? [])
  const request = ++modsRequest
  try {
    const next = await invoke<ModList>('list_mods', { config })
    if (request !== modsRequest) return
    modList = next
    modsError = undefined
    gameFolderConflict = await invoke<GameFolderConflictInfo | null>('diagnose_game_folder_conflict', { config }).catch(() => null)
  } catch (error) {
    if (request !== modsRequest) return
    modList = undefined
    modsError = String(error)
  }
  const nextConflicts = JSON.stringify(modList?.conflictingMods ?? [])
  updateChrome()
  if (tab === 'Mods' || (tab === 'Play' && nextConflicts !== prevConflicts)) renderPane()
}

/** Runs one command that changes the mods folder and shows the list it returns. */
async function changeMods(command: string, args: Record<string, unknown>): Promise<boolean> {
  if (modsBusy) return false
  modsBusy = true
  const request = ++modsRequest
  let changed = false
  try {
    const next = await invoke<ModList>(command, { config, ...args })
    changed = true
    if (request === modsRequest) {
      modList = next
      modsError = undefined
    }
  } catch (error) {
    setNotice(error, true)
  }
  modsBusy = false
  // After a failure, read the folder again so the switches show what is on disk.
  if (!changed) await refreshMods()
  updateChrome()
  if (tab === 'Mods') renderPane()
  return changed
}

async function addMod(source: string, overwrite: boolean): Promise<void> {
  modReplace = undefined
  pendingModPreview = undefined
  if (modsBusy) return
  modsBusy = true
  const request = ++modsRequest
  try {
    const report = await invoke<InstallPackageReport>('install_mod_package', { config, source, overwrite })
    if (request === modsRequest) {
      modList = report.list
      modsError = undefined
      lastModInstallUndoId = report.undoId ?? undefined
    }
    const patchNote = report.patchedAsi.length
      ? ` · Auto-patched ${report.patchedAsi.length} ASI (${report.patchedAsi.join(', ')})`
      : ''
    const skipped = report.skipped.length ? ` · Skipped ${report.skipped.length}: ${report.skipped.slice(0, 3).join(', ')}` : ''
    setNotice(`Installed ${report.installedFiles.length} file(s) from ${baseName(source)}${patchNote}.${skipped}`)
  } catch (error) {
    setNotice(error, true)
  } finally {
    modsBusy = false
    if (tab === 'Mods') renderPane()
  }
}

async function previewAndStageMod(source: string): Promise<void> {
  try {
    const preview = await invoke<ModPackagePreview>('preview_mod_package', { config, source })
    pendingModPreview = { source, preview }
    modReplace = undefined
    if (tab === 'Mods') renderPane()
  } catch (error) {
    setNotice(error, true)
  }
}

async function repairModCore(): Promise<void> {
  if (modsBusy) return
  modsBusy = true
  if (tab === 'Mods') renderPane()
  setNotice('Restoring missing mod core files…')
  try {
    const report = await invoke<ModCoreRepairReport>('repair_mod_core', {
      config,
      downloadIfMissing: true,
    })
    modList = report.list
    modsError = undefined
    if (report.stillMissing.length === 0) {
      setNotice(`Restored mod core files (${report.restored.length}). All VISE & ViceHook files are ready.`)
    } else {
      setNotice(
        `Still missing: ${report.stillMissing.join(', ')}. Windows Defender may have blocked them — add the install folder to Exclusions first, then try again.`,
        true,
      )
    }
  } catch (error) {
    setNotice(error, true)
    await refreshMods()
  } finally {
    modsBusy = false
    updateChrome()
    if (tab === 'Mods') renderPane()
  }
}

async function pickMod(): Promise<void> {
  const chosen = await open({
    title: 'Install a mod or VODKA pack (only from a source you trust)',
    directory: false,
    multiple: false,
    filters: [{ name: 'Mods & Packs', extensions: ['dll', 'asi', 'zip', 'lua', 'luau', 'dgtex'] }],
  })
  if (typeof chosen !== 'string') return
  await previewAndStageMod(chosen)
}

/* ============================================================================
 * Feature Modules (Debug, Marketplace, Trophies)
 * ============================================================================ */

const debugTab = createDebugTab({
  launch: () => config.launch,
  save: label => void saveConfig(label).catch(() => undefined),
})

const marketPage = createMarketPage({
  config: () => config,
  visible: () => tab === 'Marketplace',
  redraw: () => renderPane(),
  badge: updateMarketBadge,
  notice: setNotice,
  esc,
  formatBytes,
  icons,
})

function updateMarketBadge(): void {
  const badge = el('nav-badge-market')
  if (!badge) return
  const count = marketPage.updates()
  badge.hidden = !count
  badge.textContent = String(count)
}

const trophyFields: LaunchFieldMeta[] = [
  {
    key: 'trophies',
    label: 'Record trophies',
    description: 'Track all 54 in-game achievements and show unlock popups (takes effect on next launch).',
    control: 'toggle',
  },
  {
    key: 'trophySize',
    label: 'Notice size',
    description: 'Size of the achievement popup in game.',
    control: 'segmented',
    choices: [['small', 'Small'], ['normal', 'Normal'], ['large', 'Large']],
  },
  {
    key: 'trophyVolume',
    label: 'Unlock sound',
    description: 'Volume of the achievement unlock chime.',
    control: 'segmented',
    choices: [['off', 'Off'], ['low', 'Low'], ['normal', 'Normal'], ['high', 'High']],
  },
  {
    key: 'trophyProgress',
    label: 'Progress milestones',
    description: 'Show in-game popups at 25%, 50%, and 75% progress toward multi-step trophies.',
    control: 'toggle',
  },
]

const findLaunchField = (key: string): LaunchFieldMeta | undefined =>
  launchFields.find(f => f.key === key) ?? trophyFields.find(f => f.key === key)

const trophiesPage = createTrophiesPage({
  config: () => config,
  recording: () => config.launch.trophies !== false,
  visible: () => tab === 'Trophies',
  redraw: () => renderPane(),
  notice: setNotice,
  esc,
  row: key => {
    const field = trophyFields.find(f => f.key === key)
    return field ? renderLaunchFieldRow(field) : ''
  },
  look: () => ({
    trophySize: config.launch.trophySize || 'normal',
    trophyPlace: config.launch.trophyPlace || 'top',
    trophyVolume: config.launch.trophyVolume || 'normal',
  }),
  places: [
    ['top-left', 'Top left'],
    ['top', 'Top center'],
    ['top-right', 'Top right'],
    ['bottom-left', 'Bottom left'],
    ['bottom', 'Bottom center'],
    ['bottom-right', 'Bottom right'],
  ],
  icons,
})

/* ============================================================================
 * Main View Renderer
 * ============================================================================ */

function renderPane(): void {
  const canvas = el('canvas')
  const pane = el('pane')
  if (!canvas || !pane) return

  canvas.classList.toggle('is-console', tab === 'Console')
  pane.setAttribute('aria-labelledby', 'tab-' + tab)

  switch (tab) {
    case 'Play':
      pane.innerHTML = renderPlay()
      updateFactsBar()
      break
    case 'Setup':
      pane.innerHTML = renderSetup()
      break
    case 'Settings':
      pane.innerHTML = renderSettings()
      drawSettingsTabContent()
      break
    case 'Runtimes':
      pane.innerHTML = renderRuntimes()
      drawRuntimeProgress()
      break
    case 'Mods':
      pane.innerHTML = renderMods()
      break
    case 'Marketplace':
      pane.innerHTML = marketPage.render()
      break
    case 'Trophies':
      pane.innerHTML = trophiesPage.render()
      break
    case 'Console':
      pane.innerHTML = renderConsole()
      appendConsoleLines(logLines, true)
      wireConsoleScroll()
      break
  }

  updateChrome()
}

function wireConsoleScroll(): void {
  const output = el('log-console')
  if (!output) return
  output.addEventListener('scroll', () => {
    const atBottom = output.scrollHeight - output.scrollTop - output.clientHeight < 36
    const jump = el('jump-latest')
    if (!atBottom && autoScroll) {
      autoScroll = false
      const btn = el('toggle-autoscroll')
      if (btn) btn.setAttribute('aria-pressed', 'false')
      if (jump) jump.hidden = false
    } else if (atBottom && !autoScroll) {
      if (jump) jump.hidden = true
    }
  })
}

/* ============================================================================
 * Backend Data Sync & IPC Actions
 * ============================================================================ */

async function refreshReady(): Promise<void> {
  const allKeys: (keyof Paths)[] = ['gameDir', 'larpExe', 'dataDir', 'cacheDir', 'bindings', 'shaderReplace']
  const requiredKeys: (keyof Paths)[] = ['gameDir', 'larpExe', 'dataDir', 'cacheDir']
  const snapshot = allKeys.map(k => config.paths[k])

  const results = await Promise.allSettled(
    allKeys.map((key, i) => invoke<void>('check_path', { key, path: snapshot[i] })),
  )

  if (allKeys.some((k, i) => config.paths[k] !== snapshot[i])) return

  const wasReady = ready
  allKeys.forEach((key, i) => {
    const field = pathFields.find(f => f.key === key)!
    const raw = snapshot[i]
    const res = results[i]
    if (res.status === 'fulfilled') {
      if (field.optional && !raw) {
        pathStates[key] = { state: 'optional', detail: key === 'shaderReplace' ? 'Auto' : 'Optional' }
      } else {
        pathStates[key] = { state: 'ok', detail: field.optional ? 'Active' : 'Ready' }
      }
    } else {
      const reason = String(res.reason ?? 'Invalid path')
      pathStates[key] = {
        state: raw ? 'error' : 'missing',
        detail: raw ? reason : 'Not set',
      }
    }
  })

  ready = requiredKeys.every(k => pathStates[k].state === 'ok')
  if (tab === 'Play' && (wasReady !== ready || !ready)) {
    renderPane()
  } else if (tab === 'Play') {
    updateFactsBar()
    updateChrome()
  } else if (tab === 'Settings' && (settingsTab === 'game' || settingsTab === 'advanced')) {
    drawSettingsTabContent()
    updateChrome()
  } else {
    updateChrome()
  }
  void refreshMfgStatus()
  void maybeAutoInitializeProfile()
}

/** Looks for MFGUnlocker.dll where a start does. The classic engine does not need it. */
async function refreshMfgStatus(): Promise<void> {
  if (config.launch.engine !== 'native') return
  const request = ++mfgRequest
  const next = await invoke<MfgStatus>('mfg_status', { config }).catch(() => undefined)
  if (!next || request !== mfgRequest || JSON.stringify(next) === JSON.stringify(mfgStatus)) return
  mfgStatus = next
  if (tab === 'Play' || settingsTab === 'upscaling') refreshSettingsViewPreservingFocus()
}

async function refreshOptiStatus(): Promise<void> {
  if (!config?.paths?.larpExe) return
  const request = ++optiRequest
  const next = await invoke<OptiScalerStatus>('optiscaler_status').catch(() => null)
  if (!next || request !== optiRequest) return
  const changed = JSON.stringify(next) !== JSON.stringify(optiStatus)
  optiStatus = next
  if (changed) {
    updateFactsBar()
    if (tab === 'Settings' && settingsTab === 'upscaling') refreshSettingsViewPreservingFocus()
    void refreshSettingsWarnings()
  }
}

async function refreshSettings(report = false): Promise<void> {
  if (savingCount > 0 || Object.keys(pendingSettingWrites).length > 0 || !config.paths.dataDir) return
  const request = ++settingsRequest
  const dataDir = config.paths.dataDir
  const [snapshot, backup] = await Promise.allSettled([
    invoke<Values>('load_settings', { dataDir }),
    invoke<boolean>('has_settings_backup', { dataDir }),
  ])
  if (request !== settingsRequest || dataDir !== config.paths.dataDir) return
  const changed = snapshot.status === 'fulfilled' && JSON.stringify(snapshot.value) !== JSON.stringify(values)
  const backupChanged = backup.status === 'fulfilled' && backup.value !== hasSettingsBackup
  if (snapshot.status === 'fulfilled') {
    values = snapshot.value
    settingsLoadedOnce = true
  }
  if (backup.status === 'fulfilled') hasSettingsBackup = backup.value
  if (changed || (backupChanged && tab === 'Settings' && settingsTab === 'graphics')) {
    refreshSettingsViewPreservingFocus()
  }
  if (changed) {
    updateEasyHome()
    void refreshEstimatedVram()
    void refreshSettingsWarnings()
  }
  void maybeAutoInitializeProfile()
  if (report) {
    if (snapshot.status === 'rejected') setNotice(snapshot.reason, true)
    else if (backup.status === 'rejected') setNotice(backup.reason, true)
    else setNotice('Reloaded settings.ini from disk.')
  }
}

async function changePath(key: keyof Paths | 'mfgUnlocker', value: string): Promise<void> {
  const previous = key === 'mfgUnlocker' ? config.launch.mfgUnlocker : config.paths[key]
  if (value === previous) return
  const input = el<HTMLInputElement>('path-' + key)
  try {
    await invoke<void>('check_path', { key, path: value })
    if (key === 'dataDir') await flushSettingWrites()
    if (key === 'mfgUnlocker') config.launch.mfgUnlocker = value
    else config.paths[key] = value
    if (input) input.value = input.title = value
    setNotice()
    await saveConfig(key === 'mfgUnlocker' ? 'Custom MFG DLL' : pathFields.find(f => f.key === key)?.label)

    if (key === 'dataDir') {
      settingsRequest++
      values = {}
      hasSettingsBackup = false
      trophiesPage.reset()
      await refreshSettings()
      if (previous) {
        setNotice(`Data folder changed. Existing saves in "${previous}" were not moved — use PC Setup → Import Saves if you want to copy them here.`)
      }
    }
    if (key === 'bindings' || key === 'gameDir') {
      bindingsState = undefined
      await refreshBindings()
    }
    if (key === 'larpExe') {
      packages = []
      runtimesChecked = false
      runtimeRequest++
      void refreshRuntimes(tab === 'Runtimes')
      modList = undefined
      modsError = undefined
      modReplace = undefined
      modsRequest++
      marketPage.reset()
      if (tab === 'Mods') void refreshMods()
    }
    if (tab === 'Settings') drawSettingsTabContent()
    await refreshReady()
    if (key === 'gameDir') {
      await checkGameFolder(value)
      void refreshGameArtwork()
    }
  } catch (error) {
    if (input && (key === 'mfgUnlocker' ? config.launch.mfgUnlocker : config.paths[key]) === previous) {
      input.value = previous
    }
    setNotice(error, true)
    if (key !== 'gameDir' || !value) return
    // (The folder above the game's, or one inside it: the right one is offered.)
    const check = await invoke<SetupCheck>('check_game_folder', { gameDir: value }).catch(() => undefined)
    if (check?.folder && config.paths.gameDir === previous) {
      const [near] = gameFolderActions(check)
      setNotice(`The game's files are in ${check.folder}`, true, [near])
    }
  }
}

/** A new game folder is looked at at once: one with a copy of the program alone cannot be played from. */
async function checkGameFolder(gameDir: string): Promise<void> {
  const check = await invoke<SetupCheck>('check_game_folder', { gameDir })
  if (config.paths.gameDir !== gameDir) return
  setupChecks = setupChecks.map(c => (c.id === check.id ? check : c))
  if (tab === 'Setup') renderPane()
  updateSetupBadge()
  if (check.status !== 'bad') return
  if (!setupChecks.includes(check)) setupChecks.push(check)
  setNotice(check.detail, true, gameFolderActions(check))
}

async function pickPath(key: keyof Paths | 'mfgUnlocker'): Promise<void> {
  const field = pathFields.find(f => f.key === key)
  const ext = key === 'mfgUnlocker' ? 'dll' : field?.ext
  const current = key === 'mfgUnlocker' ? config.launch.mfgUnlocker : config.paths[key]
  const chosen = await open({
    title: 'Select ' + (field?.label ?? 'MFG-Unlocker DLL'),
    directory: !ext,
    multiple: false,
    defaultPath: current || undefined,
    filters: ext ? [{ name: ext.toUpperCase() + ' files', extensions: [ext] }] : undefined,
  })
  if (typeof chosen === 'string') await changePath(key, chosen)
}

async function launchProcess(kind: ProcessKind, benchmark = false): Promise<void> {
  if (isBusyProcess() || runtimeBusy) return
  if (kind === 'play' && !ready) return
  starting = true
  resetLiveMetrics(kind)
  setNotice()

  if (kind === 'play') {
    prePlayCancelled = false
    preGameStartedAt = Date.now()
    prePlayStepText = 'Step 1/3 · Checking core runtimes…'
    prePlayPct = 8
    updateChrome()
    updatePreGamePanel()
  } else {
    updateChrome()
  }

  try {
    if (kind === 'play') {
      // Step 1/3: Auto-install missing core runtimes (+ MFG-Unlocker on RTX 40 Ada only).
      if (!hardware) await detectHardware()
      if (prePlayCancelled) {
        setNotice('Setup canceled.')
        return
      }
      if (!runtimesChecked) await refreshRuntimes(false)
      if (prePlayCancelled) {
        setNotice('Setup canceled.')
        return
      }
      const missingStd = standardRuntimes().filter(p => p.status !== 'Verified')
      const wantMfg = isNvidiaGpu() && nvidiaNeedsMfgUnlocker()
      const mfgPkg = packages.find(p => p.id === 'mfg-unlocker')
      const missingMfg = wantMfg && mfgPkg && mfgPkg.status !== 'Verified'
      if (missingStd.length > 0 || missingMfg) {
        prePlayStepText = 'Step 1/3 · Installing missing core runtimes…'
        prePlayPct = 14
        runtimeBusy = true
        runtimeRequest++
        runtimeLoading = false
        updatePreGamePanel()
        try {
          if (missingStd.length > 0) {
            runtimeProgress = {
              id: '',
              message: 'Step 1/3 · Installing missing core runtimes…',
              bytes: 0,
              total: null,
            }
            updatePreGamePanel()
            packages = await invoke<Package[]>('install_runtimes', {
              larpExe: config.paths.larpExe,
              id: null,
            })
          }
          if (!prePlayCancelled && missingMfg) {
            runtimeProgress = {
              id: 'mfg-unlocker',
              message: 'Installing MFG-Unlocker…',
              bytes: 0,
              total: null,
            }
            updatePreGamePanel()
            packages = await invoke<Package[]>('install_runtimes', {
              larpExe: config.paths.larpExe,
              id: 'mfg-unlocker',
            })
          }
          runtimesChecked = true
        } finally {
          runtimeBusy = false
          runtimeProgress = undefined
        }
        await refreshMfgStatus()
        await refreshOptiStatus()
        updateFactsBar()
      }
      if (prePlayCancelled) {
        setNotice('Setup canceled.')
        return
      }

      // Step 2/3: Auto-apply hardware profile & lock anti-bottleneck Native PC core defaults.
      prePlayStepText = 'Step 2/3 · Applying Native PC & optimal GPU settings…'
      prePlayPct = 78
      updatePreGamePanel()
      if (
        !config.initialProfileApplied &&
        !config.hardwareProfile &&
        Object.keys(values).length < 5
      ) {
        const profileId: HardwareProfileCard['id'] = recommendedProfileId() ?? 'ps5_pro'
        const reply = await invoke<HardwareProfileReply>('apply_hardware_profile', {
          config,
          profileId,
        })
        values = reply.values
        config = reply.config
        activeProfileId = reply.config.hardwareProfile || profileId
        hasSettingsBackup = true
      }
      if (config.launch.coreLock !== false) {
        const gtx = isGtxGpu()
        config.launch.engine = gtx ? 'classic' : 'native'
        config.launch.prepareMode = gtx ? 'balanced' : 'full'
        config.launch.lazyPipelines = false
        config.launch.lightingSplit = 'on'
        config.launch.asyncBvhBuilds = 'on'
        config.launch.rcasTiled = true
        config.launch.anisoAll = true
        config.launch.sunLeafShadows = true
        config.launch.keepModJobHooks = true
        config.launch.cpuProfile = 'auto'
        config.launch.useMfgUnlocker = wantMfg
        config.initialProfileApplied = true
        await saveConfig()
      }
      if (nrLockActive) {
        await invoke<boolean>('clear_nr_session_lock').catch(() => false)
        nrLockActive = false
      }
      if (prePlayCancelled) {
        setNotice('Setup canceled.')
        return
      }

      // Step 3/3: Hand off to Native PC full shader/pipeline preparation & launch.
      prePlayStepText = 'Step 3/3 · Preparing shaders & starting Native PC…'
      prePlayPct = null
      updatePreGamePanel()
    }

    await flushSettingWrites()
    await Promise.all([configQueue, settingsQueue])
    await invoke<void>('start_process', { config, kind, changes: {}, benchmark })
  } catch (error) {
    telemetry.startedAt = null
    setNotice(error, true)
  } finally {
    starting = false
    prePlayStepText = ''
    prePlayPct = null
    prePlayCancelled = false
    updatePreGamePanel()
    updateFactsBar()
    updateChrome()
  }
}

async function stopProcess(): Promise<void> {
  if (stopping) return
  if (starting && !process?.active) {
    prePlayCancelled = true
    return
  }
  if (!process?.active) return
  stopping = true
  updateChrome()
  try {
    await invoke<void>('stop_process')
  } catch (error) {
    stopping = false
    setNotice(error, true)
    updateChrome()
  }
}

async function refreshRuntimes(rerender = true): Promise<void> {
  const request = ++runtimeRequest
  runtimeLoading = true
  if (rerender && tab === 'Runtimes') renderPane()
  try {
    const next = await invoke<Package[]>('runtime_status', { larpExe: config.paths.larpExe })
    if (request === runtimeRequest) {
      packages = next
      runtimesChecked = true
      void refreshMfgStatus()
    }
  } catch (error) {
    if (request === runtimeRequest && rerender) setNotice(error, true)
  } finally {
    if (request === runtimeRequest) {
      runtimeLoading = false
      updateFactsBar()
      if (tab === 'Runtimes') renderPane()
      else if (tab === 'Play') {
        updateQuickGraphics()
      } else if (tab === 'Settings' && settingsTab === 'upscaling') {
        drawSettingsTabContent()
        updateChrome()
      } else {
        updateChrome()
      }
    }
  }
}

async function installRuntimeIds(ids: string[]): Promise<void> {
  if (runtimeBusy || isBusyProcess() || !config.paths.larpExe || !ids.length) return
  runtimeBusy = true
  runtimeRequest++
  runtimeLoading = false
  setNotice()
  updateChrome()

  try {
    const larpExe = config.paths.larpExe
    for (const id of ids) {
      runtimeProgress = { id, message: `Installing ${id}…`, bytes: 0, total: null }
      updateChrome()
      drawRuntimeProgress()
      packages = await invoke<Package[]>('install_runtimes', { larpExe, id })
    }
    runtimesChecked = true
    setNotice('Installed and verified DLSS Frame Gen + MFG-Unlocker runtimes.')
  } catch (error) {
    setNotice(error, true)
    await refreshRuntimes(false)
  } finally {
    runtimeBusy = false
    runtimeProgress = undefined
    void refreshMfgStatus()
    void refreshOptiStatus()
    updateFactsBar()
    if (tab === 'Runtimes') renderPane()
    else if (tab === 'Play') {
      updateQuickGraphics()
    } else if (tab === 'Settings') {
      drawSettingsTabContent()
      updateChrome()
    } else {
      updateChrome()
    }
  }
}

async function runRuntimeAction(act: string, id?: string): Promise<void> {
  if (runtimeBusy || isBusyProcess() || !config.paths.larpExe) return
  let files: string[] = []
  if (act === 'import') {
    const selection = await open({
      title: 'Import runtime files',
      multiple: true,
      filters: [{ name: 'Runtime files', extensions: ['dll', 'zip', 'nupkg', 'txt'] }],
    })
    files = Array.isArray(selection) ? selection : selection ? [selection] : []
    if (!files.length || runtimeBusy || isBusyProcess()) return
  }

  runtimeBusy = true
  runtimeRequest++
  runtimeLoading = false
  runtimeProgress = {
    id: id ?? (act === 'all' ? '' : act),
    message: 'Preparing…',
    bytes: 0,
    total: null,
  }
  updateChrome()
  drawRuntimeProgress()
  setNotice()

  try {
    const larpExe = config.paths.larpExe
    packages =
      act === 'import'
        ? await invoke<Package[]>('import_runtime', { larpExe, id, files })
        : await invoke<Package[]>('install_runtimes', { larpExe, id: act === 'all' ? null : act })
    runtimesChecked = true
    setNotice(act === 'import' ? 'Verified and imported runtime files.' : 'Runtime installation complete.')
  } catch (error) {
    setNotice(error, true)
    await refreshRuntimes(false)
  } finally {
    runtimeBusy = false
    runtimeProgress = undefined
    void refreshMfgStatus()
    void refreshOptiStatus()
    updateFactsBar()
    if (tab === 'Runtimes') renderPane()
    else if (tab === 'Play') {
      updateQuickGraphics()
    } else if (tab === 'Settings') {
      drawSettingsTabContent()
      updateChrome()
    } else {
      updateChrome()
    }
  }
}

async function openRuntimeFolderDialog(pkgId: string): Promise<void> {
  const root = larpRootDir()
  if (!root) return
  const pkg = packages.find(p => p.id === pkgId)
  const targetDir = pkg && pkg.status !== 'Missing' && pkg.folder ? `${root}\\${pkg.folder}` : root
  try {
    await open({
      title: pkg ? `${pkg.title} — ${targetDir}` : `Runtime Directory — ${root}`,
      directory: true,
      multiple: false,
      defaultPath: targetDir,
    })
  } catch {
    await open({
      title: `Runtime Directory — ${root}`,
      directory: true,
      multiple: false,
      defaultPath: root,
    })
  }
}

/* ============================================================================
 * Settings Mutation & Presets
 * ============================================================================ */

function setLaunchOptionValue(key: keyof LaunchOptions, value: string | boolean | number | null): void {
  if (key === 'optiscalerXefgMultiplier' && typeof value === 'string') {
    const parsed = Number.parseInt(value, 10)
    if (Number.isFinite(parsed)) value = parsed
  }
  const prevValue = config.launch[key]
  const consoleChange = key === 'console' && typeof value === 'string' && value !== config.launch.console
  Object.assign(config.launch, { [key]: value })
  if (key === 'console') {
    withOptGuardSilent(() => dropNativeOnSeriesS())
  }
  // Each console has its preset: graphics quality back to the game's own for that
  // console, Series S lighter, Series X with the finest textures (↺ restores).
  if (consoleChange) void replaceSettings('apply_console_preset', value as string)
  const field = findLaunchField(key)
  const label =
    key === 'resolution'
      ? 'Resolution'
      : key === 'engine'
        ? 'Native PC renderer'
        : key === 'keepModJobHooks'
          ? 'Keep CPU Optimizations with Mods'
          : field?.label ?? key
  const choiceLabel = field?.choices?.find(([v]) => v === value)?.[1]
  const on = field?.words ? value === field.words[1] : value
  const valStr = key === 'subrenderWorkers' && value === 0 ? 'Auto' : key === 'cpuProfile' && choiceLabel ? choiceLabel : typeof on === 'boolean' ? (on ? 'On' : 'Off') : value == null ? 'Default' : formatChoiceLabel(String(value))
  void saveConfig(`${label}: ${valStr}`).catch(() => undefined)
  refreshSettingsViewPreservingFocus()
  if (key === 'keepModJobHooks') {
    const dot = el('mod-job-hooks-dot')
    if (dot) dot.className = `dot ${config.launch.keepModJobHooks ? 'ok' : 'hollow'}`
    const cb = document.querySelector<HTMLInputElement>('input[data-option="keepModJobHooks"]')
    if (cb) cb.checked = config.launch.keepModJobHooks
  }
  if (key === 'engine') void refreshMfgStatus()
  if (key === 'optiscalerXefg' && value === true) {
    const fgNow = settingValue('frame_generation')
    if (fgNow === 'off' || fgNow === 'default') {
      saveTitleSetting('frame_generation', '2x', 'Frame Generation')
    }
    if (runtimesChecked && packages.length > 0) {
      const missingOpti = ['optiscaler', 'dlssg-to-xefg', 'xess'].filter(id => {
        const entry = packages.find(r => r.id === id)
        return entry?.status === 'Missing'
      })
      if (missingOpti.length > 0) {
        setNotice(`OptiScaler + dlssg-to-xefg cần cài đủ 3 gói trong tab Lõi (đang thiếu: ${missingOpti.join(', ')}).`, true)
      }
    }
  }
  if (key === 'optiscalerXefg' || key === 'optiscalerXefgMultiplier' || key === 'engine') {
    void refreshOptiStatus()
  }
  if (key === 'optiscalerXefg' || key === 'optiscalerXefgMultiplier' || key === 'resolution' || key === 'rtFarObjects' || key === 'engine') {
    void refreshSettingsWarnings()
  }

  if (key === 'trophies' || key === 'trophySize' || key === 'trophyPlace' || key === 'trophyVolume' || key === 'trophyProgress') {
    trophiesPage.changed(key)
  }
  if (!optGuardSilent && prevValue !== value) {
    const warning = evaluateLaunchDowngrade(key, prevValue, value, label)
    if (warning) openOptGuardModal(warning)
  }
}

function handleLaunchInput(target: HTMLInputElement | HTMLSelectElement, key: keyof LaunchOptions | 'aspectRatio'): void {
  if (!target.reportValidity()) return
  if (key === 'aspectRatio') {
    setLaunchOptionValue('resolution', resolutionForAspect(target.value, config.launch.resolution, resolutionChoices(), hardware))
    return
  }
  const field = findLaunchField(key)
  let value: string | boolean | number | null = target.value
  if (key === 'mipBias') {
    value = target.value.trim() || 'stable'
    if (!field?.choices?.some(([mode]) => mode === value) &&
        (!/^[+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?$/i.test(value) || !Number.isFinite(Math.fround(Number(value))))) {
      setNotice('Choose stable, auto-soft, auto, off or a finite numeric offset.', true)
      return
    }
  } else if (target instanceof HTMLInputElement) {
    if (target.type === 'checkbox') value = field?.words ? field.words[target.checked ? 1 : 0] : target.checked
    else if (target.type === 'number') value = target.value === '' ? null : target.valueAsNumber
  } else if (key === 'subrenderWorkers') {
    value = Number(target.value)
  } else if (target.value === '') {
    value = null
  }
  if (
    typeof value === 'number' &&
    (!Number.isFinite(value) || (field?.control === 'integer' && !Number.isSafeInteger(value)))
  ) {
    setNotice(`Enter a valid number for ${field?.label ?? key}.`, true)
    return
  }
  setLaunchOptionValue(key, value)
}

async function replaceSettings(command: 'apply_ps5_pro_preset' | 'apply_console_preset' | 'restore_settings_backup', target?: string): Promise<void> {
  if (presetDisabled()) return
  const dataDir = config.paths.dataDir
  const applying = command !== 'restore_settings_backup'
  const focusId = document.querySelector<HTMLButtonElement>('.share-settings button:focus')?.id
  presetBusy = true
  updateChrome()
  void flushSettingWrites()
  await queueSettingsWrite(async previousSaved => {
    if (!previousSaved) return
    values = await invoke<Values>(command, target ? { dataDir, console: target } : { dataDir })
    hasSettingsBackup = applying
    setNotice(command === 'apply_console_preset'
      ? (target === 'series-x'
        ? 'Series X Preset applied (previous settings backed up to settings-old.ini)'
        : 'Series S Preset applied (previous settings backed up to settings-old.ini)')
      : applying
        ? 'PS5 Pro Preset applied (previous settings backed up to settings-old.ini)'
        : 'Previous settings.ini restored')
  })
  presetBusy = false
  updateChrome()
  refreshSettingsViewPreservingFocus()
  if (focusId && document.activeElement === document.body) {
    el(focusId)?.focus({ preventScroll: true })
  }
}

type ImportedSettings = { config: Config; values: Values; launchCount: number; settingsCount: number; rsStudio: string }

async function loadPs5PresetValues(): Promise<void> {
  if (ps5PresetValues) return
  try {
    ps5PresetValues = await invoke<Values>('ps5_pro_preset_values')
    updateQuickGraphics()
  } catch {
    ps5PresetValues = null
  }
}

async function exportSettings(): Promise<void> {
  if (presetDisabled()) return
  const date = new Date().toISOString().slice(0, 10)
  const path = await save({
    title: 'Export settings',
    defaultPath: `rsstudio-settings-${date}.json`,
    filters: [{ name: 'R&S Studio settings', extensions: ['json'] }],
  })
  if (!path) return
  await flushSettingWrites()
  await configQueue.catch(() => undefined)
  try {
    await invoke<void>('export_settings', { path, dataDir: config.paths.dataDir, launch: config.launch })
    setNotice(`Settings exported to ${path}`)
  } catch (error) {
    setNotice(error, true)
  }
}

async function importSettings(): Promise<void> {
  if (presetDisabled()) return
  const chosen = await open({
    title: 'Import settings',
    multiple: false,
    directory: false,
    filters: [{ name: 'R&S Studio settings', extensions: ['json'] }],
  })
  if (typeof chosen !== 'string') return
  const dataDir = config.paths.dataDir
  presetBusy = true
  updateChrome()
  void flushSettingWrites()
  await configQueue.catch(() => undefined)
  await queueSettingsWrite(async previousSaved => {
    if (!previousSaved) return
    const result = await invoke<ImportedSettings>('import_settings', { path: chosen, dataDir, config })
    config.launch = result.config.launch
    values = result.values
    hasSettingsBackup = true
    setNotice(`Imported ${result.settingsCount} graphics settings and ${result.launchCount} launch options. Your previous settings were backed up.`)
  })
  presetBusy = false
  updateChrome()
  refreshSettingsViewPreservingFocus()
}

function applyBestPreset(): void {
  const nvidia = isNvidiaGpu()
  if (nvidia) {
    const dlssFg = nvidiaSupportsDlssFg(hardware?.gpu)
    config.launch.useMfgUnlocker = dlssFg
    void saveConfig(dlssFg ? 'MFG-Unlocker: On' : 'MFG-Unlocker: Off (RTX 20/30)').catch(() => undefined)
    const fgBackend = dlssFg ? 'dlss' : 'xess'
    pendingSettingWrites.upscaler = 'dlss'
    pendingSettingWrites.upscaler_mode = 'quality'
    pendingSettingWrites.frame_generation = '2x'
    pendingSettingWrites.frame_generator = fgBackend
    pendingSettingWrites.reflex = 'on'
    values.upscaler = 'dlss'
    values.upscaler_mode = 'quality'
    values.frame_generation = '2x'
    values.frame_generator = fgBackend
    values.reflex = 'on'
    void flushSettingWrites(dlssFg ? 'DLSS Quality + DLSS FG 2× + Reflex' : 'DLSS Quality + XeSS FG 2× + Reflex')
  } else {
    const backend = isIntelGpu() ? 'xess' : 'fsr'
    config.launch.useMfgUnlocker = false
    void saveConfig('MFG-Unlocker: Off').catch(() => undefined)
    pendingSettingWrites.upscaler = backend
    pendingSettingWrites.upscaler_mode = 'quality'
    pendingSettingWrites.frame_generation = '2x'
    pendingSettingWrites.frame_generator = backend
    values.upscaler = backend
    values.upscaler_mode = 'quality'
    values.frame_generation = '2x'
    values.frame_generator = backend
    void flushSettingWrites(backend === 'xess' ? 'XeSS Quality + XeSS FG 2×' : 'FSR Quality + FSR FG 2×')
  }
  refreshSettingsViewPreservingFocus()
}

async function resetActiveSettingsTab(): Promise<void> {
  if (settingsTab === 'keybinds') {
    capturingBind = null
    savingCount++
    updateSyncPill()
    try {
      const payload = await invoke<BindingsPayload>('reset_bindings', {
        bindingsPath: config.paths.bindings,
        gameDir: config.paths.gameDir,
      })
      bindingsState = payload.bindings
      bindingsPath = payload.path
      bindingsExists = payload.exists
      bindingsError = undefined
      if (!config.paths.bindings && payload.path) {
        config.paths.bindings = payload.path
        await invoke<void>('save_config', { config })
      }
      drawSettingsTabContent()
      flashSaved('Keybinds reset')
    } catch (error) {
      setNotice(error, true)
    } finally {
      savingCount = Math.max(0, savingCount - 1)
      updateSyncPill()
    }
    return
  }

  const resetKeys = (keys: string[]) => {
    let launchChanged = false
    for (const key of keys) {
      if (key === 'resolution') {
        config.launch.resolution = boot.defaultLaunch.resolution
        launchChanged = true
        continue
      }
      const def = definitions.get(key)
      if (def && !def.launchOnly) {
        delete values[key]
        pendingSettingWrites[key] = 'default'
      } else if (key in boot.defaultLaunch) {
        Object.assign(config.launch, { [key]: boot.defaultLaunch[key as keyof LaunchOptions] })
        launchChanged = true
      }
    }
    return launchChanged
  }

  let launchChanged = false
  let tabLabel = ''
  if (settingsTab === 'graphics') {
    tabLabel = 'Display'
    launchChanged = resetKeys(graphicsTabFields)
  } else if (settingsTab === 'upscaling') {
    tabLabel = 'Upscaling'
    launchChanged = resetKeys(upscalingTabFields)
  } else if (settingsTab === 'raytracing') {
    tabLabel = 'Ray Tracing'
    launchChanged = resetKeys(rayTracingTabFields)
  } else if (settingsTab === 'hdrfx') {
    tabLabel = 'HDR & FX'
    launchChanged = resetKeys([...hdrColorFields, ...postfxFields])
  } else if (settingsTab === 'world') {
    tabLabel = 'World'
    launchChanged = resetKeys(worldFields)
  } else if (settingsTab === 'interface') {
    tabLabel = 'Interface'
    launchChanged = resetKeys([...cameraFields, ...interfaceOverlayFields])
  } else if (settingsTab === 'sound') {
    tabLabel = 'Sound'
    launchChanged = resetKeys(soundTabFields)
  } else if (settingsTab === 'advanced') {
    tabLabel = 'Advanced'
    const allAdv = [
      ...advancedEngineFields,
      ...advancedOverrideFields,
      ...[...definitions.values()].filter(d => d.advanced).map(d => d.key),
    ]
    launchChanged = resetKeys(allAdv)
  }

  drawSettingsTabContent()
  if (launchChanged) await saveConfig(`${tabLabel} reset`)
  await flushSettingWrites(`${tabLabel} reset`)
}

let resetSnapshot: { values: Values; launch: LaunchOptions } | null = null

function updateResetButtons(): void {
  const undo = el<HTMLButtonElement>('undo-reset-btn')
  if (undo) {
    undo.hidden = !resetSnapshot
  }
}

async function resetAllSettings(): Promise<void> {
  if (!config.paths.dataDir) {
    setNotice('Choose the data folder first.', true)
    return
  }
  if (!(await askBeforeReset())) return
  await flushSettingWrites()
  const prevSnapshot = { values: structuredClone(values), launch: structuredClone(config.launch) }
  try {
    const nextValues = await invoke<Values>('reset_all_settings', { dataDir: config.paths.dataDir })
    resetSnapshot = prevSnapshot
    values = nextValues
    pendingSettingWrites = {}
    for (const key of [
      ...graphicsTabFields,
      ...hdrColorFields,
      ...postfxFields,
      ...worldFields,
      ...cameraFields,
      ...interfaceOverlayFields,
      ...rayTracingTabFields,
      ...soundTabFields,
      ...upscalingTabFields,
      ...advancedEngineFields,
      ...advancedOverrideFields,
    ]) {
      const defVal = boot.defaultLaunch[key as keyof LaunchOptions]
      if (defVal !== undefined && key in boot.defaultLaunch) {
        Object.assign(config.launch, { [key]: defVal })
      }
    }
    drawSettingsTabContent()
    updateResetButtons()
    await saveConfig('All settings reset').catch(() => undefined)
    flashSaved('All settings reset')
  } catch (error) {
    setNotice(error, true)
  }
}

async function undoReset(): Promise<void> {
  const prev = resetSnapshot
  if (!prev || !config.paths.dataDir) return
  try {
    const restored = await invoke<Values>('restore_settings_backup', { dataDir: config.paths.dataDir })
    values = restored
    config.launch = prev.launch
    resetSnapshot = null
    drawSettingsTabContent()
    updateResetButtons()
    await saveConfig('Previous settings restored').catch(() => undefined)
    flashSaved('Previous settings restored')
  } catch (error) {
    setNotice(error, true)
  }
}

/* ============================================================================
 * PC Setup
 * ============================================================================ */

let setupChecks: SetupCheck[] = []
let setupLoading = false
let setupBusy: string | null = null
let setupResults: Record<string, string> = {}
let saveSources: SaveSource[] | null = null
let nativeState: NativeState | undefined
let nativeResult = ''
let shaderToolResult = ''
let nativeAsked = false
let savesExtra: string | null = null
type MigrateSource = 'vodka' | 'lmb'
let migrateSource: MigrateSource = 'vodka'
let migrateModalOpen = false
let vodkaPreview: VodkaProfilePreview | null = null
let vodkaCustomDir: string | null = null
let vodkaOptions: VodkaImportOptions = {
  saves: true,
  settings: true,
  bindings: true,
  launcherOptions: true,
  mods: true,
}
let vodkaOptionsInit = false
let vodkaImporting = false
let vodkaReport: VodkaImportReport | null = null
let vodkaError: string | null = null

function migrateMeta(src: MigrateSource): { name: string; hint: string; inspectCmd: string; importCmd: string } {
  if (src === 'lmb') {
    return {
      name: 'LMB',
      hint: '%APPDATA%\\larp-more-better',
      inspectCmd: 'inspect_lmb_profile',
      importCmd: 'import_from_lmb',
    }
  }
  return {
    name: 'VODKA',
    hint: '%APPDATA%\\app.skuza.vodka',
    inspectCmd: 'inspect_vodka_profile',
    importCmd: 'import_from_vodka',
  }
}

function drawMigrateModal(): void {
  const modal = el('migrate-modal')
  const backdrop = el('migrate-modal-backdrop')
  if (!modal || !backdrop) return
  modal.classList.toggle('is-open', migrateModalOpen)
  backdrop.classList.toggle('is-open', migrateModalOpen)
  modal.setAttribute('aria-hidden', String(!migrateModalOpen))
  if (!migrateModalOpen) return
  modal.innerHTML = `
    <div class="rs-migrate-head">
      <div>
        <h2 class="rs-migrate-title" id="migrate-modal-title">Transfer Data &amp; Mods</h2>
        <p class="rs-migrate-sub">Copy saves, settings, keybinds &amp; mods from VODKA or LMB (copy-only, automatic backup).</p>
      </div>
      <button type="button" class="rs-migrate-close" data-action="close-migrate-modal" aria-label="Close"${vodkaImporting ? ' disabled' : ''}>×</button>
    </div>
    <div class="rs-migrate-body">${renderVodkaMigration()}</div>`
}

function syncMigrateViews(): void {
  if (migrateModalOpen) drawMigrateModal()
  if (tab === 'Setup') renderPane()
}

async function refreshVodkaPreview(): Promise<void> {
  try {
    const meta = migrateMeta(migrateSource)
    const preview = await invoke<VodkaProfilePreview>(meta.inspectCmd, {
      dataDir: config.paths.dataDir,
      customDir: vodkaCustomDir,
    })
    vodkaPreview = preview
    if (!vodkaOptionsInit || vodkaCustomDir !== null) {
      vodkaOptions = {
        saves: preview.saveFiles > 0,
        settings: preview.hasSettingsIni,
        bindings: preview.hasBindingsIni,
        launcherOptions: preview.hasLauncherConfig,
        mods: (preview.modsCount ?? 0) > 0,
      }
      vodkaOptionsInit = true
    }
  } catch (error) {
    vodkaError = String(error)
  }
}

/** Mirrors `pcsetup::recommended_preset` (Rust): console and texture detail by VRAM. */
function recommendedPreset(): { console: string; texture: string } | null {
  const gb = (hardware?.vramBytes ?? 0) / 2 ** 30
  if (gb <= 0) return null
  if (gb < 7) return { console: 'series-s', texture: '2 levels down' }
  if (gb < 11) return { console: 'series-s', texture: 'default' }
  return null
}

async function refreshSetup(): Promise<void> {
  if (setupLoading) return
  setupLoading = true
  // (The settings it recommends go by the card.)
  void detectHardware()
  if (tab === 'Setup') renderPane()
  try {
    const [checks, saves, native, devMode] = await Promise.all([
      invoke<SetupCheck[]>('pc_checks', {
        config,
        console: config.launch.console,
        texture: settingValue('texture_detail'),
      }),
      config.paths.dataDir
        ? invoke<SaveSource[]>('find_saves', { dataDir: config.paths.dataDir, extra: savesExtra })
        : Promise.resolve([] as SaveSource[]),
      invoke<NativeState>('native_state', { config }).catch(() => undefined),
      invoke<boolean>('check_developer_mode').catch(() => null),
      refreshVodkaPreview(),
    ])
    setupChecks = checks
    saveSources = saves
    nativeState = native
    devModeEnabled = devMode
  } catch (error) {
    setNotice(error, true)
  } finally {
    setupLoading = false
    if (tab === 'Setup') renderPane()
    updateSetupBadge()
  }
}

function updateSetupBadge(): void {
  const badge = el('nav-badge-setup')
  if (!badge) return
  const problems = setupChecks.filter(c => c.status === 'bad' || c.status === 'warn').length
  badge.hidden = problems === 0
  badge.textContent = String(problems)
}

async function applySetupFix(id: string): Promise<boolean> {
  setupBusy = id
  if (tab === 'Setup') renderPane()
  try {
    if (id === 'preset') {
      const preset = recommendedPreset()
      if (preset) {
        if (config.launch.console !== preset.console) {
          config.launch.console = preset.console
          await saveConfig('Console: Series S')
        }
        dropNativeOnSeriesS()
        if (preset.texture !== 'default' && settingValue('texture_detail') !== preset.texture) {
          saveTitleSetting('texture_detail', preset.texture, 'Texture Detail')
          await flushSettingWrites('Recommended settings')
        }
      }
      setupResults[id] = 'Recommended settings applied.'
    } else if (id === 'gpu') {
      await invoke<void>('open_link', { name: 'larpcity-releases' })
    } else if (id === 'driver') {
      await invoke<void>('open_link', { name: 'nvidia-driver' })
    } else {
      setupResults[id] = await invoke<string>('pc_fix', { config, id })
    }
    return true
  } catch (error) {
    setupResults[id] = String(error)
    return false
  } finally {
    setupBusy = null
  }
}

async function applyAllSetupFixes(): Promise<void> {
  const fixable = setupChecks.filter(isOwnFix)
  for (const check of fixable) await applySetupFix(check.id)
  await refreshSetup()
  const reboot = fixable.some(c => c.reboot)
  setNotice(reboot ? 'Recommended fixes applied. Restart Windows so the pagefile / GPU scheduling changes take effect.' : 'Recommended fixes applied.')
}

function renderSetupRow(check: SetupCheck): string {
  const dot = check.status === 'ok' ? 'ok' : check.status === 'info' ? 'hollow' : 'warn'
  const label = check.status === 'ok' ? 'OK' : check.status === 'bad' ? 'Fix needed' : check.status === 'warn' ? 'Recommended' : 'Info'
  const busy = setupBusy === check.id
  const result = setupResults[check.id]
  const flags = [check.admin ? 'asks for admin' : '', check.reboot ? 'needs a restart' : ''].filter(Boolean).join(' · ')
  return `
    <article class="runtime-row setup-row" data-status="${esc(check.status)}">
      <div class="runtime-info">
        <div class="runtime-title-line">
          <span class="dot ${dot}"></span>
          <h2 class="runtime-title">${esc(check.title)}</h2>
          <span class="runtime-tag setup-tag-${esc(check.status)}">${label}</span>
        </div>
        <p class="runtime-detail">${esc(check.detail)}</p>
        ${check.folder ? `<p class="runtime-detail">${esc(`The game's files are in ${check.folder}`)}</p>` : ''}
        ${result ? `<p class="runtime-files-note">${esc(result)}</p>` : ''}
      </div>
      <div class="runtime-actions">
        ${
          check.id === 'gamefiles' && check.fix
            ? `${check.folder ? `<button type="button" class="btn sm primary" data-action="game-folder-near" data-folder="${esc(check.folder)}"><span>Use this folder</span></button>` : ''}
              <button type="button" class="btn sm ${check.folder ? '' : 'primary'}" data-pick="gameDir">${icons.folder}<span>${esc(check.fix)}</span></button>`
            : check.fix
            ? `<button type="button" class="btn sm ${check.status === 'bad' ? 'primary' : ''}" data-action="setup-fix" data-fix="${esc(check.id)}"${busy || setupBusy ? ' disabled' : ''} title="${esc(flags)}">
                ${busy ? icons.refresh : icons.check}<span>${esc(busy ? 'Applying…' : check.fix)}</span>
              </button>`
            : ''
        }
        ${flags && check.fix ? `<span class="setup-flags">${esc(flags)}</span>` : ''}
      </div>
    </article>`
}

/** Dedicated 1-click Shader Toolkit (Rebuild, Fix, Overwrite) for both Native & Classic engines. */
function renderShaderToolkit(): string {
  const n = nativeState
  const busy = setupBusy !== null || !!n?.running || isBusyProcess() || runtimeBusy
  const modeLabel = config.launch.engine === 'native' ? 'Native PC' : 'Classic'
  const packInfo = n
    ? `Native: ${formatBytes(n.madeBytes)} · Pipelines: ${formatBytes(n.pipelineBytes)}`
    : 'Ready to verify, rebuild, or overwrite shader caches.'
  return `
    <section class="runtimes-header-bar" id="shader-toolkit-anchor">
      <div class="runtimes-summary">
        <div class="runtimes-summary-top">
          <span class="card-title">Shader Toolkit</span>
          <span class="readiness-pill"><span class="dot ok"></span><span>${esc(modeLabel)}</span></span>
        </div>
        <div class="runtimes-dir"><span class="runtimes-dir-text">Fix broken shaders, wipe &amp; rebuild caches cleanly, or overwrite from a ZIP/folder without touching saves or mods.</span></div>
      </div>
      <div class="runtimes-top-actions">
        <button type="button" class="btn sm primary" data-action="shader-rebuild"${busy ? ' disabled' : ''}><span>Rebuild Shaders</span></button>
        <button type="button" class="btn sm" data-action="shader-fix"${busy ? ' disabled' : ''}><span>Fix Shaders</span></button>
        <button type="button" class="btn sm" data-action="shader-overwrite-zip"${busy ? ' disabled' : ''}><span>Overwrite (ZIP/File)</span></button>
        <button type="button" class="btn sm" data-action="shader-overwrite-dir"${busy ? ' disabled' : ''}><span>Overwrite (Folder)</span></button>
      </div>
    </section>
    <section class="card" aria-label="Shader Toolkit">
      <article class="runtime-row">
        <div class="runtime-info">
          <p class="runtime-detail">${esc(packInfo)}</p>
          <p class="runtime-detail">Rebuild wipes Classic + Native caches and recompiles fresh; Fix removes foreign files &amp; partial markers while keeping valid shaders; Overwrite imports shader-replace, render.pack, or pipeline caches.</p>
          ${shaderToolResult ? `<p class="runtime-files-note">${esc(shaderToolResult)}</p>` : ''}
        </div>
      </article>
    </section>`
}

/** What the native version made from the game's files, how large it is, and a way to delete it. */
function renderNative(): string {
  const n = nativeState
  if (!n || (config.launch.engine !== 'native' && n.missing.length && !n.madeBytes && !n.pipelineBytes)) return ''
  const status = n.running ? 'Game running' : n.made && !n.missing.length ? 'Ready' : 'Not made yet'
  const dot = n.running || (n.made && !n.missing.length) ? 'ok' : 'hollow'
  const nothing = !n.madeBytes && !n.pipelineBytes
  const busy = setupBusy !== null || n.running || !!process?.active
  const actions = nativeAsked
    ? `<button type="button" class="btn sm" data-action="native-keep">Cancel</button>
       <button type="button" class="btn sm primary" data-action="native-clean"${busy ? ' disabled' : ''}><span>Delete</span></button>`
    : `<button type="button" class="btn sm" data-action="native-ask"${busy || nothing ? ' disabled' : ''}><span>Delete made files</span></button>`
  return `
    <section class="runtimes-header-bar">
      <div class="runtimes-summary">
        <div class="runtimes-summary-top">
          <span class="card-title">Native version</span>
          <span class="readiness-pill"><span class="dot ${dot}"></span><span>${status}</span></span>
        </div>
        <div class="runtimes-dir"><span class="runtimes-dir-text">${esc(n.folder)}</span></div>
      </div>
      <div class="runtimes-top-actions">${actions}</div>
    </section>
    <section class="card" aria-label="Native version">
      <article class="runtime-row">
        <div class="runtime-info">
          <p class="runtime-detail">Made from your game: ${formatBytes(n.madeBytes)} · Pipelines: ${formatBytes(n.pipelineBytes)}${n.freeBytes == null ? '' : ` · Free: ${formatBytes(n.freeBytes)}`}</p>
          <p class="runtime-detail">${nativeAsked ? 'The next native start makes them again, which can take half an hour or more.' : 'Every native start uses these files. Saves and settings are not among them.'}</p>
          ${nativeResult ? `<p class="runtime-files-note">${esc(nativeResult)}</p>` : ''}
        </div>
      </article>
    </section>`
}

function renderSaves(): string {
  if (!config.paths.dataDir) return ''
  const list = saveSources ?? []
  const rows = list.length
    ? list
        .map(src => {
          const when = src.newest ? new Date(src.newest * 1000).toLocaleString() : 'unknown date'
          return `
            <article class="runtime-row">
              <div class="runtime-info">
                <div class="runtime-title-line">
                  <span class="dot ok"></span>
                  <h2 class="runtime-title">${esc(src.label)}</h2>
                  <span class="runtime-tag">${src.slots} save${src.slots === 1 ? '' : 's'}</span>
                </div>
                <p class="runtime-detail">${esc(src.dataDir)} · newest ${esc(when)}</p>
                ${setupResults['saves:' + src.dataDir] ? `<p class="runtime-files-note">${esc(setupResults['saves:' + src.dataDir])}</p>` : ''}
              </div>
              <div class="runtime-actions">
                <button type="button" class="btn sm primary" data-action="saves-import" data-source="${esc(src.dataDir)}"${setupBusy ? ' disabled' : ''}>
                  ${icons.download}<span>Import saves</span>
                </button>
              </div>
            </article>`
        })
        .join('')
    : `<div class="empty-state">${saveSources === null ? 'Looking for LarpCity saves…' : 'No LarpCity saves found automatically. Pick the LarpCity folder (the one with larp.exe or its data folder).'}</div>`
  return `
    <section class="runtimes-header-bar">
      <div class="runtimes-summary">
        <div class="runtimes-summary-top">
          <span class="card-title">Coming from LarpCity?</span>
        </div>
        <div class="runtimes-dir"><span class="runtimes-dir-text">Bring your story saves over. Your current R&amp;S Studio saves are backed up first, never deleted.</span></div>
      </div>
      <div class="runtimes-top-actions">
        <button type="button" class="btn sm" data-action="saves-browse">${icons.folder}<span>Pick folder</span></button>
      </div>
    </section>
    <section class="card" aria-label="LarpCity saves">${rows}</section>`
}

function renderVodkaMigration(): string {
  const p = vodkaPreview
  const meta = migrateMeta(migrateSource)
  const srcName = meta.name
  const srcHint = meta.hint
  const pickLabel = migrateSource === 'lmb' ? 'Pick LMB folder' : 'Pick VODKA folder'
  const migrateTitle = migrateSource === 'lmb' ? 'Migrate from LMB' : 'Migrate from VODKA'
  const detectedLabel = migrateSource === 'lmb' ? 'LMB detected' : 'VODKA detected'
  const importBtnLabel = migrateSource === 'lmb' ? 'Import Selected from LMB' : 'Import Selected from VODKA'
  const hasAny = Boolean(p?.found)
  const savesAvail = Boolean(p && p.saveFiles > 0)
  const settingsAvail = Boolean(p?.hasSettingsIni)
  const bindingsAvail = Boolean(p?.hasBindingsIni)
  const configAvail = Boolean(p?.hasLauncherConfig)
  const modsAvail = Boolean(p && (p.modsCount ?? 0) > 0)

  const canImport =
    hasAny &&
    !vodkaImporting &&
    !setupBusy &&
    ((vodkaOptions.saves && savesAvail) ||
      (vodkaOptions.settings && settingsAvail) ||
      (vodkaOptions.bindings && bindingsAvail) ||
      (vodkaOptions.launcherOptions && configAvail) ||
      (vodkaOptions.mods && modsAvail))

  const savesMeta = !p
    ? 'Scanning…'
    : savesAvail
      ? `${p.saveSlots > 0 ? `${p.saveSlots} story slot${p.saveSlots === 1 ? '' : 's'} · ` : ''}${p.saveFiles} file${p.saveFiles === 1 ? '' : 's'} (${formatBytes(p.saveBytes)})`
      : 'No save files detected'
  const settingsMeta = !p
    ? 'Scanning…'
    : settingsAvail
      ? 'settings.ini'
      : '—'
  const bindingsMeta = !p
    ? 'Scanning…'
    : bindingsAvail
      ? 'bindings.ini'
      : '—'
  const launchMeta = !p
    ? 'Scanning…'
    : configAvail
      ? `${p.detectedOptionsSummary || 'launcher-config.json'}`
      : '—'
  const modsMeta = !p
    ? 'Scanning…'
    : modsAvail
      ? `${p.modsCount} mod/plugin`
      : '—'

  const statusPill = !p
    ? `<span class="readiness-pill"><span class="dot hollow"></span><span>Scanning…</span></span>`
    : p.sameAsCurrent
      ? `<span class="readiness-pill"><span class="dot warn"></span><span>Same as R&amp;S Studio profile</span></span>`
      : p.found
        ? `<span class="readiness-pill"><span class="dot ok"></span><span>${p.autoDetected ? detectedLabel : 'Folder ready'}</span></span>`
        : `<span class="readiness-pill"><span class="dot hollow"></span><span>Not found automatically</span></span>`

  const sourceLine = p?.sourceDir ? esc(p.sourceDir) : srcHint

  const bodyHtml = !p
    ? `<div class="empty-state">Scanning…</div>`
    : p.sameAsCurrent
      ? `<div class="empty-state">Same as R&amp;S Studio profile</div>`
      : !p.found
        ? `<div class="empty-state"><code>${esc(p.sourceDir || srcHint)}</code> — <strong>${pickLabel}</strong></div>`
        : `
          <div class="vodka-opt-grid">
            <label class="vodka-opt-tile${savesAvail ? '' : ' is-disabled'}${vodkaOptions.saves && savesAvail ? ' is-checked' : ''}">
              <input type="checkbox" data-vodka-opt="saves"${vodkaOptions.saves && savesAvail ? ' checked' : ''}${savesAvail && !vodkaImporting ? '' : ' disabled'}>
              <span class="vodka-opt-copy">
                <span class="vodka-opt-title">Game Saves</span>
                <span class="vodka-opt-meta">${esc(savesMeta)}</span>
              </span>
            </label>
            <label class="vodka-opt-tile${settingsAvail ? '' : ' is-disabled'}${vodkaOptions.settings && settingsAvail ? ' is-checked' : ''}">
              <input type="checkbox" data-vodka-opt="settings"${vodkaOptions.settings && settingsAvail ? ' checked' : ''}${settingsAvail && !vodkaImporting ? '' : ' disabled'}>
              <span class="vodka-opt-copy">
                <span class="vodka-opt-title">Graphics &amp; Game Settings</span>
                <span class="vodka-opt-meta">${esc(settingsMeta)}</span>
              </span>
            </label>
            <label class="vodka-opt-tile${bindingsAvail ? '' : ' is-disabled'}${vodkaOptions.bindings && bindingsAvail ? ' is-checked' : ''}">
              <input type="checkbox" data-vodka-opt="bindings"${vodkaOptions.bindings && bindingsAvail ? ' checked' : ''}${bindingsAvail && !vodkaImporting ? '' : ' disabled'}>
              <span class="vodka-opt-copy">
                <span class="vodka-opt-title">Controls / Keybinds</span>
                <span class="vodka-opt-meta">${esc(bindingsMeta)}</span>
              </span>
            </label>
            <label class="vodka-opt-tile${configAvail ? '' : ' is-disabled'}${vodkaOptions.launcherOptions && configAvail ? ' is-checked' : ''}">
              <input type="checkbox" data-vodka-opt="launcherOptions"${vodkaOptions.launcherOptions && configAvail ? ' checked' : ''}${configAvail && !vodkaImporting ? '' : ' disabled'}>
              <span class="vodka-opt-copy">
                <span class="vodka-opt-title">Game Paths &amp; Launch Options</span>
                <span class="vodka-opt-meta">${esc(launchMeta)}</span>
              </span>
            </label>
            <label class="vodka-opt-tile${modsAvail ? '' : ' is-disabled'}${vodkaOptions.mods && modsAvail ? ' is-checked' : ''}">
              <input type="checkbox" data-vodka-opt="mods"${vodkaOptions.mods && modsAvail ? ' checked' : ''}${modsAvail && !vodkaImporting ? '' : ' disabled'}>
              <span class="vodka-opt-copy">
                <span class="vodka-opt-title">Mods, Plugins &amp; Scripts</span>
                <span class="vodka-opt-meta">${esc(modsMeta)}</span>
              </span>
            </label>
          </div>
          <div class="vodka-migrate-footer">
            <div class="vodka-safety-pill">
              <span class="dot ok"></span>
              <span>Copy-only · source files are never modified · Automatic backup created before writing</span>
            </div>
            <button type="button" class="btn primary" data-action="vodka-import"${canImport ? '' : ' disabled'}>
              ${vodkaImporting ? icons.refresh : icons.download}
              <span>${vodkaImporting ? 'Importing…' : importBtnLabel}</span>
            </button>
          </div>`

  const feedbackHtml = vodkaError
    ? `<div class="vodka-report-banner is-error"><strong>Import failed:</strong> ${esc(vodkaError)}</div>`
    : vodkaReport
      ? `<div class="vodka-report-banner is-ok">
          <strong>${esc(vodkaReport.importedSections.join(' · '))}</strong>
          <small>Backup: <code>${esc(vodkaReport.backupPath)}</code></small>
        </div>`
      : ''

  return `
    <section class="runtimes-header-bar" id="vodka-migrate-section">
      <div class="runtimes-summary">
        <div class="runtimes-summary-top">
          <span class="card-title">${migrateTitle}</span>
          ${statusPill}
        </div>
        <div class="runtimes-dir"><span class="runtimes-dir-text">${sourceLine}</span></div>
      </div>
      <div class="runtimes-top-actions">
        <div class="segmented" role="radiogroup" aria-label="Source launcher">
          <button type="button" class="seg-btn" data-action="migrate-src-vodka" aria-pressed="${migrateSource === 'vodka'}">VODKA</button>
          <button type="button" class="seg-btn" data-action="migrate-src-lmb" aria-pressed="${migrateSource === 'lmb'}">LMB</button>
        </div>
        <button type="button" class="btn sm" data-action="vodka-rescan"${vodkaImporting ? ' disabled' : ''}>${icons.refresh}<span>Refresh</span></button>
        <button type="button" class="btn sm" data-action="vodka-browse"${vodkaImporting ? ' disabled' : ''}>${icons.folder}<span>${pickLabel}</span></button>
      </div>
    </section>
    <section class="card vodka-migrate-card" aria-label="${esc(migrateTitle)}">
      ${bodyHtml}
      ${feedbackHtml}
    </section>`
}

function renderSetup(): string {
  const problems = setupChecks.filter(c => c.status === 'bad' || c.status === 'warn')
  const passed = setupChecks.filter(c => c.status === 'ok').length
  const total = setupChecks.length || 7
  const pct = setupChecks.length ? Math.round((passed / Math.max(1, total)) * 100) : 0
  const circ = 232.48
  const dashOff = (circ * (1 - pct / 100)).toFixed(1)
  const fixable = setupChecks.filter(isOwnFix)
  const needsAdmin = fixable.some(c => c.admin)
  const sorted = [...setupChecks].sort((a, b) => {
    const rank = (s: string) => (s === 'bad' ? 0 : s === 'warn' ? 1 : s === 'info' ? 2 : 3)
    return rank(a.status) - rank(b.status)
  })
  const list = sorted.length
    ? sorted.map(renderSetupRow).join('')
    : `<div class="empty-state">${setupLoading ? 'Checking your PC…' : 'Press Recheck to check your PC.'}</div>`
  const gpuShort = compactGpuName(hardware?.gpu)
  const vram = hardware?.vramBytes != null ? formatBytes(hardware.vramBytes) : ''
  return `
    <div class="runtimes-stack">
      <div class="ps5-setup-grid">
        <aside class="ps5-setup-left">
          <div class="ps5-setup-summary-card">
            <div class="ps5-health-top">
              <div class="ps5-ring-box">
                <svg width="88" height="88" viewBox="0 0 88 88" aria-hidden="true">
                  <circle cx="44" cy="44" r="37" fill="none" stroke="rgba(255,255,255,0.10)" stroke-width="6"/>
                  <circle cx="44" cy="44" r="37" fill="none" stroke="${problems.length ? '#f59e0b' : '#22c55e'}" stroke-width="6" stroke-linecap="round"
                          stroke-dasharray="${circ}" stroke-dashoffset="${dashOff}" transform="rotate(-90 44 44)"/>
                </svg>
                <div class="ps5-ring-center">
                  <strong data-no-i18n>${setupChecks.length ? `${passed}/${total}` : '—'}</strong>
                  <span>Passed</span>
                </div>
              </div>
              <div class="ps5-health-copy">
                <strong>${setupLoading ? 'Checking…' : problems.length ? `${problems.length} to look at` : setupChecks.length ? 'System healthy' : 'Not checked'}</strong>
                <span>${needsAdmin ? 'Some fixes ask for administrator approval once. ' : ''}Nothing changes until you press a button.</span>
              </div>
            </div>
            <div class="ps5-gpu-box">
              <span class="ps5-gpu-k">Detected hardware</span>
              <strong data-no-i18n>${esc(gpuShort)}</strong>
              ${vram ? `<small data-no-i18n>${esc(vram)} VRAM</small>` : ''}
            </div>
            <button type="button" class="btn primary ps5-full-btn" data-action="setup-apply-all"${!fixable.length || setupBusy || setupLoading ? ' disabled' : ''}>
              ${icons.check}<span>${fixable.length ? `Apply all recommended (${fixable.length})` : 'Nothing to fix'}</span>
            </button>
            <button type="button" class="btn sm ps5-full-btn" data-action="setup-recheck"${setupLoading ? ' disabled' : ''}>
              ${icons.refresh}<span>Recheck</span>
            </button>
          </div>

          <div class="ps5-migrate-callout">
            <div>
              <strong>Import saves &amp; settings</strong>
              <p>Import saves, graphics settings, and mods from a previous launcher with automatic backup.</p>
            </div>
            <button type="button" class="ps5-pill-action" data-action="scroll-migrate"><span>Transfer now</span><span aria-hidden="true">→</span></button>
          </div>
        </aside>

        <section class="ps5-setup-right" aria-label="PC checks">
          ${
            devModeEnabled === null
              ? ''
              : `<div class="callout" role="status">
                  <div class="callout-body">
                    <span class="callout-icon">${devModeEnabled ? icons.check : icons.info}</span>
                    <p class="callout-text"><strong>Windows Developer Mode:</strong> ${
                      devModeEnabled
                        ? 'Đã bật — tối ưu cache &amp; giảm biên dịch shader nền của NVIDIA driver.'
                        : 'Chưa bật — NVIDIA driver có thể tốn thêm 1–2 luồng CPU biên dịch shader nền.'
                    }</p>
                  </div>
                  ${
                    devModeEnabled
                      ? ''
                      : `<div class="callout-actions"><button type="button" class="btn sm primary" data-action="open-developer-settings"><span>Mở cài đặt Developer Mode</span></button></div>`
                  }
                </div>`
          }
          <div class="card ps5-checks-card">${list}</div>
        </section>
      </div>
      ${renderShaderToolkit()}
      ${renderNative()}
      <div id="vodka-migrate-anchor">${renderVodkaMigration()}</div>
      ${renderSaves()}
    </div>`
}

function selectTab(next: Tab, focus = false): void {
  if (tab !== next) {
    if (tab === 'Marketplace') marketPage.left()
    tab = next
    if (notice && !notice.error) setNotice()
    renderPane()
    const canvas = el('canvas')
    if (canvas) canvas.scrollTop = 0
    if (tab === 'Settings' || tab === 'Play') void refreshSettings()
    // (Both read much from the disk. During play what is known already has to do.)
    if (tab === 'Runtimes' && !runtimeBusy) {
      if (runtimesChecked) whenIdle('runtimes', () => void refreshRuntimes())
      else void refreshRuntimes()
    }
    if (tab === 'Setup') {
      if (setupChecks.length) whenIdle('setup', () => void refreshSetup())
      else void refreshSetup()
    }
    if (tab === 'Mods') {
      modReplace = undefined
      void refreshMods()
    }
    if (tab === 'Marketplace') marketPage.opened()
    if (tab === 'Trophies') trophiesPage.opened()
  }
  if (focus) el('tab-' + next)?.focus()
}

/* ============================================================================
 * Named Actions
 * ============================================================================ */

async function runAction(name: string, triggerBtn?: HTMLButtonElement): Promise<void> {
  switch (name) {
    case 'trophies-more':
      await trophiesPage.action(name)
      break
    case 'dismiss-notice':
      setNotice()
      break
    case 'toggle-more-menu':
      setMoreMenuOpen(!moreMenuOpen)
      break
    case 'scroll-migrate':
      el('vodka-migrate-anchor')?.scrollIntoView({ behavior: 'smooth', block: 'start' })
      break
    case 'mods-add':
      await pickMod()
      break
    case 'viethoa-install':
      await installVietHoa()
      break
    case 'viethoa-toggle':
      await toggleVietHoa()
      break
    case 'viethoa-remove':
      await removeVietHoa()
      break
    case 'viethoa-jump':
      selectTab('Mods')
      break
    case 'menyoo-install':
      await installMenyoo()
      break
    case 'menyoo-toggle':
      await toggleMenyoo()
      break
    case 'menyoo-remove':
      await removeMenyoo()
      break
    case 'menyoo-jump':
      selectTab('Mods')
      break
    case 'mods-replace':
      if (modReplace) await addMod(modReplace, true)
      break
    case 'mods-replace-cancel':
      modReplace = undefined
      renderPane()
      break
    case 'mods-preview-install':
      if (pendingModPreview) await addMod(pendingModPreview.source, false)
      break
    case 'mods-preview-replace':
      if (pendingModPreview) await addMod(pendingModPreview.source, true)
      break
    case 'mods-preview-cancel':
      pendingModPreview = undefined
      renderPane()
      break
    case 'auto-fix-game-conflict': {
      if (autoFixConflictBusy) break
      autoFixConflictBusy = true
      renderPane()
      try {
        const report = await invoke<AutoFixConflictReport>('auto_fix_game_folder_conflict', { config })
        setNotice(report.summary)
        if (!report.relaunchRequired) {
          gameFolderConflict = null
          await Promise.all([refreshMods(), refreshVietHoa(), refreshReady()])
        }
      } catch (error) {
        setNotice(error, true)
      } finally {
        autoFixConflictBusy = false
        renderPane()
      }
      break
    }
    case 'mods-undo-install': {
      const undoId = lastModInstallUndoId
      if (!undoId || modsBusy) break
      modsBusy = true
      try {
        const next = await invoke<ModList>('undo_mod_install', { config, undoId })
        modList = next
        lastModInstallUndoId = undefined
        setNotice('Undid last mod install and restored backups.')
      } catch (error) {
        setNotice(error, true)
      } finally {
        modsBusy = false
        if (tab === 'Mods') renderPane()
      }
      break
    }
    case 'mods-folder':
      await invoke('open_mods_folder', { config })
      break
    case 'mods-open-root':
      await invoke('open_install_folder', { config })
      break
    case 'mods-open-defender':
      await invoke('open_windows_security')
      break
    case 'mods-copy-root': {
      const rootPath = modList?.installRoot || modList?.dir?.replace(/[\\/]mods$/i, '') || ''
      if (rootPath) {
        await navigator.clipboard.writeText(rootPath)
        setNotice(`Copied exclusion folder path: ${rootPath}`)
      }
      break
    }
    case 'mods-repair-core':
      await repairModCore()
      break
    case 'mods-refresh':
      await refreshMods()
      break
    case 'mods-all-off':
      await changeMods('set_mods_off', { off: true })
      break
    case 'mods-all-on':
      await changeMods('set_mods_off', { off: false })
      break
    case 'notice-open-setup':
      selectTab('Setup')
      break
    case 'game-folder-pick':
      await pickPath('gameDir')
      break
    case 'game-folder-near': {
      const near = triggerBtn?.dataset.folder || gameFolderNear
      if (near) await changePath('gameDir', near)
      break
    }
    case 'notice-open-graphics':
      settingsTab = 'graphics'
      selectTab('Settings')
      break
    case 'notice-open-mods':
      selectTab('Mods')
      break
    case 'core-lock-unlock':
      openOptGuardModal({
        settingLabel: 'Core Optimization Lock',
        fromLabel: 'LOCKED · ON',
        toLabel: 'UNLOCKED',
        reason: 'Unlocking disables pre-launch VRAM/worker safety guards and automatic settings.ini healing. On 6–8 GB GPUs or dirty configs, this can trigger DXGI_ERROR_DEVICE_HUNG (0x887A0006) crashes and heavy stutter. Only unlock for debugging or manual tuning.',
        revert: () => {
          config.launch.coreLock = true
          void saveConfig()
          drawSettingsTabContent()
        },
        keep: () => {
          config.launch.coreLock = false
          void saveConfig()
          drawSettingsTabContent()
          setNotice('Core Optimization Lock unlocked (Dev / Pro mode).')
        },
        revertLabel: 'Keep Core Lock ON',
        keepLabel: 'Unlock anyway (Dev / Pro)',
      })
      break
    case 'core-lock-enable':
      config.launch.coreLock = true
      await saveConfig()
      drawSettingsTabContent()
      setNotice('Core Optimization Lock enabled.')
      break
    case 'hero-play':
    case 'topbar-launch':
      if (process?.active) await stopProcess()
      else await launchProcess('play')
      break
    case 'stop-process':
      await stopProcess()
      break
    case 'native-play-now':
      nativeActionSent = 'play'
      updateNativePrepDrawer()
      try {
        await invoke('native_progress_action', { action: 'play' })
      } catch (error) {
        nativeActionSent = null
        updateNativePrepDrawer()
        setNotice(error, true)
      }
      break
    case 'native-cancel':
      nativeActionSent = 'quit'
      updateNativePrepDrawer()
      try {
        await invoke('native_progress_action', { action: 'quit' })
      } catch {
        await stopProcess()
      }
      break
    case 'rail-status':
      if (process?.active || process?.failed) selectTab('Console')
      else selectTab('Play')
      break
    case 'open-palette':
      setDonateOpen(false)
      setPaletteOpen(!paletteOpen)
      break
    case 'close-palette':
      setPaletteOpen(false)
      break
    case 'open-donate':
      setPaletteOpen(false)
      setDonateOpen(true)
      break
    case 'close-donate':
      setDonateOpen(false)
      break
    case 'toggle-vietqr':
      setDonateQrOpen(!donateQrOpen)
      break
    case 'copy-donate-text': {
      const value = triggerBtn?.dataset.copy ?? ''
      if (value) {
        try {
          await navigator.clipboard.writeText(value)
          if (triggerBtn) {
            const labelSpan = triggerBtn.querySelector('span')
            const prev = labelSpan ? labelSpan.textContent : triggerBtn.textContent
            triggerBtn.classList.add('is-copied')
            if (labelSpan) labelSpan.textContent = 'Copied'
            else triggerBtn.textContent = 'Copied'
            window.setTimeout(() => {
              triggerBtn.classList.remove('is-copied')
              if (labelSpan && prev !== null) labelSpan.textContent = prev
              else if (prev !== null) triggerBtn.textContent = prev
            }, 1500)
          }
        } catch {
          setNotice('Could not copy to the clipboard.', true)
        }
      }
      break
    }
    case 'win-min':
      await getCurrentWindow().minimize()
      break
    case 'win-max':
      await getCurrentWindow().toggleMaximize()
      await syncWindowMaxState()
      break
    case 'win-close':
      await getCurrentWindow().close()
      break
    case 'palette-reset': {
      const activePreset = detectActivePreset(config.theme)
      const custom = hasCustomTokenOverrides(config.theme)
      config.theme = custom ? buildThemeForPreset(activePreset) : buildThemeForPreset('ps5pro')
      applyThemeToDocument(config.theme)
      drawPaletteDrawer()
      updatePaletteTrigger()
      await saveConfig()
      break
    }
    case 'palette-copy': {
      const css = formatCssTokensSnippet(config.theme)
      await navigator.clipboard.writeText(css)
      if (triggerBtn) {
        const prev = triggerBtn.innerHTML
        triggerBtn.innerHTML = `${icons.check}<span>Copied</span>`
        window.clearTimeout(copyFeedbackTimer)
        copyFeedbackTimer = window.setTimeout(() => {
          triggerBtn.innerHTML = prev
        }, 1600)
      }
      break
    }
    case 'clear-search': {
      search = ''
      const inp = el<HTMLInputElement>('setting-search')
      if (inp) {
        inp.value = ''
        inp.focus()
      }
      drawSettingsTabContent()
      break
    }
    case 'apply-best-preset':
      applyBestPreset()
      break
    case 'apply-ps5-pro-preset':
      await replaceSettings('apply_ps5_pro_preset')
      // PS5 Pro runs as Series X (its texture pool), as in VODKA and LMB.
      if (config.launch.console !== 'series-x') {
        config.launch.console = 'series-x'
        dropNativeOnSeriesS()
        void saveConfig('Console: Series X').catch(() => undefined)
        refreshSettingsViewPreservingFocus()
      }
      break
    case 'restore-settings-backup':
      await replaceSettings('restore_settings_backup')
      break
    case 'export-settings':
      await exportSettings()
      break
    case 'import-settings':
      await importSettings()
      break
    case 'install-dlss-fg': {
      const stack = dlssFgStackState()
      const toInstall = stack.missingIds.length ? stack.missingIds : ['streamline', 'mfg']
      await installRuntimeIds(toInstall)
      if (isNvidiaGpu()) {
        applyBestPreset()
      }
      break
    }
    case 'reload-settings':
      await refreshSettings(true)
      break
    case 'reload-bindings':
      capturingBind = null
      await refreshBindings(true)
      break
    case 'reset-tab':
      await resetActiveSettingsTab()
      break
    case 'reset-all':
      await resetAllSettings()
      break
    case 'undo-reset':
      await undoReset()
      break
    case 'debug-clear':
      debugTab.clear()
      break
    case 'debug-add':
      if (triggerBtn?.dataset.debugName) debugTab.add(triggerBtn.dataset.debugName)
      break
    case 'refresh-runtimes':
      await refreshRuntimes()
      break
    case 'copy-runtime-dir': {
      const dir = larpRootDir()
      if (!dir) break
      await navigator.clipboard.writeText(dir)
      setNotice('Copied runtime directory path.')
      break
    }
    case 'toggle-autoscroll': {
      autoScroll = !autoScroll
      if (triggerBtn) triggerBtn.setAttribute('aria-pressed', String(autoScroll))
      if (autoScroll) {
        const output = el('log-console')
        if (output) output.scrollTop = output.scrollHeight
        const jump = el('jump-latest')
        if (jump) jump.hidden = true
      }
      break
    }
    case 'jump-latest': {
      autoScroll = true
      const toggleBtn = el('toggle-autoscroll')
      if (toggleBtn) toggleBtn.setAttribute('aria-pressed', 'true')
      const output = el('log-console')
      if (output) output.scrollTop = output.scrollHeight
      const jump = el('jump-latest')
      if (jump) jump.hidden = true
      break
    }
    case 'copy-logs': {
      const visible = filteredLogs()
      if (!visible.length) break
      await navigator.clipboard.writeText(visible.map(formatPlainLog).join(''))
      if (triggerBtn) {
        const prev = triggerBtn.innerHTML
        triggerBtn.innerHTML = `${icons.check}<span>Copied</span>`
        window.setTimeout(() => {
          triggerBtn.innerHTML = prev
        }, 1400)
      }
      break
    }
    case 'clear-logs':
      logLines = []
      updateConsoleFilterCounts()
      appendConsoleLines([], true)
      setNotice()
      break
    case 'start-benchmark':
      if (benchmarkAvailable && !gameRuns() && !updateInstalling) await launchProcess('play', true)
      break
    case 'benchmark-results': await invoke<void>('open_benchmark_results'); break
    case 'open-logs':
      await invoke<void>('open_logs')
      break
    case 'support-bundle': {
      const bundle = await invoke<SupportBundle>('support_bundle')
      let copied = true
      try {
        await navigator.clipboard.writeText(bundle.text)
      } catch {
        copied = false
      }
      const where = bundle.savedTo ? ` Saved to ${bundle.savedTo}.` : ''
      setNotice(
        copied
          ? `Support bundle copied to the clipboard.${where} User names and personal paths are replaced with <USER>; check it before sharing.`
          : `Could not copy to the clipboard.${where}`,
        !copied && !bundle.savedTo,
        [{ label: 'Open Logs Folder', action: 'open-logs' }],
      )
      break
    }
    case 'open-link':
      await invoke<void>('open_link', { name: triggerBtn?.dataset.link ?? '' })
      break
    case 'native-ask':
    case 'native-keep':
      nativeAsked = name === 'native-ask'
      renderPane()
      break
    case 'native-clean': {
      nativeAsked = false
      setupBusy = 'native-files'
      renderPane()
      try {
        const freed = await invoke<number>('clean_native', { config })
        nativeResult = `Freed ${formatBytes(freed)}.`
      } catch (error) {
        nativeResult = String(error)
      } finally {
        setupBusy = null
      }
      await refreshSetup()
      break
    }
    case 'shader-fix':
    case 'shader-rebuild':
    case 'shader-overwrite-zip':
    case 'shader-overwrite-dir': {
      setMoreMenuOpen(false)
      let source: string | null = null
      let mode: 'fix' | 'rebuild' | 'overwrite' =
        name === 'shader-fix' ? 'fix' : name === 'shader-rebuild' ? 'rebuild' : 'overwrite'
      if (mode === 'overwrite') {
        const picked = await open(
          name === 'shader-overwrite-dir'
            ? { title: 'Select shader folder (shader-replace / native / cache)', directory: true, multiple: false }
            : {
                title: 'Select shader archive or file (.zip, render.pack, render.pipelines, .dxil)',
                multiple: false,
                filters: [{ name: 'Shader files', extensions: ['zip', 'pack', 'pipelines', 'dxil', 'views', 'cbvs', 'srvs'] }],
              },
        )
        if (typeof picked !== 'string' || !picked) break
        source = picked
      }
      setupBusy = name
      if (tab === 'Setup') renderPane()
      try {
        const report = await invoke<{ action: string; summary: string; shouldCompile: boolean }>('shader_tool', {
          config,
          action: mode,
          source,
        })
        shaderToolResult = report.summary
        setNotice(report.summary)
        await refreshSetup()
        if (report.shouldCompile && config.paths.larpExe) {
          await launchProcess(config.launch.engine === 'native' ? 'play' : 'shaders')
        }
      } catch (error) {
        shaderToolResult = String(error)
        setNotice(error, true)
      } finally {
        setupBusy = null
        if (tab === 'Setup') renderPane()
        updateChrome()
      }
      break
    }
    case 'disable-neural-rendering': {
      saveTitleSetting('neural_rendering', 'off', 'DLSS 5 Neural Rendering')
      setNotice('Turned off DLSS 5 Neural Rendering to prevent 6–12 GB VRAM overflow and 0x887A0006 crashes.')
      updateQuickGraphics()
      break
    }
    case 'apply-safe-vram-preset': {
      const vramGb = hardware?.vramBytes != null ? hardware.vramBytes / 1024 ** 3 : 8
      await applyHardwareProfile(vramGb < 7 ? 'low' : 'medium')
      break
    }
    case 'unlock-dlss5': {
      try {
        await invoke<boolean>('clear_nr_session_lock')
        nrLockActive = false
        syncNrLockCallout()
        setNotice('DLSS 5 session lock cleared. DLSS 5 will run on the next launch.')
      } catch (error) {
        setNotice(error, true)
      }
      break
    }
    case 'optiscaler-backup-install': {
      if (optiStatusBusy) break
      optiStatusBusy = true
      refreshSettingsViewPreservingFocus()
      try {
        optiStatus = await invoke<OptiScalerStatus>('optiscaler_backup_and_install')
        setNotice('Đã sao lưu dxgi.dll cũ sang dxgi.dll.rs-backup và kích hoạt OptiScaler XeFG.')
        updateFactsBar()
        void refreshSettingsWarnings()
      } catch (error) {
        setNotice(error, true)
      } finally {
        optiStatusBusy = false
        refreshSettingsViewPreservingFocus()
      }
      break
    }
    case 'optiscaler-restore-backup': {
      if (optiStatusBusy) break
      optiStatusBusy = true
      refreshSettingsViewPreservingFocus()
      try {
        optiStatus = await invoke<OptiScalerStatus>('optiscaler_restore_backup')
        setNotice('Đã khôi phục dxgi.dll gốc từ bản sao lưu.')
        updateFactsBar()
        void refreshSettingsWarnings()
      } catch (error) {
        setNotice(error, true)
      } finally {
        optiStatusBusy = false
        refreshSettingsViewPreservingFocus()
      }
      break
    }
    case 'optimize-heavy-rt': {
      if (heavyRtOptimizing) break
      heavyRtOptimizing = true
      updateQuickGraphics()
      try {
        const res = await invoke<OptimizeHeavyRtReply>('optimize_heavy_rt_settings', { config })
        values = res.values
        config = res.config
        if (res.changes.length > 0) {
          hasSettingsBackup = true
          setNotice(`Đã tối ưu ${res.changes.length} mục RT/Upscale nặng: ${res.changes.join(', ')}`)
        } else {
          setNotice('Không còn mục RT/Upscale nặng nào cần hạ thêm.')
        }
        refreshSettingsViewPreservingFocus()
        void refreshEstimatedVram()
        void refreshSettingsWarnings()
      } catch (error) {
        setNotice(error, true)
      } finally {
        heavyRtOptimizing = false
        updateQuickGraphics()
      }
      break
    }
    case 'open-developer-settings': {
      try {
        await invoke('open_developer_settings')
      } catch (error) {
        setNotice(error, true)
      }
      break
    }
    case 'open-host-0':
    case 'open-host-1':
    case 'open-host-2':
      await invoke('open_mods_folder', { config, category: ['plugins', 'scripts', 'profiles'][Number(name.slice(-1))] })
      break
    case 'disable-conflicting-mods': {
      if (modsBusy) break
      modsBusy = true
      const request = ++modsRequest
      if (tab === 'Play' || tab === 'Mods') renderPane()
      try {
        const report = await invoke<ProxyActionReport>('disable_proxy_files', { config })
        if (request === modsRequest) {
          modList = report.list
          modsError = undefined
        }
        if (report.moved.length) {
          lastProxyUndoId = report.undoId
          setNotice(`Disabled proxy DLL(s): ${report.moved.join(', ')}. Use Undo to restore.`)
        } else {
          setNotice('No proxy DLL files found on disk.')
        }
      } catch (error) {
        setNotice(error, true)
        await refreshMods()
      } finally {
        modsBusy = false
        if (tab === 'Play' || tab === 'Mods') renderPane()
      }
      break
    }
    case 'restore-proxy-files': {
      const undoId = lastProxyUndoId
      if (!undoId || modsBusy) break
      modsBusy = true
      if (tab === 'Play' || tab === 'Mods') renderPane()
      try {
        const report = await invoke<ProxyActionReport>('restore_proxy_files', { config, undoId })
        modList = report.list
        lastProxyUndoId = undefined
        setNotice(`Restored proxy DLL(s): ${report.moved.join(', ')}`)
      } catch (error) {
        setNotice(error, true)
        await refreshMods()
      } finally {
        modsBusy = false
        if (tab === 'Play' || tab === 'Mods') renderPane()
      }
      break
    }
    case 'switch-to-native': {
      setLaunchOptionValue('engine', 'native')
      if (tab === 'Play') renderPane()
      setNotice('Switched to Native PC Engine. First launch will prepare shaders once.')
      break
    }
    case 'dismiss-native-hint': {
      nativeHintDismissed = true
      try {
        localStorage.setItem('rsstudio.nativeHintDismissed', '1')
      } catch {
        // Ignore unavailable localStorage.
      }
      if (tab === 'Play') renderPane()
      break
    }
    case 'setup-recheck':
      nativeAsked = false
      nativeResult = ''
      setupResults = {}
      await refreshSetup()
      break
    case 'setup-fix': {
      const id = triggerBtn?.dataset.fix ?? ''
      if (id) {
        await applySetupFix(id)
        await refreshSetup()
      }
      break
    }
    case 'setup-apply-all':
      await applyAllSetupFixes()
      break
    case 'saves-browse': {
      const chosen = await open({ title: 'Select your LarpCity folder', directory: true, multiple: false })
      if (typeof chosen === 'string') {
        savesExtra = chosen
        await refreshSetup()
        if (!(saveSources ?? []).length) setNotice('No saves found in that folder (looked for data\\7952987A\\saves).', true)
      }
      break
    }
    case 'saves-import': {
      const source = triggerBtn?.dataset.source ?? ''
      if (source && config.paths.dataDir) {
        setupBusy = 'saves'
        renderPane()
        try {
          setupResults['saves:' + source] = await invoke<string>('import_saves', { source, dataDir: config.paths.dataDir })
        } catch (error) {
          setupResults['saves:' + source] = String(error)
        } finally {
          setupBusy = null
          renderPane()
        }
      }
      break
    }
    case 'open-migrate-modal':
      vodkaCustomDir = null
      vodkaOptionsInit = false
      vodkaReport = null
      vodkaError = null
      migrateModalOpen = true
      drawMigrateModal()
      void refreshVodkaPreview().then(() => syncMigrateViews())
      break
    case 'close-migrate-modal':
      if (!vodkaImporting) {
        migrateModalOpen = false
        drawMigrateModal()
      }
      break
    case 'open-color-studio':
      settingsTab = 'color'
      selectTab('Settings')
      break
    case 'open-vodka-migrate':
      migrateSource = 'vodka'
      vodkaCustomDir = null
      vodkaOptionsInit = false
      vodkaReport = null
      vodkaError = null
      migrateModalOpen = true
      drawMigrateModal()
      void refreshVodkaPreview().then(() => syncMigrateViews())
      break
    case 'open-lmb-migrate':
      migrateSource = 'lmb'
      vodkaCustomDir = null
      vodkaOptionsInit = false
      vodkaReport = null
      vodkaError = null
      migrateModalOpen = true
      drawMigrateModal()
      void refreshVodkaPreview().then(() => syncMigrateViews())
      break
      break
    case 'migrate-src-vodka':
      migrateSource = 'vodka'
      vodkaCustomDir = null
      vodkaOptionsInit = false
      vodkaReport = null
      vodkaError = null
      syncMigrateViews()
      void refreshVodkaPreview().then(() => syncMigrateViews())
      break
    case 'migrate-src-lmb':
      migrateSource = 'lmb'
      vodkaCustomDir = null
      vodkaOptionsInit = false
      vodkaReport = null
      vodkaError = null
      syncMigrateViews()
      void refreshVodkaPreview().then(() => syncMigrateViews())
      break
    case 'open-discord-settings':
      settingsTab = 'advanced'
      selectTab('Settings')
      break
    case 'open-discord-regions':
      try {
        await invoke('open_discord_regions')
      } catch (err) {
        setNotice(String(err), true)
      }
      break
    case 'vodka-rescan':
      vodkaError = null
      vodkaReport = null
      await refreshVodkaPreview()
      syncMigrateViews()
      break
    case 'vodka-browse': {
      const meta = migrateMeta(migrateSource)
      const chosen = await open({
        title: `Select your ${meta.name} profile folder`,
        directory: true,
        multiple: false,
      })
      if (typeof chosen === 'string') {
        vodkaCustomDir = chosen
        vodkaError = null
        vodkaReport = null
        await refreshVodkaPreview()
        syncMigrateViews()
      }
      break
    }
    case 'vodka-import': {
      if (!vodkaPreview?.found || vodkaImporting) break
      vodkaImporting = true
      vodkaError = null
      vodkaReport = null
      syncMigrateViews()
      try {
        const meta = migrateMeta(migrateSource)
        const report = await invoke<VodkaImportReport>(meta.importCmd, {
          config,
          sourceDir: vodkaPreview.sourceDir,
          options: vodkaOptions,
        })
        config = report.config
        vodkaReport = report
        await Promise.all([refreshSettings(), refreshBindings(), refreshReady(), refreshMods(), refreshVietHoa()])
        updateChrome()
        setNotice(
          `Imported from ${meta.name} (${report.filesCopied} file${report.filesCopied === 1 ? '' : 's'}). Backup saved in ${report.backupPath}.`,
        )
      } catch (error) {
        vodkaError = String(error)
        setNotice(error, true)
      } finally {
        vodkaImporting = false
        syncMigrateViews()
      }
      break
    }
    case 'toggle-sidebar': {
      const frame = el('app-frame')
      if (!frame) break
      const next = frame.dataset.sidebarCollapsed !== 'true'
      frame.dataset.sidebarCollapsed = String(next)
      const btn = el('collapse-btn')
      btn?.setAttribute('aria-expanded', String(!next))
      try {
        window.localStorage.setItem('rs-sidebar-collapsed', next ? '1' : '0')
      } catch {
        // ignore storage errors
      }
      break
    }
    case 'replay-intro': {
      const frame = el('app-frame')
      if (!frame || gameRuns()) break
      const { replaySignatureSplash } = (await import('./splash')) as any
      replaySignatureSplash?.(frame, rsLogoUrl, heroBannerUrl)
      break
    }
    case 'check-update':
      await checkForUpdates(true)
      break
    case 'install-update':
      await installUpdate()
      break
    case 'dismiss-update':
      updateDismissed = true
      updateModalOpen = false
      drawUpdateUi()
      break
    case 'dismiss-update-modal':
      updateModalOpen = false
      drawUpdateUi()
      break
    case 'open-log-report':
      openLogReportModal({
        failed: Boolean(process?.failed),
        cancelled: false,
        message: process?.message || 'Manual diagnostic log submission',
        durationSecs: 0,
      })
      break
    case 'submit-dev-logs':
      await submitDevLogs()
      break
    case 'dismiss-log-report':
      if (!logReportSending) {
        logReportModalOpen = false
        drawLogReportModal()
      }
      break
    case 'opt-guard-resolve': {
      const active = optGuardWarning
      optGuardWarning = null
      drawOptGuardModal()
      if (active?.resolve) {
        withOptGuardSilent(() => active.resolve!())
        setNotice('Đã áp dụng cài đặt mới và tắt mục xung đột.')
      }
      break
    }
    case 'opt-guard-revert': {
      const active = optGuardWarning
      optGuardWarning = null
      drawOptGuardModal()
      if (active) {
        withOptGuardSilent(() => active.revert())
        setNotice('Đã hoàn tác về cài đặt tối ưu.')
      }
      break
    }
    case 'opt-guard-keep': {
      const active = optGuardWarning
      optGuardWarning = null
      drawOptGuardModal()
      active?.keep?.()
      break
    }
    case 'oneclick-optimize-install':
      await runOneClickOptimizeAndInstall()
      break
    case 'open-language-picker': {
      const sel = el<HTMLSelectElement>('rs-top-lang-select')
      if (sel) {
        sel.focus()
        try {
          ;(sel as HTMLSelectElement & { showPicker?: () => void }).showPicker?.()
        } catch {
          // Focus fallback when picker API is unavailable
        }
      }
      break
    }
  }
}

/* ============================================================================
 * Auto-Updater (GitHub Releases, git.gtahub.st mirror)
 * ============================================================================ */

function drawUpdateUi(): void {
  const version = shortVer(boot?.appVersion || packageVersion)
  const railBtn = el<HTMLButtonElement>('rail-update-btn')
  if (railBtn) {
    railBtn.disabled = updateChecking || updateInstalling
    railBtn.classList.toggle('has-update', Boolean(updateInfo?.updateAvailable))
    const brandHead = `<img src="${rsMarkUrl}" alt="RS" draggable="false" /><strong data-no-i18n>R&amp;S STUDIO</strong>`
    if (updateInstalling) {
      railBtn.innerHTML = `${brandHead}<span class="dot live"></span><span class="rail-update-label">Updating…</span>`
    } else if (updateChecking) {
      railBtn.innerHTML = `${brandHead}<span class="rail-update-ver" data-no-i18n>v${esc(version)}</span><span class="rail-update-label">…</span>`
    } else if (updateInfo?.updateAvailable) {
      const isHotfix = Boolean(updateInfo.isHotfix)
      railBtn.innerHTML = `${brandHead}<span class="dot live"></span><span class="rail-update-label">${isHotfix ? 'Hotfix' : `v${esc(updateInfo.latestVersion)}`}</span>`
      railBtn.title = isHotfix
        ? `R&S Studio v${updateInfo.latestVersion} Hotfix is available — click to install`
        : `R&S Studio v${updateInfo.latestVersion} is available — click to install`
    } else {
      railBtn.innerHTML = `${brandHead}<span class="rail-update-ver" data-no-i18n>v${esc(version)}</span>`
      railBtn.title = `R&S Studio by rinphetamin v${version}`
    }
  }

  const banner = el('update-banner')
  const showBanner = !updateModalOpen && (updateInstalling || (Boolean(updateInfo?.updateAvailable) && !updateDismissed))
  if (banner) {
    banner.hidden = !showBanner
    if (showBanner) {
      if (updateInstalling) {
        const p = updateProgress
        const msg = p?.message || 'Preparing update…'
        const hasTotal = p?.total != null && p.total > 0
        const pct = hasTotal ? Math.min(100, Math.round((p!.bytes / p!.total!) * 100)) : null
        const detail =
          p?.stage === 'downloading' && hasTotal
            ? `${formatBytes(p.bytes)} / ${formatBytes(p.total!)} (${pct}%)`
            : p?.stage === 'downloading' && p.bytes > 0
              ? formatBytes(p.bytes)
              : ''
        banner.innerHTML = `
          <div class="update-banner-head">
            <div class="update-banner-copy">
              <strong>${esc(msg)}</strong>
              ${detail ? `<small>${esc(detail)}</small>` : ''}
            </div>
          </div>
          <div class="update-banner-track${pct == null ? ' indeterminate' : ''}">
            <div class="update-banner-fill" style="width:${pct ?? 35}%"></div>
          </div>`
      } else if (updateInfo?.updateAvailable) {
        const isHotfix = Boolean(updateInfo.isHotfix)
        const sizeText = updateInfo.assetSize ? ` · ${formatBytes(updateInfo.assetSize)}` : ''
        const shortBuild = isHotfix && updateInfo.latestBuildId ? ` · Build ${esc(updateInfo.latestBuildId.slice(0, 12))}` : ''
        const busy = isBusyProcess() || runtimeBusy
        const headline = isHotfix
          ? `R&amp;S Studio v${esc(updateInfo.latestVersion)} Hotfix is available`
          : `R&amp;S Studio v${esc(updateInfo.latestVersion)} is available`
        banner.innerHTML = `
          <div class="update-banner-head">
            <div class="update-banner-copy">
              <strong>${headline}</strong>
              <small>Installed v${esc(updateInfo.currentVersion)}${shortBuild}${esc(sizeText)} · Verified with SHA-256 from ${esc(updateInfo.source ?? 'GitHub')}</small>
            </div>
            <div class="update-banner-actions">
              <button type="button" class="btn sm ghost" data-action="dismiss-update">Later</button>
              <button type="button" class="btn sm primary" data-action="install-update"${busy ? ' disabled' : ''}>
                <span>Update &amp; Restart</span>
              </button>
            </div>
          </div>`
      }
    }
  }

  // Big centered Update Popup Modal (huge Update Now button + small subtle Later underneath)
  const modal = el('update-modal')
  const backdrop = el('update-modal-backdrop')
  if (!modal || !backdrop) return
  const showModal = (updateInstalling || Boolean(updateInfo?.updateAvailable)) && updateModalOpen
  modal.classList.toggle('is-open', showModal)
  backdrop.classList.toggle('is-open', showModal)
  modal.setAttribute('aria-hidden', String(!showModal))
  if (!showModal) return

  const sizeText = updateInfo?.assetSize ? ` · ${formatBytes(updateInfo.assetSize)}` : ''
  const busy = isBusyProcess() || runtimeBusy
  if (updateInstalling) {
    const p = updateProgress
    const msg = p?.message || 'Preparing update…'
    const hasTotal = p?.total != null && p.total > 0
    const pct = hasTotal ? Math.min(100, Math.round((p!.bytes / p!.total!) * 100)) : null
    const detail =
      p?.stage === 'downloading' && hasTotal
        ? `${formatBytes(p.bytes)} / ${formatBytes(p.total!)} (${pct}%)`
        : p?.stage === 'downloading' && p.bytes > 0
          ? formatBytes(p.bytes)
          : ''
    modal.innerHTML = `
      <div class="rs-update-logo-ring"><img src="${rsMarkUrl}" alt="R&amp;S Studio" draggable="false" /></div>
      <div class="rs-update-kicker"><span class="dot live"></span><span>Updating…</span></div>
      <h2 class="rs-update-title" id="update-modal-title" data-no-i18n>R&amp;S Studio v${esc(updateInfo?.latestVersion ?? '')}</h2>
      <div class="rs-update-progress-wrap">
        <div class="rs-update-progress-meta">
          <span>${esc(msg)}</span>
          ${detail ? `<small data-no-i18n>${esc(detail)}</small>` : ''}
        </div>
        <div class="rs-stage-track${pct == null ? ' indeterminate' : ''}">
          <div class="rs-stage-fill" style="width:${pct ?? 38}%"></div>
        </div>
      </div>`
  } else if (updateInfo?.updateAvailable) {
    const isHotfix = Boolean(updateInfo.isHotfix)
    const shortBuild = isHotfix && updateInfo.latestBuildId ? ` · Build ${esc(updateInfo.latestBuildId.slice(0, 12))}` : ''
    modal.innerHTML = `
      <div class="rs-update-logo-ring"><img src="${rsMarkUrl}" alt="R&amp;S Studio" draggable="false" /></div>
      <div class="rs-update-kicker"><span class="dot live"></span><span>${isHotfix ? 'Hotfix Available' : 'New Update Available'}</span></div>
      <h2 class="rs-update-title" id="update-modal-title" data-no-i18n>R&amp;S Studio v${esc(updateInfo.latestVersion)}${isHotfix ? ' · Hotfix' : ''}</h2>
      <p class="rs-update-sub">Installed v${esc(updateInfo.currentVersion)}${shortBuild}${esc(sizeText)} · Verified with SHA-256 from ${esc(updateInfo.source ?? 'GitHub')}</p>
      <div class="rs-update-actions">
        <button type="button" class="rs-update-primary-btn" data-action="install-update"${busy ? ' disabled' : ''}>
          ${icons.download}<span>Update Now</span>
        </button>
        <button type="button" class="rs-update-later-btn" data-action="dismiss-update-modal">Later</button>
      </div>`
  }
}

const uploadIconSvg =
  '<svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="17 8 12 3 7 8"/><line x1="12" y1="3" x2="12" y2="15"/></svg>'

const shieldCheckSvg =
  '<svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/><path d="m9 12 2 2 4-4"/></svg>'

const warnTriangleSvg =
  '<svg viewBox="0 0 24 24" width="26" height="26" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M10.29 3.86 1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0z"/><line x1="12" y1="9" x2="12" y2="13"/><line x1="12" y1="17" x2="12.01" y2="17"/></svg>'

function withOptGuardSilent(fn: () => void): void {
  const prev = optGuardSilent
  optGuardSilent = true
  try {
    fn()
  } finally {
    optGuardSilent = prev
  }
}

function gpuVramGb(): number {
  return hardware?.vramBytes != null ? hardware.vramBytes / 1024 ** 3 : 0
}

function formatLaunchDisplayVal(key: keyof LaunchOptions, value: unknown): string {
  const field = findLaunchField(key)
  if (field?.words) return value === field.words[1] ? 'On' : 'Off'
  if (typeof value === 'boolean') return value ? 'On' : 'Off'
  if (value == null || value === '') return 'Auto'
  const choice = field?.choices?.find(([v]) => v === String(value))?.[1]
  return choice ?? formatChoiceLabel(String(value))
}

function formatTitleDisplayVal(value: string): string {
  return value === 'default' ? 'Auto' : formatChoiceLabel(value)
}

function parseResWH(res: string): [number, number] | null {
  const m = /^(\d+)x(\d+)$/i.exec(res.trim())
  if (!m) return null
  const w = Number(m[1])
  const h = Number(m[2])
  return w > 0 && h > 0 ? [w, h] : null
}

function isHighResPair(w: number, h: number): boolean {
  return w >= 3440 || w * h >= 3440 * 1440
}

function isHighResActive(): boolean {
  const res = config.launch.resolution
  const parsed = res && res !== 'default' ? parseResWH(res) : null
  if (parsed) return isHighResPair(parsed[0], parsed[1])
  const dw = hardware?.displayWidth ?? 0
  const dh = hardware?.displayHeight ?? 0
  return dw > 0 && dh > 0 ? isHighResPair(dw, dh) : false
}

function evaluateLaunchDowngrade(
  key: keyof LaunchOptions,
  prevValue: unknown,
  nextValue: unknown,
  label: string,
): OptGuardWarning | null {
  const make = (reason: string, revertValue: string | boolean | number | null): OptGuardWarning => ({
    settingLabel: label,
    fromLabel: formatLaunchDisplayVal(key, prevValue),
    toLabel: formatLaunchDisplayVal(key, nextValue),
    reason,
    revert: () => setLaunchOptionValue(key, revertValue),
  })
  const vram = gpuVramGb()

  if (key === 'optiscalerXefg' && nextValue === true && prevValue !== true) {
    const conflicts: string[] = []
    if (config.launch.xemfgStandalone) conflicts.push('XeMFG (Độc lập)')
    if (config.launch.useMfgUnlocker) conflicts.push('MFG-Unlocker tích hợp')
    if (conflicts.length > 0) {
      return {
        settingLabel: label,
        fromLabel: formatLaunchDisplayVal(key, prevValue),
        toLabel: formatLaunchDisplayVal(key, nextValue),
        kicker: 'Xung đột trình tạo khung hình · Cần xử lý',
        title: `OptiScaler + dlssg-to-xefg xung đột với ${conflicts.join(' & ')}`,
        reason: `Không nên bật đồng thời OptiScaler + dlssg-to-xefg với ${conflicts.join(' / ')} vì cả hai đều chiếm đường dẫn Frame Generation và dễ gây crash hoặc mất khung hình.`,
        resolveLabel: `Giữ OptiScaler và tắt ${conflicts.join(' & ')}`,
        revertLabel: 'Hủy, giữ nguyên cài đặt cũ',
        keepLabel: 'Chấp nhận rủi ro, vẫn bật cả hai',
        resolve: () => {
          if (config.launch.xemfgStandalone) setLaunchOptionValue('xemfgStandalone', false)
          if (config.launch.useMfgUnlocker) setLaunchOptionValue('useMfgUnlocker', false)
        },
        revert: () => setLaunchOptionValue(key, false),
      }
    }
  }
  if (
    (key === 'xemfgStandalone' || key === 'useMfgUnlocker') &&
    nextValue === true &&
    prevValue !== true &&
    config.launch.optiscalerXefg
  ) {
    return {
      settingLabel: label,
      fromLabel: formatLaunchDisplayVal(key, prevValue),
      toLabel: formatLaunchDisplayVal(key, nextValue),
      kicker: 'Xung đột trình tạo khung hình · Cần xử lý',
      title: `${label} xung đột với OptiScaler + dlssg-to-xefg`,
      reason: 'Cả hai đều thay thế cơ chế Frame Generation. Bật cùng lúc có thể khiến game văng, treo hoặc không kích hoạt đúng hệ số nhân.',
      resolveLabel: `Giữ ${label} và tắt OptiScaler + dlssg-to-xefg`,
      revertLabel: 'Hủy, giữ OptiScaler + dlssg-to-xefg',
      keepLabel: 'Chấp nhận rủi ro, vẫn bật cả hai',
      resolve: () => setLaunchOptionValue('optiscalerXefg', false),
      revert: () => setLaunchOptionValue(key, false),
    }
  }
  if (
    key === 'optiscalerXefgMultiplier' &&
    ((config.launch.optiscalerXefg && Number(nextValue) >= 3) || Number(nextValue) >= 4) &&
    Number(nextValue) > Number(prevValue ?? 2)
  ) {
    return make(
      `Hệ số nhân Frame Gen ${nextValue}× chèn thêm ${Number(nextValue) - 1} khung hình ảo giữa mỗi khung thật. Nếu cấu hình máy không đáp ứng tốt (FPS gốc thấp dưới 45), hình ảnh sẽ dễ bị bóng mờ (ghosting), nhòe vật thể khi di chuyển và tăng độ trễ thao tác. Khuyên dùng 2× hoặc 3× nếu thấy nhòe.`,
      Math.max(2, Number(prevValue ?? 2)),
    )
  }

  if (key === 'rtFarObjects' && nextValue === true && prevValue !== true && vram > 0 && vram <= 12.5) {
    return make(
      'Vật thể động trong phản chiếu RT xa (rtFarObjects) làm tăng mạnh chi phí BVH/CPU mỗi khung hình trên GPU ≤12 GB. Khuyên giữ Tắt để tránh tụt FPS gốc.',
      false,
    )
  }
  if (key === 'engine' && nextValue === 'classic' && prevValue !== 'classic') {
    return make(
      'Switching away from Native PC falls back to the Classic engine, which hits severe CPU render-thread bottlenecks (~25–35 real FPS), heavier mod stuttering, and loses native shader pre-hydration.',
      'native',
    )
  }
  if (key === 'keepModJobHooks' && nextValue === false && prevValue === true) {
    return make(
      'Turning off CPU Optimizations with Mods disables multi-threaded game job hooks whenever third-party mods are enabled, reducing FPS and increasing CPU bottlenecks. Only turn this off if a specific mod crashes.',
      true,
    )
  }
  if (key === 'lightingSplit' && nextValue === 'off' && prevValue !== 'off') {
    return make(
      'Turning off Lighting Split pushes heavy lighting work onto fewer CPU threads on Native PC, causing frame-time spikes and lower FPS in dense areas.',
      'on',
    )
  }
  if (key === 'asyncBvhBuilds' && nextValue === 'off' && prevValue !== 'off') {
    return make(
      'Turning off Async BVH Builds forces ray-tracing acceleration updates onto the main graphics queue instead of running asynchronously, hurting smoothness and GPU utilization.',
      'on',
    )
  }
  if (key === 'rcasTiled' && nextValue === false && prevValue === true) {
    return make(
      'Turning off Tile-Aware RCAS Sharpening increases GPU memory bandwidth usage while producing identical image sharpness.',
      true,
    )
  }
  if (key === 'anisoAll' && nextValue === false && prevValue === true) {
    return make(
      'Turning off 16× Anisotropic Filtering makes angled roads, terrain, and signs noticeably blurrier with virtually zero FPS benefit.',
      true,
    )
  }
  if (key === 'sunLeafShadows' && nextValue === false && prevValue === true) {
    return make(
      'Turning off Alpha-Tested Sun Leaf Shadows reduces foliage shadow sharpness when Raw Shadows are active.',
      true,
    )
  }
  if (key === 'rawShadows' && nextValue === 'off' && prevValue !== 'off' && isNvidiaGpu() && vram >= 11) {
    return make(
      'Turning off Raw Shadows disables sharp direct ray-traced sun shadow reconstruction on your RTX GPU.',
      prevValue === 'both' ? 'both' : 'sun',
    )
  }
  if (key === 'prepareMode' && nextValue === 'fast' && prevValue !== 'fast') {
    return make(
      'Setting Shader Preparation to Fast skips pre-compiling pipelines before launch, causing heavy stuttering and freezes when entering new areas.',
      'full',
    )
  }
  if (key === 'lazyPipelines' && nextValue === true && prevValue === false) {
    return make(
      'Enabling Lazy Pipeline Compilation compiles shaders on a single thread during gameplay, causing 2–8 second freezes while driving or turning the camera.',
      false,
    )
  }
  if (key === 'allowTearing' && nextValue === false && prevValue === true) {
    return make(
      'Turning off Allow Tearing adds input latency and disables smooth G-SYNC / FreeSync VRR pacing. Only turn this off if you see horizontal tearing on a non-VRR display.',
      true,
    )
  }
  if (key === 'vsync' && nextValue === true && prevValue === false) {
    return make(
      'Enabling VSync adds input latency and can sharply drop FPS to half your refresh rate whenever frame times dip.',
      false,
    )
  }
  if (
    key === 'cpuProfile' &&
    (nextValue === 'safe' || nextValue === 'custom') &&
    prevValue !== 'safe' &&
    prevValue !== 'custom'
  ) {
    return make(
      'Changing CPU Profile away from Auto disables automatic P/E-core and X3D worker tuning for your CPU, which can worsen frame pacing and bottlenecks.',
      'auto',
    )
  }
  if (key === 'asyncCompute' && nextValue === false && prevValue === true) {
    return make(
      'Turning off Async Compute Queue prevents the GPU from overlapping compute passes with graphics work, reducing GPU efficiency.',
      true,
    )
  }
  if (key === 'weatherFix' && nextValue === false && prevValue === true) {
    return make(
      'Turning off Dynamic Weather Fix can cause stuck weather states and broken time-of-day progression in this build.',
      true,
    )
  }
  if (key === 'dlssInt8' && nextValue !== 'off' && hardware?.gpu && !nvidiaSupportsSm86Int8(hardware.gpu)) {
    return make(
      'DLSS INT8 (dlssg_sm86.dll) is strictly for RTX 30 (Ampere) GPUs. RTX 40/50 run native FP8/FP16 DLSS faster, and RTX 20 (Turing) lacks SM86 INT8 support.',
      'off',
    )
  }
  if (key === 'useMfgUnlocker') {
    const needsMfg = isNvidiaGpu() && nvidiaNeedsMfgUnlocker()
    const dlssFg = isNvidiaGpu() && nvidiaSupportsDlssFg()
    if (nextValue === false && prevValue === true && needsMfg) {
      return make(
        'Turning off MFG-Unlocker disables 3×/4× Multi Frame Generation on your GeForce RTX 40 (Ada) GPU.',
        true,
      )
    }
    if (nextValue === true && prevValue === false && hardware && !needsMfg) {
      return make(
        dlssFg
          ? 'RTX 50 (Blackwell) already supports native 4× Multi Frame Generation directly in the NVIDIA driver. Loading MFGUnlocker.dll is unnecessary and can cause Streamline mutex warnings.'
          : 'Enabling MFG-Unlocker on RTX 20/30 or non-DLSS-FG GPUs lacks hardware Optical Flow, inflating latency, adding +1.3 GiB VRAM overhead, and halving FPS. Use XeSS 2× Frame Gen instead.',
        false,
      )
    }
  }
  if (key === 'resolution' && vram > 0 && vram < 7 && typeof nextValue === 'string') {
    const nextWH = parseResWH(nextValue)
    if (nextWH && (nextWH[0] > 1920 || nextWH[0] * nextWH[1] > 1920 * 1200)) {
      const safeRevert =
        vram < 5
          ? '1280x720'
          : resolutionAspect(nextValue) === '16:10'
            ? '1920x1200'
            : '1920x1080'
      return make(
        'Resolutions above 1920×1200 exceed 4–6 GB VRAM budgets and cause checkerboard road textures or DXGI_ERROR_DEVICE_HUNG (0x887A0006). Lower to 1920×1200 / 1920×1080 (or 1280×720 on 4 GB).',
        safeRevert,
      )
    }
  }
  if (key === 'resolution' && vram > 0 && vram < 9.5 && typeof nextValue === 'string') {
    const nextWH = parseResWH(nextValue)
    if (nextWH && isHighResPair(nextWH[0], nextWH[1])) {
      const prevWH = typeof prevValue === 'string' && prevValue !== 'default' ? parseResWH(prevValue) : null
      const safeRevert =
        prevWH && !isHighResPair(prevWH[0], prevWH[1])
          ? (prevValue as string)
          : resolutionAspect(nextValue) === '21:9'
            ? '2560x1080'
            : '1920x1080'
      return make(
        '3440×1440 / 4K exceeds 8 GB VRAM budgets in this title, pushing textures out to System RAM (PCIe spill) and dropping FPS to ~10 FPS after a few minutes. 2560×1080 (21:9) or 1920×1080 stays inside VRAM smoothly.',
        safeRevert,
      )
    }
  }
  if (key === 'console' && nextValue === 'series-s' && prevValue === 'series-x' && vram >= 11) {
    return make(
      'Switching to Series S on a 12 GB+ VRAM GPU shrinks the texture pool from 6,236 MiB to 3,977 MiB, making vehicles and character faces look blurry without improving CPU bottlenecks.',
      'series-x',
    )
  }
  return null
}

function evaluateTitleDowngrade(
  key: string,
  prevValue: string,
  nextValue: string,
  label: string,
): OptGuardWarning | null {
  const make = (reason: string, revertValue: string): OptGuardWarning => ({
    settingLabel: label,
    fromLabel: formatTitleDisplayVal(prevValue),
    toLabel: formatTitleDisplayVal(nextValue),
    reason,
    revert: () => {
      saveTitleSetting(key, revertValue, label)
      refreshSettingsViewPreservingFocus()
    },
  })
  const vram = gpuVramGb()
  const ramGb = hardware?.ramBytes ? hardware.ramBytes / 1024 ** 3 : 0
  const activeRes =
    config.launch.resolution && config.launch.resolution !== 'default'
      ? config.launch.resolution
      : hardware?.displayWidth && hardware?.displayHeight
        ? `${hardware.displayWidth}x${hardware.displayHeight}`
        : ''
  const activeWH = activeRes ? parseResWH(activeRes) : null
  const isNon16by9 = activeWH ? Math.abs(activeWH[0] / activeWH[1] - 16 / 9) > 0.04 : false

  // 3-choice conflict: Path Tracing <-> Standalone RTAO
  if (key === 'path_tracing' && (nextValue === 'lite' || nextValue === 'full') && settingValue('standalone_rtao') === 'on') {
    return {
      settingLabel: label,
      fromLabel: formatTitleDisplayVal(prevValue),
      toLabel: formatTitleDisplayVal(nextValue),
      kicker: 'Xung đột Ray Tracing · Tác động nặng FPS',
      title: 'Path Tracing đang xung đột với Standalone RTAO',
      reason: 'Path Tracing đã tự tính ánh sáng và bóng đổ tia. Bật thêm Standalone RTAO sẽ chồng lớp ambient occlusion, gây tốn GPU/VRAM gấp đôi và có thể tối/nhiễu hình.',
      resolveLabel: `Giữ Path Tracing (${formatTitleDisplayVal(nextValue)}) và tắt RTAO`,
      revertLabel: 'Hủy, giữ nguyên RTAO',
      keepLabel: 'Chấp nhận lag, bật cả hai',
      resolve: () => {
        saveTitleSetting('standalone_rtao', 'off', definitions.get('standalone_rtao')?.label ?? 'Standalone RTAO')
        refreshSettingsViewPreservingFocus()
      },
      revert: () => {
        saveTitleSetting(key, prevValue, label)
        refreshSettingsViewPreservingFocus()
      },
    }
  }
  if (key === 'standalone_rtao' && nextValue === 'on' && ['lite', 'full'].includes(settingValue('path_tracing'))) {
    const ptMode = settingValue('path_tracing')
    return {
      settingLabel: label,
      fromLabel: formatTitleDisplayVal(prevValue),
      toLabel: formatTitleDisplayVal(nextValue),
      kicker: 'Xung đột Ray Tracing · Tác động nặng FPS',
      title: 'Standalone RTAO đang xung đột với Path Tracing',
      reason: `Bạn đang bật Path Tracing (${formatTitleDisplayVal(ptMode)}). Standalone RTAO chỉ thiết kế để chạy khi Path Tracing tắt; bật cả hai gây trùng lặp truy vết tia và tụt FPS mạnh.`,
      resolveLabel: 'Giữ Standalone RTAO và tắt Path Tracing',
      revertLabel: `Hủy, giữ Path Tracing (${formatTitleDisplayVal(ptMode)})`,
      keepLabel: 'Chấp nhận lag, bật cả hai',
      resolve: () => {
        saveTitleSetting('path_tracing', 'off', definitions.get('path_tracing')?.label ?? 'Path Tracing')
        refreshSettingsViewPreservingFocus()
      },
      revert: () => {
        saveTitleSetting(key, prevValue, label)
        refreshSettingsViewPreservingFocus()
      },
    }
  }

  // 3-choice conflict: DLSS 5 Neural Rendering <-> Path Tracing (all GPUs)
  if (key === 'neural_rendering' && isNrEnabled(nextValue) && !isNrEnabled(prevValue) && ['lite', 'full'].includes(settingValue('path_tracing'))) {
    const ptMode = settingValue('path_tracing')
    return {
      settingLabel: label,
      fromLabel: formatTitleDisplayVal(prevValue),
      toLabel: formatTitleDisplayVal(nextValue),
      kicker: 'Xung đột GPU nặng · Nguy cơ tràn VRAM',
      title: 'DLSS 5 Neural Rendering xung đột với Path Tracing',
      reason: `Kết hợp Neural Rendering (DLSS 5) với Path Tracing (${formatTitleDisplayVal(ptMode)}) tạo tải GPU/VRAM cực nặng và dễ làm mờ nhòe khung hình hoặc crash DXGI_ERROR_DEVICE_HUNG.`,
      resolveLabel: 'Giữ DLSS 5 Neural Rendering và tắt Path Tracing',
      revertLabel: `Hủy, giữ Path Tracing (${formatTitleDisplayVal(ptMode)})`,
      keepLabel: 'Chấp nhận lag, bật cả hai',
      resolve: () => {
        saveTitleSetting('path_tracing', 'off', definitions.get('path_tracing')?.label ?? 'Path Tracing')
        refreshSettingsViewPreservingFocus()
      },
      revert: () => {
        saveTitleSetting(key, 'off', label)
        refreshSettingsViewPreservingFocus()
      },
    }
  }
  if (key === 'path_tracing' && (nextValue === 'lite' || nextValue === 'full') && prevValue !== nextValue && isNrEnabled()) {
    return {
      settingLabel: label,
      fromLabel: formatTitleDisplayVal(prevValue),
      toLabel: formatTitleDisplayVal(nextValue),
      kicker: 'Xung đột GPU nặng · Nguy cơ tràn VRAM',
      title: 'Path Tracing xung đột với DLSS 5 Neural Rendering',
      reason: `Bạn đang bật DLSS 5 Neural Rendering. Bật thêm Path Tracing (${formatTitleDisplayVal(nextValue)}) có thể làm tụt FPS xuống mức 15–25 FPS hoặc tràn VRAM.`,
      resolveLabel: `Giữ Path Tracing (${formatTitleDisplayVal(nextValue)}) và tắt DLSS 5`,
      revertLabel: 'Hủy, giữ DLSS 5 Neural Rendering',
      keepLabel: 'Chấp nhận lag, bật cả hai',
      resolve: () => {
        saveTitleSetting('neural_rendering', 'off', definitions.get('neural_rendering')?.label ?? 'DLSS 5 Neural Rendering')
        refreshSettingsViewPreservingFocus()
      },
      revert: () => {
        saveTitleSetting(key, prevValue, label)
        refreshSettingsViewPreservingFocus()
      },
    }
  }

  // 2-choice threshold warnings
  if (key === 'supersampling' && !['off', 'default'].includes(nextValue) && (isNon16by9 || (vram > 0 && vram <= 12.5))) {
    const why = isNon16by9
      ? `Màn hình hiện tại (${activeRes.replace('x', '×')}) không phải tỉ lệ 16:9 nên engine Native sẽ tự bỏ qua Supersampling. Đặt lại Tắt để tránh cấu hình dư thừa.`
      : `Supersampling ${formatTitleDisplayVal(nextValue)} tốn rất nhiều VRAM và GPU trên card ≤12 GB, dễ gây drop FPS và tăng độ trễ.`
    return make(why, 'off')
  }
  if (
    key === 'path_tracing' &&
    nextValue === 'full' &&
    prevValue !== 'full' &&
    ((vram > 0 && vram <= 12.5) ||
      ['3x', '4x'].includes(settingValue('frame_generation')) ||
      (config.launch.optiscalerXefg && (config.launch.optiscalerXefgMultiplier ?? 2) >= 3))
  ) {
    return make(
      'Path Tracing Full là chế độ rất nặng (trên RTX 3080 Ti tốn ~13.5 ms riêng GPU queue). Khi chạy trên ≤12 GB VRAM hoặc kèm Frame Gen ≥3×, FPS gốc dễ tụt dưới 25 gây bóng mờ và độ trễ cao. Nên dùng Lite hoặc Tắt.',
      prevValue === 'lite' ? 'lite' : 'off',
    )
  }
  if (
    key === 'frame_generation' &&
    ['3x', '4x'].includes(nextValue) &&
    ((vram > 0 && vram <= 8.5 && isHighResActive()) || (ramGb > 0 && ramGb <= 16.5 && vram > 0 && vram <= 8.5))
  ) {
    return make(
      `Frame Generation ${nextValue.toUpperCase()} trên máy 8 GB VRAM (${ramGb > 0 ? `${Math.round(ramGb)} GB RAM` : 'độ phân giải cao'}) dễ gây tràn bộ nhớ và tăng độ trễ rõ rệt. Khuyên dùng 2× hoặc Tắt.`,
      '2x',
    )
  }
  if (key === 'frame_generation' && nextValue === '4x' && prevValue !== '4x') {
    return make(
      'Mức Tạo khung hình 4× chèn thêm 3 khung hình ảo giữa mỗi khung thật. Nếu cấu hình máy không đáp ứng tốt (FPS gốc thấp), hình ảnh sẽ rất dễ bị bóng mờ (ghosting), nhòe chi tiết chuyển động và tăng độ trễ chuột. Khuyên dùng 2× hoặc 3× để hình ảnh sạch hơn.',
      prevValue && prevValue !== '4x' ? prevValue : '2x',
    )
  }
  if (key === 'ray_reconstruction' && nextValue === 'on' && prevValue !== 'on' && vram > 0 && vram <= 8.5) {
    return make(
      'DLSS Ray Reconstruction tốn thêm đáng kể VRAM trên GPU ≤8 GB và dễ bị tràn bộ nhớ sang RAM khi vào khu vực đông đúc.',
      'off',
    )
  }
  if (key === 'texture_quality' && ['high', 'ultra'].includes(nextValue) && vram > 0 && vram <= 6.5) {
    return make(
      'Mức Texture cao trên GPU ≤6 GB dễ vượt ngân sách VRAM, gây lỗi mặt đường ô bàn cờ (checkerboard) hoặc khựng hình khi lái xe.',
      'medium',
    )
  }
  if (key === 'texture_detail' && ['full', 'default'].includes(nextValue) && vram > 0 && vram <= 6.5) {
    return make(
      'Chi tiết texture gốc trên GPU ≤6 GB dễ tràn VRAM gây mất nét hoặc mặt đường ô bàn cờ. Khuyên hạ xuống 1 level down.',
      '1 level down',
    )
  }
  if (
    (key === 'bvh_quality' || key === 'texture_streaming_quality') &&
    ['high', 'ultra'].includes(nextValue) &&
    vram > 0 &&
    vram <= 8.5
  ) {
    return make(
      `${label} mức ${formatTitleDisplayVal(nextValue)} tốn nhiều VRAM trên GPU ≤8 GB, dễ gây spill sang RAM và drop FPS khi di chuyển nhanh.`,
      'medium',
    )
  }
  if (key === 'yellow_filter' && prevValue !== nextValue) {
    const pct = Number.parseFloat(nextValue.replace('%', ''))
    const hasPreset =
      (settingValue('color_preset') !== 'default' && settingValue('color_preset') !== 'off') ||
      colorStudio.isNcgCleanActive()
    if (Number.isFinite(pct) && pct >= 50 && hasPreset) {
      return make(
        'Bộ lọc vàng đang ở mức cao (≥50%) trong khi bạn đã bật Preset màu / NCG Clean, sẽ làm màu hình ảnh bị ám vàng quá đà và sai tông.',
        '0%',
      )
    }
  }

  if (key === 'full_reflections' && nextValue === 'on' && prevValue !== 'on' && vram > 0 && vram <= 12.5) {
    return make(
      'Phản chiếu RT đầy đủ (full_reflections) rất nặng GPU & BVH trên card ≤12 GB, dễ tụt FPS cơ sở 10–25%. Khuyên giữ Tắt.',
      'off',
    )
  }
  if (key === 'upscaler_mode' && ['ultra quality', 'native'].includes(nextValue) && vram >= 9.5 && vram <= 12.5 && isHighResActive()) {
    return make(
      `GPU ${vram.toFixed(1)} GB ở độ phân giải siêu rộng / 4K: mức ${formatTitleDisplayVal(nextValue)} gây áp lực ngân sách 10 GiB DXGI và tụt 20–30% FPS gốc. Khuyên dùng Quality.`,
      'quality',
    )
  }
  if (key === 'neural_rendering' && isNrEnabled(nextValue) && nextValue !== prevValue && vram > 0 && vram < 14) {
    const why =
      nextValue === 'force on'
        ? 'Bắt buộc bật DLSS 5 (Force on) sẽ tắt hoàn toàn cơ chế tự bảo vệ VRAM (nr-session.lock / tạm dừng khi thiếu VRAM). Trên card 6–12 GB rất dễ tràn sang RAM gây tụt mạnh FPS hoặc crash DXGI_ERROR_DEVICE_HUNG (0x887A0006).'
        : 'Enabling DLSS 5 Neural Rendering on a 6–12 GB VRAM GPU uses ~2 GB extra VRAM, causing severe shared-RAM lag (8–12 FPS) or DXGI_ERROR_DEVICE_HUNG (0x887A0006) crashes.'
    return make(why, 'off')
  }
  if (key === 'upscaler' && nextValue === 'off' && prevValue !== 'off') {
    return make(
      'Turning off the Upscaler forces native rendering with full ray tracing, heavily bottlenecking your GPU and dropping FPS drastically.',
      prevValue || 'default',
    )
  }
  if (vram > 0 && vram < 7 && key === 'upscaler_mode' && ['quality', 'ultra quality', 'native'].includes(nextValue)) {
    return make(
      'On 4–6 GB GPUs, Quality / Ultra Quality / Native upscaling overflows VRAM and causes missing or checkerboard road textures. Performance mode is strongly recommended.',
      'performance',
    )
  }
  if (vram > 0 && vram < 9.5 && isHighResActive()) {
    if (key === 'upscaler_mode' && ['balanced', 'quality', 'ultra quality'].includes(nextValue)) {
      return make(
        'At 3440×1440 / 4K on an 8 GB GPU, Balanced/Quality upscaling overflows VRAM and traps textures in System RAM. Performance mode is strongly recommended.',
        'performance',
      )
    }
    if (key === 'frame_generation' && nextValue === '4x') {
      return make(
        '4× Frame Generation on 8 GB VRAM at 3440×1440 / 4K adds extra Optical Flow buffer pressure and triggers VRAM overflow. Use 2× or 3× instead.',
        '3x',
      )
    }
    if (key === 'hdr' && nextValue === 'on' && prevValue !== 'on') {
      return make(
        'Enabling HDR on 8 GB VRAM at 3440×1440 / 4K adds 10-bit/16-bit render target overhead and increases VRAM spill risk. Keep HDR off or lower resolution to 2560×1080.',
        'off',
      )
    }
  }
  if (key === 'upscaler_mode' && nextValue === 'native' && prevValue !== 'native' && vram > 0 && vram < 14) {
    return make(
      'Using Native (DLAA) on GPUs under 16 GB VRAM dramatically increases GPU load and VRAM pressure, causing lower real FPS and stutters in dense districts.',
      prevValue === 'native' ? 'quality' : prevValue,
    )
  }
  if (key === 'reflex' && nextValue === 'off' && prevValue !== 'off' && isNvidiaGpu()) {
    return make(
      'Turning off NVIDIA Reflex increases render-queue input latency and makes camera and driving controls feel noticeably heavier.',
      prevValue === 'boost' ? 'boost' : 'on',
    )
  }
  if (key === 'frame_rate' && nextValue === '30' && prevValue !== '30') {
    return make(
      'Locking frame rate to 30 FPS caps smoothness and input responsiveness even when your hardware can run higher.',
      prevValue === '30' ? '60' : prevValue,
    )
  }
  if (key === 'global_illumination_quality' && nextValue === 'ultra' && prevValue !== 'ultra') {
    return make(
      'Ultra Global Illumination causes white outdoor fog artifacts and heavy GPU overhead in this build. High is strongly recommended.',
      prevValue === 'ultra' ? 'high' : prevValue,
    )
  }
  if (key === 'async_compute_enabled' && nextValue === 'on' && prevValue !== 'on') {
    return make(
      'Enabling in-game Async Compute caps subrender recording at 5 workers instead of 8, increasing CPU bottlenecks in crowded city districts.',
      'off',
    )
  }
  if (
    key === 'frame_warp' &&
    nextValue === 'on' &&
    prevValue !== 'on' &&
    ['2x', '3x', '4x'].includes(settingValue('frame_generation'))
  ) {
    return make(
      'Enabling Reflex 2 Frame Warp together with Frame Generation can cause frame-pacing conflicts and stutter. Turn Frame Generation off first if you want to test Frame Warp.',
      'off',
    )
  }
  if (
    key === 'frame_generator' &&
    nextValue === 'dlss' &&
    prevValue !== 'dlss' &&
    hardware &&
    (!isNvidiaGpu() || !nvidiaSupportsDlssFg())
  ) {
    if (isNvidiaGpu() && hardware.gpu && nvidiaSupportsSm86Int8(hardware.gpu)) {
      return make(
        'RTX 30 (Ampere): DLSS Frame Generation uses experimental SM86 INT8 (dlssg_sm86.dll), which adds VRAM overhead. Switch back to XeSS 2× if you hit instability.',
        prevValue === 'dlss' ? 'xess' : prevValue,
      )
    }
    return make(
      'Native DLSS Frame Generation requires RTX 40/50 Optical Flow hardware. On your GPU, XeSS or FSR 2× Frame Generation runs far smoother without crashes or Present stalls.',
      prevValue === 'dlss' ? (isNvidiaGpu() || isIntelGpu() ? 'xess' : 'fsr') : prevValue,
    )
  }
  return null
}

function openOptGuardModal(warning: OptGuardWarning): void {
  optGuardWarning = warning
  drawOptGuardModal()
}

function drawOptGuardModal(): void {
  const modal = el('opt-guard-modal')
  const backdrop = el('opt-guard-backdrop')
  if (!modal || !backdrop) return
  const w = optGuardWarning
  const show = Boolean(w)
  modal.classList.toggle('is-open', show)
  backdrop.classList.toggle('is-open', show)
  modal.setAttribute('aria-hidden', String(!show))
  if (!w) return

  const kickerText = w.kicker ?? 'Cảnh báo xung đột / hiệu năng'
  const titleText = w.title ?? 'Thay đổi này có thể gây tụt FPS hoặc nghẽn phần cứng'
  const actionsHtml = w.resolve
    ? `
      <button type="button" class="rs-update-primary-btn rs-opt-guard-revert-btn" data-action="opt-guard-resolve">
        <span>${esc(w.resolveLabel ?? 'Giữ lựa chọn mới và tắt mục xung đột')}</span>
      </button>
      <button type="button" class="rs-opt-guard-secondary-btn" data-action="opt-guard-revert">
        ${icons.revert}<span>${esc(w.revertLabel ?? 'Hủy, giữ nguyên cài đặt cũ')}</span>
      </button>
      <button type="button" class="rs-update-later-btn" data-action="opt-guard-keep">${esc(w.keepLabel ?? 'Chấp nhận lag, bật cả hai')}</button>`
    : `
      <button type="button" class="rs-update-primary-btn rs-opt-guard-revert-btn" data-action="opt-guard-revert">
        ${icons.revert}<span>${esc(w.revertLabel ?? 'Quay về cài đặt tối ưu')}</span>
      </button>
      <button type="button" class="rs-update-later-btn" data-action="opt-guard-keep">${esc(w.keepLabel ?? 'Vẫn giữ cài đặt tùy chỉnh')}</button>`

  modal.innerHTML = `
    <div class="rs-update-logo-ring rs-opt-guard-ring">
      ${warnTriangleSvg}
    </div>
    <div class="rs-update-kicker rs-opt-guard-kicker">
      <span class="dot warn"></span>
      <span>${esc(kickerText)}</span>
    </div>
    <h2 class="rs-update-title" id="opt-guard-title">${esc(titleText)}</h2>
    <div class="rs-opt-guard-diff">
      <strong>${esc(w.settingLabel)}</strong>
      <span class="rs-opt-guard-vals">
        <span>${esc(w.fromLabel)}</span><span data-no-i18n> → </span><span>${esc(w.toLabel)}</span>
      </span>
    </div>
    <p class="rs-update-sub">${esc(w.reason)}</p>
    <div class="rs-update-actions">
      ${actionsHtml}
    </div>`

  translateDom(modal)
}

async function maybeAutoInitializeProfile(): Promise<void> {
  if (
    autoInitProfileRunning ||
    !ready ||
    !hardware ||
    !settingsLoadedOnce ||
    !config.paths.dataDir ||
    config.initialProfileApplied ||
    isBusyProcess() ||
    profileBusy ||
    oneClickBusy
  ) {
    return
  }
  autoInitProfileRunning = true
  try {
    // Only auto-populate settings.ini on fresh or sparse legacy installs (< 5 recognized keys).
    if (config.hardwareProfile || Object.keys(values).length >= 5) {
      config.initialProfileApplied = true
      await saveConfig().catch(() => undefined)
      return
    }
    const profileId: HardwareProfileCard['id'] = recommendedProfileId() ?? 'ps5_pro'
    const reply = await invoke<HardwareProfileReply>('apply_hardware_profile', { config, profileId })
    values = reply.values
    config = reply.config
    config.initialProfileApplied = true
    config.launch.engine = 'native'
    hasSettingsBackup = true
    activeProfileId = reply.config.hardwareProfile || profileId
    await saveConfig().catch(() => undefined)
    setNotice('Applied optimal Native PC & GPU settings automatically for your hardware.')
    updateFactsBar()
    if (tab === 'Play') {
      updateQuickGraphics()
      updateHardwareProfiles()
    } else if (tab === 'Settings') {
      drawSettingsTabContent()
    }
  } catch {
    // Non-fatal: player can still pick a profile manually.
  } finally {
    autoInitProfileRunning = false
  }
}

const LOG_EXPERIENCE_OPTIONS: readonly { id: string; label: string; tone: string }[] = [
  { id: 'smooth', label: 'Smooth', tone: 'good' },
  { id: 'okay', label: 'Playable', tone: 'info' },
  { id: 'stutter', label: 'Lag / Stutter', tone: 'warn' },
  { id: 'crash', label: 'Bug / Crash', tone: 'bad' },
]

function openLogReportModal(session: PlaySessionEnded): void {
  logReportSession = session
  logReportSending = false
  logReportResult = null
  logReportPreview = null
  logReportRating = session.failed ? 'crash' : ''
  logReportNote = ''
  logReportModalOpen = true
  drawLogReportModal()
  void invoke<LogReportPreview>('preview_dev_logs', {
    failed: session.failed,
    exitMessage: session.message || '',
  })
    .then(preview => {
      if (logReportModalOpen && logReportSession === session) {
        logReportPreview = preview
        drawLogReportModal()
      }
    })
    .catch(() => {})
}

function drawLogReportModal(): void {
  const modal = el('log-report-modal')
  const backdrop = el('log-report-backdrop')
  if (!modal || !backdrop) return
  const show = logReportModalOpen && Boolean(logReportSession)
  modal.classList.toggle('is-open', show)
  backdrop.classList.toggle('is-open', show)
  modal.setAttribute('aria-hidden', String(!show))
  if (!show || !logReportSession) return

  const crashed = logReportSession.failed
  modal.classList.toggle('is-crash', crashed)
  const errSummary = crashed && logReportSession.message ? logReportSession.message : ''
  const result = logReportResult

  const discordIconSvg = `<svg viewBox="0 0 24 24" width="20" height="20" fill="currentColor" aria-hidden="true"><path d="M20.317 4.37a19.79 19.79 0 0 0-4.885-1.515.074.074 0 0 0-.079.037c-.21.375-.444.864-.608 1.25a18.27 18.27 0 0 0-5.487 0 12.64 12.64 0 0 0-.617-1.25.077.077 0 0 0-.079-.037A19.736 19.736 0 0 0 3.677 4.37a.07.07 0 0 0-.032.027C.533 9.046-.32 13.58.099 18.057a.082.082 0 0 0 .031.057 19.9 19.9 0 0 0 5.993 3.03.078.078 0 0 0 .084-.028c.462-.63.874-1.295 1.226-1.994.021-.041.001-.09-.041-.106a13.107 13.107 0 0 1-1.872-.892.077.077 0 0 1-.008-.128 10.2 10.2 0 0 0 .372-.292.074.074 0 0 1 .077-.01c3.928 1.793 8.18 1.793 12.062 0a.074.074 0 0 1 .078.01c.12.098.246.198.373.292a.077.077 0 0 1-.006.127 12.299 12.299 0 0 1-1.873.892.077.077 0 0 0-.041.107c.36.698.772 1.362 1.225 1.993a.076.076 0 0 0 .084.028 19.839 19.839 0 0 0 6.002-3.03.077.077 0 0 0 .032-.054c.5-5.177-.838-9.674-3.549-13.66a.061.061 0 0 0-.031-.028zM8.02 15.33c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.956-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.956 2.418-2.157 2.418zm7.975 0c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.955-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.946 2.418-2.157 2.418z"/></svg>`

  const discordCtaHtml = `
    <button type="button" class="rs-log-discord-cta" data-action="open-link" data-link="discord-invite">
      ${discordIconSvg}
      <span class="rs-log-discord-copy">
        <strong>Join Discord for Support &amp; Bug Reports</strong>
        <small>Get live help, report issues &amp; grab hotfixes</small>
      </span>
    </button>`

  let bodyHtml = ''
  if (result?.sent) {
    bodyHtml = `
      <div class="rs-log-status ok">
        <span class="dot ok"></span>
        <span>Logs sent successfully (${esc(result.summaryLine)}). Thank you for helping upgrade R&amp;S Studio!</span>
      </div>
      <div class="rs-update-actions">
        ${discordCtaHtml}
        <button type="button" class="rs-log-send-btn" data-action="dismiss-log-report">
          ${icons.check}<span>Done</span>
        </button>
      </div>`
  } else {
    const errBox = result?.error
      ? `<div class="rs-log-status bad"><span class="dot bad"></span><span>${esc(result.error)}</span></div>`
      : ''
    const crashDetail = errSummary
      ? `<div class="rs-log-crash-box" data-no-i18n>${esc(errSummary.slice(0, 320))}</div>`
      : ''
    const expButtons = LOG_EXPERIENCE_OPTIONS.map(opt => {
      const selected = logReportRating === opt.id
      return `<button type="button" class="rs-log-exp-btn tone-${opt.tone}${selected ? ' is-selected' : ''}" data-log-rating="${opt.id}" aria-pressed="${selected}"${logReportSending ? ' disabled' : ''}>
        <span class="rs-log-exp-dot" aria-hidden="true"></span>
        <span>${opt.label}</span>
      </button>`
    }).join('')
    bodyHtml = `
      ${crashDetail}
      ${errBox}
      <div class="rs-log-exp-box">
        <div class="rs-log-exp-label">${crashed ? 'How was your gameplay before the crash?' : 'How was your gameplay experience in this session?'}</div>
        <div class="rs-log-exp-row">${expButtons}</div>
      </div>
      <div class="rs-log-note-wrap">
        <input
          type="text"
          id="log-report-note"
          class="rs-log-note-input"
          maxlength="240"
          placeholder="Share your experience or note (e.g. smooth, lag in city…)"
          value="${esc(logReportNote)}"
          ${logReportSending ? 'disabled' : ''}
        />
      </div>
      <div class="rs-update-actions">
        ${discordCtaHtml}
        <button type="button" class="rs-log-send-btn${crashed || logReportRating ? ' is-highlight' : ''}" data-action="submit-dev-logs"${logReportSending ? ' disabled' : ''}>
          ${logReportSending ? '<span class="rs-spinner"></span><span>Compressing &amp; Sending Logs…</span>' : `${uploadIconSvg}<span>${result?.error ? 'Retry Sending Logs' : 'Send Logs to Developer'}</span>`}
        </button>
        <div class="rs-log-sub-actions">
          <button type="button" class="rs-update-later-btn" data-action="open-logs"${logReportSending ? ' disabled' : ''}>Open Logs Folder</button>
          <span class="rs-log-sep">·</span>
          <button type="button" class="rs-update-later-btn" data-action="dismiss-log-report"${logReportSending ? ' disabled' : ''}>Later</button>
        </div>
      </div>`
  }

  modal.innerHTML = `
    <div class="rs-update-logo-ring${crashed ? ' is-crash' : ''}">
      <img src="${rsMarkUrl}" alt="R&amp;S Studio" draggable="false" />
    </div>
    <div class="rs-update-kicker${crashed ? ' is-crash' : ''}">
      <span class="dot ${crashed ? 'bad' : 'live'}"></span>
      <span>${crashed ? 'Crash / Unexpected Exit Detected' : 'Session Finished · Help Improve Your Game'}</span>
    </div>
    <h2 class="rs-update-title" id="log-report-title">${crashed ? 'Game Crashed — Send Logs to Developer' : 'Send Session Logs to Developer'}</h2>
    <p class="rs-update-sub">${
      crashed
        ? 'The game exited unexpectedly. Join our Discord for fast troubleshooting or send anonymous crash logs below.'
        : 'How did your session feel? Join Discord for live support & bug reports, or send anonymous logs to help optimize FPS.'
    }</p>
    <div class="rs-log-privacy-pill">
      ${shieldCheckSvg}
      <span>100% Private · Personal paths &amp; usernames are automatically stripped</span>
    </div>
    ${logReportPreview ? `<details class="rs-log-preview">
      <summary>Preview report contents before sending</summary>
      <div class="rs-log-preview-body" data-no-i18n>
        <div>Session: <code>${esc(logReportPreview.sessionId)}</code> · Engine: <code>${esc(logReportPreview.engine)}</code></div>
        <div>FPS: ${esc(logReportPreview.perfSummary)}</div>
        <div>Files: ${esc(logReportPreview.files.join(', '))}</div>
        <pre>${esc(logReportPreview.sessionStatus.trim())}</pre>
      </div>
    </details>` : ''}
    ${bodyHtml}`

  translateDom(modal)

  const noteInput = el<HTMLInputElement>('log-report-note')
  noteInput?.addEventListener('input', () => {
    logReportNote = noteInput.value
  })
}

async function submitDevLogs(): Promise<void> {
  if (logReportSending || !logReportSession) return
  const noteInput = el<HTMLInputElement>('log-report-note')
  if (noteInput) logReportNote = noteInput.value
  logReportSending = true
  logReportResult = null
  drawLogReportModal()
  try {
    const res = await invoke<SendLogReportResult>('send_dev_logs', {
      failed: logReportSession.failed,
      exitMessage: logReportSession.message || '',
      experience: logReportRating,
      userNote: logReportNote.trim(),
    })
    logReportResult = res
    if (res.sent) {
      setNotice(`Logs sent to developer (${res.summaryLine}). Thank you!`, false)
    }
  } catch (error) {
    logReportResult = {
      sent: false,
      archivePath: '',
      sizeBytes: 0,
      summaryLine: '',
      statusCode: null,
      error: error instanceof Error ? error.message : String(error),
    }
  } finally {
    logReportSending = false
    drawLogReportModal()
  }
}

async function checkForUpdates(manual: boolean): Promise<void> {
  if (updateChecking || updateInstalling) return
  if (manual && updateInfo?.updateAvailable) {
    updateDismissed = false
    updateModalOpen = true
    drawUpdateUi()
    return
  }
  updateChecking = true
  drawUpdateUi()
  try {
    const info = await invoke<UpdateInfo>('check_update')
    updateInfo = info
    if (info.updateAvailable) {
      updateDismissed = false
      if (manual || updateModalShownFor !== info.latestVersion) {
        updateModalShownFor = info.latestVersion
        updateModalOpen = true
      }
    } else if (manual) {
      setNotice(`R&S Studio by rinphetamin v${info.currentVersion} is up to date.`)
    }
  } catch (error) {
    if (manual) setNotice(error, true)
  } finally {
    updateChecking = false
    drawUpdateUi()
  }
}

async function installUpdate(): Promise<void> {
  if (updateInstalling) return
  if (isBusyProcess()) {
    setNotice('Stop R&S Studio before installing an update.', true)
    return
  }
  if (runtimeBusy) {
    setNotice('Wait for runtime installation to finish before updating.', true)
    return
  }
  updateInstalling = true
  updateDismissed = false
  updateModalOpen = true
  updateProgress = { stage: 'checking', message: 'Starting update…', bytes: 0, total: null }
  updateChrome()
  try {
    await invoke<UpdateInfo>('install_update', { larpExe: config.paths.larpExe })
  } catch (error) {
    updateInstalling = false
    updateProgress = undefined
    setNotice(error, true)
    updateChrome()
  }
}

/* ============================================================================
 * Event Delegation & Keyboard Navigation
 * ============================================================================ */

function wireEvents(): void {
  if (app) {
    settingsSearch.wire(app)
    colorStudio.wire(app)
  }
  app.addEventListener('click', async event => {
    const target = event.target as HTMLElement

    if (moreMenuOpen && !target.closest('#ps5-more-menu, #ps5-more-btn')) {
      setMoreMenuOpen(false)
    }

    if (target.id === 'drawer-backdrop') {
      setPaletteOpen(false)
      return
    }

    if (target.id === 'donate-backdrop') {
      setDonateOpen(false)
      return
    }

    if (target.id === 'update-modal-backdrop' && !updateInstalling) {
      updateModalOpen = false
      drawUpdateUi()
      return
    }
    if (target.id === 'log-report-backdrop' && !logReportSending) {
      logReportModalOpen = false
      drawLogReportModal()
      return
    }
    if (target.id === 'opt-guard-backdrop') {
      optGuardWarning = null
      drawOptGuardModal()
      return
    }
    if (target.id === 'migrate-modal-backdrop' && !vodkaImporting) {
      migrateModalOpen = false
      drawMigrateModal()
      return
    }

    const dropEl = target.closest<HTMLElement>('.ps5-dropzone[data-action="mods-add"]')
    if (dropEl) {
      await runAction('mods-add')
      return
    }

    const button = target.closest<HTMLButtonElement>('button')
    if (!button) return
    if (moreMenuOpen && button.closest('#ps5-more-menu')) setMoreMenuOpen(false)

    try {
      if (button.dataset.logRating) {
        if (!logReportSending) {
          const picked = button.dataset.logRating
          logReportRating = logReportRating === picked ? '' : picked
          const modal = el('log-report-modal')
          if (modal) {
            for (const b of modal.querySelectorAll<HTMLButtonElement>('[data-log-rating]')) {
              const sel = b.dataset.logRating === logReportRating
              b.classList.toggle('is-selected', sel)
              b.setAttribute('aria-pressed', String(sel))
            }
          }
        }
        return
      } else if (button.dataset.uiScale) {
        writeUiScale(button.dataset.uiScale)
        for (const b of document.querySelectorAll<HTMLButtonElement>('[data-ui-scale]')) {
          b.setAttribute('aria-pressed', String(b.dataset.uiScale === button.dataset.uiScale))
        }
        await applyUiScale()
        return
      } else if (button.dataset.kbCancel) {
        capturingBind = null
        drawSettingsTabContent()
        return
      } else if (button.dataset.kbBindEsc) {
        commitCapturedKey('Esc')
        return
      } else if (button.dataset.kbCapture) {
        const action = button.dataset.kbCapture
        const index = button.dataset.kbIndex !== undefined ? Number.parseInt(button.dataset.kbIndex, 10) : null
        capturingBind = { action, index: Number.isNaN(index as number) ? null : index }
        drawSettingsTabContent()
        return
      } else if (button.dataset.kbRemove && button.dataset.kbIndex !== undefined && bindingsState) {
        const action = button.dataset.kbRemove
        const idx = Number.parseInt(button.dataset.kbIndex, 10)
        const list = [...(bindingsState.keys[action] ?? [])]
        if (idx >= 0 && idx < list.length) {
          list.splice(idx, 1)
          bindingsState.keys[action] = list
          drawSettingsTabContent()
          void persistBindings('Keybind removed')
        }
        return
      } else if (button.dataset.kbSprint && bindingsState) {
        bindingsState.sprintMode = button.dataset.kbSprint as SprintMode
        drawSettingsTabContent()
        void persistBindings('Sprint mode saved')
        return
      } else if (button.dataset.kbPrompts && bindingsState) {
        bindingsState.prompts = button.dataset.kbPrompts as PromptStyle
        drawSettingsTabContent()
        void persistBindings('Button prompts saved')
        return
      } else if (button.dataset.kbAutocenter && bindingsState) {
        bindingsState.vehicleAutoCenter = button.dataset.kbAutocenter as AutoCenterMode
        drawSettingsTabContent()
        void persistBindings('Vehicle auto-center saved')
        return
      } else if (button.dataset.jumpSettings) {
        capturingBind = null
        settingsTab = button.dataset.jumpSettings as SettingsTab
        selectTab('Settings')
      } else if (button.dataset.tab) {
        capturingBind = null
        selectTab(button.dataset.tab as Tab)
      } else if (button.dataset.settingsTab) {
        capturingBind = null
        settingsTab = button.dataset.settingsTab as SettingsTab
        drawSettingsTabContent()
        const canvas = el('canvas')
        if (canvas) canvas.scrollTop = 0
      } else if (button.dataset.action) {
        await runAction(button.dataset.action, button)
      } else if (button.dataset.market) {
        await marketPage.click(button)
      } else if (button.dataset.trophyFilter) {
        trophiesPage.click(button)
      } else if (button.dataset.modMove) {
        const position = Number(button.dataset.modPosition)
        await changeMods('move_mod', { name: button.dataset.modMove, position })
      } else if (button.dataset.modRemove) {
        const name = button.dataset.modRemove
        if (await changeMods('remove_mod', { name })) {
          setNotice(`Removed ${name}. The file was moved to mods\\removed.`)
        }
      } else if (button.dataset.pick) {
        await pickPath(button.dataset.pick as keyof Paths | 'mfgUnlocker')
      } else if (button.dataset.clearPath) {
        await changePath(button.dataset.clearPath as keyof Paths | 'mfgUnlocker', '')
      } else if (button.dataset.process) {
        if (button.dataset.process === 'shaders' && config.launch.engine === 'native') {
          selectTab('Setup')
          setTimeout(() => el('shader-toolkit-anchor')?.scrollIntoView({ behavior: 'smooth', block: 'start' }), 60)
        } else {
          await launchProcess(button.dataset.process as ProcessKind)
        }
      } else if (button.dataset.runtime) {
        await runRuntimeAction(button.dataset.runtime, button.dataset.package)
      } else if (button.dataset.openRuntimeFolder !== undefined) {
        await openRuntimeFolderDialog(button.dataset.openRuntimeFolder)
      } else if (button.dataset.segKind && button.dataset.segKey && button.dataset.segValue !== undefined) {
        const kind = button.dataset.segKind
        const key = button.dataset.segKey
        const val = button.dataset.segValue
        if (kind === 'setting') {
          saveTitleSetting(key, val)
          refreshSettingsViewPreservingFocus()
        } else {
          setLaunchOptionValue(key as keyof LaunchOptions, val)
        }
      } else if (button.dataset.revertKind && button.dataset.revertKey) {
        const kind = button.dataset.revertKind
        const key = button.dataset.revertKey
        if (kind === 'setting') {
          saveTitleSetting(key, 'default')
          refreshSettingsViewPreservingFocus()
        } else if (key === 'mfgUnlocker') {
          await changePath('mfgUnlocker', '')
        } else {
          const defVal = boot.defaultLaunch[key as keyof LaunchOptions]
          if (defVal !== undefined) setLaunchOptionValue(key as keyof LaunchOptions, defVal)
        }
      } else if (button.dataset.logFilter) {
        logFilter = button.dataset.logFilter as LogFilter
        for (const b of document.querySelectorAll<HTMLButtonElement>('[data-log-filter]')) {
          b.setAttribute('aria-pressed', String(b.dataset.logFilter === logFilter))
        }
        appendConsoleLines(logLines, true)
      } else if (button.dataset.homeMode) {
        const nextMode = button.dataset.homeMode === 'advanced' ? 'advanced' : 'easy'
        config.homeMode = nextMode
        syncAppHomeMode()
        await saveConfig()
        if (tab === 'Play') {
          renderPane()
          void refreshEstimatedVram()
        }
      } else if (button.dataset.easyAspect) {
        const aspect = button.dataset.easyAspect
        if (aspect === '21:9' || aspect === '32:9') {
          config.launch.ultrawide = true
        }
        setLaunchOptionValue('resolution', resolutionForAspect(aspect, config.launch.resolution, resolutionChoices(), hardware))
        updateEasyHome()
        void refreshEstimatedVram()
      } else if (button.dataset.easyUpscaleMode) {
        saveTitleSetting('upscaler_mode', button.dataset.easyUpscaleMode, 'Upscaler Mode')
        updateEasyHome()
        void refreshEstimatedVram()
      } else if (button.dataset.easyFg) {
        const nextFg = button.dataset.easyFg
        if (nextFg !== 'off') {
          const gen = settingValue('frame_generator')
          if (gen === 'default') {
            const bestGen = isNvidiaGpu() && nvidiaSupportsDlssFg(hardware?.gpu) ? 'dlss' : isNvidiaGpu() || isIntelGpu() ? 'xess' : 'fsr'
            saveTitleSetting('frame_generator', bestGen, 'Frame Generator')
          }
        }
        saveTitleSetting('frame_generation', nextFg, 'Frame Generation')
        updateEasyHome()
        void refreshEstimatedVram()
      } else if (button.dataset.easyFps) {
        saveTitleSetting('frame_rate', button.dataset.easyFps, 'FPS Cap')
        updateEasyHome()
      } else if (button.dataset.colorPreset) {
        applyColorPresetSelection(button.dataset.colorPreset)
      } else if (button.dataset.colorStrength) {
        saveTitleSetting('color_preset_strength', button.dataset.colorStrength, 'Color Preset Strength')
        drawSettingsTabContent()
      } else if (button.dataset.hwProfile) {
        await applyHardwareProfile(button.dataset.hwProfile as HardwareProfileCard['id'])
      } else if (button.dataset.preset) {
        const nextPreset = button.dataset.preset as PresetId
        config.theme = buildThemeForPreset(nextPreset)
        applyThemeToDocument(config.theme)
        drawPaletteDrawer()
        updatePaletteTrigger()
        await saveConfig()
      }
    } catch (error) {
      setNotice(error, true)
    }
  })

  app.addEventListener('change', event => {
    const audioSel = event.target instanceof HTMLSelectElement ? event.target : null
    if (audioSel?.matches('[data-audio-device]')) {
      const id = audioSel.value
      const name = audioSel.selectedOptions[0]?.dataset.deviceName ?? ''
      if (id === 'default') {
        saveTitleSetting('audio_device', 'default', 'Output device')
        saveTitleSetting('audio_device_name', 'default')
      } else {
        saveTitleSetting('audio_device', id, 'Output device')
        if (name) saveTitleSetting('audio_device_name', name)
      }
      return
    }
    const target = event.target as HTMLInputElement | HTMLSelectElement
    if (marketPage.change(target)) return
    if (target.dataset.language !== undefined) {
      for (const sel of document.querySelectorAll<HTMLSelectElement>('select[data-language]')) {
        if (sel !== target) sel.value = target.value
      }
      void setLanguage(target.value)
      void invoke('set_launcher_language', { language: target.value }).catch(() => {})
    } else if (target.dataset.path) {
      void changePath(target.dataset.path as keyof Paths | 'mfgUnlocker', target.value.trim())
    } else if (target.dataset.actionToggle === 'viethoa') {
      void toggleVietHoa()
    } else if (target.dataset.modToggle) {
      const enabled = (target as HTMLInputElement).checked
      void changeMods('set_mod_enabled', { name: target.dataset.modToggle, enabled })
    } else if (target.dataset.setting) {
      saveTitleSetting(target.dataset.setting, target.value)
      refreshSettingsViewPreservingFocus()
    } else if (target.dataset.option) {
      handleLaunchInput(target, target.dataset.option as keyof LaunchOptions | 'aspectRatio')
    } else if (target.dataset.discord) {
      const key = target.dataset.discord as keyof DiscordRpcConfig
      const dc = getDiscordConfig()
      if (key === 'clientId' || key === 'configUrl') {
        dc[key] = target.value.trim()
      } else {
        dc[key] = (target as HTMLInputElement).checked
      }
      void saveConfig('Discord RPC').catch(err => setNotice(String(err), true))
    } else if (target.dataset.vodkaOpt) {
      const key = target.dataset.vodkaOpt as keyof VodkaImportOptions
      vodkaOptions = { ...vodkaOptions, [key]: (target as HTMLInputElement).checked }
      syncMigrateViews()
    } else if (target.dataset.kbBool && bindingsState) {
      const key = target.dataset.kbBool as
        | 'nativeAim'
        | 'invertY'
        | 'menuMouse'
        | 'keyboardDriving'
        | 'nativeActions'
        | 'wheelWeaponSwitch'
      bindingsState[key] = (target as HTMLInputElement).checked
      void persistBindings('Saved')
    } else if (target.dataset.kbNum && bindingsState) {
      const key = target.dataset.kbNum as 'aimSensitivity' | 'sensitivity'
      const parsed = Number.parseFloat(target.value)
      if (Number.isFinite(parsed) && parsed > 0) {
        bindingsState[key] =
          key === 'aimSensitivity'
            ? Math.min(0.05, Math.max(0.00005, parsed))
            : Math.min(5, Math.max(0.005, parsed))
        drawSettingsTabContent()
        void persistBindings('Sensitivity saved')
      } else {
        target.value = String(bindingsState[key])
      }
    } else if (target.dataset.swatchHex) {
      const token = target.dataset.swatchHex
      if (!isValidHex(target.value)) {
        const resolved = resolveEffectiveTokens(config.theme)
        target.value = resolved[token]
        target.removeAttribute('aria-invalid')
      }
    }
  })

  app.addEventListener('input', event => {
    const target = event.target as HTMLInputElement
    if (marketPage.input(target) || debugTab.input(target)) return

    if (target.id === 'setting-search') {
      if (!search.trim()) untestedOpen = !!el<HTMLDetailsElement>('advanced-disclosure')?.open
      search = target.value
      const caret = target.selectionStart
      drawSettingsTabContent()
      const nextInp = el<HTMLInputElement>('setting-search')
      if (nextInp) {
        nextInp.focus()
        if (caret != null) nextInp.setSelectionRange(caret, caret)
      }
    } else if (target.dataset.slider) {
      const key = target.dataset.slider
      const idx = Number.parseInt(target.value, 10)
      if (key === 'upscaler_sharpening') {
        const steps = ['off', '0.1', '0.2', '0.3', '0.4', '0.5', '0.6', '0.7', '0.8', '0.9', '1']
        saveTitleSetting(key, steps[idx] ?? 'default', undefined, 180)
        syncSliderInPlace(key)
      } else if (key === 'gamma') {
        saveTitleSetting(key, String(idx), undefined, 180)
        syncSliderInPlace(key)
      }
    } else if (target.dataset.kbRange && bindingsState) {
      const key = target.dataset.kbRange as 'aimSensitivity' | 'sensitivity'
      const parsed = Number.parseFloat(target.value)
      if (Number.isFinite(parsed) && parsed > 0) {
        bindingsState[key] = parsed
        const min = Number.parseFloat(target.min)
        const max = Number.parseFloat(target.max)
        const pct = Math.max(0, Math.min(100, ((parsed - min) / (max - min)) * 100))
        target.style.setProperty('--fill', `${pct}%`)
        const numInput = document.querySelector<HTMLInputElement>(`input[data-kb-num="${key}"]`)
        if (numInput) numInput.value = String(parsed)
        scheduleBindingsSave('Sensitivity saved')
      }
    } else if (target.dataset.swatchPicker) {
      const key = target.dataset.swatchPicker
      const isCore = CORE_TOKEN_KEYS.includes(key as (typeof CORE_TOKEN_KEYS)[number])
      applyTokenColorChange(key, target.value, isCore)
    } else if (target.dataset.swatchHex) {
      const key = target.dataset.swatchHex
      if (isValidHex(target.value)) {
        const isCore = CORE_TOKEN_KEYS.includes(key as (typeof CORE_TOKEN_KEYS)[number])
        applyTokenColorChange(key, target.value, isCore)
      } else {
        target.setAttribute('aria-invalid', 'true')
      }
    }
  })

  app.addEventListener(
    'toggle',
    event => {
      const target = event.target as HTMLElement
      if (target.id === 'palette-tokens-disclosure') {
        tokensOpen = (target as HTMLDetailsElement).open
      } else if (target.id === 'advanced-disclosure') {
        untestedOpen = (target as HTMLDetailsElement).open
      } else if (target.id === 'kb-look-disclosure') {
        lookKeysOpen = (target as HTMLDetailsElement).open
      }
    },
    true,
  )

  document.addEventListener(
    'keydown',
    event => {
      if ((event.ctrlKey || event.metaKey) && !event.shiftKey && !event.altKey && event.key.toLowerCase() === 'k') {
        event.preventDefault()
        if (tab !== 'Settings') selectTab('Settings')
        requestAnimationFrame(() => settingsSearch.focus())
        return
      }
      if (capturingBind) {
        event.preventDefault()
        event.stopPropagation()
        if (event.key === 'Escape') {
          capturingBind = null
          drawSettingsTabContent()
          return
        }
        const token = domKeyToToken(event)
        if (token) commitCapturedKey(token)
        return
      }
      if (event.key === 'Escape' && optGuardWarning) {
        event.preventDefault()
        optGuardWarning = null
        drawOptGuardModal()
        return
      }
      if (event.key === 'Escape' && migrateModalOpen && !vodkaImporting) {
        event.preventDefault()
        migrateModalOpen = false
        drawMigrateModal()
        return
      }
      if (event.key === 'Escape' && logReportModalOpen && !logReportSending) {
        event.preventDefault()
        logReportModalOpen = false
        drawLogReportModal()
        return
      }
      if (event.key === 'Escape' && updateModalOpen && !updateInstalling) {
        event.preventDefault()
        updateModalOpen = false
        drawUpdateUi()
        return
      }
      if (event.key === 'Escape' && moreMenuOpen) {
        event.preventDefault()
        setMoreMenuOpen(false)
        return
      }
      if (event.key === 'Escape' && donateOpen) {
        event.preventDefault()
        setDonateOpen(false)
        return
      }
      if (event.key === 'Escape' && paletteOpen) {
        event.preventDefault()
        setPaletteOpen(false)
        return
      }
      if (
        (event.key === 'Enter' || event.key === ' ') &&
        event.target instanceof HTMLElement &&
        event.target.matches('.ps5-dropzone[data-action="mods-add"]')
      ) {
        event.preventDefault()
        void runAction('mods-add')
        return
      }

    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k') {
      event.preventDefault()
      if (currentHomeMode() === 'easy') {
        config.homeMode = 'advanced'
        syncAppHomeMode()
        void saveConfig()
      }
      settingsTab = 'advanced'
      if (tab !== 'Settings') selectTab('Settings')
      else drawSettingsTabContent()
      el<HTMLInputElement>('setting-search')?.focus()
      return
    }

    if (!(event.target instanceof HTMLElement) || !event.target.closest('.ps5-squircle-bar[role="tablist"], .rs-side-nav[role="tablist"], .top-tabs[role="tablist"], .rail-nav[role="tablist"]')) return
    const tabIds: Tab[] = currentHomeMode() === 'easy' ? ['Play', 'Mods', 'Console'] : TABS.map(t => t.id)
    const index = tabIds.indexOf(tab)
    switch (event.key) {
      case 'ArrowUp':
      case 'ArrowLeft':
        selectTab(tabIds[(index + tabIds.length - 1) % tabIds.length], true)
        break
      case 'ArrowDown':
      case 'ArrowRight':
        selectTab(tabIds[(index + 1) % tabIds.length], true)
        break
      case 'Home':
        selectTab(tabIds[0], true)
        break
      case 'End':
        selectTab(tabIds[tabIds.length - 1], true)
        break
      default:
        return
    }
    event.preventDefault()
  }, true)

  document.addEventListener(
    'mousedown',
    event => {
      if (!capturingBind) return
      const target = event.target as HTMLElement | null
      if (target?.closest('[data-kb-cancel], [data-kb-bind-esc]')) return
      event.preventDefault()
      event.stopPropagation()
      const token = mouseButtonToToken(event.button)
      if (token) commitCapturedKey(token)
    },
    true,
  )

  document.addEventListener(
    'contextmenu',
    event => {
      if (capturingBind) {
        event.preventDefault()
      }
    },
    true,
  )

  document.addEventListener(
    'wheel',
    event => {
      if (!capturingBind || event.deltaY === 0) return
      event.preventDefault()
      event.stopPropagation()
      commitCapturedKey(event.deltaY < 0 ? 'WheelUp' : 'WheelDown')
    },
    { capture: true, passive: false },
  )

  // What may have changed while the launcher was not in front.
  window.addEventListener('focus', () => {
    colorStudio.resetCache()
    void refreshSettings()
    void refreshMfgStatus()
    void lookForGame()
    if (el('discord-rpc-status-line')) void refreshDiscordStatus()
  })
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) return
    colorStudio.resetCache()
    void refreshSettings()
  })
  window.addEventListener('blur', () => {
    if (!gameRuns()) return
    dropFrameRate()
    updateLiveFigures()
  })
}

/* ============================================================================
 * Shell Bootstrap
 * ============================================================================ */

/* ============================================================================
 * UI Scale: the whole page zooms with the window (like a console launcher), so a
 * maximized window on a big screen gets bigger type and controls instead of empty
 * space. Design size 1040x700 = 100 %. A fixed scale can be picked in Appearance.
 * ============================================================================ */

const UI_SCALE_KEY = 'rsstudio.uiScale'
const UI_SCALE_CHOICES: [string, string][] = [
  ['auto', 'Auto'],
  ['0.9', '90%'],
  ['1', '100%'],
  ['1.15', '115%'],
  ['1.3', '130%'],
]
let appliedZoom = 0

function readUiScale(): string {
  try {
    const value = localStorage.getItem(UI_SCALE_KEY)
    return value && UI_SCALE_CHOICES.some(([v]) => v === value) ? value : 'auto'
  } catch {
    return 'auto'
  }
}

function writeUiScale(value: string): void {
  try {
    localStorage.setItem(UI_SCALE_KEY, value)
  } catch {
    // storage unavailable: the choice lasts for this session only
  }
}

async function autoUiZoom(): Promise<number> {
  try {
    const win = getCurrentWindow()
    const [size, factor] = await Promise.all([win.innerSize(), win.scaleFactor()])
    const fit = Math.min(size.width / factor / 1280, size.height / factor / 720)
    return Math.min(1.5, Math.max(0.85, Math.round(fit * 20) / 20))
  } catch {
    return 1
  }
}

async function applyUiScale(): Promise<void> {
  const pref = readUiScale()
  const zoom = pref === 'auto' ? await autoUiZoom() : Number(pref)
  if (!Number.isFinite(zoom) || Math.abs(zoom - appliedZoom) < 0.001) return
  appliedZoom = zoom
  try {
    await getCurrentWebview().setZoom(zoom)
  } catch {
    // outside Tauri (vite dev in a browser): CSS zoom is close enough
    document.documentElement.style.zoom = String(zoom)
  }
}

function renderLanguageControl(): string {
  const current = getLanguagePreference()
  return `<select id="launcher-language" class="select-native" data-language aria-label="Language">${LAUNCHER_LANGUAGES.map(
    ([value, name]) =>
      `<option value="${value}"${value === current ? ' selected' : ''}${value === 'auto' ? '' : ' data-no-i18n'}>${esc(name)}</option>`,
  ).join('')}</select>`
}

function renderUiScaleControl(): string {
  const current = readUiScale()
  return `<div class="segmented" role="radiogroup" aria-label="Interface size">${UI_SCALE_CHOICES.map(
    ([value, label]) =>
      `<button type="button" class="seg-btn" data-ui-scale="${value}" aria-pressed="${value === current}">${label}</button>`,
  ).join('')}</div>`
}

/** What the header was last fitted for: its width and its words. */
let headerFitted = ''

/** The labels are longer in some languages, and so is the version of a test build. The header goes denser step by
 *  step until all of it is inside the window: in French the maximize and close buttons were not.
 *
 *  A width is only true once no transition is running (`is-fitting` turns them off), and with the same width and the
 *  same words the header only ever gets denser. So it always settles: in 0.6.0-test.1 it went round the steps for
 *  ever on PCs with Windows' animation effects off, and its buttons moved away from under the mouse. */
function fitHeader(): void {
  const nav = document.querySelector<HTMLElement>('.top-nav')
  if (!nav) return
  const fits = () => nav.scrollWidth <= nav.clientWidth
  const asked = `${nav.clientWidth} ${nav.textContent}`
  const same = asked === headerFitted
  if (same && fits()) return
  headerFitted = asked
  nav.classList.add('is-fitting')
  for (let step = same ? Number(nav.dataset.dense ?? 0) : 0; step <= 4; step++) {
    nav.dataset.dense = String(step)
    if (fits()) break
  }
  nav.classList.remove('is-fitting')
}

function watchHeader(): void {
  const observer = new ResizeObserver(fitHeader)
  for (const part of document.querySelectorAll('.top-nav, .top-tabs, .top-nav-right')) observer.observe(part)
  // The labels get their own font a moment after the page: the room they need changes, and nothing else does.
  void document.fonts?.ready.then(() => {
    headerFitted = ''
    fitHeader()
  })
}

async function syncWindowMaxState(): Promise<void> {
  try {
    const maximized = await getCurrentWindow().isMaximized()
    const frame = el('app-frame')
    if (frame) frame.classList.toggle('is-maximized', maximized)
    const btn = el<HTMLButtonElement>('win-max-btn')
    if (btn) {
      btn.innerHTML = maximized ? icons.winRestore : icons.winMax
      btn.setAttribute('aria-label', maximized ? 'Restore window' : 'Maximize window')
      btn.title = maximized ? 'Restore' : 'Maximize'
    }
  } catch {
    // Ignore when running outside Tauri window context
  }
}

let donateOpen = false
let donateQrOpen = false

function setDonateOpen(openState: boolean): void {
  donateOpen = openState
  const modal = el('donate-modal')
  const backdrop = el('donate-backdrop')
  if (modal) {
    modal.classList.toggle('is-open', openState)
    modal.setAttribute('aria-hidden', String(!openState))
  }
  if (backdrop) {
    backdrop.classList.toggle('is-open', openState)
  }
  if (!openState) setDonateQrOpen(false)
}

function setDonateQrOpen(openState: boolean): void {
  donateQrOpen = openState
  const modal = el('donate-modal')
  const panel = el('donate-vietqr-panel')
  const row = el('donate-vietqr-row')
  if (modal) modal.classList.toggle('is-qr-open', openState)
  if (panel) panel.hidden = !openState
  if (row) {
    row.classList.toggle('is-expanded', openState)
    row.setAttribute('aria-expanded', String(openState))
  }
}

function mountShell(): void {
  const verShort = shortVer(boot?.appVersion || packageVersion)
  let sidebarCollapsed = false
  try {
    sidebarCollapsed = window.localStorage.getItem('rs-sidebar-collapsed') === '1'
  } catch {
    sidebarCollapsed = false
  }
  const tileMeta: { id: Tab; shortLabel: string; icon: string }[] = [
    { id: 'Setup', shortLabel: 'Optimize', icon: icons.setup },
    { id: 'Settings', shortLabel: 'Settings', icon: icons.settings },
    { id: 'Runtimes', shortLabel: 'Core', icon: icons.runtimes },
    { id: 'Mods', shortLabel: 'Mods', icon: icons.mods },
    { id: 'Marketplace', shortLabel: 'Market', icon: icons.market },
    { id: 'Trophies', shortLabel: 'Trophies', icon: icons.trophies },
    { id: 'Console', shortLabel: 'Log', icon: icons.console },
  ]
  app.innerHTML = `
    <div class="app-frame studio-shell rs-ps5e-shell rs-graphite-shell" id="app-frame" data-tab="${tab}" data-home-mode="${currentHomeMode()}" data-sidebar-collapsed="${sidebarCollapsed}">
      <!-- Collapsible Left Sidebar (Neo-Graphite v1.0) -->
      <aside class="rs-sidebar" aria-label="R&S Studio navigation">
        <div class="rs-brand-lockup">
          <div class="rs-brand-mark-wrap">
            <img src="${rsMarkUrl}" alt="R&amp;S Studio" draggable="false" />
          </div>
          <div class="rs-brand-text">
            <span class="rs-brand-name" data-no-i18n>R&amp;S Studio</span>
            <span class="rs-brand-meta" data-no-i18n>v${esc(verShort)} · NATIVE PC</span>
          </div>
        </div>

        <nav class="ps5-squircle-bar rs-side-nav" role="tablist" aria-orientation="vertical" aria-label="Primary views">
          <button type="button" class="ps5-tile is-game" id="tab-Play" role="tab" data-tab="Play" aria-controls="pane" aria-selected="${tab === 'Play'}" title="Grand Theft Auto VI">
            <span class="ps5-tile-inner">
              <img id="ps5-tile-game-img" src="${rsMarkUrl}" class="is-fallback" alt="GTA VI" draggable="false" />
              <span class="ps5-tile-lbl">Play</span>
            </span>
          </button>

          <button type="button" class="ps5-tile is-vn" id="top-viethoa-pill" data-action="viethoa-jump" title="VietHoa: Install" aria-label="VietHoa: Install">
            <span class="ps5-tile-inner">
              <span class="ps5-vn-dot" hidden></span>
              <span class="ps5-vn-star-box">${VN_STAR_SM_SVG}</span>
              <span class="ps5-tile-lbl">VietHoa</span>
            </span>
          </button>

          <button type="button" class="ps5-tile is-menyoo" id="top-menyoo-pill" data-action="menyoo-jump" title="Menyoo: Install" aria-label="Menyoo: Install">
            <span class="ps5-tile-inner">
              <span class="ps5-vn-dot" hidden></span>
              <span class="rs-menyoo-tile-mark" aria-hidden="true">M</span>
              <span class="ps5-tile-lbl">Menyoo</span>
            </span>
          </button>

          <button type="button" class="ps5-tile is-color" id="side-color-btn" data-action="open-color-studio" title="Color Studio" aria-label="Color Studio">
            <span class="ps5-tile-inner">
              ${icons.palette}
              <span class="ps5-tile-lbl">Color Studio</span>
            </span>
          </button>

          ${tileMeta
            .map(
              item => `
              <button type="button" class="ps5-tile" id="tab-${item.id}" role="tab" data-tab="${item.id}" aria-controls="pane" aria-selected="${tab === item.id}">
                <span class="ps5-tile-inner">
                  ${item.icon}
                  <span class="ps5-tile-lbl">${item.shortLabel}</span>
                  ${item.id === 'Setup' ? '<span class="ps5-badge is-blue" id="nav-badge-setup" hidden>0</span>' : ''}
                  ${item.id === 'Runtimes' ? '<span class="ps5-badge" id="nav-badge-runtimes" hidden>0</span>' : ''}
                  ${item.id === 'Mods' ? '<span class="ps5-badge" id="nav-badge-mods" hidden>0</span>' : ''}
                  ${item.id === 'Marketplace' ? '<span class="ps5-badge" id="nav-badge-market" hidden>0</span>' : ''}
                  ${item.id === 'Console' ? '<span class="dot live ps5-console-dot" id="nav-dot-console" hidden></span>' : ''}
                </span>
              </button>`,
            )
            .join('')}
        </nav>

        <div class="rs-sidebar-foot">
          <button type="button" class="ps5-quick-play" id="ps5-quick-play" data-action="topbar-launch">
            ${icons.play}<span class="rs-quick-play-label">Play game</span>
          </button>
          <div class="rs-sidebar-foot-row">
            <button type="button" class="rs-collapse-btn" id="collapse-btn" data-action="toggle-sidebar" title="Collapse sidebar" aria-label="Collapse sidebar" aria-expanded="${!sidebarCollapsed}">
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M15 18l-6-6 6-6"/><line x1="6" y1="6" x2="6" y2="18"/></svg>
            </button>
            <button type="button" class="rs-replay-btn rs-side-foot-extra" id="replay-intro-btn" data-action="replay-intro" title="Replay 3D Intro" aria-label="Replay 3D Intro">▶</button>
          </div>
        </div>
      </aside>

      <!-- Right Full-Bleed Stage -->
      <div class="rs-stage">
        <div class="ps5-hero-art" id="ps5-hero-art" style="background-image:url('${heroBannerUrl}')" aria-hidden="true"></div>
        <div class="ps5-ambient-stage" style="background-image:url('${heroBannerUrl}')" aria-hidden="true"></div>
        <div class="rs-stage-scrim" aria-hidden="true"></div>
        <span class="reticle tl" aria-hidden="true"></span>
        <span class="reticle tr" aria-hidden="true"></span>
        <span class="reticle bl" aria-hidden="true"></span>
        <span class="reticle br" aria-hidden="true"></span>

        <!-- Floating Topbar -->
        <header class="ps5-sysbar" data-tauri-drag-region>
          <div class="ps5-sys-tabs" data-tauri-drag-region>
            <div class="ps5-mode-switch ps5-sys-mode-switch" role="tablist" aria-label="Interface mode">
              <button type="button" role="tab" class="ps5-mode-btn${currentHomeMode() === 'easy' ? ' is-active' : ''}" aria-selected="${currentHomeMode() === 'easy'}" data-home-mode="easy"><span>Simple</span></button>
              <button type="button" role="tab" class="ps5-mode-btn${currentHomeMode() === 'advanced' ? ' is-active' : ''}" aria-selected="${currentHomeMode() === 'advanced'}" data-home-mode="advanced"><span>Advanced</span></button>
            </div>
          </div>

          <div class="ps5-sys-right">
            <div class="rs-top-lang-wrap" id="rs-top-lang-wrap" title="Language">
              <span class="rs-top-lang-icon" aria-hidden="true">
                <svg class="rs-top-lang-globe" viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="M2 12h20"/><path d="M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z"/></svg>
              </span>
              <select class="rs-top-lang-select" id="rs-top-lang-select" data-language aria-label="Language">
                ${LAUNCHER_LANGUAGES.map(([value, name]) => `<option value="${value}"${value === getLanguagePreference() ? ' selected' : ''}${value === 'auto' ? '' : ' data-no-i18n'}>${esc(name)}</option>`).join('')}
              </select>
              <span class="rs-top-lang-chevron" aria-hidden="true">
                <svg viewBox="0 0 20 20" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><path d="m6 8 4 4 4-4"/></svg>
              </span>
            </div>
            <button type="button" class="rs-top-icon-btn rs-discord-btn" id="rs-discord-pill" data-action="open-link" data-link="discord-invite" title="Discord Community" aria-label="Discord Community">
              <svg viewBox="0 0 24 24" width="17" height="17" fill="currentColor" aria-hidden="true"><path d="M20.317 4.37a19.79 19.79 0 0 0-4.885-1.515.074.074 0 0 0-.079.037c-.21.375-.444.864-.608 1.25a18.27 18.27 0 0 0-5.487 0 12.64 12.64 0 0 0-.617-1.25.077.077 0 0 0-.079-.037A19.736 19.736 0 0 0 3.677 4.37a.07.07 0 0 0-.032.027C.533 9.046-.32 13.58.099 18.057a.082.082 0 0 0 .031.057 19.9 19.9 0 0 0 5.993 3.03.078.078 0 0 0 .084-.028c.462-.63.874-1.295 1.226-1.994.021-.041.001-.09-.041-.106a13.107 13.107 0 0 1-1.872-.892.077.077 0 0 1-.008-.128 10.2 10.2 0 0 0 .372-.292.074.074 0 0 1 .077-.01c3.928 1.793 8.18 1.793 12.062 0a.074.074 0 0 1 .078.01c.12.098.246.198.373.292a.077.077 0 0 1-.006.127 12.299 12.299 0 0 1-1.873.892.077.077 0 0 0-.041.107c.36.698.772 1.362 1.225 1.993a.076.076 0 0 0 .084.028 19.839 19.839 0 0 0 6.002-3.03.077.077 0 0 0 .032-.054c.5-5.177-.838-9.674-3.549-13.66a.061.061 0 0 0-.031-.028zM8.02 15.33c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.956-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.956 2.418-2.157 2.418zm7.975 0c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.955-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.946 2.418-2.157 2.418z"/></svg>
              <span class="dot warn"></span>
            </button>
            <button type="button" class="rs-top-icon-btn" data-action="open-palette" title="Palette Studio" aria-label="Palette Studio">
              ${icons.palette}
            </button>
            <button type="button" class="ps5-donate-btn" id="ps5-donate-btn" data-action="open-donate" title="Support R&S Studio" aria-label="Support R&S Studio">
              <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M19 14c1.49-1.46 3-3.21 3-5.5A5.5 5.5 0 0 0 16.5 3c-1.76 0-3 .5-4.5 2-1.5-1.5-2.74-2-4.5-2A5.5 5.5 0 0 0 2 8.5c0 2.3 1.5 4.05 3 5.5l7 7Z"/></svg>
              <span>Support</span>
            </button>
            <span class="ps5-clock" id="ps5-clock" data-no-i18n>--:--</span>
            <div class="win-controls" aria-label="Window controls">
              <button type="button" class="win-btn" data-action="win-min" title="Minimize" aria-label="Minimize window">${icons.winMin}</button>
              <button type="button" class="win-btn" id="win-max-btn" data-action="win-max" title="Maximize" aria-label="Maximize window">${icons.winMax}</button>
              <button type="button" class="win-btn close" data-action="win-close" title="Close" aria-label="Close window">${icons.winClose}</button>
            </div>
          </div>
        </header>

        <div class="workspace">
          <main class="canvas" id="canvas">
            <div class="canvas-inner">
              <!-- Play Hub Hero (Visible on Play Tab) -->
              <section class="ps5-hub-hero" id="ps5-hub-hero" aria-label="R&S Studio Game Hub">
                <div class="ps5-art-window" aria-hidden="true"></div>
                <div class="ps5-hub-row">
                  <div class="ps5-hub-left">
                    <div class="ps5-hub-badges">
                      <span class="ps5-ver-chip" data-no-i18n>R&amp;S STUDIO v${esc(verShort)} · by rinphetamin</span>
                      <button type="button" class="ps5-status-inline" data-action="rail-status" title="Open Console / Show details">
                        <span class="dot" id="rail-status-dot"></span>
                        <span class="rail-status-text" id="rail-status-text" aria-live="polite">Initializing…</span>
                        <span class="live-chip" id="topbar-live-chip" hidden>
                          <span class="dot live"></span>
                          <span class="live-chip-label" id="topbar-live-label"></span>
                        </span>
                      </button>
                    </div>
                    <h1 class="ps5-hub-title" id="topbar-title" data-no-i18n>Grand Theft Auto VI</h1>
                    <div class="ps5-cta-row">
                      <div class="ps5-play-ring">
                        <button type="button" class="btn primary btn-launch ps5-play-pill" id="topbar-launch" data-action="topbar-launch">
                          ${icons.play}<span>Play game</span>
                        </button>
                      </div>
                      <button type="button" class="btn ps5-sec-pill" id="home-migrate-btn" data-action="open-migrate-modal">
                        ${icons.download}<span>Transfer Data &amp; Mods</span>
                      </button>
                      <div class="ps5-more-wrap">
                        <button type="button" class="ps5-more-btn" id="ps5-more-btn" data-action="toggle-more-menu" aria-haspopup="menu" aria-expanded="false" title="More options" aria-label="More options">•••</button>
                        <div class="ps5-more-menu" id="ps5-more-menu" role="menu" hidden>
                          <button type="button" role="menuitem" data-action="open-color-studio">${icons.palette}<span>Color Studio</span></button>
                          <button type="button" class="ps5-pro-only" role="menuitem" data-action="oneclick-optimize-install">${icons.shieldCheck}<span>1-Click Optimize &amp; Core</span></button>
                          <button type="button" class="ps5-pro-only" role="menuitem" data-process="shaders">${icons.shaders}<span>Prepare Shaders</span></button>
                          <button type="button" class="ps5-pro-only" role="menuitem" data-action="shader-rebuild">${icons.shaders}<span>Rebuild Shaders</span></button>
                          <button type="button" class="ps5-pro-only" role="menuitem" data-action="shader-fix">${icons.setup}<span>Fix Shaders</span></button>
                          <button type="button" class="ps5-pro-only" role="menuitem" data-action="shader-overwrite-zip">${icons.download}<span>Overwrite Shaders (ZIP)…</span></button>
                          <button type="button" class="ps5-pro-only" role="menuitem" data-action="shader-overwrite-dir">${icons.folder}<span>Overwrite Shaders (Folder)…</span></button>
                          <button type="button" class="ps5-pro-only" role="menuitem" data-tab="Setup">${icons.setup}<span>Import saves &amp; settings</span></button>
                          <button type="button" role="menuitem" data-action="open-palette">${icons.palette}<span>Palette Studio</span></button>
                          <button type="button" role="menuitem" data-action="replay-intro">${icons.play}<span>Replay 3D Intro</span></button>
                          <button type="button" role="menuitem" data-action="open-logs">${icons.folder}<span>Open Logs Folder</span></button>
                        </div>
                      </div>
                    </div>
                  </div>
                  <div class="ps5-hub-telemetry" id="play-facts"></div>
                </div>
              </section>

              <!-- Compact Header (Visible on Utility Tabs) -->
              <section class="ps5-sub-header" id="ps5-sub-header" aria-label="Page header">
                <h1 class="ps5-sub-title" id="ps5-sub-title">PC Setup</h1>
                <p class="page-meta" id="topbar-meta"></p>
              </section>

              <div class="update-banner" id="update-banner" role="region" aria-label="R&S Studio update" hidden></div>
              <div class="rs-stage-banner" id="oneclick-progress-panel" aria-label="1-Click Optimization & Core Runtimes" hidden>
                <div class="rs-stage-top">
                  <div class="rs-stage-left">
                    <span class="rs-stage-spinner" aria-hidden="true"></span>
                    <div class="rs-stage-titles">
                      <strong>1-Click Optimization &amp; Core Runtimes</strong>
                      <span id="oneclick-stage-msg">Step 1/3: Checking &amp; installing missing core runtimes…</span>
                    </div>
                  </div>
                  <div class="rs-stage-right">
                    <span class="rs-stage-timer" id="oneclick-pct">…</span>
                  </div>
                </div>
                <div class="rs-stage-track indeterminate" id="oneclick-track" role="progressbar" aria-label="1-Click setup progress">
                  <div class="rs-stage-fill" id="oneclick-fill"></div>
                </div>
              </div>
              <div class="notice" id="notice" role="status" hidden></div>
              <div id="pane" role="tabpanel"></div>
            </div>
          </main>
        </div>
      </div>
    </div>

    <div class="drawer-backdrop" id="drawer-backdrop"></div>
    <aside class="palette-drawer" id="palette-drawer" role="dialog" aria-label="Palette Studio" aria-hidden="true">
      <div class="drawer-head">
        <span class="drawer-head-title">${icons.palette}<span>Palette Studio</span></span>
        <button type="button" class="btn sm icon-only ghost" data-action="close-palette" aria-label="Close Palette Studio">${icons.close}</button>
      </div>
      <div class="drawer-body" id="palette-drawer-body"></div>
      <div class="drawer-foot">
        <button type="button" class="btn sm" id="palette-reset-btn" data-action="palette-reset">Reset</button>
        <button type="button" class="btn sm primary" data-action="palette-copy">${icons.copy}<span>Copy CSS Tokens</span></button>
      </div>
    </aside>

    <div class="donate-backdrop" id="donate-backdrop"></div>
    <section class="donate-modal" id="donate-modal" role="dialog" aria-modal="true" aria-labelledby="donate-modal-title" aria-hidden="true">
      <div class="donate-head">
        <div>
          <h2 class="donate-title" id="donate-modal-title">Support R&amp;S Studio</h2>
          <p class="donate-sub">R&amp;S Studio is completely free and open-source. Voluntary contributions help maintain updates, performance tuning, and the Vietnamese localization.</p>
        </div>
        <button type="button" class="donate-close" data-action="close-donate" aria-label="Close">×</button>
      </div>

      <div class="donate-options">
        <button type="button" class="donate-opt-row" data-action="open-link" data-link="donate-paypal">
          <span class="donate-opt-left">
            <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M7.5 21h-3l2-14.5A2.5 2.5 0 0 1 9 4.5h5.2c2.9 0 4.8 1.5 4.3 4.4-.5 3-2.7 4.6-5.7 4.6H10l-1.1 7.5H7.5z"/><path d="M11 21h-1.8l1.2-8.2h2.4c2.4 0 4.2-1.1 4.8-3.4.9.8 1.3 2 1 3.5-.5 2.8-2.4 4.3-5.2 4.3h-1.6L11 21z"/></svg>
            <strong data-no-i18n>PayPal</strong>
          </span>
          <span class="donate-opt-right" data-no-i18n>paypal.me/rinnin</span>
        </button>

        <button type="button" class="donate-opt-row" data-action="open-link" data-link="donate-momo">
          <span class="donate-opt-left">
            <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="2" y="5" width="20" height="14" rx="2.5"/><path d="M2 10h20"/><path d="M6 15h4"/></svg>
            <strong data-no-i18n>MoMo</strong>
          </span>
          <span class="donate-opt-right">MoMo Wallet (VN)</span>
        </button>

        <button type="button" class="donate-opt-row" id="donate-vietqr-row" data-action="toggle-vietqr" aria-expanded="false" aria-controls="donate-vietqr-panel">
          <span class="donate-opt-left">
            <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 10.5 12 4l9 6.5"/><path d="M5 10.5V19h14v-8.5"/><path d="M9 19v-5h6v5"/></svg>
            <strong>Bank Transfer via VietQR</strong>
          </span>
          <span class="donate-opt-right"><span data-no-i18n>VietinBank</span><span class="donate-chevron" aria-hidden="true">▾</span></span>
        </button>
      </div>

      <div class="donate-qr-panel" id="donate-vietqr-panel" hidden>
        <div class="donate-qr-card">
          <img src="${vietQrRinUrl}" alt="VietQR VietinBank - HO TRAN LONG VU" draggable="false" />
        </div>
        <div class="donate-bank-rows">
          <div class="donate-bank-row">
            <div class="donate-bank-val"><span>Bank:</span> <strong data-no-i18n>VietinBank</strong></div>
          </div>
          <div class="donate-bank-row">
            <div class="donate-bank-val"><span>Account number:</span> <strong data-no-i18n>108881206754</strong></div>
            <button type="button" class="donate-copy-btn" data-action="copy-donate-text" data-copy="108881206754"><span>Copy</span></button>
          </div>
          <div class="donate-bank-row">
            <div class="donate-bank-val"><span>Account holder:</span> <strong data-no-i18n>HO TRAN LONG VU</strong></div>
          </div>
          <div class="donate-bank-row">
            <div class="donate-bank-val"><span>Transfer note:</span> <strong data-no-i18n>Ung ho R&amp;S Studio</strong></div>
            <button type="button" class="donate-copy-btn" data-action="copy-donate-text" data-copy="Ung ho R&amp;S Studio"><span>Copy</span></button>
          </div>
          <p class="donate-bank-hint">Any amount is appreciated — enter it directly in your banking app.</p>
        </div>
      </div>

      <div class="donate-foot">
        <button type="button" class="donate-foot-link" data-action="open-link" data-link="discord-invite">Join Discord Community</button>
        <button type="button" class="donate-foot-link" data-action="open-link" data-link="donate-paypal">Open PayPal Page</button>
      </div>
    </section>

    <div class="rs-update-backdrop" id="update-modal-backdrop"></div>
    <section class="rs-update-modal" id="update-modal" role="dialog" aria-modal="true" aria-labelledby="update-modal-title" aria-hidden="true"></section>

    <div class="rs-update-backdrop rs-log-backdrop" id="log-report-backdrop"></div>
    <section class="rs-update-modal rs-log-modal" id="log-report-modal" role="dialog" aria-modal="true" aria-labelledby="log-report-title" aria-hidden="true"></section>

    <div class="rs-update-backdrop rs-opt-guard-backdrop" id="opt-guard-backdrop"></div>
    <section class="rs-update-modal rs-opt-guard-modal" id="opt-guard-modal" role="dialog" aria-modal="true" aria-labelledby="opt-guard-title" aria-hidden="true"></section>

    <div class="rs-update-backdrop rs-migrate-backdrop" id="migrate-modal-backdrop"></div>
    <section class="rs-update-modal rs-migrate-modal" id="migrate-modal" role="dialog" aria-modal="true" aria-labelledby="migrate-modal-title" aria-hidden="true"></section>`
}

let hardwareAsked = false

/** Once is enough: neither the card nor the processor changes meanwhile. */
async function detectHardware(): Promise<void> {
  if (hardwareAsked) return
  hardwareAsked = true
  try {
    hardware = await invoke<Hardware>('hardware_info')
  } catch (error) {
    hardwareAsked = false
    setNotice(error, true)
    return
  }
  if (tab === 'Play') {
    updateFactsBar()
    updateQuickGraphics()
    updateHardwareProfiles()
    renderPane()
  } else if (tab === 'Settings' && settingsTab === 'upscaling') {
    drawSettingsTabContent()
  }
  const meta = el('topbar-meta')
  if (meta && tab === 'Play') meta.textContent = getTopbarSubtitle()
  void refreshSettingsWarnings()
  void maybeAutoInitializeProfile()
}

async function main(): Promise<void> {
  document.documentElement.dataset.gameRunning = 'false'
  watchDom()
  const hadStoredLang = (() => {
    try {
      return localStorage.getItem('rsstudio.language') !== null
    } catch {
      return false
    }
  })()
  await setLanguage(readLanguagePreference()).catch(() => setLanguage('en'))
  mountShell()
  updatePs5Clock()
  watchHeader()
  const [started, running, benchmark] = await Promise.all([
    invoke<Bootstrap>('bootstrap'),
    invoke<boolean>('game_running').catch(() => false),
    invoke<boolean>('benchmark_available').catch(() => false),
  ])
  boot = started
  config = boot.config
  activeProfileId = config.hardwareProfile || undefined
  if (config.language && config.language !== 'auto' && (!hadStoredLang || getLanguagePreference() === 'auto')) {
    await setLanguage(config.language).catch(() => {})
    document.querySelectorAll<HTMLSelectElement>('select[data-language]').forEach(s => {
      s.value = getLanguagePreference()
    })
  }
  void invoke('set_launcher_language', {
    language: getLanguagePreference(),
  }).catch(() => {})
  definitions = new Map(boot.definitions.map(def => [def.key, def]))
  outsideGame = running === true
  benchmarkAvailable = benchmark === true
  void refreshBenchmark()
  syncAppHomeMode()
  syncGameRunning()

  await Promise.all([
    listen<ProcessStatus>('process-status', ({ payload }) => {
      const wasActive = !!process?.active
      const wasStarting = wasActive && process?.message === NATIVE_STARTING
      process = payload
      if (process.kind === 'play') outsideGame = false
      syncGameRunning()
      if (process.active && !wasActive) {
        resetLiveMetrics(process.kind)
        if (process.kind === 'play') {
          preGameStartedAt = Date.now()
          preGameStage =
            config.launch.engine === 'native'
              ? 'Loading Native PC engine & checking shader cache…'
              : 'Launching game window…'
        }
      }
      // (A first native start makes its files for a long time before there is a game.)
      else if (process.active && wasStarting && process.message !== NATIVE_STARTING) telemetry.startedAt = Date.now()
      if (process.active && process.message.startsWith(NATIVE_FELL_BACK)) {
        setNotice(process.message, true, [{ label: 'Open Logs Folder', action: 'open-logs' }])
      }
      if (!process.active) {
        stopping = false
        nativeProgress = null
        nativeActionSent = null
        telemetry.startedAt = null
        preGameStartedAt = null
        preGameStage = ''
        syncGameRunning()
        updatePreGamePanel()
        updateNativePrepDrawer()
        if (process.failed && process.message) {
          const refined = refineFailureNotice(process.message)
          setNotice(refined.text, true, refined.actions)
        } else {
          setNotice(process.message, process.failed)
        }
        if (process.kind === 'play') {
          void refreshBenchmark()
          void refreshSettings()
          void refreshNrLock()
          if (tab === 'Setup') void refreshSetup()
        }
      }
      updateChrome()
    }),
    listen<LogLine[]>('process-log', ({ payload }) => {
      const currentKind = process?.kind
      let news = false
      const stamped: StoredLogLine[] = payload.map(line => {
        news = ingestLogMetrics(line) || news
        const looksShader =
          currentKind === 'shaders' ||
          /^(?:PROGRESS |programs\s+\d+|containers\s+\d+|DXIL\s+|replaced\s+\d+)/i.test(line.text.trim())
        return {
          ...line,
          category: looksShader ? 'shaders' : 'game',
          timestamp: formatTimestamp(line.at),
        }
      })
      if (process?.kind === 'play' && !document.hasFocus()) dropFrameRate()
      if (news) updateLiveFigures()
      logLines.push(...stamped)
      if (logLines.length > MAX_LOG_LINES) {
        logLines.splice(0, logLines.length - MAX_LOG_LINES)
      }
      updateConsoleFilterCounts()
      if (tab === 'Console') appendConsoleLines(stamped)
    }),
    listen<NativeProgress | null>('native-progress', ({ payload }) => {
      const prevPhase = nativeProgress?.phase
      nativeProgress = payload
      if (!payload || payload.phase !== prevPhase) nativeActionSent = null
      syncGameRunning()
      updateNativePrepDrawer()
      updateTopbarLiveChip()
      updateChrome()
    }),
    listen<RuntimeProgress>('runtime-progress', ({ payload }) => {
      runtimeProgress = payload
      updateTopbarLiveChip()
      if (oneClickBusy) updateOneClickPanel()
      if (starting) updatePreGamePanel()
      if (tab === 'Runtimes') drawRuntimeProgress()
    }),
    listen<UpdateProgress>('update-progress', ({ payload }) => {
      updateProgress = payload
      drawUpdateUi()
    }),
    listen<PlaySessionEnded>('play-session-ended', ({ payload }) => {
      void refreshVietHoa()
  void refreshMenyoo()
      // Always prompt on crash/failure, and after every normal play session
      // (skip only an immediate manual cancel before the game even launched).
      if (payload.failed || !payload.cancelled || payload.durationSecs >= 8) {
        openLogReportModal(payload)
      }
    }),
    listen<DiscordRpcStatus>('discord-rpc-status', ({ payload }) => {
      discordStatus = payload
      updateDiscordStatusLine()
      if (payload.gameRunning !== gameRuns()) void lookForGame()
    }),
    listen<string>('optiscaler-warning', ({ payload }) => {
      if (payload) setNotice(payload, true)
      void refreshOptiStatus()
    }),
  ])

  void refreshDiscordStatus()

  // Real drag-and-drop mod installation on the Mods tab.
  void getCurrentWebview()
    .onDragDropEvent(event => {
      const zone = document.querySelector<HTMLElement>('.ps5-dropzone')
      if (event.payload.type === 'enter' || event.payload.type === 'over') {
        if (tab === 'Mods' && zone) zone.classList.add('is-dragover')
        return
      }
      if (zone) zone.classList.remove('is-dragover')
      if (event.payload.type === 'drop' && tab === 'Mods' && !modsBusy && modList && !modList.gameFolder) {
        const supported = event.payload.paths.filter(p => /\.(zip|dll|asi|lua|luau|dgtex)$/i.test(p))
        if (!supported.length) {
          setNotice('Unsupported file type. Drop a .zip, .dll, .asi, .lua, .luau, or .dgtex file.', true)
          return
        }
        void previewAndStageMod(supported[0])
      }
    })
    .catch(() => {})

  applyThemeToDocument(config.theme)
  wireEvents()
  renderPane()
  updateFactsBar()
  void syncWindowMaxState()
  void applyUiScale()
  window.addEventListener('resize', () => {
    void syncWindowMaxState()
    void applyUiScale()
  })

  if (boot.notice) {
    setNotice(boot.notice + '\n' + boot.configPath, true)
  }

  void refreshReady()
  void refreshGameArtwork()
  void refreshSettings()
  void refreshNrLock()
  void refreshOptiStatus()
  void refreshBindings()
  void refreshVietHoa()
  void refreshMenyoo()
  void loadPs5PresetValues()
  whenIdle('mods', () => void refreshMods())
  whenIdle('marketplace', () => void marketPage.start().catch(error => console.warn('Marketplace updates', error)))
  if (config.paths.larpExe) {
    whenIdle('runtimes', () => void refreshRuntimes(false))
  }
  drawUpdateUi()
  const frameEl = el('app-frame')
  if (frameEl && !gameRuns()) playSignatureSplash(frameEl, rsLogoUrl, heroBannerUrl)
  window.setTimeout(() => {
    whenIdle('update', () => void checkForUpdates(false))
  }, 1200)

  // First start: open PC Setup once so new users see the recommended fixes.
  let setupSeen = true
  try {
    setupSeen = localStorage.getItem('rsstudio.setupSeen') === '1'
    localStorage.setItem('rsstudio.setupSeen', '1')
  } catch {
    // No storage: skip the first-run jump.
  }
  if (!setupSeen) selectTab('Setup')
  else whenIdle('setup', () => void refreshSetup())

  whenIdle('hardware', () => void detectHardware())
}

void main().catch(error => {
  if (el('notice')) {
    setNotice(error, true)
  } else if (app) {
    app.innerHTML = `<div style="padding:24px;color:#fecaca;font-family:system-ui,sans-serif;background:#050814;min-height:100vh"><h2 style="margin:0 0 8px;color:#f87171">R&amp;S Studio Startup Error</h2><pre style="white-space:pre-wrap;font-size:13px;color:#e2e8f0">${esc(error instanceof Error ? error.stack || error.message : String(error))}</pre></div>`
  }
})
