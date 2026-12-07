import { useCallback, useEffect, useState } from "react";
import { api } from "@/lib/api";
import { AssetUploadControl } from "@/components/AssetUploadControl";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Input } from "@/components/ui/input";

export type Artist = { id: string; name: string; externalReference: string | null; imageUrl: string | null; imageAssetId: string | null };

export function AdminArtistsPanel() {
  const [artists, setArtists] = useState<Artist[]>([]);
  const [search, setSearch] = useState("");
  const [id, setId] = useState<string | null>(null);
  const [name, setName] = useState("");
  const [externalReference, setExternalReference] = useState("");
  const [imageUrl, setImageUrl] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const load = useCallback(async () => {
    try { setArtists(await api.get<Artist[]>("/admin/artists")); }
    catch (e) { setError(e instanceof Error ? e.message : "Não foi possível carregar artistas."); }
  }, []);
  useEffect(() => { void load(); }, [load]);
  const reset = () => { setId(null); setName(""); setExternalReference(""); setImageUrl(""); };
  const save = async () => {
    setBusy(true); setError("");
    try {
      const body = { name, externalReference: externalReference || null, imageUrl: imageUrl || null };
      if (id) await api.post(`/admin/artists/${id}/update`, body);
      else await api.post("/admin/artists", body);
      reset(); await load();
    } catch (e) { setError(e instanceof Error ? e.message : "Não foi possível salvar."); }
    finally { setBusy(false); }
  };
  const remove = async (artist: Artist) => {
    if (!window.confirm(`Excluir ${artist.name}?`)) return;
    setBusy(true); setError("");
    try { await api.post(`/admin/artists/${artist.id}/delete`); if (id === artist.id) reset(); await load(); }
    catch (e) { setError(e instanceof Error ? e.message : "Não foi possível excluir."); }
    finally { setBusy(false); }
  };
  const current = artists.find((artist) => artist.id === id);
  return <Card className="mt-6">
    <details>
      <summary className="cursor-pointer text-xl font-semibold">Catálogo de artistas</summary>
      <p className="mt-2 text-sm text-ink-muted">Artistas podem ser usados em indicações de vários eventos. A imagem compartilhada pode atualizar a apresentação de eventos publicados.</p>
      {error && <p role="alert" className="mt-2 text-danger">{error}</p>}
      <div className="mt-4 grid gap-2 sm:grid-cols-2">
        <label>Nome<Input aria-label="Nome do artista" value={name} onChange={(e) => setName(e.target.value)} /></label>
        <label>Referência externa (opcional)<Input aria-label="Referência externa" value={externalReference} onChange={(e) => setExternalReference(e.target.value)} /></label>
        <label className="sm:col-span-2">URL de imagem (opcional)<Input aria-label="URL da imagem do artista" value={imageUrl} onChange={(e) => setImageUrl(e.target.value)} placeholder="https://…" /></label>
      </div>
      <div className="mt-3 flex gap-2"><Button disabled={busy || !name.trim()} onClick={() => void save()}>{id ? "Salvar artista" : "Adicionar artista"}</Button>{id && <Button variant="outline" onClick={reset}>Cancelar edição</Button>}</div>
      {current && <div className="mt-3"><AssetUploadControl label={`Imagem de ${current.name}`} currentUrl={current.imageAssetId ? `/media/assets/${current.imageAssetId}/card` : current.imageUrl} uploadPath={`/admin/artists/${current.id}/image`} removePath={`/admin/artists/${current.id}/image/remove`} compact onChanged={() => { setImageUrl(""); void load(); }} /></div>}
      <Input className="mt-5" aria-label="Buscar artista" placeholder="Buscar artista" value={search} onChange={(e) => setSearch(e.target.value)} />
      <ul className="mt-3 space-y-2">{artists.filter((artist) => artist.name.toLocaleLowerCase().includes(search.toLocaleLowerCase())).map((artist) => <li key={artist.id} className="flex flex-wrap items-center gap-2 rounded-lg border border-mint/20 p-2"><span className="min-w-0 flex-1"><strong>{artist.name}</strong><span className="block break-all text-xs text-ink-muted">{artist.id}</span></span><Button size="sm" variant="outline" onClick={() => { setId(artist.id); setName(artist.name); setExternalReference(artist.externalReference ?? ""); setImageUrl(artist.imageUrl ?? ""); }}>Editar</Button><Button size="sm" variant="outline" disabled={busy} onClick={() => void remove(artist)}>Excluir</Button></li>)}</ul>
    </details>
  </Card>;
}
