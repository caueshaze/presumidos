export type Mode = "merge" | "create_only" | "sync";
export type ArtistDecision = { action: string; artistId?: string | null; onConflict?: string | null };
export type Decisions = { eventId: string | null; artists: Record<string, ArtistDecision> };
export type Change = { kind: string; path: string; action: string };
export type Artist = { id: string; name: string; kind?: string; imageUrl: string | null; imageAssetId?: string | null };
export type Credit = { artistId?: string; entityId?: string; roles: string[] };
export type Option = {
  externalKey: string;
  label: string;
  visualEntityId?: string | null;
  artists?: Credit[] | null;
  entities?: Credit[] | null;
  artistIds?: string[];
  imageUrl?: string | null;
  imageAsset?: unknown;
};
export type Item = { externalKey: string; title: string; group?: string | null; kind: string; options: Option[] };
export type Manifest = {
  name: string;
  description?: string | null;
  coverUrl?: string | null;
  coverAsset?: unknown;
  artists?: Artist[];
  entities?: Artist[];
  items: Item[];
};
export type ArtistWrite = { key: string; artist: Artist; create: boolean; update: boolean };
export type Preview = {
  planId: string | null;
  stateToken: string | null;
  eventId: string | null;
  categoryCount: number;
  optionCount: number;
  artistCount: number;
  changes: Change[];
  conflicts: string[];
  warnings: string[];
  currentManifest: Manifest | null;
  projectedManifest: Manifest | null;
  artistWrites: ArtistWrite[];
};
export type Report = {
  planId: string;
  eventId: string;
  versionId: string;
  categoryCount: number;
  optionCount: number;
  artistCount: number;
  changes: Change[];
};
export type InputArtist = { key: string; name?: string; kind?: string };

export function inputArtists(text: string): InputArtist[] {
  try {
    const doc = JSON.parse(text) as {
      artists?: InputArtist[];
      entities?: InputArtist[];
      categories?: { options?: { visualEntityKey?: string; artists?: { key?: string }[]; entities?: { key?: string }[] }[] }[];
    };
    const entities = new Map<string, InputArtist>();
    const topLevel = Array.isArray(doc.entities) ? doc.entities : Array.isArray(doc.artists) ? doc.artists : [];
    for (const entry of topLevel) if (typeof entry?.key === "string") entities.set(entry.key, entry);
    if (Array.isArray(doc.categories)) {
      for (const category of doc.categories) {
        if (!Array.isArray(category?.options)) continue;
        for (const option of category.options) {
          const credits = Array.isArray(option?.entities) ? option.entities : Array.isArray(option?.artists) ? option.artists : [];
          for (const credit of credits) {
            if (typeof credit?.key === "string" && !entities.has(credit.key)) {
              entities.set(credit.key, { key: credit.key });
            }
          }
          if (typeof option?.visualEntityKey === "string" && !entities.has(option.visualEntityKey)) {
            entities.set(option.visualEntityKey, { key: option.visualEntityKey });
          }
        }
      }
    }
    return [...entities.values()];
  } catch {
    return [];
  }
}
