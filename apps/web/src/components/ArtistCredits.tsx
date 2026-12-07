export const entityKinds = [
  ["person", "Pessoa"],
  ["group", "Grupo / Banda"],
  ["movie", "Filme"],
  ["series", "Série"],
  ["album", "Álbum"],
  ["song", "Música"],
  ["music_video", "Videoclipe"],
  ["team", "Time / Seleção"],
  ["podcast", "Podcast"],
  ["special", "Especial"],
] as const;
export type EntityKind = (typeof entityKinds)[number][0];

export function entityKindLabel(kind?: string | null): string {
  return entityKinds.find(([code]) => code === kind)?.[1] ?? "Pessoa";
}

export const artistRoles = [
  ["primary", "Principal"], ["featured", "Participação especial"],
  ["collaborator", "Colaborador"], ["composer", "Compositor"],
  ["lyricist", "Letrista"], ["producer", "Produtor"], ["performer", "Intérprete"],
  ["director", "Diretor"], ["creator", "Criador"],
  ["work", "Obra"], ["actor", "Atuação"], ["writer", "Roteiro"],
  ["other", "Outro"],
] as const;
export type ArtistRole = (typeof artistRoles)[number][0];
export type ArtistCredit = { artistId: string; name: string; kind?: EntityKind; roles: ArtistRole[] };

export function ArtistCredits({ artists }: { artists?: ArtistCredit[] }) {
  if (!artists?.length) return null;
  return <span className="mt-1 block text-xs font-normal text-ink-muted">{artists.map((artist) => {
    const labels = artist.roles.map((role) => artistRoles.find(([code]) => code === role)?.[1] ?? role);
    return <span key={artist.artistId} className="block">{artist.name}{labels.length > 0 ? ` · ${labels.join(", ")}` : ""}</span>;
  })}</span>;
}
