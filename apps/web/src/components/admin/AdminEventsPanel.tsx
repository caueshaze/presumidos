import { formatKickoff } from "@/lib/utils";
import { AdminBulkImportPanel } from "@/components/admin/AdminBulkImportPanel";
import { AdminManifestPanel } from "@/components/AdminManifestPanel";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { ErrorBanner } from "@/components/ui/field";
import type { AdminEventRecord } from "@/types";

type Props = {
  events: AdminEventRecord[] | undefined;
  isLoading: boolean;
  isError: boolean;
  onApplied: () => void;
  onManage: (eventId: string) => void;
};

export function AdminEventsPanel({
  events,
  isLoading,
  isError,
  onApplied,
  onManage,
}: Props) {
  return (
    <div className="mt-6 space-y-4">
      <AdminBulkImportPanel events={events} onApplied={onApplied} onOpen={onManage} />
      <AdminManifestPanel onApplied={() => void onApplied()} />
      <Card>
        <h2 className="text-xl">Edições do Presumidos</h2>
        <p className="mt-1 text-sm text-ink-muted">
          Selecione uma edição para gerenciar partidas, categorias, palpites, resultados e configurações.
        </p>
      </Card>
      {isLoading ? (
        <Card><p className="text-ink-muted">Carregando edições...</p></Card>
      ) : isError ? (
        <ErrorBanner>Não foi possível carregar as edições.</ErrorBanner>
      ) : (
        events?.map((event: AdminEventRecord) => {
          const historical = event.status === "finished" || (event.endsAt != null && new Date(event.endsAt).getTime() <= Date.now());
          return (
            <Card key={event.id} className="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
              <div>
                <h3 className="text-lg">{event.name}</h3>
                <p className="mt-1 text-sm text-ink-muted">
                  {event.kind === "football" ? "Futebol" : "Evento customizado"} · {event.slug}
                  {event.endsAt ? ` · termina em ${formatKickoff(event.endsAt)}` : " · sem data de término"}
                </p>
                <p className="mt-2 text-sm font-semibold text-mint-dark">
                  {event.archivedAt ? "Arquivado" : historical ? "Encerrado / histórico" : event.status === "draft" ? "Rascunho" : "Em andamento"}
                </p>
                <p className="mt-1 text-xs text-ink-muted">
                  Origem: {event.origin === "system" ? "Padrão Presumidos" : `Criado por @${event.createdByUsername ?? "usuário"}`} · {event.itemCount} perguntas · {event.optionCount} opções · {event.poolCount} pools
                </p>
                <p className="mt-1 text-xs text-ink-muted">
                  Versão publicada: {event.currentVersionNumber ? `V${event.currentVersionNumber}` : "nenhuma"} · {event.workingVersionId ? "revisão pendente" : "sem revisão pendente"}
                </p>
                <p className="mt-1 text-xs text-ink-muted">Atualizado em {formatKickoff(event.updatedAt)}</p>
              </div>
              <div className="flex flex-wrap gap-2">
                <Button size="sm" onClick={() => onManage(event.id)}>
                  Gerenciar edição
                </Button>
              </div>
            </Card>
          );
        })
      )}
    </div>
  );
}

