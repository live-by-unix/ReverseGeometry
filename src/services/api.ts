import { invoke } from "@tauri-apps/api/core";

export interface SteamInstall {
  root: string;
  client_type: string;
}

export interface GameInstall {
  app_id: number;
  name: string;
  installdir: string;
  game_dir: string;
  library_path: string;
  build_id: string | null;
  manifest_id: string | null;
  size_on_disk: number | null;
  last_updated: number | null;
}

export interface GameInfo {
  install: GameInstall;
  gd_version: string | null;
  version_source: string | null;
  executable: string | null;
  running: boolean;
  save_dir: string | null;
  geode_version: string | null;
  geode_installed: boolean;
}

export interface StatusReport {
  steam: SteamInstall | null;
  steam_running: boolean;
  game: GameInfo | null;
  installed_mod_count: number;
  update_count: number;
  backup_count: number;
  proton_selected: string | null;
  app_version: string;
}

export interface GeodeMod {
  id: string;
  name: string;
  description: string;
  about: string | null;
  changelog: string | null;
  featured: boolean;
  download_count: number;
  tags: string[];
  developers: { username: string; display_name: string; is_owner: boolean }[];
  versions: ModVersion[];
  links: { source?: string; homepage?: string; community?: string };
  repository: string | null;
}

export interface ModVersion {
  version: string;
  description: string;
  download_link: string;
  hash: string | null;
  geode: string | null;
  gd: Record<string, unknown>;
  status: string;
  early_load: boolean;
  requires_patching: boolean;
  api: boolean;
  dependencies: { id: string; version?: string }[];
}

export interface IndexPage {
  mods: GeodeMod[];
  total: number | null;
}

export interface InstalledMod {
  id: string;
  name: string;
  version: string;
  author: string;
  description: string;
  geode_req: string | null;
  gd_req: unknown;
  path: string;
  size_bytes: number;
  modified_at: number;
}

export interface CompatReport {
  compatible: boolean;
  gd_ok: boolean;
  geode_ok: boolean;
  gd_requirement: string | null;
  geode_requirement: string | null;
  problems: string[];
}

export interface BackupRow {
  id: number;
  name: string;
  path: string;
  kind: string;
  game_version: string | null;
  file_count: number;
  total_bytes: number;
  created_at: number;
}

export interface BackupManifest {
  format: string;
  created_at: number;
  app_version: string;
  game_version: string | null;
  os: string;
  files: { path: string; size: number; sha256: string }[];
}

export interface AchievementProgress {
  id: string;
  name: string;
  description: string;
  progress: number;
  completed: boolean;
}

export interface GameSaveInfo {
  profile: {
    player_name: string | null;
    player_user_id: number | null;
    player_udid: string | null;
    account_id: number | null;
  };
  achievements: AchievementProgress[];
  achievements_completed: number;
  achievements_total: number;
  raw_size: number;
}

export interface BoomlingsStatus {
  logged_in: boolean;
  username: string | null;
  account_id: number | null;
  player_id: number | null;
  credential_backend: string;
}

export interface ProtonTool {
  name: string;
  path: string;
  version: string | null;
  source: string;
  selected: boolean;
}

export interface Settings {
  theme: string;
  accent: string;
  sidebar_compact: boolean;
  density: string;
  animations: boolean;
  reduced_motion: boolean;
  startup_page: string;
  close_to_tray: boolean;
  check_updates: boolean;
  auto_backup: boolean;
  auto_backup_interval_hours: number;
  backup_count_keep: number;
  steam_path_override: string | null;
  game_path_override: string | null;
  log_level: string;
}

export interface OperationRow {
  operation: string;
  target: string | null;
  status: string;
  detail: string | null;
  created_at: number;
}

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  return invoke<T>(cmd, args ?? {});
}

export const api = {
  getStatus: () => call<StatusReport>("get_status"),
  rescan: () => call<StatusReport>("rescan"),
  getGameInfo: () => call<GameInfo>("get_game_info"),
  getLibraries: () =>
    call<{ path: string; apps: number[] }[]>("get_libraries"),
  launchGame: () => call<string>("launch_game"),

  listIndexMods: (query?: string, featured = false, limit = 50, offset = 0) =>
    call<IndexPage>("list_index_mods", {
      query: query ?? null,
      featuredOnly: featured,
      limit,
      offset,
    }),
  getIndexMod: (id: string) => call<GeodeMod>("get_index_mod", { id }),
  listInstalledMods: () => call<InstalledMod[]>("list_installed_mods"),
  installMod: (modId: string, version?: string) =>
    call<InstalledMod>("install_mod", { modId, version: version ?? null }),
  uninstallMod: (modId: string) => call<void>("uninstall_mod", { modId }),
  setModEnabled: (modId: string, enabled: boolean) =>
    call<void>("set_mod_enabled", { modId, enabled }),
  updateMod: (modId: string) => call<InstalledMod>("update_mod", { modId }),
  checkModCompat: (modId: string) =>
    call<CompatReport>("check_mod_compat", { modId }),
  listModUpdates: () =>
    call<[InstalledMod, ModVersion | null][]>("list_mod_updates"),

  listSaveFiles: () => call<string[]>("list_save_files"),
  createBackup: (name?: string) => call<BackupRow>("create_backup", { name: name ?? null }),
  listBackups: () => call<BackupRow[]>("list_backups"),
  verifyBackup: (id: number) => call<BackupManifest>("verify_backup_cmd", { id }),
  restoreBackup: (id: number, confirm: boolean) =>
    call<string[]>("restore_backup", { id, confirm }),
  deleteBackup: (id: number, confirm: boolean) =>
    call<void>("delete_backup", { id, confirm }),
  importBackup: (path: string) => call<BackupRow>("import_backup", { path }),
  exportBackup: (id: number, destPath: string) =>
    call<string>("export_backup", { id, destPath }),

  getAchievements: () => call<GameSaveInfo | null>("get_achievements"),

  boomlingsStatus: () => call<BoomlingsStatus>("boomlings_status"),
  boomlingsLogin: (username: string, password: string) =>
    call<BoomlingsStatus>("boomlings_login", { username, password }),
  boomlingsLogout: () => call<void>("boomlings_logout"),
  boomlingsDownloadSave: () => call<{ message: string }>("boomlings_download_save"),
  boomlingsUploadSave: () => call<string>("boomlings_upload_save"),

  listProtonTools: () => call<ProtonTool[]>("list_proton_tools"),
  selectProtonTool: (toolName: string | null) =>
    call<void>("select_proton_tool", { toolName }),
  installGeProton: () => call<string>("install_ge_proton"),

  getSettings: () => call<Settings>("get_settings"),
  saveSettings: (settings: Settings) => call<void>("save_settings", { settings }),
  getOperationHistory: (limit = 100) =>
    call<OperationRow[]>("get_operation_history", { limit }),
  exportDiagnostics: () => call<string>("export_diagnostics"),
  checkAppUpdate: () => call<Record<string, string>>("check_app_update"),
};
