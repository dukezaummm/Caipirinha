import { useCallback, useEffect, useState } from "react";
import { CircleCheck, CircleAlert, Folder, FolderOpen, RotateCcw } from "lucide-react";
import { api, quietApi, type GameDirStatus, type PathWhich, type Prefs } from "../api";
import { FRow, Label, PageHead, Pane, Row } from "../components/Panel";
import { Switch } from "../components/Switch";
import { SavesPane } from "../components/SavesPane";
import { CommunityBox } from "../components/Coffee";
import { useI18n } from "../i18n";
import { BANNERS, chosenId, setBanner, useBanner } from "../lib/banners";
import { MyWallpapers } from "../components/MyWallpapers";
import { useLarpPick } from "../lib/useLarpPick";
import { gameProblemText } from "../lib/gameProblem";
import { useStore } from "../state/store";

// creditos: cada projeto de origem com link, uma linha e a licenca (conferidas no repositorio de cada um)

/** Uma pasta do Sobre: nome, para que serve, o caminho, o estado real e as acoes Abrir pasta e Trocar. */
function DirRow({ title, desc, tip, path, loading, ok, state, openLabel, changeLabel, canOpen, onOpen, canChange, onChange }: {
  title: string; desc: string; tip?: string; path: string | null; loading: boolean; ok: boolean; state: string;
  openLabel: string; changeLabel: string; canOpen: boolean; onOpen: () => void; canChange: boolean; onChange: () => void;
}) {
  const bad = !loading && !ok;
  return (
    <div className="dir-row">
      <div className="dir-row-h">
        <b>{title}</b>
        <span className="dir-row-d">{desc}{tip && <> {tip}</>}</span>
      </div>
      {path && <code className="dir-row-p" title={path}>{path}</code>}
      <div className="dir-row-f">
        <span className={`dir-row-s${loading ? "" : ok ? " ok" : " bad"}`} role="status">
          {!loading && (ok ? <CircleCheck size={14} aria-hidden /> : bad ? <CircleAlert size={14} aria-hidden /> : null)}
          <span>{state}</span>
        </span>
        <div className="larp-st-act">
          <button type="button" className="btn sub sm" disabled={!canOpen} onClick={onOpen}><FolderOpen size={13} aria-hidden />{openLabel}</button>
          <button type="button" className="btn sub sm" disabled={!canChange} onClick={onChange}>{changeLabel}</button>
        </div>
      </div>
    </div>
  );
}

