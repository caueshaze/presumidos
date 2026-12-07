import { Card } from "@/components/ui/card";
import { Button } from "@/components/ui/button";
import { ErrorBanner } from "@/components/ui/field";
import { useEventBuilder } from "@/pages/EventBuilder/useEventBuilder";
import { EventBuilderOfficialResult } from "@/components/event-builder-items/EventBuilderOfficialResult";

type Props = {
  eventId: string;
  eventName: string;
  onRecalculateEvent: () => void | Promise<unknown>;
  recalcPending: boolean;
};

export function AdminCustomResultsPanel({
  eventId,
  eventName,
  onRecalculateEvent,
  recalcPending,
}: Props) {
  const builder = useEventBuilder(eventId);
  const { draft, error, action, results, setResults, multipleResults, setMultipleResults } = builder;

  if (!draft) {
    return (
      <Card>
        {error ? <ErrorBanner>{error}</ErrorBanner> : <p className="text-sm text-ink-muted">Carregando perguntas da edição...</p>}
      </Card>
    );
  }

  return (
    <div className="space-y-4">
      <Card className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
        <div>
          <h2 className="text-xl">Resultados oficiais e apuração</h2>
          <p className="mt-1 text-sm text-ink-muted">
            Defina o resultado oficial de cada categoria e recalcule a pontuação de {eventName}.
          </p>
        </div>
        <Button
          variant="outline"
          disabled={recalcPending}
          onClick={() => {
            if (window.confirm(`Recalcular toda a pontuação da edição "${eventName}"?`)) {
              void onRecalculateEvent();
            }
          }}
        >
          {recalcPending ? "Recalculando..." : "Recalcular pontuação desta edição"}
        </Button>
      </Card>

      {error && <ErrorBanner>{error}</ErrorBanner>}

      {draft.items.length === 0 ? (
        <Card>
          <p className="text-sm text-ink-muted">Nenhuma categoria ou pergunta cadastrada nesta edição.</p>
        </Card>
      ) : (
        draft.items.map((item) => (
          <Card key={item.id}>
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                {item.group && (
                  <p className="text-xs font-semibold uppercase tracking-[0.14em] text-mint-dark">
                    {item.group}
                  </p>
                )}
                <h3 className="text-lg font-semibold text-ink">{item.title}</h3>
              </div>
              <span className="rounded-pill bg-mint/15 px-3 py-1 text-xs font-semibold text-mint-dark">
                {item.kind === "single_choice"
                  ? "Escolha única"
                  : item.kind === "multiple_choice"
                    ? "Múltipla escolha"
                    : "Numérica"}
              </span>
            </div>
            <EventBuilderOfficialResult
              item={item}
              state={{
                action,
                results,
                setResults,
                multipleResults,
                setMultipleResults,
                editable: false,
              }}
            />
          </Card>
        ))
      )}
    </div>
  );
}
