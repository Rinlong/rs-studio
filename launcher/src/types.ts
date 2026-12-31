export type Values = Record<string, string>
export type Tab = 'Play' | 'Setup' | 'Settings' | 'Runtimes' | 'Mods' | 'Marketplace' | 'Trophies' | 'Console'

/** Non-blocking hardware/VRAM advisory returned by `audit_settings_warnings`. */
export interface SettingWarning {
  key: string
  current: string
  recommended: string
  severity: 'info' | 'warn' | 'danger' | string
  code: string
  message: string
}

/** A .dll or .asi in the mods folder, as `src-tauri/src/mods.rs` sends it. */
export interface ModRow {
  name: string
  path: string
  kind: 'dll' | 'asi'
  size: number
  enabled: boolean
  /** 1-based load position; null while disabled. */
  position: number | null
}

export interface ModList {
  dir: string
  installRoot: string
  allOff: boolean
  envOff: boolean
  /** Set when the mods folder is inside the game folder, which is never written to. */
  gameFolder: string | null
  mods: ModRow[]
  viseReady: boolean
  viceHookReady: boolean
  viceHookDisabled: boolean
  viseMissing: string[]
  viceHookMissing: string[]
  modCoreMissing: string[]
  canSelfRepairModCore: boolean
  scriptsCount: number
  texturesCount: number
  visePlugins: string[]
  conflictingMods?: string[]
  proxyLocations: string[]
  hostLocations: string[]
}

export interface GameFolderConflictInfo {
  kind: 'strayExeInAncestor' | 'launcherInsideGameFolder' | 'launcherMixedInGameRoot'
  conflictDir: string
  runtimeDir: string
  suggestedTarget: string
  summary: string
}

export interface AutoFixConflictReport {
  kind: 'strayExeInAncestor' | 'launcherInsideGameFolder' | 'launcherMixedInGameRoot'
  relaunchRequired: boolean
  newDir: string | null
  isolatedFile: string | null
  filesCopied: number
  summary: string
}

export interface ModCoreRepairReport {
  restored: string[]
  stillMissing: string[]
  downloaded: boolean
  list: ModList
}

export interface InstallPackageReport {
  installedFiles: string[]
  skipped: string[]
  patchedAsi: string[]
  undoId?: string | null
  list: ModList
}

export interface ModPreviewItem {
  source: string
  destination: string
  exists: boolean
  action: 'install' | 'replace' | 'merge' | 'keep-existing'
}

export interface ModPackagePreview {
  sourceName: string
  targetMode: 'native' | 'classic'
  items: ModPreviewItem[]
  skipped: string[]
  dependencies: string[]
  conflicts: string[]
}

export interface ProxyActionReport {
  undoId: string
  moved: string[]
  list: ModList
}

export interface LogReportPreview {
  sessionId: string
  engine: string
  perfSummary: string
  sessionStatus: string
  files: string[]
  archiveName: string
  sizeBytes: number
}

export interface VietHoaStatus {
  dllEnabled: boolean
  repair: boolean
  updateAvailable: boolean
  installedVersion: string
  reason: string
  sessionState: 'unknown' | 'error' | 'missing' | 'confirmed' | 'disabled' | 'partial' | 'ambiguous'
  alternate: boolean
  packageAvailable: boolean
  installed: boolean
  enabled: boolean
  dllName: string
  packDir: string
  dtxCount: number
  hasFont: boolean
  stringCount: number
  versionLabel: string
}

export interface VietHoaSyncResult {
  updated: boolean
  status: VietHoaStatus
}

export interface MenyooStatus {
  packageAvailable: boolean
  installed: boolean
  enabled: boolean
  dllEnabled: boolean
  legacyDxgi: boolean
  repair: boolean
  reason: string
  dllName: string
  versionLabel: string
  cardCount: number
  hasViLocale: boolean
}

export interface HardwareProfileReply {
  values: Values
  config: Config
  console: string
}
export type ProcessKind = 'play' | 'shaders' | 'profile'
export interface AudioOutput {
  id: string
  name: string
}

export type SettingsTab =
  | 'graphics'
  | 'upscaling'
  | 'raytracing'
  | 'hdrfx'
  | 'color'
  | 'world'
  | 'interface'
  | 'sound'
  | 'keybinds'
  | 'game'
  | 'advanced'
  | 'debug'
