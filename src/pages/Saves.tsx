import { PageHead } from "../components/Panel";
import { SavesPane } from "../components/SavesPane";
import { useI18n } from "../i18n";

/** Tela propria dos saves: backup antes de jogar, restaurar e copiar de outra instalacao. */
export function Saves() {
  const { lang } = useI18n();
  const pt = lang === "pt";
  return (
    <div className="page">
      <PageHead
        title="Saves"
        sub={pt ? "Backup automático antes de jogar, restaurar e copiar de outra pasta do jogo." : "Automatic backup before playing, restore, and copy from another game folder."}
      />
      <SavesPane />
    </div>
  );
}