export function About() {
  const { t, f } = useI18n();
  const { info, prefs, run, savePrefs, toast, openOnboarding, dismissNotice } = useStore();
  const { pick, picking } = useLarpPick();
  const banner = useBanner();
  const sel = chosenId();
  const bannerName = (b: { id: string; label: string; custom?: boolean }) => (b.custom ? t.about.wall.mine : b.id === "classico" ? t.about.bannerClassic : b.label);
  const [gameSt, setGameSt] = useState<GameDirStatus | null>(null);
  const [pickingGame, setPickingGame] = useState(false);
  const loadGame = useCallback(async () => { setGameSt((await run(api.gameDirStatus)) ?? null); }, [run]);
  useEffect(() => { void loadGame(); }, [loadGame, info?.larp_dir]);
  const gameOk = !!gameSt?.saved_check?.valid;
  // relatorios de crash: so com o webhook na build (sem ele a linha nem aparece)
  const [reports, setReports] = useState(false);
  useEffect(() => { quietApi.reportInfo().then((r) => setReports(r.available), () => setReports(false)); }, []);

  const pickGame = async () => {
    setPickingGame(true);
    const dir = await run(() => api.pickFolder(t.onboard.gamePickTitle));
    if (dir) {
      const c = await run(() => api.checkGameDir(dir));
      if (c?.valid) {
        const r = await run(() => api.setGameDir(c.dir));
        if (r) { setGameSt(r.status); dismissNotice(); toast(t.about.gameDirSaved, "ok"); }
      } else if (c) toast(gameProblemText(c.problem ?? "other", c.missing, t), "warn");
    }
    setPickingGame(false);
  };

  const folders: { which: PathWhich; label: string }[] = [
    { which: "logs", label: t.about.fLogs },
    { which: "sessions", label: t.about.fSessions },
  ];
  const toggles: { key: keyof Pick<Prefs, "close_on_play" | "live_monitor" | "check_updates">; title: string; desc: string }[] = [
    { key: "close_on_play", title: t.about.pClose, desc: t.about.pCloseD },
    { key: "live_monitor", title: t.about.pLive, desc: t.about.pLiveD },
    { key: "check_updates", title: t.about.pCheck, desc: t.about.pCheckD },
  ];

  return (
    <div className="stack">
      <PageHead title={t.about.title} sub={t.about.sub} />
      <div className="panes about-grid">
        {/* ---------- visual: previa grande do banner, miniaturas iguais embaixo, configuracao inicial no rodape ---------- */}
        <div className="col">
          <Pane className="look-pane" label={t.about.look} hint={bannerName(banner)}>
            <div className="banner-hero" style={{ backgroundImage: `url("${banner.src}")`, backgroundPosition: banner.position }} aria-hidden>
              <span className="banner-hero-l">{bannerName(banner)}</span>
            </div>
            <div className="banner-pick" role="radiogroup" aria-label={t.about.banner}>
              {BANNERS.map((b) => (
                <button
                  key={b.id} type="button" role="radio" aria-checked={sel === b.id} title={bannerName(b)}
                  className={`banner-opt${sel === b.id ? " on" : ""}`}
                  onClick={() => setBanner(b.id)}
                >
                  <span className="banner-thumb" style={{ backgroundImage: `url(${b.src})`, backgroundPosition: b.position }} aria-hidden />
                  <span className="banner-name">{bannerName(b)}</span>
                </button>
              ))}
            </div>
            <p className="help-p">{t.about.bannerD}</p>
            <MyWallpapers />
            <div className="pane-end">
              <Row title={t.onboard.aboutRow} desc={t.onboard.aboutRowD}>
                <button type="button" className="btn sub sm" onClick={() => openOnboarding()}>
                  <RotateCcw size={13} aria-hidden />{t.onboard.aboutRun}
                </button>
              </Row>
            </div>
          </Pane>
        </div>

        {/* ---------- pastas + preferencias ---------- */}
        <div className="col">
          <Pane label={t.about.folders} labelId="ab-files">
            {/* 1a linha: a copia do jogo do jogador (caminho, estado da checagem funda, abrir e trocar) */}
            <DirRow
              title={t.about.gameDir} desc={t.about.gameDirD} tip={t.about.gameDirTip}
              path={gameSt?.saved ?? null} loading={!gameSt} ok={gameOk}
              state={!gameSt ? "-" : !gameSt.saved ? t.about.notSet : gameOk ? t.about.gameDirOk
                : gameProblemText(gameSt.saved_check?.problem ?? "other", gameSt.saved_check?.missing ?? null, t)}
              openLabel={t.about.openLarp} changeLabel={t.about.change}
              canOpen={!!gameSt?.saved} onOpen={() => void run(() => api.openPath("game"))}
              canChange={!pickingGame && !!info?.larp_found} onChange={() => void pickGame()}
            />
            {/* 2a linha: a pasta do Caipirinha (build, kit e logs) */}
            <DirRow
              title={t.about.ssDir} desc={t.about.ssDirD}
              path={info?.larp_dir ?? null} loading={!info} ok={!!info?.larp_found}
              state={!info ? "-" : !info.larp_dir ? t.about.notSet : info.larp_found ? t.about.ssDirOk : t.about.larpNotFound}
              openLabel={t.about.openLarp} changeLabel={t.about.change}
              canOpen={!!info?.larp_dir} onOpen={() => void run(() => api.openPath("larp"))}
              canChange={!picking} onChange={() => void pick()}
            />
            <FRow label={t.about.openFolder}>
              <div className="pills">
                {folders.map((x) => (
                  <button key={x.which} type="button" className="pill" onClick={() => void run(() => api.openPath(x.which))}>
                    <Folder size={13} aria-hidden />{x.label}
                  </button>
                ))}
              </div>
            </FRow>
          </Pane>

          <Pane label={t.about.prefs} className="prefs-pane">
            {prefs && toggles.map((x) => (
              <Row key={x.key} title={x.title} desc={x.desc}>
                <Switch on={prefs[x.key]} label={x.title} onChange={(v) => void savePrefs({ [x.key]: v })} />
              </Row>
            ))}
            {prefs && reports && (
              <Row title={t.about.pCrash} desc={t.about.pCrashD}>
                <Switch on={prefs.crash_reports !== false} label={t.about.pCrash} onChange={(v) => void savePrefs({ crash_reports: v })} />
              </Row>
            )}
            <CommunityBox />
          </Pane>

          <SavesPane />
        </div>

        {/* ---------- sistema: versoes e maquina lado a lado, links no rodape ---------- */}
        <Pane className="span">
          <div className="about-sys">
            <div>
              <Label>{t.about.versions}</Label>
              <FRow label={t.about.launcher}><span className="fval">{info?.version ?? "-"}</span></FRow>
              <FRow label={t.about.larp}><span className="fval">{`Caipirinha ${__APP_VERSION__}`}</span></FRow>
            </div>
            <div>
              <Label>{t.about.machine}</Label>
              {info && (
                <>
                  <FRow label={t.about.gpu}><span className="fval">{info.gpu}</span></FRow>
                  <FRow label={t.about.cpu}><span className="fval">{info.cpu} <span className="muted">· {info.threads} {t.about.threads}</span></span></FRow>
                  <FRow label={t.about.memory}><span className="fval">{f.num(info.ram_gb)} {t.units.gb} RAM{info.vram_gb ? <span className="muted"> · {f.num(info.vram_gb)} {t.units.gb} VRAM</span> : null}</span></FRow>
                </>
              )}
            </div>
          </div>
          <div className="about-links">
            <Label>{t.about.credits}</Label>
            <p className="help-p">{t.about.creditsLead}</p>
            <p className="help-p">{t.about.legal}</p>
          </div>
        </Pane>
      </div>
    </div>
  );
}
