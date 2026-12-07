import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { AdminBulkImportPanel } from "./AdminBulkImportPanel";

const { get, post, reauth } = vi.hoisted(() => ({ get: vi.fn(), post: vi.fn(), reauth: vi.fn() }));
vi.mock("@/lib/api", () => ({ api: { get, post } }));
vi.mock("@/hooks/queries", () => ({ useReauth: () => ({ mutateAsync: reauth }) }));
vi.mock("@/lib/adminReauth", () => ({ withAdminReauth: (action: () => Promise<unknown>) => action() }));
const text = JSON.stringify({ format: "presumidos.bulk-import", schemaVersion: 1, event: { key: "show" }, artists: [{ key: "a", name: "Artista" }], categories: [{ key: "cat", options: [{ key: "one", artists: [{ key: "a", roles: ["composer"] }] }] }] });
const resolved = { planId: "plan", stateToken: "token", eventId: null, categoryCount: 1, optionCount: 2, artistCount: 1, conflicts: [], warnings: [], changes: [{ kind: "option", path: "cat/old", action: "remove" }], artistWrites: [{ key: "a", artist: { id: "id-a", name: "Artista", imageUrl: null }, create: false, update: true }], currentManifest: null, projectedManifest: { name: "Show", artists: [{ id: "id-a", name: "Artista" }], items: [{ externalKey: "cat", title: "Categoria", kind: "single_choice", options: [{ externalKey: "one", label: "Obra", artists: [{ artistId: "id-a", roles: ["composer"] }] }] }] } };
const report = { planId: "plan", eventId: "event-id", versionId: "version-id", categoryCount: 1, optionCount: 2, artistCount: 1, changes: resolved.changes };
function upload(textValue = text) { const file = new File([textValue], "arquivo.json", { type: "application/json" }); Object.defineProperty(file, "text", { value: () => Promise.resolve(textValue) }); fireEvent.change(screen.getByLabelText("Arquivo JSON"), { target: { files: [file] } }); }
beforeEach(() => { vi.clearAllMocks(); get.mockResolvedValue([{ id: "id-a", name: "Artista existente", imageUrl: null }]); });

it("resolve conflitos, confirma sincronização e abre o evento após aplicar", async () => {
  const open = vi.fn();
  post.mockResolvedValueOnce({ ...resolved, planId: null, stateToken: null, conflicts: ["Artista 'a' tem nome semelhante; escolha vincular ou criar."], projectedManifest: null, artistWrites: [] }).mockResolvedValueOnce(resolved).mockResolvedValueOnce(report);
  render(<AdminBulkImportPanel onOpen={open} />);
  fireEvent.click(screen.getByText("Importador universal de eventos"));
  upload();
  await screen.findByText("Arquivo: arquivo.json");
  fireEvent.change(screen.getByLabelText("Modo de importação"), { target: { value: "sync" } });
  fireEvent.click(screen.getByRole("button", { name: "Gerar prévia" }));
  expect(await screen.findByText(/tem nome semelhante/)).toBeTruthy();
  fireEvent.click(screen.getByText("Resolver identidades e divergências"));
  fireEvent.change(screen.getByLabelText("Identidade de a"), { target: { value: "link" } });
  fireEvent.change(screen.getByLabelText("Participante para a"), { target: { value: "id-a" } });
  fireEvent.change(screen.getByLabelText("Se os dados forem diferentes"), { target: { value: "accept" } });
  fireEvent.click(screen.getByRole("button", { name: "Gerar nova prévia" }));
  await screen.findByText("Alterações no catálogo global");
  expect(post.mock.calls[1][1].decisions.artists.a).toEqual({ action: "link", artistId: "id-a", onConflict: "accept" });
  fireEvent.click(screen.getByText("Estrutura e créditos após a importação"));
  expect(screen.getByText(/Artista \(Compositor\)/)).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Revisar confirmação" }));
  const confirm = screen.getByRole("button", { name: "Confirmar e aplicar" });
  expect(confirm.hasAttribute("disabled")).toBe(true);
  expect(screen.getByText("Remoções previstas na revisão:")).toBeTruthy();
  fireEvent.click(screen.getByLabelText(/Confirmo a sincronização/));
  fireEvent.click(confirm);
  fireEvent.change(screen.getByLabelText("Senha de administrador"), { target: { value: "senha" } });
  fireEvent.click(screen.getByRole("button", { name: "Autenticar e aplicar" }));
  await screen.findByText("Importação aplicada");
  expect(reauth).toHaveBeenCalledWith("senha");
  expect(post.mock.calls[2][1]).toEqual({ planId: "plan", stateToken: "token", confirmSync: true });
  fireEvent.click(screen.getByRole("button", { name: "Abrir evento no construtor" }));
  expect(open).toHaveBeenCalledWith("event-id");
});

