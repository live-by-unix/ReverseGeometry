import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, fireEvent, waitFor, within } from "@testing-library/react";

vi.mock("../services/api", () => ({
  api: {
    getSettings: vi.fn().mockResolvedValue({
      theme: "dark",
      accent: "#7c5cff",
      sidebar_compact: false,
      density: "comfortable",
      animations: true,
      reduced_motion: false,
      startup_page: "home",
      close_to_tray: false,
      check_updates: true,
      auto_backup: false,
      auto_backup_interval_hours: 24,
      backup_count_keep: 10,
      steam_path_override: null,
      game_path_override: null,
      log_level: "info",
    }),
    saveSettings: vi.fn().mockResolvedValue(undefined),
    getStatus: vi.fn().mockResolvedValue({
      steam: { root: "/steam", client_type: "native" },
      steam_running: true,
      game: null,
      installed_mod_count: 0,
      update_count: 0,
      backup_count: 0,
      proton_selected: null,
      app_version: "1.0.0",
    }),
    checkAppUpdate: vi.fn().mockRejectedValue(new Error("offline")),
    launchGame: vi.fn(),
    getOperationHistory: vi.fn().mockResolvedValue([]),
    listProtonTools: vi.fn().mockResolvedValue([]),
  },
}));

vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));

import App from "../App";


describe("App shell", () => {
  beforeEach(() => vi.clearAllMocks());

  it("renders sidebar navigation", async () => {
    render(<App />);
    expect(await screen.findByText("ReverseGeometry")).toBeInTheDocument();
    const sidebar = document.querySelector("aside")!;
    for (const label of ["Home", "Geode", "Mods", "Achievements", "Saves", "Boomlings Account", "Appearance", "Settings"]) {
      expect(within(sidebar as HTMLElement).getByText(label)).toBeInTheDocument();
    }
  });

  it("navigates between pages", async () => {
    render(<App />);
    const sidebar = document.querySelector("aside")!;
    fireEvent.click(within(sidebar as HTMLElement).getByText("Appearance"));
    expect(await screen.findByText("Accent color")).toBeInTheDocument();
    fireEvent.click(within(sidebar as HTMLElement).getByText("Settings"));
    await waitFor(() => expect(screen.getByText("General")).toBeInTheDocument());
  });

  it("shows not-found badge when game missing", async () => {
    render(<App />);
    const badges = await screen.findAllByText("Not found");
    expect(badges.length).toBeGreaterThan(0);
    expect(screen.getByText(/Geometry Dash installation not found/)).toBeInTheDocument();
  });

  it("launch button disabled without game", async () => {
    render(<App />);
    const btn = (await screen.findAllByText("Launch Geometry Dash"))[0].closest("button");
    expect(btn).toBeDisabled();
  });
});
