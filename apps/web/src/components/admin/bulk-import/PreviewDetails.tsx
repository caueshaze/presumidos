import { entityKindLabel } from "@/components/ArtistCredits";
import type { Artist, Change, Credit, Option, Preview } from "./types";

const labels: Record<string, string> = {
  primary: "Principal",
  featured: "Participação especial",
  collaborator: "Colaborador",
  composer: "Compositor",
  lyricist: "Letrista",
  producer: "Produtor",
  performer: "Intérprete",
  director: "Diretor",
  creator: "Criador",
  work: "Obra",
  actor: "Atuação",
  writer: "Roteiro",
  other: "Outro",
};
const action: Record<string, string> = { create: "Criar", update: "Alterar", remove: "Remover" };

function credits(option: Option): Credit[] {
  return option.entities ?? option.artists ?? (option.artistIds ?? []).map((artistId) => ({ artistId, roles: [] }));
}
function describe(option: Option, artists: Artist[]): string {
  const values = credits(option);
  return values.length
    ? values
        .map((credit) => {
          const id = credit.entityId ?? credit.artistId ?? "";
          const name = artists.find((a) => a.id === id)?.name ?? id;
          const visual = option.visualEntityId === id ? ", imagem principal" : "";
          return `${name} (${credit.roles.map((role) => labels[role] ?? role).join(", ") || "sem papel"}${visual})`;
        })
        .join(" · ")
    : "Sem entidades vinculadas";
}
export function ChangeList({ changes }: { changes: Change[] }) {
  return changes.length ? (
    <ul className="mt-2 space-y-1 text-sm">
      {changes.map((c, i) => (
        <li key={`${c.kind}-${c.path}-${i}`} className={c.action === "remove" ? "font-semibold text-danger" : "text-ink"}>
          {action[c.action] ?? c.action}: {c.kind === "category" ? "categoria" : c.kind === "option" ? "opção" : c.kind} · {c.path}
        </li>
      ))}
    </ul>
  ) : (
    <p className="mt-2 text-sm text-ink-muted">Nenhuma alteração de categoria ou opção identificada.</p>
  );
}
export function PreviewDetails({ preview }: { preview: Preview }) {
  const next = preview.projectedManifest;
  const current = preview.currentManifest;
  const nextCatalog = next?.entities ?? next?.artists ?? [];
  const currentCatalog = current?.entities ?? current?.artists ?? [];
  return (
    <div className="mt-4 space-y-4">
      <div className="grid grid-cols-3 gap-2 text-center text-sm">
        <p><strong className="block text-xl">{preview.categoryCount}</strong> categorias no arquivo</p>
        <p><strong className="block text-xl">{preview.optionCount}</strong> opções no arquivo</p>
        <p><strong className="block text-xl">{preview.artistCount}</strong> entidades resolvidas</p>
      </div>
      {preview.conflicts.length > 0 && (
        <div role="alert" className="rounded-lg border border-danger/40 p-3">
          <p className="font-semibold text-danger">Conflitos a resolver</p>
          <ul className="mt-1 list-inside list-disc text-sm">{preview.conflicts.map((c, i) => <li key={i}>{c}</li>)}</ul>
        </div>
      )}
      {preview.warnings.length > 0 && (
        <div className="rounded-lg border border-amber-500/40 p-3">
          <p className="font-semibold">Avisos</p>
          <ul className="mt-1 list-inside list-disc text-sm">{preview.warnings.map((w, i) => <li key={i}>{w}</li>)}</ul>
        </div>
      )}
      {next && (
        <>
          <div>
            <h3 className="font-semibold">Alterações propostas</h3>
            {current && current.name !== next.name && <p className="text-sm">Nome do evento: {current.name} → {next.name}</p>}
            {current && current.description !== next.description && <p className="text-sm">Descrição: {current.description || "sem descrição"} → {next.description || "sem descrição"}</p>}
            {current && (current.coverUrl !== next.coverUrl || JSON.stringify(current.coverAsset) !== JSON.stringify(next.coverAsset)) && <p className="text-sm">A capa do evento será alterada.</p>}
            {current && current.items.map((v) => v.externalKey).join("\0") !== next.items.map((v) => v.externalKey).join("\0") && <p className="text-sm">A lista ou ordem de categorias será alterada.</p>}
            <ChangeList changes={preview.changes} />
          </div>
          {preview.artistWrites.some((a) => a.update) && (
            <div className="rounded-lg border border-amber-500/50 p-3">
              <p className="font-semibold">Alterações no catálogo global</p>
              <p className="text-sm">Estes dados são compartilhados e podem mudar a apresentação de outros eventos.</p>
              <ul className="mt-1 list-inside list-disc text-sm">
                {preview.artistWrites.filter((a) => a.update).map((a) => (
                  <li key={a.key}>{a.key}: {a.artist.name}{a.artist.kind ? ` (${entityKindLabel(a.artist.kind)})` : ""}{a.artist.imageUrl ? ` · ${a.artist.imageUrl}` : " · sem URL de imagem"}</li>
                ))}
              </ul>
            </div>
          )}
          <details>
            <summary className="cursor-pointer font-semibold">Estrutura e créditos após a importação</summary>
            <p className="mt-1 text-sm text-ink-muted">A ordem abaixo é a ordem prevista da revisão.</p>
            {next.items.map((item) => {
              const oldItem = current?.items.find((v) => v.externalKey === item.externalKey);
              return (
                <div key={item.externalKey} className="mt-3 rounded-lg border border-mint/20 p-3">
                  <h4 className="font-semibold">
                    {item.group && <span className="mr-2 text-xs font-semibold text-mint-dark">[{item.group}]</span>}
                    {item.title} <span className="text-xs font-normal text-ink-muted">({item.externalKey})</span>
                  </h4>
                  {oldItem && oldItem.title !== item.title && <p className="text-sm text-ink-muted">Nome anterior: {oldItem.title}</p>}
                  {oldItem && oldItem.options.map((o) => o.externalKey).join("\0") !== item.options.map((o) => o.externalKey).join("\0") && <p className="text-sm text-ink-muted">A lista ou ordem de opções será alterada.</p>}
                  <ol className="mt-2 space-y-2">
                    {item.options.map((option) => {
                      const old = oldItem?.options.find((v) => v.externalKey === option.externalKey);
                      const now = describe(option, nextCatalog);
                      const before = old ? describe(old, currentCatalog) : null;
                      return (
                        <li key={option.externalKey} className="text-sm">
                          <strong>{option.label}</strong> <span className="text-xs text-ink-muted">({option.externalKey})</span>
                          {old && old.label !== option.label && <div className="text-ink-muted">Nome anterior: {old.label}</div>}
                          <div>{now}</div>
                          {before && before !== now && <div className="text-ink-muted">Antes: {before}</div>}
                          {old && (old.imageUrl !== option.imageUrl || JSON.stringify(old.imageAsset) !== JSON.stringify(option.imageAsset)) && <div className="text-ink-muted">A imagem da opção será alterada.</div>}
                        </li>
                      );
                    })}
                  </ol>
                </div>
              );
            })}
          </details>
          <details>
            <summary className="cursor-pointer font-semibold">Entidades resolvidas</summary>
            <ul className="mt-2 space-y-1 text-sm">
              {preview.artistWrites.map((entry) => (
                <li key={entry.key}>
                  {entry.artist.name}{entry.artist.kind ? ` (${entityKindLabel(entry.artist.kind)})` : ""} · {entry.key} · {entry.create ? "novo cadastro" : entry.update ? "atualizar catálogo" : "reutilizar"}
                </li>
              ))}
            </ul>
          </details>
        </>
      )}
    </div>
  );
}
