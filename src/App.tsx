import { useEffect, type ComponentType } from "react";
import { useBanner } from "./lib/banners";
import { selftestPath } from "./lib/pdfExport";
import { Dock } from "./components/Dock";
import { LauncherPrompt } from "./components/LauncherPrompt";
import { WallpaperNotice } from "./components/MyWallpapers";
import { QuitAsk } from "./components/QuitAsk";
import { Onboarding } from "./components/Onboarding";
import { Splash } from "./components/Splash";
import { Toasts } from "./components/Toast";
import { TopBar } from "./components/TopBar";
import { I18nProvider } from "./i18n";
import { About } from "./pages/About";
import { Home } from "./pages/Home";
import { Mods } from "./pages/Mods";
import { OptionsEssentials } from "./pages/OptionsLazy";
import { Perf } from "./pages/Perf";
import { Saves } from "./pages/Saves";
import { Updates } from "./pages/Updates";
import { LauncherProvider } from "./state/launcher";
import { StoreProvider, useStore, type Tab } from "./state/store";
import "./App.css";
import "./styles/pages.css";
import "./styles/charts.css";

const PAGES: Record<Tab, ComponentType> = {
  home: Home, perf: Perf, mods: Mods, saves: Saves, opts: OptionsEssentials, updates: Updates, about: About,
  // telas do kit antigo: quem cair nelas volta para o Inicio
  tech: Home, tests: Home, kit: Home, pcsetup: Home, comp: Home, log: Home,
};

function Shell() {
  const { tab, setTab, lang, game, onboardingOpen } = useStore();
  // gancho de teste do PDF (CAIPIRINHA_PDF_SELFTEST): abre o Desempenho, que exporta sozinho
  useEffect(() => { void selftestPath().then((p) => { if (p) setTab("perf"); }); }, [setTab]);
  const Page = PAGES[tab];
  const banner = useBanner();
  return (
    <I18nProvider lang={lang}>
      <div className={`app${game.running ? " game-on" : ""}`}>
        <div className="backdrop" style={{ backgroundImage: `url("${banner.src}")`, backgroundPosition: banner.position }} />
        {onboardingOpen ? <Onboarding /> : (
          <>
            <TopBar />
            <main className="content" id="main">
              <Page key={tab} />
            </main>
            <Dock />
            <LauncherPrompt />
          </>
        )}
        <QuitAsk />
        <Toasts />
        <WallpaperNotice />
        <Splash />
      </div>
    </I18nProvider>
  );
}

export default function App() {
  return (
    <StoreProvider>
      <LauncherProvider>
        <Shell />
      </LauncherProvider>
    </StoreProvider>
  );
}