it("preserva arquivo e decisões depois de um plano obsoleto", async () => {
  post.mockResolvedValueOnce(resolved).mockRejectedValueOnce(new Error("O destino mudou desde a prévia; valide novamente.")).mockResolvedValueOnce(resolved);
  render(<AdminBulkImportPanel onOpen={() => {}} />);
  fireEvent.click(screen.getByText("Importador universal de eventos")); upload();
  await screen.findByText("Arquivo: arquivo.json");
  fireEvent.click(screen.getByText("Resolver identidades e divergências"));
  fireEvent.change(screen.getByLabelText("Identidade de a"), { target: { value: "keep" } });
  fireEvent.click(screen.getByRole("button", { name: "Gerar prévia" }));
  await screen.findByRole("button", { name: "Revisar confirmação" });
  fireEvent.click(screen.getByRole("button", { name: "Revisar confirmação" }));
  fireEvent.click(screen.getByRole("button", { name: "Confirmar e aplicar" }));
  fireEvent.change(screen.getByLabelText("Senha de administrador"), { target: { value: "senha" } });
  fireEvent.click(screen.getByRole("button", { name: "Autenticar e aplicar" }));
  expect(await screen.findByText(/O JSON e as decisões foram preservados/)).toBeTruthy();
  expect((screen.getByLabelText("Identidade de a") as HTMLSelectElement).value).toBe("keep");
  expect(screen.queryByRole("button", { name: "Revisar confirmação" })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Gerar nova prévia" }));
  await waitFor(() => expect(post).toHaveBeenCalledTimes(3));
  expect(post.mock.calls[2][1].content).toBe(text);
  expect(post.mock.calls[2][1].decisions.artists.a.action).toBe("keep");
});

it("rejeita JSON inválido sem chamar a prévia", async () => {
  render(<AdminBulkImportPanel onOpen={() => {}} />); fireEvent.click(screen.getByText("Importador universal de eventos")); upload("{");
  expect(await screen.findByText(/JSON inválido/)).toBeTruthy();
  expect(post).not.toHaveBeenCalled();
});

it("lê documentos V2 com entities, group, kind e visualEntityKey", async () => {
  const v2Text = JSON.stringify({
    format: "presumidos.bulk-import",
    schemaVersion: 2,
    event: { key: "globo-2027", name: "Globo de Ouro 2027", lockAt: "2027-01-10T20:00:00Z", revealAt: "2027-01-10T20:00:00Z" },
    entities: [
      { key: "fernanda", name: "Fernanda Torres", kind: "person" },
      { key: "ainda-estou-aqui", name: "Ainda Estou Aqui", kind: "movie" },
    ],
    categories: [{
      key: "best-actress",
      name: "Melhor Atriz",
      group: "Cinema",
      options: [{
        key: "fernanda-ainda-estou-aqui",
        name: "Fernanda Torres",
        visualEntityKey: "fernanda",
        entities: [{ key: "fernanda", roles: ["actor"] }, { key: "ainda-estou-aqui", roles: ["work"] }],
      }],
    }],
  });
  post.mockResolvedValueOnce({
    ...resolved,
    artistCount: 2,
    projectedManifest: {
      name: "Globo de Ouro 2027",
      entities: [
        { id: "id-f", name: "Fernanda Torres", kind: "person", imageUrl: null },
        { id: "id-m", name: "Ainda Estou Aqui", kind: "movie", imageUrl: null },
      ],
      items: [{
        externalKey: "best-actress",
        title: "Melhor Atriz",
        group: "Cinema",
        kind: "single_choice",
        options: [{
          externalKey: "fernanda-ainda-estou-aqui",
          label: "Fernanda Torres",
          visualEntityId: "id-f",
          entities: [{ entityId: "id-f", roles: ["actor"] }, { entityId: "id-m", roles: ["work"] }],
        }],
      }],
    },
    artistWrites: [
      { key: "fernanda", artist: { id: "id-f", name: "Fernanda Torres", kind: "person", imageUrl: null }, create: true, update: false },
      { key: "ainda-estou-aqui", artist: { id: "id-m", name: "Ainda Estou Aqui", kind: "movie", imageUrl: null }, create: true, update: false },
    ],
  });
  render(<AdminBulkImportPanel onOpen={() => {}} />);
  fireEvent.click(screen.getByText("Importador universal de eventos"));
  upload(v2Text);
  await screen.findByText("Arquivo: arquivo.json");
  fireEvent.click(screen.getByText("Resolver identidades e divergências"));
  expect(screen.getByText(/Pessoa/)).toBeTruthy();
  expect(screen.getByText(/Filme/)).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Gerar prévia" }));
  await screen.findByText("Estrutura e créditos após a importação");
  fireEvent.click(screen.getByText("Estrutura e créditos após a importação"));
  expect(screen.getByText(/\[Cinema\]/)).toBeTruthy();
  expect(screen.getByText(/Fernanda Torres \(Atuação, imagem principal\) · Ainda Estou Aqui \(Obra\)/)).toBeTruthy();
});
