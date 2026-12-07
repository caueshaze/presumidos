import { useEffect, useMemo, useState } from "react";
import { api } from "@/lib/api";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/field";
import type { CatalogEntity } from "./AdminArtistsPanel";

type Candidate = {
  key: string; resourceType: "movie" | "tv" | "person"; resourceId: number;
  imageUrl: string | null; originalName: string; localizedName: string; year: string | null; detail: string | null;
};
type SearchRow = { entityId: string; entityName: string; candidates: Candidate[] };

export function AdminTmdbEnrichment({ entities, onApplied }: { entities: CatalogEntity[]; onApplied: () => void }) {
  const [configured, setConfigured] = useState<boolean | null>(null);
  const [selected, setSelected] = useState<string[]>([]);
  const [query, setQuery] = useState("");
  const [category, setCategory] = useState<"all" | "person" | "movie" | "series" | "special">("all");
  const [rows, setRows] = useState<SearchRow[]>([]);
  const [choices, setChoices] = useState<Record<string, string>>({});
  const [replace, setReplace] = useState<Record<string, boolean>>({});
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [searchedWithoutImage, setSearchedWithoutImage] = useState<string[]>([]);

  useEffect(() => {
    let alive = true;
    api.get<{ configured: boolean }>("/admin/catalog-entities/tmdb/status")
      .then((data) => { if (alive) setConfigured(data.configured); })
      .catch((e) => { if (alive) setError(e instanceof Error ? e.message : "Não foi possível verificar o TMDB."); });
    return () => { alive = false; };
  }, []);

  const supported = useMemo(() => entities.filter((e) => ["person", "movie", "series", "special"].includes(e.kind)
    && (category === "all" || e.kind === category)), [entities, category]);
  const visible = useMemo(() => supported.filter((e) => e.name.toLocaleLowerCase().includes(query.toLocaleLowerCase())), [supported, query]);
  const byId = useMemo(() => new Map(entities.map((e) => [e.id, e])), [entities]);
  const allVisible = visible.length > 0 && visible.every((e) => selected.includes(e.id));
  const search = async (ids: string[]) => {
    if (!ids.length) return;
    setBusy(true); setError(""); setRows([]); setChoices({}); setReplace({});
    try {
      const found = await api.post<SearchRow[]>("/admin/catalog-entities/tmdb/search", { entityIds: ids });
      setRows(found);
      setSelected((current) => current.filter((id) => !ids.includes(id)));
    } catch (e) { setError(e instanceof Error ? e.message : "Não foi possível pesquisar no TMDB."); }
    finally { setBusy(false); }
  };

  const searchWithoutImage = () => {
    const seen = new Set(searchedWithoutImage);
    const ids = supported.filter((e) => !e.imageUrl && !e.imageAssetId && !e.tmdbResourceId && !seen.has(e.id)).slice(0, 25).map((e) => e.id);
    if (ids.length) setSearchedWithoutImage((current) => [...current, ...ids]);
    void search(ids);
  };

  const apply = async () => {
    const planned = rows.flatMap((row) => {
      const key = choices[row.entityId];
      return key ? [{ row, key, entity: byId.get(row.entityId) }] : [];
    });
    if (!planned.length) return;
    const replaceCount = planned.filter(({ row }) => replace[row.entityId]).length;
    const summary = `Aplicar ${planned.length} correspondência(s) TMDB?${replaceCount ? ` ${replaceCount} substituirá(ão) imagem(ns) existente(s).` : ""}`;
    if (!window.confirm(summary)) return;
    setBusy(true); setError("");
    const completed = new Set<string>();
    let failed: unknown = null;
    try {
      for (const { row, key } of planned) {
        try {
          await api.post("/admin/catalog-entities/tmdb/apply", { entityId: row.entityId, candidateKey: key, replaceImage: replace[row.entityId] === true });
          completed.add(row.entityId);
        } catch (e) { failed = e; break; }
      }
      if (completed.size) {
        setRows((current) => current.filter((row) => !completed.has(row.entityId)));
        setChoices((current) => Object.fromEntries(Object.entries(current).filter(([id]) => !completed.has(id))));
        setReplace((current) => Object.fromEntries(Object.entries(current).filter(([id]) => !completed.has(id))));
        setSelected((current) => current.filter((id) => !completed.has(id)));
        onApplied();
      }
      if (failed) setError(failed instanceof Error ? failed.message : "Parte do lote foi aplicada; revise os itens restantes.");
    } catch (e) { setError(e instanceof Error ? e.message : "Não foi possível aplicar as correspondências."); }
    finally { setBusy(false); }
  };

  return <section className="mt-5 rounded-xl border border-mint/25 bg-card/70 p-4" aria-label="Enriquecimento TMDB">
    <h3 className="font-semibold">Enriquecer com TMDB</h3>
    <p className="mt-1 text-sm text-ink-muted">Buscas administrativas para imagens e identificação externa. A imagem é vinculada como URL TMDB.</p>
    {configured === false && <p role="status" className="mt-2 text-sm text-ink-muted">Integração opcional não configurada no servidor.</p>}
    {error && <p role="alert" className="mt-2 text-sm text-danger">{error}</p>}
    {configured && <>
      <div className="mt-3 flex flex-wrap items-center gap-2">
        <Input aria-label="Filtrar entidades para TMDB" placeholder="Filtrar catálogo" value={query} onChange={(e) => setQuery(e.target.value)} />
        <Select aria-label="Categoria para busca TMDB" value={category} onChange={(e) => { setCategory(e.target.value as typeof category); setSelected([]); }}>
          <option value="all">Todas as categorias</option>
          <option value="person">Pessoas</option>
          <option value="movie">Filmes</option>
          <option value="series">Séries</option>
          <option value="special">Especiais (filme ou TV)</option>
        </Select>
        <Button variant="outline" disabled={busy || !visible.length} onClick={() => setSelected(allVisible ? selected.filter((id) => !visible.some((e) => e.id === id)) : [...new Set([...selected, ...visible.map((e) => e.id)])])}>{allVisible ? "Desmarcar filtradas" : "Selecionar filtradas"}</Button>
        <Button disabled={busy || rows.length > 0 || selected.length === 0} onClick={() => void search(selected.slice(0, 25))}>Buscar selecionadas ({Math.min(selected.length, 25)})</Button>
        <Button variant="outline" disabled={busy || rows.length > 0 || !supported.some((e) => !e.imageUrl && !e.imageAssetId && !e.tmdbResourceId && !searchedWithoutImage.includes(e.id))} onClick={searchWithoutImage}>Buscar próximo lote sem imagem</Button>
      </div>
      <p className="mt-2 text-xs text-ink-muted">Disponível para pessoas, filmes, séries e especiais; os demais tipos do catálogo ficam fora da busca TMDB.</p>
      {selected.length > 25 && <p className="mt-2 text-xs text-ink-muted">Cada lote consulta até 25 entidades. As correspondências aplicadas saem da seleção; então você pode buscar o próximo grupo.</p>}
      <ul className="mt-3 max-h-48 space-y-1 overflow-y-auto rounded-lg border border-mint/15 p-2">
        {visible.map((entity) => <li key={entity.id} className="flex items-center gap-2 text-sm">
          <input aria-label={`Selecionar ${entity.name}`} type="checkbox" checked={selected.includes(entity.id)} onChange={(e) => setSelected((current) => e.target.checked ? [...new Set([...current, entity.id])] : current.filter((id) => id !== entity.id))} />
          <span className="min-w-0 flex-1 truncate">{entity.name} · {entity.kind}{entity.tmdbResourceId ? ` · TMDB ${entity.tmdbResourceType}:${entity.tmdbResourceId}` : ""}</span>
          {entity.imageUrl || entity.imageAssetId ? <span className="text-xs text-ink-muted">com imagem</span> : null}
        </li>)}
      </ul>
      {rows.length > 0 && <div className="mt-4 space-y-4">
        <h4 className="font-semibold">Revise as correspondências antes de aplicar</h4>
        {rows.map((row) => {
          const entity = byId.get(row.entityId);
          return <article key={row.entityId} className="rounded-lg border border-mint/20 p-3">
            <h5 className="font-semibold">{row.entityName}</h5>
            {!row.candidates.length && <p className="mt-2 text-sm text-ink-muted">Nenhum candidato encontrado.</p>}
            <ul className="mt-2 grid gap-2 sm:grid-cols-2">
              {row.candidates.map((candidate) => <li key={candidate.key} className={`flex gap-3 rounded-lg border p-2 ${choices[row.entityId] === candidate.key ? "border-mint-dark bg-mint/10" : "border-mint/15"}`}>
                {candidate.imageUrl ? <img src={candidate.imageUrl} alt="" loading="lazy" className="h-24 w-16 shrink-0 rounded object-cover" /> : <div className="h-24 w-16 shrink-0 rounded bg-mint/10" />}
                <div className="min-w-0 flex-1 text-sm">
                  <p className="font-semibold">{candidate.localizedName} {candidate.year && `(${candidate.year})`}</p>
                  <p className="text-ink-muted">Original: {candidate.originalName}</p>
                  <p className="text-xs text-ink-muted">TMDB {candidate.resourceType}:{candidate.resourceId}{candidate.detail ? ` · ${candidate.detail}` : ""}</p>
                  <label className="mt-2 flex items-center gap-2"><input type="radio" name={`tmdb-${row.entityId}`} checked={choices[row.entityId] === candidate.key} disabled={!candidate.imageUrl} onChange={() => setChoices((current) => ({ ...current, [row.entityId]: candidate.key }))} /> {candidate.imageUrl ? "Escolher" : "Sem imagem disponível"}</label>
                </div>
              </li>)}
            </ul>
            {(entity?.imageUrl || entity?.imageAssetId) && choices[row.entityId] && <label className="mt-3 flex items-center gap-2 text-sm text-danger"><input type="checkbox" checked={replace[row.entityId] === true} onChange={(e) => setReplace((current) => ({ ...current, [row.entityId]: e.target.checked }))} /> Confirmo a substituição da imagem existente</label>}
          </article>;
        })}
        <div className="flex flex-wrap items-center gap-2">
          <Button disabled={busy || Object.keys(choices).length === 0} onClick={() => void apply()}>Confirmar correspondências ({Object.keys(choices).length})</Button>
          <Button variant="outline" disabled={busy} onClick={() => { setRows([]); setChoices({}); }}>Descartar revisão</Button>
        </div>
      </div>}
    </>}
  </section>;
}
