import { AppProvider, useApp } from "./context";
import { Sidebar } from "./components/Sidebar";
import { Toasts } from "./components/Toasts";
import { HomePage } from "./pages/HomePage";
import { GeodePage } from "./pages/GeodePage";
import { ModsPage } from "./pages/ModsPage";
import { AchievementsPage } from "./pages/AchievementsPage";
import { SavesPage } from "./pages/SavesPage";
import { BoomlingsPage } from "./pages/BoomlingsPage";
import { AppearancePage } from "./pages/AppearancePage";
import { SettingsPage } from "./pages/SettingsPage";

function Shell() {
  const { page } = useApp();
  return (
    <div className="flex h-full">
      <Sidebar />
      <main className="flex-1 overflow-y-auto">
        <div className="mx-auto max-w-5xl px-6 py-6 animate-fade-in" key={page}>
          {page === "home" && <HomePage />}
          {page === "geode" && <GeodePage />}
          {page === "mods" && <ModsPage />}
          {page === "achievements" && <AchievementsPage />}
          {page === "saves" && <SavesPage />}
          {page === "boomlings" && <BoomlingsPage />}
          {page === "appearance" && <AppearancePage />}
          {page === "settings" && <SettingsPage />}
        </div>
      </main>
      <Toasts />
    </div>
  );
}

export default function App() {
  return (
    <AppProvider>
      <Shell />
    </AppProvider>
  );
}
