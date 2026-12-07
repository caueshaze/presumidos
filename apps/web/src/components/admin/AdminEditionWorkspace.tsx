// @ts-nocheck
import { ArrowLeft, Trophy } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { EventBuilderPage } from "@/pages/EventBuilder/Page";
import { KnockoutManagement } from "./admin-matches/KnockoutManagement";
import { MatchEditor } from "./admin-matches/MatchEditor";
import { MatchList } from "./admin-matches/MatchList";
import { AdminPredictionsPanel } from "./AdminPredictionsPanel";
import { AdminScoringPanel } from "./AdminScoringPanel";
import { AdminCustomPredictionsPanel } from "./AdminCustomPredictionsPanel";
import { AdminCustomResultsPanel } from "./AdminCustomResultsPanel";
import { AdminEditionSettingsPanel } from "./AdminEditionSettingsPanel";
import { customSections, footballSections, MetricCard } from "./AdminWorkspacePrimitives";

export function AdminEditionWorkspace({
  event,
  section,
  setSection,
  onBack,
  workspace,
  panelContext,
}: {
  event: any;
  section: string;
  setSection: (next: string) => void;
  onBack: () => void;
  workspace: Record<string, any>;
  panelContext: Record<string, any>;
}) {
  const isFootball = event.kind === "football";
  const sections = isFootball ? footballSections : customSections;
  const activeSection = sections.some((item) => item.id === section) ? section : "overview";
  const activeSectionLabel = sections.find((item) => item.id === activeSection)?.label ?? "Visão geral";
  const historical =
    event.status === "finished" ||
    (event.endsAt != null && new Date(event.endsAt).getTime() <= Date.now());

  const {
    adminMatches, visibleMatches, selectedMatchId, setSelectedMatchId, selectedMatch,
    selectedMatchAudit, matchFilters, setMatchFilters, phaseOptions, groupOptions,
    hasActiveMatchFilters, knockoutMatches, knockoutReleased, setKnockoutReleased,
    knockoutReleasedQuery, handleToggleKnockout, knockoutToggleMsg,
    resultHome, setResultHome, resultAway, setResultAway, penHome, setPenHome, penAway, setPenAway,
    newMatchHome, setNewMatchHome, newMatchAway, setNewMatchAway, newMatchPhase, setNewMatchPhase,
    newMatchDate, setNewMatchDate, newMatchTime, setNewMatchTime, createMatchError,
    createMatchSuccess, showCreateMatchForm, setShowCreateMatchForm, setCreateMatchError,
    editHome, setEditHome, editAway, setEditAway, editPhase, setEditPhase,
    editMatchDate, setEditMatchDate, editMatchTime, setEditMatchTime, scheduleError,
    handleCreateMatch, createMatch, handleToggleFinished, handleSaveResult, recalcMatch,
    handleUpdateSchedule, updateMatchSchedule, handleDeleteMatch, deleteMatch,
    predictionFilters, setPredictionFilters, adminUsers, adminPools, adminPredictions,
    selectedMatchRows, overrideExpiry, setOverrideExpiry, overrideReason, setOverrideReason,
    handleReopenPrediction, revokeReopen, runAdminAction,
    downloadManifest, downloadPackage, publishEventVersion, setEventPoolCreation, setEventTheme,
    handleFinishEvent, finishEvent, handleDeleteEvent, deleteEvent, recalcEvent,
  } = workspace;

  const triggerRecalculateEvent = () =>
    runAdminAction(() => recalcEvent.mutateAsync(event.id));

  const matchProps = {
    knockoutMatches, knockoutReleased,
    setKnockoutReleasedPending: setKnockoutReleased.isPending,
    knockoutReleasedLoading: knockoutReleasedQuery.isLoading,
    onToggleKnockout: handleToggleKnockout,
    matchFilters, setMatchFilters, phaseOptions, groupOptions, visibleMatches,
    hasActiveMatchFilters, selectedMatchId, setSelectedMatchId, selectedMatch,
    auditEntries: selectedMatchAudit.data, resultHome, setResultHome, resultAway, setResultAway,
    penHome, setPenHome, penAway, setPenAway, newMatchHome, setNewMatchHome, newMatchAway,
    setNewMatchAway, newMatchPhase, setNewMatchPhase, newMatchDate, setNewMatchDate, newMatchTime,
    setNewMatchTime, createMatchError, createMatchSuccess, showCreateMatchForm,
    setShowCreateMatchForm, setCreateMatchError, knockoutToggleMsg, editHome, setEditHome,
    editAway, setEditAway, editPhase, setEditPhase, editMatchDate, setEditMatchDate,
    editMatchTime, setEditMatchTime, scheduleError, onCreateMatch: handleCreateMatch,
    createMatchPending: createMatch.isPending, onToggleFinished: handleToggleFinished,
    onSaveResult: handleSaveResult,
    onRecalculate: () =>
      selectedMatch
        ? runAdminAction(() =>
            recalcMatch.mutateAsync({ matchId: selectedMatch.matchRecord.id, eventId: event.id }),
          )
        : undefined,
    onUpdateSchedule: handleUpdateSchedule,
    updateSchedulePending: updateMatchSchedule.isPending,
    onDeleteMatch: handleDeleteMatch,
    deleteMatchPending: deleteMatch.isPending,
  };

  const scheduledCount = (adminMatches.data ?? []).filter(
    (m) => !m.matchRecord.finished && m.matchRecord.homeScore == null,
  ).length;
  const finishedCount = (adminMatches.data ?? []).filter((m) => m.matchRecord.finished).length;

  return (
    <div className="mt-6 space-y-5">
      <Card>
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <div className="flex flex-wrap items-center gap-2 text-xs font-semibold uppercase tracking-[0.14em] text-ink-muted">
              <button type="button" onClick={onBack} className="inline-flex items-center gap-1 text-mint-dark hover:underline">
                <ArrowLeft className="h-3.5 w-3.5" />
                Edições
              </button>
              <span>/</span>
              <span>{event.name}</span>
              <span>/</span>
              <span className="text-ink">{activeSectionLabel}</span>
            </div>
            <div className="mt-2 flex flex-wrap items-center gap-2">
              <h2 className="text-2xl">{event.name}</h2>
              <span className="rounded-pill bg-mint/15 px-3 py-0.5 text-xs font-semibold text-mint-dark">
                {isFootball ? "Futebol" : "Evento customizado"}
              </span>
              <span className="rounded-pill bg-card px-3 py-0.5 text-xs font-semibold text-ink-muted">
                {event.archivedAt ? "Arquivado" : historical ? "Encerrado" : event.status === "draft" ? "Rascunho" : "Ativo"}
              </span>
            </div>
          </div>
          <Button variant="outline" size="sm" onClick={onBack}>
            ← Voltar às edições
          </Button>
        </div>

        <div className="mt-4 flex flex-wrap gap-2">
          {sections.map((item) => (
            <Button
              key={item.id}
              size="sm"
              variant={activeSection === item.id ? "primary" : "outline"}
              onClick={() => setSection(item.id)}
            >
              {item.label}
            </Button>
          ))}
        </div>
      </Card>

      {activeSection === "overview" && (
        <div className="space-y-4">
          <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
            <MetricCard icon={<Trophy className="h-5 w-5" />} label="Bolões" value={event.poolCount} />
            {isFootball ? (
              <>
                <MetricCard icon={<Trophy className="h-5 w-5" />} label="Partidas" value={(adminMatches.data ?? []).length} />
                <MetricCard icon={<Trophy className="h-5 w-5" />} label="Agendadas" value={scheduledCount} />
                <MetricCard icon={<Trophy className="h-5 w-5" />} label="Finalizadas" value={finishedCount} />
              </>
            ) : (
              <>
                <MetricCard icon={<Trophy className="h-5 w-5" />} label="Perguntas" value={event.itemCount} />
                <MetricCard icon={<Trophy className="h-5 w-5" />} label="Opções" value={event.optionCount} />
                <MetricCard
                  icon={<Trophy className="h-5 w-5" />}
                  label="Versão publicada"
                  value={event.currentVersionNumber ? `V${event.currentVersionNumber}` : "Rascunho"}
                />
              </>
            )}
          </div>
          <Card className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
            <div>
              <h3 className="text-lg">Apuração da edição</h3>
              <p className="text-sm text-ink-muted">
                Recalcule os pontos apenas desta edição sem impactar outros bolões ou campeonatos.
              </p>
            </div>
            <Button
              variant="outline"
              disabled={recalcEvent.isPending}
              onClick={() => {
                if (window.confirm(`Recalcular toda a pontuação da edição "${event.name}"?`)) {
                  void triggerRecalculateEvent();
                }
              }}
            >
              {recalcEvent.isPending ? "Recalculando..." : "Recalcular pontuação desta edição"}
            </Button>
          </Card>
        </div>
      )}

      {isFootball && activeSection === "matches" && (
        <div className="grid gap-5 xl:grid-cols-[1.1fr_0.9fr] [&>*]:min-w-0">
          <MatchList {...matchProps} />
          <MatchEditor {...matchProps} />
        </div>
      )}

      {isFootball && activeSection === "knockout" && (
        <div className="space-y-5">
          <KnockoutManagement {...matchProps} />
          <div className="grid gap-5 xl:grid-cols-[1.1fr_0.9fr] [&>*]:min-w-0">
            <MatchList {...matchProps} />
            <MatchEditor {...matchProps} />
          </div>
        </div>
      )}

      {isFootball && activeSection === "predictions" && (
        <AdminPredictionsPanel
          filters={predictionFilters}
          setFilters={setPredictionFilters}
          matches={adminMatches.data}
          users={adminUsers.data}
          pools={adminPools.data}
          predictions={adminPredictions.data}
          selectedMatchRows={selectedMatchRows}
          overrideExpiry={overrideExpiry}
          setOverrideExpiry={setOverrideExpiry}
          overrideReason={overrideReason}
          setOverrideReason={setOverrideReason}
          onReopenPrediction={handleReopenPrediction}
          onRevokeReopen={(overrideId) => runAdminAction(() => revokeReopen.mutateAsync(overrideId))}
        />
      )}

      {isFootball && activeSection === "results" && (
        <div className="space-y-5">
          <div className="grid gap-5 xl:grid-cols-[1.1fr_0.9fr] [&>*]:min-w-0">
            <MatchList {...matchProps} />
            <MatchEditor {...matchProps} />
          </div>
          <AdminScoringPanel {...panelContext} eventId={event.id} eventName={event.name} onRecalculateEvent={triggerRecalculateEvent} recalcEventPending={recalcEvent.isPending} />
        </div>
      )}

      {!isFootball && activeSection === "builder" && (
        <EventBuilderPage embedded embeddedEventId={event.id} />
      )}

      {!isFootball && activeSection === "predictions" && (
        <AdminCustomPredictionsPanel
          eventId={event.id}
          pools={adminPools.data}
          users={adminUsers.data}
        />
      )}

      {!isFootball && activeSection === "results" && (
        <AdminCustomResultsPanel
          eventId={event.id}
          eventName={event.name}
          onRecalculateEvent={triggerRecalculateEvent}
          recalcPending={recalcEvent.isPending}
        />
      )}

      {activeSection === "settings" && (
        <AdminEditionSettingsPanel
          event={event}
          historical={historical}
          onDownloadManifest={downloadManifest}
          onDownloadPackage={downloadPackage}
          onPublish={(eventId, versionId) =>
            void runAdminAction(() => publishEventVersion.mutateAsync({ eventId, versionId }))
          }
          publishPending={publishEventVersion.isPending}
          onSetPoolCreation={(eventId, enabled) =>
            void runAdminAction(() => setEventPoolCreation.mutateAsync({ eventId, enabled }))
          }
          poolCreationPending={setEventPoolCreation.isPending}
          onSetTheme={(eventId, themeKey) =>
            void runAdminAction(() => setEventTheme.mutateAsync({ eventId, themeKey }))
          }
          themePending={setEventTheme.isPending}
          onFinish={handleFinishEvent}
          finishPending={finishEvent.isPending}
          onDelete={handleDeleteEvent}
          deletePending={deleteEvent.isPending}
          onRecalculateEvent={triggerRecalculateEvent}
          recalcPending={recalcEvent.isPending}
        />
      )}
    </div>
  );
}
