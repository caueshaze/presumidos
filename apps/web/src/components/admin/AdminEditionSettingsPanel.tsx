import { useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { EditionThemeSelector } from "@/components/EditionThemeSelector";
import { formatKickoff } from "@/lib/utils";
import type { AdminEventRecord } from "@/types";

type Props = {
  event: AdminEventRecord;
  historical: boolean;
  onDownloadManifest: (eventId: string, slug: string) => void | Promise<void>;
  onDownloadPackage: (eventId: string, slug: string) => void | Promise<void>;
  onPublish: (eventId: string, versionId: string) => void | Promise<void>;
  publishPending: boolean;
  onSetPoolCreation: (eventId: string, enabled: boolean) => void | Promise<void>;
  poolCreationPending: boolean;
  onSetTheme: (eventId: string, themeKey: string | null) => void | Promise<void>;
  themePending: boolean;
  onFinish: (eventId: string, name: string) => void | Promise<void>;
  finishPending: boolean;
  onDelete: (event: AdminEventRecord) => void | Promise<void>;
  deletePending: boolean;
  onRecalculateEvent: () => void | Promise<unknown>;
  recalcPending: boolean;
};

export function AdminEditionSettingsPanel({
  event,
  historical,
  onDownloadManifest,
  onDownloadPackage,
  onPublish,
  publishPending,
  onSetPoolCreation,
  poolCreationPending,
  onSetTheme,
  themePending,
  onFinish,
  finishPending,
  onDelete,
  deletePending,
  onRecalculateEvent,
  recalcPending,
}: Props) {
  const [themeKey, setThemeKey] = useState(event.themeKey ?? "");
  useEffect(() => {
    setThemeKey(event.themeKey ?? "");
  }, [event.id, event.themeKey]);

  return (
    <div className="space-y-4">
      <Card>
        <h2 className="text-xl">Identidade visual da edição</h2>
        <p className="mt-1 text-sm text-ink-muted">
          Escolha o tema contextual aplicado automaticamente ao acessar esta edição ou qualquer bolão vinculado a ela.
        </p>
        <div className="mt-4 space-y-3">
          <EditionThemeSelector value={themeKey} onChange={setThemeKey} />
          <Button
            size="sm"
            disabled={themePending}
            onClick={() => void onSetTheme(event.id, themeKey || null)}
          >
            {themePending ? "Salvando tema..." : "Salvar tema da edição"}
          </Button>
        </div>
      </Card>

      <Card>
        <h2 className="text-xl">Ciclo de vida e publicação</h2>
        <p className="mt-1 text-sm text-ink-muted">
          Slug: <code>{event.slug}</code> · Atualizado em {formatKickoff(event.updatedAt)}
        </p>
        <div className="mt-4 flex flex-wrap gap-2">
          {!event.archivedAt && event.kind === "custom" && (
            <>
              <Button size="sm" variant="outline" onClick={() => void onDownloadManifest(event.id, event.slug)}>
                Exportar JSON
              </Button>
              <Button size="sm" variant="outline" onClick={() => void onDownloadPackage(event.id, event.slug)}>
                Exportar pacote
              </Button>
              {event.workingVersionId && (
                <Button size="sm" disabled={publishPending} onClick={() => void onPublish(event.id, event.workingVersionId!)}>
                  Publicar revisão
                </Button>
              )}
              <Button
                size="sm"
                variant="outline"
                disabled={poolCreationPending}
                onClick={() => void onSetPoolCreation(event.id, !event.poolCreationEnabled)}
              >
                {event.poolCreationEnabled ? "Desativar novos pools" : "Permitir novos pools"}
              </Button>
            </>
          )}
          {!event.archivedAt && !historical && (
            <Button
              size="sm"
              variant="outline"
              disabled={finishPending || !event.endsAt}
              onClick={() => void onFinish(event.id, event.name)}
            >
              Encerrar edição
            </Button>
          )}
          {!event.archivedAt && (
            <Button
              size="sm"
              variant="outline"
              className="text-danger"
              disabled={deletePending}
              onClick={() => void onDelete(event)}
            >
              {event.status === "draft" && event.poolCount === 0 ? "Excluir evento" : "Arquivar evento"}
            </Button>
          )}
        </div>
      </Card>

      <Card>
        <h2 className="text-xl">Pontuação desta edição</h2>
        <p className="mt-1 text-sm text-ink-muted">
          Recalcula apenas os palpites e rankings vinculados a <strong>{event.name}</strong>, preservando as demais edições.
        </p>
        <div className="mt-4">
          <Button
            variant="outline"
            disabled={recalcPending}
            onClick={() => {
              if (window.confirm(`Recalcular toda a pontuação da edição "${event.name}"?`)) {
                void onRecalculateEvent();
              }
            }}
          >
            {recalcPending ? "Recalculando..." : "Recalcular pontuação desta edição"}
          </Button>
        </div>
      </Card>
    </div>
  );
}
