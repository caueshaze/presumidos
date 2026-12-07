import { useEffect, useState } from "react";
import { api } from "@/lib/api";
import { entityKindLabel } from "@/components/ArtistCredits";
import type { AdminEventRecord } from "@/types";
import type { Artist, ArtistDecision, Decisions, InputArtist } from "./types";

type Props = { artists: InputArtist[]; decisions: Decisions; events?: AdminEventRecord[]; disabled?: boolean; onChange: (value: Decisions) => void };
export function DecisionsEditor({ artists, decisions, events, disabled, onChange }: Props) {
  const [catalog, setCatalog] = useState<Artist[]>([]);
  const [catalogError, setCatalogError] = useState("");
  useEffect(() => {
    let alive = true;
    api.get<Artist[]>("/admin/catalog-entities")
      .then((value) => { if (alive) setCatalog(value); })
      .catch(() => { if (alive) setCatalogError("Não foi possível carregar o catálogo. Tente novamente ao reabrir a página."); });
    return () => { alive = false; };
  }, []);
  const setArtist = (key: string, decision: ArtistDecision | undefined) => {
    const next = { ...decisions.artists };
    if (decision) next[key] = decision; else delete next[key];
    onChange({ ...decisions, artists: next });
  };
  return (
    <details className="mt-4 rounded-lg border border-mint/20 p-3">
      <summary className="cursor-pointer font-semibold">Resolver identidades e divergências</summary>
      <fieldset disabled={disabled}>
        <p className="mt-2 text-sm text-ink-muted">Faça escolhas para os conflitos apresentados e gere outra prévia. A alteração de dados globais pode mudar a imagem de outros eventos.</p>
        <label className="mt-3 block text-sm">
          Associar a evento existente
          <select className="mt-1 w-full rounded-lg border p-2 text-ink" value={decisions.eventId ?? ""} onChange={(e) => onChange({ ...decisions, eventId: e.target.value || null })}>
            <option value="">Resolver automaticamente pela chave</option>
            {events?.filter((e) => e.kind === "custom" && !e.archivedAt).map((e) => <option key={e.id} value={e.id}>{e.name} · {e.slug}</option>)}
          </select>
        </label>
        {catalogError && <p role="alert" className="mt-2 text-danger">{catalogError}</p>}
        {artists.map((artist) => {
          const selected = decisions.artists[artist.key];
          return (
            <div className="mt-3 rounded-lg border border-mint/15 p-3" key={artist.key}>
              <p className="text-sm font-semibold">
                {artist.name || artist.key}{" "}
                <span className="font-normal text-ink-muted">
                  ({artist.key}{artist.kind ? ` · ${entityKindLabel(artist.kind)}` : ""})
                </span>
              </p>
              <label className="mt-2 block text-sm">
                Identidade de {artist.key}
                <select className="mt-1 w-full rounded-lg border p-2 text-ink" value={selected?.action ?? ""} onChange={(e) => { const action = e.target.value; setArtist(artist.key, action ? { action, artistId: null, onConflict: null } : undefined); }}>
                  <option value="">Automática pela chave</option>
                  <option value="create">Criar participante</option>
                  <option value="link">Vincular ao catálogo</option>
                  <option value="keep">Manter dados do catálogo</option>
                  <option value="accept">Aceitar dados importados</option>
                </select>
              </label>
              {selected?.action === "link" && (
                <>
                  <label className="mt-2 block text-sm">
                    Participante para {artist.key}
                    <select className="mt-1 w-full rounded-lg border p-2 text-ink" value={selected.artistId ?? ""} onChange={(e) => setArtist(artist.key, { ...selected, artistId: e.target.value || null })}>
                      <option value="">Selecione</option>
                      {catalog.map((a) => (
                        <option key={a.id} value={a.id}>
                          {a.name}{a.kind ? ` · ${entityKindLabel(a.kind)}` : ""} · {a.id}
                        </option>
                      ))}
                    </select>
                  </label>
                  <label className="mt-2 block text-sm">
                    Se os dados forem diferentes
                    <select className="mt-1 w-full rounded-lg border p-2 text-ink" value={selected.onConflict ?? ""} onChange={(e) => setArtist(artist.key, { ...selected, onConflict: e.target.value || null })}>
                      <option value="">Solicitar decisão</option>
                      <option value="keep">Manter dados existentes</option>
                      <option value="accept">Aceitar dados importados</option>
                    </select>
                  </label>
                </>
              )}
            </div>
          );
        })}
      </fieldset>
    </details>
  );
}
