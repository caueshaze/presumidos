export type Mode = "merge" | "create_only" | "sync";
export type ArtistDecision = { action: string; artistId?: string | null; onConflict?: string | null };
export type Decisions = { eventId: string | null; artists: Record<string, ArtistDecision> };
export type Change = { kind: string; path: string; action: string };
export type Artist = { id: string; name: string; imageUrl: string | null; imageAssetId?: string | null };
export type Credit = { artistId: string; roles: string[] };
export type Option = { externalKey: string; label: string; artists?: Credit[] | null; artistIds?: string[]; imageUrl?: string | null; imageAsset?: unknown };
export type Item = { externalKey: string; title: string; kind: string; options: Option[] };
export type Manifest = { name: string; description?: string | null; coverUrl?: string | null; coverAsset?: unknown; artists?: Artist[]; items: Item[] };
export type ArtistWrite = { key: string; artist: Artist; create: boolean; update: boolean };
export type Preview = { planId: string | null; stateToken: string | null; eventId: string | null; categoryCount: number; optionCount: number; artistCount: number; changes: Change[]; conflicts: string[]; warnings: string[]; currentManifest: Manifest | null; projectedManifest: Manifest | null; artistWrites: ArtistWrite[] };
export type Report = { planId: string; eventId: string; versionId: string; categoryCount: number; optionCount: number; artistCount: number; changes: Change[] };
export type InputArtist = { key: string; name?: string };

export function inputArtists(text: string): InputArtist[] {
  try {
    const doc = JSON.parse(text) as { artists?: InputArtist[]; categories?: { options?: { artists?: { key?: string }[] }[] }[] };
    const artists = new Map<string, InputArtist>();
    if (Array.isArray(doc.artists)) for (const artist of doc.artists) if (typeof artist?.key === "string") artists.set(artist.key, artist);
    if (Array.isArray(doc.categories)) for (const category of doc.categories) if (Array.isArray(category?.options)) for (const option of category.options) if (Array.isArray(option?.artists)) for (const artist of option.artists) if (typeof artist?.key === "string" && !artists.has(artist.key)) artists.set(artist.key, { key: artist.key });
    return [...artists.values()];
  } catch { return []; }
}
