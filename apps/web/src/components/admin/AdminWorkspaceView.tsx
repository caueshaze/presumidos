// @ts-nocheck
import { CheckCircle2, Clock3, Eye, EyeOff, Flag, Lock, Send, TimerReset, Trophy, Users } from "lucide-react";
import { PageShell } from "@/components/PageShell";
import { formatKickoff } from "@/lib/utils";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { ErrorBanner } from "@/components/ui/field";
import { AdminEventsPanel } from "@/components/admin/AdminEventsPanel";
import { AdminEditionWorkspace } from "@/components/admin/AdminEditionWorkspace";
import { AdminArtistsPanel } from "@/components/admin/AdminArtistsPanel";
import { AdminAuditPanel } from "@/components/admin/AdminAuditPanel";
import { AdminPoolsPanel } from "@/components/admin/AdminPoolsPanel";
import { AdminReportsPanel } from "@/components/admin/AdminReportsPanel";
import { AdminSettingsPanel } from "@/components/admin/AdminSettingsPanel";
import { AdminUsersPanel } from "@/components/admin/AdminUsersPanel";
import { MetricCard, tabs } from "./AdminWorkspacePrimitives";

export function AdminWorkspaceView({ workspace }: { workspace: Record<string, any> }) {
  const {
    panelContext, tab, setTab, selectedEventId, editionSection, openEdition, setEditionSection,
    closeEdition, error, overview, adminEvents,
  } = workspace;
  const selectedEvent = adminEvents.data?.find((item: any) => item.id === selectedEventId) ?? null;
  return (
    <PageShell className="max-w-[1280px]">
      <div className="rounded-[28px] border border-mint/20 bg-[radial-gradient(circle_at_top_left,rgba(130,207,255,0.22),transparent_35%),linear-gradient(180deg,rgba(255,255,255,0.96),rgba(248,255,252,0.92))] p-5 shadow-card dark:border-mint/15 dark:bg-[radial-gradient(circle_at_top_left,rgba(79,206,159,0.18),transparent_34%),radial-gradient(circle_at_86%_16%,rgba(95,176,230,0.14),transparent_30%),linear-gradient(180deg,rgba(22,33,30,0.96),rgba(12,20,18,0.92))] sm:p-6">
        <div className="flex flex-col gap-4 lg:flex-row lg:items-end lg:justify-between">
          <div>
            <p className="text-sm font-semibold uppercase tracking-[0.22em] text-mint-dark">
              Console Admin
            </p>
            <h1 className="mt-2 font-heading text-3xl text-ink sm:text-4xl">
              Operação profissional do bolão
            </h1>
            <p className="mt-2 max-w-3xl text-sm text-ink-muted">
              Edições, catálogo, bolões, usuários, denúncias, auditoria e configurações em uma única superfície.
            </p>
          </div>
        </div>

        <div className="mt-5 flex flex-wrap gap-2">
          {tabs.map((item) => (
            <Button
              key={item.id}
              variant={tab === item.id ? "primary" : "outline"}
              size="sm"
              onClick={() => setTab(item.id)}
            >
              {item.label}
            </Button>
          ))}
        </div>
      </div>

      {error && (
        <div className="mt-5">
          <ErrorBanner>{error}</ErrorBanner>
        </div>
      )}

      {tab === "overview" && (
        <div className="mt-6 grid gap-4 lg:grid-cols-4">
          <MetricCard icon={<Trophy className="h-5 w-5" />} label="Edições ativas" value={overview.data?.activeEvents ?? "-"} />
          <MetricCard icon={<Clock3 className="h-5 w-5" />} label="Total de edições" value={overview.data?.totalEvents ?? "-"} />
          <MetricCard icon={<Flag className="h-5 w-5" />} label="Bolões" value={overview.data?.poolCount ?? "-"} />
          <MetricCard icon={<Users className="h-5 w-5" />} label="Usuários" value={overview.data?.userCount ?? "-"} />
          <MetricCard icon={<CheckCircle2 className="h-5 w-5" />} label="Palpites" value={overview.data?.predictionCount ?? "-"} />
          <MetricCard icon={<Lock className="h-5 w-5" />} label="Usuários bloqueados" value={overview.data?.blockedUserCount ?? "-"} tone="danger" />
          <MetricCard icon={<Send className="h-5 w-5" />} label="Denúncias abertas" value={overview.data?.openReportsCount ?? "-"} />

          <Card className="lg:col-span-4">
            <h2 className="text-xl">Atividades recentes</h2>
            <div className="mt-3 space-y-3">
              {overview.data?.activityFeed.map((item: any) => (
                <div key={item.id} className="rounded-lg border border-mint/15 bg-card/75 px-4 py-3">
                  <p className="font-semibold text-ink">{item.label}</p>
                  <p className="mt-1 text-xs uppercase tracking-[0.14em] text-ink-muted">
                    {item.action} · {formatKickoff(item.at)}
                  </p>
                </div>
              ))}
            </div>
          </Card>
        </div>
      )}

      {tab === "catalog" && <AdminArtistsPanel />}
      {tab === "events" && (
        selectedEvent ? (
          <AdminEditionWorkspace
            event={selectedEvent}
            section={editionSection}
            setSection={setEditionSection}
            onBack={closeEdition}
            workspace={workspace}
            panelContext={panelContext}
          />
        ) : (
          <AdminEventsPanel
            events={adminEvents.data}
            isLoading={adminEvents.isLoading}
            isError={adminEvents.isError}
            onApplied={() => void adminEvents.refetch()}
            onManage={(eventId) => openEdition(eventId)}
          />
        )
      )}

      <AdminUsersPanel {...panelContext} />

      <AdminPoolsPanel {...panelContext} />

      <AdminReportsPanel {...panelContext} />

      <AdminAuditPanel {...panelContext} />

      <AdminSettingsPanel {...panelContext} />

    </PageShell>
  );
}