export type SprintMode = 'click' | 'hold' | 'tap' | 'holda'
export type PromptStyle = 'auto' | 'keys' | 'xbox' | 'playstation'
export type AutoCenterMode = 'auto' | 'off' | 'on'
export type LogFilter = 'all' | 'game' | 'shaders'
export type PresetId = 'ps5pro' | 'sunset' | 'ember' | 'obsidian' | 'paper' | 'zinc' | 'chalk' | 'ink'
export type BackendPresetId = 'ps5pro' | 'sunset' | 'ember' | 'obsidian' | 'paper' | 'zinc' | 'chalk'

export interface Paths {
  gameDir: string
  larpExe: string
  dataDir: string
  cacheDir: string
  bindings: string
  shaderReplace: string
}

export interface LaunchOptions {
  engine: string
  console: string
  resolution: string
  skipIntro: boolean
  streamBudget: number | null
  cardBudget: number | null
  keptMipsMb: number | null
  texturePolicy: string | null
  quadPrewarm: boolean
  rainBarriers: string | null
  ultimateEdition: boolean
  viceCityPack: boolean
  dlssPreset: string
  dlssInt8: string
  rt: string
  mipBias: number | null
  subrenderWorkers: number
  cpuProfile: string
  lazyPipelines: boolean
  perfOverlay: boolean
  hidePipelineBanner: boolean
  keyboardMouse: boolean
  ultrawide: boolean
  allowTearing: boolean
  vsync: boolean
  asyncCompute: boolean
  weatherFix: boolean
  dsTriggers: boolean
  dsTriggerStrength: string
  dsLightbar: string
  xboxLed: string
  dsHaptics: boolean
  dsSpeaker: boolean
  dsPoliceRadio: boolean
  dsPs5Feel: string
  dsHapticsGainDb: number | null
  dsSpeakerGainDb: number | null
  dsHapticsLog: boolean
  dstorageCacheGb: number | null
  useMfgUnlocker: boolean
  mfgUnlocker: string
  /** What DLSS Frame Generation is told of the camera: `real` or `projection`. */
  fgCamera: string
  /** Raw shadow reconstruction mode: `off`, `sun`, or `both`. */
  rawShadows: string
  /** Alpha-tested sun leaf shadows. */
  sunLeafShadows: boolean
  /** RT Ultra denoiser preset: `off`, `crisp`, `max`, or `raw`. */
  rtUltra: string
  /** Upgrade plain trilinear mip samplers to 16× anisotropic. */
  anisoAll: boolean
  /** Tile-aware shared-memory RCAS sharpening pass. */
  rcasTiled: boolean
  /** Lighting split mode: `auto`, `on`, or `off`. */
  lightingSplit: string
  /** Async BVH builds mode: `auto`, `on`, or `off`. */
  asyncBvhBuilds: string
  /** Performance & GPU timing telemetry: `standard` (mandatory default) or `detailed`. */
  perfTelemetry: string
  /** Keep CPU job-system optimizations (`LARP_MODS_KEEP_JOB_HOOKS=1`) even when third-party mods are enabled. */
  keepModJobHooks: boolean
  optimizationsReviewed: boolean
  /** Enforces pre-launch safe VRAM, worker, and `settings.ini` healing guards (default true). */
  coreLock: boolean
  /** Native: include moving objects in far ray-traced reflections (`LARP_RT_FAR_OBJECTS`). */
  rtFarObjects: boolean
  /** Native: Steady Indirect Light (`LARP_STEADY_INDIRECT_LIGHT`). Off by default. */
  steadyLight: boolean
  steadyLightReviewed: boolean
  /** Sharp Sun & Night Shadows (`LARP_SHADOW_FIX`). */
  sharpShadows: boolean
  /** Classic AMD RX 6000 foliage outline fix (`LARP_KILLS_GO_ON=all`). */
  amdFoliageFix: boolean
  /** Fog filter override (`LARP_FOG_FILTER`): `default`, `off`, or `on`. */
  fogFilter: string
  /** Force Ray Reconstruction & Max Ray Tracing even below 10 GB VRAM (`LARP_RR_FORCE=1`). */
  rrForce: boolean
  /** DLSS Ray Reconstruction preset (`LARP_DLSS_RR_PRESET` / `LARP_RR_PRESET`). */
  rrPreset: string
  /** Optional `LARP_*` / `RS_*` environment overrides from the Debug tab (one per line). */
  debugVars?: string
  /** OptiScaler v10 + dlssg-to-xefg Intel XeSS Multi-Frame Generation (2x–6x). */
  optiscalerXefg?: boolean
  optiscalerXefgMultiplier?: number
  /** MFG-Unlocker XeMFG standalone mode. */
  xemfgStandalone?: boolean
  /** Fast startup (`LARP_FAST_STARTUP`). */
  fastStartup?: boolean
  /** RDNA2 shadow fix (`LARP_RDNA2_BENT_CONES` / `LARP_RDNA2_NIGHT_SHADOWS`). */
  rdna2ShadowFix?: boolean
  /** FG engine used by `dlssg_sm86.dll`: `default`, `dlss`, or `xess`. */
  dlssInt8FgEngine?: string
  /** Optional explicit frame cap (`LARP_FRAME_CAP`). */
  frameCap?: number | null
  /** Xbox impulse triggers (`LARP_IMPULSE_TRIGGERS`). */
  xboxTriggers?: boolean
  /** Controller menu chord toggle (`off` or `on`). */
  padMenu?: string
  /** Allow pre-release / dev launcher updates. */
  allowDevUpdates?: boolean
  /** Record in-game achievements and show unlock popups (`LARP_ACHIEVEMENTS=1`). */
  trophies: boolean
  /** Achievement popup size (`small`, `normal`, or `large`). */
  trophySize: string
  /** Achievement popup screen position. */
  trophyPlace: string
  /** Achievement unlock chime volume (`off`, `low`, `normal`, or `high`). */
  trophyVolume: string
  /** Show 25%/50%/75% milestone popups (`LARP_ACHIEVEMENT_PROGRESS=1`). */
  trophyProgress: boolean
}

