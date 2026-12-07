import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { AdminArtistsPanel } from "./AdminArtistsPanel";

const { get, post } = vi.hoisted(() => ({ get: vi.fn(), post: vi.fn() }));
vi.mock("@/lib/api", () => ({ api: { get, post, upload: vi.fn() } }));

beforeEach(() => {
  vi.clearAllMocks();
});

it("creates a catalog entity with kind and server-generated ID", async () => {
  get.mockResolvedValue([]);
  post.mockResolvedValue({ id: "generated" });
  render(<AdminArtistsPanel />);
  expect(screen.getByText("Catálogo de entidades")).toBeTruthy();
  fireEvent.change(screen.getByLabelText("Tipo da entidade"), { target: { value: "movie" } });
  fireEvent.change(screen.getByLabelText("Nome da entidade"), { target: { value: "Ainda Estou Aqui" } });
  fireEvent.change(screen.getByLabelText("Referência externa"), { target: { value: "imdb-1" } });
  fireEvent.click(screen.getByRole("button", { name: "Adicionar entidade" }));
  await waitFor(() =>
    expect(post).toHaveBeenCalledWith("/admin/catalog-entities", {
      name: "Ainda Estou Aqui",
      kind: "movie",
      externalReference: "imdb-1",
      imageUrl: null,
    }),
  );
});

it("filters entities by kind and shows usage counters", async () => {
  get.mockResolvedValue([
    { id: "e-1", name: "Fernanda Torres", kind: "person", externalReference: null, imageUrl: null, imageAssetId: null, usageCount: 2, eventCount: 1 },
    { id: "e-2", name: "Ainda Estou Aqui", kind: "movie", externalReference: null, imageUrl: "https://example.test/poster.webp", imageAssetId: null, usageCount: 4, eventCount: 2 },
  ]);
  render(<AdminArtistsPanel />);
  await screen.findByText("Fernanda Torres");
  expect(screen.getByText("2 indicações · 1 eventos")).toBeTruthy();
  expect(screen.getByText("4 indicações · 2 eventos")).toBeTruthy();
  fireEvent.change(screen.getByLabelText("Filtrar por tipo"), { target: { value: "movie" } });
  expect(screen.queryByText("Fernanda Torres")).toBeNull();
  expect(screen.getByText("Ainda Estou Aqui")).toBeTruthy();
});
