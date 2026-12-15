import type { ComponentType } from "react";
import { Activity, Download, Info, Play, Puzzle, Save, SlidersHorizontal } from "lucide-react";
import { useI18n } from "../i18n";
import { useLauncher } from "../state/launcher";
import { useStore, type Tab } from "../state/store";

type Icon = ComponentType<{ size?: number; "aria-hidden"?: boolean }>;
const NAV: [Tab, Icon][] = [
  ["home", Play], ["perf", Activity], ["mods", Puzzle], ["saves", Save], ["opts", SlidersHorizontal], ["updates", Download], ["about", Info],
];

export function Dock() {
  const { t } = useI18n();
  const { tab, setTab, modUpdates } = useStore();
  const { available: launcherNew } = useLauncher();
  // so o launcher novo acende o ponto: versoes oficiais do LARP nao sao oferecidas aqui (Kit > Versao do LARP)
  const hasUpdate = !!launcherNew;
  return (
    <nav className="dock" aria-label={t.nav.label}>
      {NAV.map(([id, Ico]) => {
        const label = t.nav[id];
        return (
          <button
            key={id} type="button" className={`dock-btn${tab === id ? " active" : ""}`}
            onClick={() => setTab(id)} data-tip={label} aria-label={label} aria-current={tab === id ? "page" : undefined}
          >
            <Ico size={18} aria-hidden />
            {id === "updates" && hasUpdate && <span className="dock-pip" aria-hidden />}
            {id === "mods" && modUpdates.length > 0 && <span className="dock-pip" aria-hidden />}
          </button>
        );
      })}
    </nav>
  );
}