export interface PlaySessionEnded {
  failed: boolean
  cancelled: boolean
  message: string
  durationSecs: number
}

export interface SendLogReportResult {
  sent: boolean
  archivePath: string
  sizeBytes: number
  summaryLine: string
  statusCode: number | null
  error: string | null
}

export interface Theme {
  preset: string
  colors: Values
}

export interface DiscordRpcConfig {
  enabled: boolean
  clientId: string
  configUrl?: string
  showActivity: boolean
}

export interface DiscordRpcStatus {
  state: 'starting' | 'disabled' | 'needs-app-id' | 'waiting' | 'connected'
  message: string
  appIdSource: 'custom' | 'built-in' | 'server' | null
  details: string | null
  activityState: string | null
  startedAt: number | null
  gameRunning: boolean
  telemetryAvailable: boolean
  onMission: boolean
  coords: [number, number, number] | null
  region: string | null
  travel: string | null
  regionsFile: string
}

export interface Config {
  paths: Paths
  launch: LaunchOptions
  theme: Theme
  discord?: DiscordRpcConfig
  language?: string
  hardwareProfile?: string
  homeMode?: 'easy' | 'advanced'
  initialProfileApplied?: boolean
}

export interface Definition {
  key: string
  label: string
  description: string
  choices: string[]
  defaultDetail: string | null
  advanced: boolean
  launchOnly: boolean
}

export interface Bootstrap {
  appVersion: string
  config: Config
  configPath: string
  defaultLaunch: LaunchOptions
  definitions: Definition[]
  notice: string | null
}

export interface UpdateInfo {
  currentVersion: string
  latestVersion: string
  updateAvailable: boolean
  isHotfix?: boolean
  currentBuildId?: string
  latestBuildId?: string | null
  releaseName: string
  releaseUrl: string
  notes: string
  assetUrl: string | null
  assetSize: number | null
  checksumsUrl: string | null
  source?: string
}

export interface UpdateProgress {
  stage: string
  message: string
  bytes: number
  total: number | null
}

export interface CpuProfileValues {
  workers: number
  asyncCompute: boolean
}

export interface CpuProfile extends CpuProfileValues {
  id: string
  label: string
}

export interface SupportBundle {
  text: string
  savedTo: string
}

