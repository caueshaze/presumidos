import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { AdminTmdbEnrichment } from "./AdminTmdbEnrichment";

const { get, post } = vi.hoisted(() => ({ get: vi.fn(), post: vi.fn() }));
vi.mock("@/lib/api", () => ({ api: { get, post } }));

const entity = { id: "entity-1", name: "Ainda Estou Aqui", kind: "movie" as const, externalReference: null, imageUrl: null, imageAssetId: null };

beforeEach(() => {
  vi.clearAllMocks();
  vi.stubGlobal("confirm", vi.fn(() => true));
  get.mockResolvedValue({ configured: true });
});

it("searches and applies a manually selected backend candidate", async () => {
  post.mockImplementation(async (path: string) => path.endsWith("/search") ? [{
    entityId: entity.id, entityName: entity.name, candidates: [{ key: "candidate", resourceType: "movie", resourceId: 123,
      imageUrl: "https://image.tmdb.org/t/p/w342/test.jpg", originalName: "I'm Still Here", localizedName: "Ainda Estou Aqui", year: "2024", detail: "Drama" }],
  }] : { applied: true });
  const onApplied = vi.fn();
  render(<AdminTmdbEnrichment entities={[entity]} onApplied={onApplied} />);
  await screen.findByText("Buscar próximo lote sem imagem");
  fireEvent.click(screen.getByRole("checkbox", { name: "Selecionar Ainda Estou Aqui" }));
  fireEvent.click(screen.getByRole("button", { name: "Buscar selecionadas (1)" }));
  await screen.findByText("Original: I'm Still Here");
  fireEvent.click(screen.getByLabelText("Escolher"));
  fireEvent.click(screen.getByRole("button", { name: "Confirmar correspondências (1)" }));
  await waitFor(() => expect(post).toHaveBeenCalledWith("/admin/catalog-entities/tmdb/apply", {
    entityId: entity.id, candidateKey: "candidate", replaceImage: false,
  }));
  expect(onApplied).toHaveBeenCalledOnce();
});

it("requires an explicit replacement checkbox for an entity with an image", async () => {
  const withImage = { ...entity, imageUrl: "https://example.test/current.jpg" };
  post.mockImplementation(async (path: string) => path.endsWith("/search") ? [{
    entityId: entity.id, entityName: entity.name, candidates: [{ key: "candidate", resourceType: "movie", resourceId: 123,
      imageUrl: "https://image.tmdb.org/t/p/w342/test.jpg", originalName: "I'm Still Here", localizedName: "Ainda Estou Aqui", year: "2024", detail: null }],
  }] : { applied: true });
  render(<AdminTmdbEnrichment entities={[withImage]} onApplied={vi.fn()} />);
  await screen.findByText("Buscar próximo lote sem imagem");
  fireEvent.click(screen.getByRole("checkbox", { name: "Selecionar Ainda Estou Aqui" }));
  fireEvent.click(screen.getByRole("button", { name: "Buscar selecionadas (1)" }));
  await screen.findByText("Original: I'm Still Here");
  fireEvent.click(screen.getByLabelText("Escolher"));
  expect(screen.getByText("Confirmo a substituição da imagem existente")).toBeTruthy();
  expect(post).not.toHaveBeenCalledWith("/admin/catalog-entities/tmdb/apply", expect.anything());
});

it("filters the catalog by TMDB category and excludes unsupported music entities", async () => {
  const person = { ...entity, id: "person-1", name: "Pessoa", kind: "person" as const };
  const song = { ...entity, id: "song-1", name: "Canção", kind: "song" as const };
  render(<AdminTmdbEnrichment entities={[entity, person, song]} onApplied={vi.fn()} />);

  await screen.findByText("Buscar próximo lote sem imagem");
  expect(screen.getByRole("checkbox", { name: "Selecionar Ainda Estou Aqui" })).toBeTruthy();
  expect(screen.getByRole("checkbox", { name: "Selecionar Pessoa" })).toBeTruthy();
  expect(screen.queryByRole("checkbox", { name: "Selecionar Canção" })).toBeNull();

  fireEvent.change(screen.getByLabelText("Categoria para busca TMDB"), { target: { value: "movie" } });
  expect(screen.getByRole("checkbox", { name: "Selecionar Ainda Estou Aqui" })).toBeTruthy();
  expect(screen.queryByRole("checkbox", { name: "Selecionar Pessoa" })).toBeNull();
  expect(screen.queryByRole("checkbox", { name: "Selecionar Canção" })).toBeNull();
});
