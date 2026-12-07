export const artistRoles = [
  ["primary", "Principal"], ["featured", "Participação especial"],
  ["collaborator", "Colaborador"], ["composer", "Compositor"],
  ["lyricist", "Letrista"], ["producer", "Produtor"], ["performer", "Intérprete"],
  ["director", "Diretor"], ["creator", "Criador"], ["other", "Outro"],
] as const;
export type ArtistRole = (typeof artistRoles)[number][0];
export type ArtistCredit = { artistId: string; name: string; roles: ArtistRole[] };

export function ArtistCredits({ artists }: { artists?: ArtistCredit[] }) {
  if (!artists?.length) return null;
  return <span className="mt-1 block text-xs font-normal text-ink-muted">{artists.map((artist) => {
    const labels = artist.roles.map((role) => artistRoles.find(([code]) => code === role)?.[1] ?? role);
    return <span key={artist.artistId} className="block">{artist.name}{labels.length > 0 ? ` · ${labels.join(", ")}` : ""}</span>;
  })}</span>;
}
