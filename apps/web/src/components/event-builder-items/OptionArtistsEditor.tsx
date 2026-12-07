import { useState } from "react";
import { useAuth } from "@/hooks/useAuth";
import { api } from "@/lib/api";
import type { Artist } from "@/components/admin/AdminArtistsPanel";
import { artistRoles, type ArtistRole } from "@/components/ArtistCredits";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/field";
import type { Item, Option } from "./types";

type Selection = { artistId: string; roles: ArtistRole[] };

export function OptionArtistsEditor({ eventId, item, option, load }: { eventId: string; item: Item; option: Option; load: (id: string) => Promise<void> }) {
  const { isAdmin } = useAuth();
  const initial = () => option.artists?.map(({ artistId, roles }) => ({ artistId, roles: [...roles] })) ?? (option.artistIds ?? []).map((artistId) => ({ artistId, roles: [] }));
  const [artists, setArtists] = useState<Artist[]>([]);
  const [selected, setSelected] = useState<Selection[]>(initial);
  const [next, setNext] = useState("");
  const [search, setSearch] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  if (!isAdmin) return null;
  const open = async (opened: boolean) => {
    if (!opened) return;
    setSelected(initial()); setError("");
    try { setArtists(await api.get<Artist[]>("/admin/artists")); }
    catch (e) { setError(e instanceof Error ? e.message : "Não foi possível carregar artistas."); }
  };
  const save = async () => {
    setBusy(true); setError("");
    try { await api.post(`/admin/events/${eventId}/items/${item.id}/options/${option.id}/artists`, { artists: selected }); await load(eventId); }
    catch (e) { setError(e instanceof Error ? e.message : "Não foi possível salvar vínculos."); }
    finally { setBusy(false); }
  };
  const move = (index: number, direction: number) => setSelected((current) => {
    const copy = [...current]; const target = index + direction;
    if (target >= 0 && target < copy.length) [copy[index], copy[target]] = [copy[target], copy[index]];
    return copy;
  });
  const toggleRole = (id: string, role: ArtistRole) => setSelected((current) => current.map((entry) => entry.artistId !== id ? entry : {
    ...entry, roles: entry.roles.includes(role) ? entry.roles.filter((r) => r !== role) : [...entry.roles, role],
  }));
  return <details className="mt-2 w-full" onToggle={(e) => void open(e.currentTarget.open)}>
    <summary className="cursor-pointer text-sm font-semibold text-mint-dark">Artistas vinculados ({option.artistIds?.length ?? option.artists?.length ?? 0})</summary>
    {error && <p role="alert" className="text-danger">{error}</p>}
    <ol className="mt-2 space-y-2">{selected.map(({ artistId, roles }, index) => {
      const name = artists.find((a) => a.id === artistId)?.name ?? option.artists?.find((a) => a.artistId === artistId)?.name ?? artistId;
      return <li key={artistId} className="rounded-lg border border-mint/15 p-2"><div className="flex items-center gap-2"><span className="flex-1">{name}</span><Button type="button" size="sm" variant="outline" disabled={index === 0} aria-label="Mover artista para cima" onClick={() => move(index,-1)}>↑</Button><Button type="button" size="sm" variant="outline" disabled={index === selected.length - 1} aria-label="Mover artista para baixo" onClick={() => move(index,1)}>↓</Button><Button type="button" size="sm" variant="outline" onClick={() => setSelected((current) => current.filter((entry) => entry.artistId !== artistId))}>Remover</Button></div>
        <fieldset className="mt-2"><legend className="text-xs font-semibold text-ink-muted">Papéis de {name}</legend><div className="mt-1 flex flex-wrap gap-x-3 gap-y-1">{artistRoles.map(([code,label]) => <label key={code} className="flex items-center gap-1 text-xs"><input type="checkbox" checked={roles.includes(code)} onChange={() => toggleRole(artistId, code)} />{label}</label>)}</div></fieldset></li>;
    })}</ol>
    <Input className="mt-2" aria-label={`Buscar artista para ${option.label}`} placeholder="Buscar pelo nome" value={search} onChange={(e) => { setSearch(e.target.value); setNext(""); }} />
    <div className="mt-2 flex gap-2"><Select aria-label={`Selecionar artista para ${option.label}`} value={next} onChange={(e) => setNext(e.target.value)}><option value="">Selecione um artista</option>{artists.filter((a) => !selected.some((entry) => entry.artistId === a.id) && a.name.toLocaleLowerCase().includes(search.toLocaleLowerCase())).map((a) => <option key={a.id} value={a.id}>{a.name} · {a.id.slice(0,8)}</option>)}</Select><Button type="button" size="sm" variant="outline" disabled={!next} onClick={() => { setSelected((current) => [...current,{ artistId: next, roles: [] }]); setNext(""); setSearch(""); }}>Adicionar</Button></div>
    <Button type="button" className="mt-2" size="sm" disabled={busy} onClick={() => void save()}>Salvar artistas</Button>
  </details>;
}
