import { useState } from "react";
import { useAuth } from "@/hooks/useAuth";
import { api } from "@/lib/api";
import type { CatalogEntity } from "@/components/admin/AdminArtistsPanel";
import {
  artistRoles,
  entityKindLabel,
  entityKinds,
  type ArtistRole,
  type EntityKind,
} from "@/components/ArtistCredits";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/field";
import type { Item, Option } from "./types";

type Selection = { artistId: string; roles: ArtistRole[] };

export function OptionArtistsEditor({
  eventId,
  item,
  option,
  load,
}: {
  eventId: string;
  item: Item;
  option: Option;
  load: (id: string) => Promise<void>;
}) {
  const { isAdmin } = useAuth();
  const initial = () =>
    option.artists?.map(({ artistId, roles }) => ({ artistId, roles: [...roles] })) ??
    (option.artistIds ?? []).map((artistId) => ({ artistId, roles: [] }));
  const [entities, setEntities] = useState<CatalogEntity[]>([]);
  const [selected, setSelected] = useState<Selection[]>(initial);
  const [visualEntityId, setVisualEntityId] = useState<string | null>(option.visualEntityId ?? null);
  const [next, setNext] = useState("");
  const [search, setSearch] = useState("");
  const [kindFilter, setKindFilter] = useState<"" | EntityKind>("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  if (!isAdmin) return null;

  const open = async (opened: boolean) => {
    if (!opened) return;
    setSelected(initial());
    setVisualEntityId(option.visualEntityId ?? null);
    setError("");
    try { setEntities(await api.get<CatalogEntity[]>("/admin/catalog-entities")); }
    catch (e) { setError(e instanceof Error ? e.message : "Não foi possível carregar entidades."); }
  };
  const save = async () => {
    setBusy(true); setError("");
    try {
      await api.post(`/admin/events/${eventId}/items/${item.id}/options/${option.id}/entities`, {
        entities: selected.map(({ artistId, roles }) => ({ entityId: artistId, roles })),
        visualEntityId,
      });
      await load(eventId);
    } catch (e) {
      setError(e instanceof Error ? e.message : "Não foi possível salvar vínculos.");
    } finally {
      setBusy(false);
    }
  };
  const move = (index: number, direction: number) =>
    setSelected((current) => {
      const copy = [...current];
      const target = index + direction;
      if (target >= 0 && target < copy.length) [copy[index], copy[target]] = [copy[target], copy[index]];
      return copy;
    });
  const toggleRole = (id: string, role: ArtistRole) =>
    setSelected((current) =>
      current.map((entry) =>
        entry.artistId !== id
          ? entry
          : {
              ...entry,
              roles: entry.roles.includes(role)
                ? entry.roles.filter((r) => r !== role)
                : [...entry.roles, role],
            },
      ),
    );
  const remove = (id: string) => {
    setSelected((current) => current.filter((entry) => entry.artistId !== id));
    if (visualEntityId === id) setVisualEntityId(null);
  };

  const count = option.artistIds?.length ?? option.artists?.length ?? 0;
  const available = entities.filter(
    (e) =>
      !selected.some((entry) => entry.artistId === e.id) &&
      (!kindFilter || e.kind === kindFilter) &&
      e.name.toLocaleLowerCase().includes(search.toLocaleLowerCase()),
  );

  return (
    <details className="mt-2 w-full" onToggle={(e) => void open(e.currentTarget.open)}>
      <summary className="cursor-pointer text-sm font-semibold text-mint-dark">
        Entidades vinculadas ({count})
      </summary>
      {error && <p role="alert" className="text-danger">{error}</p>}
      <ol className="mt-2 space-y-2">
        {selected.map(({ artistId, roles }, index) => {
          const catalogEntry = entities.find((e) => e.id === artistId);
          const creditEntry = option.artists?.find((e) => e.artistId === artistId);
          const name = catalogEntry?.name ?? creditEntry?.name ?? artistId;
          const kind = catalogEntry?.kind ?? creditEntry?.kind;
          return (
            <li key={artistId} className="rounded-lg border border-mint/15 p-2">
              <div className="flex flex-wrap items-center gap-2">
                <span className="flex-1 font-medium">
                  {name}
                  {kind && <span className="ml-2 text-xs text-ink-muted">({entityKindLabel(kind)})</span>}
                </span>
                <label className="flex items-center gap-1 text-xs">
                  <input
                    type="checkbox"
                    aria-label={`Imagem principal de ${name}`}
                    checked={visualEntityId === artistId}
                    onChange={() => setVisualEntityId(visualEntityId === artistId ? null : artistId)}
                  />
                  Imagem principal
                </label>
                <Button type="button" size="sm" variant="outline" disabled={index === 0} aria-label="Mover entidade para cima" onClick={() => move(index, -1)}>↑</Button>
                <Button type="button" size="sm" variant="outline" disabled={index === selected.length - 1} aria-label="Mover entidade para baixo" onClick={() => move(index, 1)}>↓</Button>
                <Button type="button" size="sm" variant="outline" onClick={() => remove(artistId)}>Remover</Button>
              </div>
              <fieldset className="mt-2">
                <legend className="text-xs font-semibold text-ink-muted">Papéis de {name}</legend>
                <div className="mt-1 flex flex-wrap gap-x-3 gap-y-1">
                  {artistRoles.map(([code, label]) => (
                    <label key={code} className="flex items-center gap-1 text-xs">
                      <input type="checkbox" checked={roles.includes(code)} onChange={() => toggleRole(artistId, code)} />
                      {label}
                    </label>
                  ))}
                </div>
              </fieldset>
            </li>
          );
        })}
      </ol>
      <div className="mt-2 grid gap-2 sm:grid-cols-[1fr_180px]">
        <Input
          aria-label={`Buscar entidade para ${option.label}`}
          placeholder="Buscar pelo nome"
          value={search}
          onChange={(e) => { setSearch(e.target.value); setNext(""); }}
        />
        <Select
          aria-label={`Filtrar tipo de entidade para ${option.label}`}
          value={kindFilter}
          onChange={(e) => { setKindFilter(e.target.value as "" | EntityKind); setNext(""); }}
        >
          <option value="">Todos os tipos</option>
          {entityKinds.map(([code, label]) => <option key={code} value={code}>{label}</option>)}
        </Select>
      </div>
      <div className="mt-2 flex gap-2">
        <Select aria-label={`Selecionar entidade para ${option.label}`} value={next} onChange={(e) => setNext(e.target.value)}>
          <option value="">Selecione uma entidade</option>
          {available.map((e) => (
            <option key={e.id} value={e.id}>
              {e.name} · {entityKindLabel(e.kind)} · {e.id.slice(0, 8)}
            </option>
          ))}
        </Select>
        <Button
          type="button"
          size="sm"
          variant="outline"
          disabled={!next}
          onClick={() => {
            setSelected((current) => [...current, { artistId: next, roles: [] }]);
            setNext("");
            setSearch("");
          }}
        >
          Adicionar
        </Button>
      </div>
      <Button type="button" className="mt-2" size="sm" disabled={busy} onClick={() => void save()}>
        Salvar vínculos
      </Button>
    </details>
  );
}
