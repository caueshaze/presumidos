import { useCallback, useEffect, useState } from "react";
import { api } from "@/lib/api";
import { AssetUploadControl } from "@/components/AssetUploadControl";
import { entityKindLabel, entityKinds, type EntityKind } from "@/components/ArtistCredits";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Select } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { AdminTmdbEnrichment } from "./AdminTmdbEnrichment";

export type CatalogEntity = {
  id: string;
  name: string;
  kind: EntityKind;
  externalReference: string | null;
  imageUrl: string | null;
  imageAssetId: string | null;
  usageCount?: number;
  eventCount?: number;
  tmdbResourceType?: "movie" | "tv" | "person" | null;
  tmdbResourceId?: number | null;
};
export type Artist = CatalogEntity;

export function AdminArtistsPanel() {
  const [entities, setEntities] = useState<CatalogEntity[]>([]);
  const [search, setSearch] = useState("");
  const [kindFilter, setKindFilter] = useState<"" | EntityKind>("");
  const [id, setId] = useState<string | null>(null);
  const [name, setName] = useState("");
  const [kind, setKind] = useState<EntityKind>("person");
  const [externalReference, setExternalReference] = useState("");
  const [imageUrl, setImageUrl] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    try { setEntities(await api.get<CatalogEntity[]>("/admin/catalog-entities")); }
    catch (e) { setError(e instanceof Error ? e.message : "Não foi possível carregar entidades do catálogo."); }
  }, []);
  useEffect(() => { void load(); }, [load]);

  const reset = () => { setId(null); setName(""); setKind("person"); setExternalReference(""); setImageUrl(""); };
  const save = async () => {
    setBusy(true); setError("");
    try {
      const body = { name, kind, externalReference: externalReference || null, imageUrl: imageUrl || null };
      if (id) await api.post(`/admin/catalog-entities/${id}/update`, body);
      else await api.post("/admin/catalog-entities", body);
      reset(); await load();
    } catch (e) { setError(e instanceof Error ? e.message : "Não foi possível salvar."); }
    finally { setBusy(false); }
  };
  const remove = async (entity: CatalogEntity) => {
    if (!window.confirm(`Excluir ${entity.name}?`)) return;
    setBusy(true); setError("");
    try { await api.post(`/admin/catalog-entities/${entity.id}/delete`); if (id === entity.id) reset(); await load(); }
    catch (e) { setError(e instanceof Error ? e.message : "Não foi possível excluir."); }
    finally { setBusy(false); }
  };

  const current = entities.find((entity) => entity.id === id);
  const visible = entities.filter((entity) =>
    (!kindFilter || entity.kind === kindFilter) &&
    entity.name.toLocaleLowerCase().includes(search.toLocaleLowerCase()),
  );

  return (
    <Card className="mt-6">
      <h2 className="text-xl font-semibold">Catálogo de entidades</h2>
      <p className="mt-1 text-sm text-ink-muted">
        Pessoas, grupos, filmes, séries, obras musicais, times e especiais compartilhados entre eventos. A imagem vinculada atualiza automaticamente as indicações sem imagem própria.
      </p>
      {error && <p role="alert" className="mt-2 text-danger">{error}</p>}
      <AdminTmdbEnrichment entities={entities} onApplied={() => void load()} />
      <div className="mt-4 grid gap-3 sm:grid-cols-2">
        <label className="text-sm font-medium">
          Tipo
          <Select aria-label="Tipo da entidade" value={kind} onChange={(e) => setKind(e.target.value as EntityKind)}>
            {entityKinds.map(([code, label]) => <option key={code} value={code}>{label}</option>)}
          </Select>
        </label>
        <label className="text-sm font-medium">
          Nome
          <Input aria-label="Nome da entidade" value={name} onChange={(e) => setName(e.target.value)} />
        </label>
        <label className="text-sm font-medium">
          Referência externa (opcional)
          <Input aria-label="Referência externa" value={externalReference} onChange={(e) => setExternalReference(e.target.value)} />
        </label>
        <label className="text-sm font-medium">
          URL de imagem (opcional)
          <Input aria-label="URL da imagem da entidade" value={imageUrl} onChange={(e) => setImageUrl(e.target.value)} placeholder="https://…" />
        </label>
      </div>
      <div className="mt-3 flex gap-2">
        <Button disabled={busy || !name.trim()} onClick={() => void save()}>
          {id ? "Salvar entidade" : "Adicionar entidade"}
        </Button>
        {id && <Button variant="outline" onClick={reset}>Cancelar edição</Button>}
      </div>
      {current && (
        <div className="mt-4">
          <AssetUploadControl
            label={`Imagem de ${current.name}`}
            currentUrl={current.imageAssetId ? `/media/assets/${current.imageAssetId}/card` : current.imageUrl}
            uploadPath={`/admin/catalog-entities/${current.id}/image`}
            removePath={`/admin/catalog-entities/${current.id}/image/remove`}
            compact
            onChanged={() => { setImageUrl(""); void load(); }}
          />
        </div>
      )}
      <div className="mt-5 grid gap-2 sm:grid-cols-[1fr_220px]">
        <Input aria-label="Buscar entidade" placeholder="Buscar por nome" value={search} onChange={(e) => setSearch(e.target.value)} />
        <Select aria-label="Filtrar por tipo" value={kindFilter} onChange={(e) => setKindFilter(e.target.value as "" | EntityKind)}>
          <option value="">Todos os tipos ({entities.length})</option>
          {entityKinds.map(([code, label]) => (
            <option key={code} value={code}>
              {label} ({entities.filter((e) => e.kind === code).length})
            </option>
          ))}
        </Select>
      </div>
      <ul className="mt-3 space-y-2">
        {visible.map((entity) => {
          const thumb = entity.imageAssetId ? `/media/assets/${entity.imageAssetId}/thumb` : entity.imageUrl;
          return (
            <li key={entity.id} className="flex flex-wrap items-center gap-3 rounded-lg border border-mint/20 p-2.5">
              {thumb ? (
                <img src={thumb} alt="" loading="lazy" className="h-10 w-10 shrink-0 rounded-md object-cover ring-1 ring-mint/20" />
              ) : (
                <span aria-hidden="true" className="flex h-10 w-10 shrink-0 items-center justify-center rounded-md bg-mint/10 text-xs font-semibold text-mint-dark">
                  {entityKindLabel(entity.kind).slice(0, 2).toUpperCase()}
                </span>
              )}
              <span className="min-w-0 flex-1">
                <span className="flex flex-wrap items-center gap-2">
                  <strong>{entity.name}</strong>
                  <span className="rounded-pill bg-mint/15 px-2 py-0.5 text-xs font-semibold text-mint-dark">
                    {entityKindLabel(entity.kind)}
                  </span>
                  <span className="text-xs text-ink-muted">
                    {entity.usageCount ?? 0} indicações · {entity.eventCount ?? 0} eventos
                  </span>
                </span>
                <span className="block break-all text-xs text-ink-muted">{entity.id}</span>
              </span>
              <Button
                size="sm"
                variant="outline"
                onClick={() => {
                  setId(entity.id);
                  setName(entity.name);
                  setKind(entity.kind ?? "person");
                  setExternalReference(entity.externalReference ?? "");
                  setImageUrl(entity.imageUrl ?? "");
                }}
              >
                Editar
              </Button>
              <Button size="sm" variant="outline" disabled={busy} onClick={() => void remove(entity)}>
                Excluir
              </Button>
            </li>
          );
        })}
      </ul>
    </Card>
  );
}