export interface Hardware {
  displayWidth: number | null
  displayHeight: number | null
  gpu: string | null
  vramBytes: number | null
  vramBudgetBytes: number | null
  estimatedVramMib?: number | null
  ramBytes: number | null
  logicalCores: number
  os: string
  cpu: { name: string | null; hybrid: boolean | null; x3d: boolean; logicalCores: number }
  cpuAuto: { profile: string | null; values: CpuProfileValues; reason: string }
  cpuProfiles: CpuProfile[]
}

export interface ProcessStatus {
  kind: ProcessKind
  active: boolean
  message: string
  done: number | null
  total: number | null
  failed: boolean
}

export interface NativeProgress {
  phase: 'prepare' | 'waiting'
  title: string
  about: string
  stepLine: string
  countLine: string
  doingLine: string
  percent: number
  indeterminate: boolean
  canPlayNow: boolean
  playLabel: string
  playAbout: string
  begins: boolean
  hastens: boolean
}

export interface LogLine {
  source: string
  text: string
  /** When it came, in milliseconds since 1970: while a game is in front the page gets its lines later. */
  at?: number
}

export interface StoredLogLine extends LogLine {
  category: 'game' | 'shaders'
  timestamp: string
}

export interface Package {
  id: string
  title: string
  detail: string
  folder: string
  status: 'Verified' | 'Installed' | 'Missing'
  missing: string[]
  mismatched: string[]
}

export interface RuntimeProgress {
  id: string
  message: string
  bytes: number
  total: number | null
}

export interface PathCheckState {
  state: 'ok' | 'missing' | 'optional' | 'error'
  detail: string
}

export interface ShaderStats {
  translated: number | null
  total: number | null
  cached: number | null
  pipelines: number | null
}

export interface LiveTelemetry {
  startedAt: number | null
  fps: number | null
  frameMs: number | null
}

export interface Bindings {
  sensitivity: number
  nativeAim: boolean
  aimSensitivity: number
  invertY: boolean
  menuMouse: boolean
  prompts: PromptStyle
  keyboardDriving: boolean
  vehicleAutoCenter: AutoCenterMode
  nativeActions: boolean
  wheelWeaponSwitch: boolean
  sprintMode: SprintMode
  keys: Record<string, string[]>
  /** Lines the game's own menus write (Walk, WalkScale, Horn, ...): sent back as they came. */
  others: [string, string][]
}

export interface BindingsPayload {
  path: string
  exists: boolean
  bindings: Bindings
}

export interface NativeState {
  folder: string
  missing: string[]
  running: boolean
  made: boolean
  madeBytes: number
  pipelineBytes: number
  freeBytes: number | null
}

/** Whether a start finds the file with which the native engine makes 3x and 4x on an RTX 40. */
export interface MfgStatus {
  found: boolean
  path: string | null
  /** NVIDIA Streamline is there, without which a start does not use the file. */
  streamline: boolean
}

export interface SetupCheck {
  id: string
  title: string
  status: 'ok' | 'warn' | 'bad' | 'info'
  detail: string
  fix?: string | null
  admin: boolean
  reboot: boolean
  /** Game files: a folder near the chosen one that holds all of them. */
  folder?: string | null
}

export interface SaveSource {
  dataDir: string
  label: string
  slots: number
  newest: number
}

export interface VodkaImportOptions {
  saves: boolean
  settings: boolean
  bindings: boolean
  launcherOptions: boolean
  mods: boolean
}

export interface VodkaProfilePreview {
  found: boolean
  autoDetected: boolean
  sourceDir: string
  dataDir: string
  sameAsCurrent: boolean
  saveSlots: number
  saveFiles: number
  saveBytes: number
  hasSettingsIni: boolean
  hasBindingsIni: boolean
  bindingsPath: string | null
  hasLauncherConfig: boolean
  detectedGameDir: string | null
  detectedCacheDir: string | null
  detectedOptionsSummary: string
  modsCount: number
  runtimeDir: string | null
}

export interface VodkaImportReport {
  filesCopied: number
  backupPath: string
  importedSections: string[]
  config: Config
}

export interface OptiScalerStatus {
  enabled: boolean
  multiplier: number
  ready: boolean
  missingRuntimes: string[]
  blockedByFile: string | null
  backupExists: boolean
  activeDir: string
}

export interface OptimizeHeavyRtReply {
  values: Values
  config: Config
  changes: string[]
}
