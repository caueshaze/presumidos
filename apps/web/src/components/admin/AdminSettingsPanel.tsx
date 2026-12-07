// @ts-nocheck
type AdminPanelProps = Record<string, any>;

type ThemeMode = "default" | "featured";

function getThemeMode(draft: Record<string, any>): ThemeMode {
  return draft.finalThemeEnabled ? "featured" : "default";
}

export function AdminSettingsPanel(props: AdminPanelProps) {
  const {
    tab,
    adminPools,
    settingsDraft,
    setSettingsDraft,
    recalcAll,
    saveSettings,
    runAdminAction,
    TextArea,
    Button,
    Card,
    Label,
    Select,
    Trophy,
  } = props;

  if (tab !== "settings" || !settingsDraft) return null;

  const themeMode = getThemeMode(settingsDraft);

  const handleThemeChange = (mode: ThemeMode) => {
    setSettingsDraft((v) => (v ? { ...v, finalThemeEnabled: mode === "featured" } : v));
  };

  return (
    <Card className="mt-6">
      <h2 className="text-2xl">Configurações operacionais</h2>
      <p className="mt-1 text-sm text-ink-muted">
        Aparência global, bolão em destaque, avisos para participantes e manutenção avançada.
      </p>

      <div className="mt-5 grid gap-5 md:grid-cols-2">
        <div>
          <Label htmlFor="platform-theme-mode">Tema visual da plataforma</Label>
          <Select
            id="platform-theme-mode"
            value={themeMode}
            onChange={(e) => handleThemeChange(e.target.value as ThemeMode)}
          >
            <option value="default">Padrão Presumidos</option>
            <option value="featured">Bolão em destaque (banner + tema especial)</option>
          </Select>
          <p className="mt-1 text-xs text-ink-muted">
            O tema especial e o banner de destaque são exibidos quando há um bolão selecionado ao lado.
          </p>
        </div>

        <div>
          <Label htmlFor="featured-pool-id">Bolão em destaque</Label>
          <Select
            id="featured-pool-id"
            value={settingsDraft.featuredPoolId ?? ""}
            onChange={(e) =>
              setSettingsDraft((v) => (v ? { ...v, featuredPoolId: e.target.value || null } : v))
            }
          >
            <option value="">Nenhum bolão selecionado</option>
            {(adminPools.data ?? []).map((pool) => (
              <option key={pool.id} value={pool.id}>
                {pool.name} · {pool.eventName}
              </option>
            ))}
          </Select>
          <p className="mt-1 text-xs text-ink-muted">
            Divulga o contexto do bolão no topo do site; as regras de entrada continuam valendo.
          </p>
        </div>

        <div className="md:col-span-2 rounded-2xl border border-mint/20 bg-card/60 p-4">
          <label className="flex items-center gap-2 text-sm font-semibold text-ink">
            <input
              type="checkbox"
              checked={settingsDraft.globalBannerEnabled}
              onChange={(e) =>
                setSettingsDraft((v) => (v ? { ...v, globalBannerEnabled: e.target.checked } : v))
              }
            />
            Exibir aviso global no topo do site
          </label>
          <div className="mt-3">
            <Label htmlFor="global-banner-text">Mensagem do aviso global</Label>
            <TextArea
              id="global-banner-text"
              value={settingsDraft.globalBannerText}
              onChange={(e) =>
                setSettingsDraft((v) => (v ? { ...v, globalBannerText: e.target.value } : v))
              }
              placeholder="Ex.: Palpites do Globo de Ouro abertos até domingo às 20h."
            />
          </div>
        </div>
      </div>

      <div className="mt-5 flex flex-wrap items-center gap-3">
        <Button onClick={() => runAdminAction(() => saveSettings.mutateAsync(settingsDraft))}>
          Salvar configurações
        </Button>
      </div>

      <div className="mt-6 border-t border-mint/15 pt-5">
        <h3 className="text-base font-semibold text-ink">Operações avançadas de pontuação</h3>
        <p className="mt-1 text-xs text-ink-muted">
          Para recalcular uma competição ou premiação específica, acesse Edições → Gerenciar edição. O recálculo global reprocessa todas as edições da plataforma.
        </p>
        <Button
          variant="outline"
          className="mt-3"
          disabled={recalcAll.isPending}
          onClick={() => {
            if (window.confirm("Recalcular a pontuação global de TODAS as edições da plataforma?")) {
              void runAdminAction(() => recalcAll.mutateAsync());
            }
          }}
        >
          <Trophy className="h-4 w-4" />
          {recalcAll.isPending ? "Recalculando..." : "Recalcular tudo (global)"}
        </Button>
      </div>
    </Card>
  );
}
