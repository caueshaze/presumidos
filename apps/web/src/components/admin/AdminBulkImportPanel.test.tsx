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
