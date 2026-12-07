import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { AdminArtistsPanel } from "./AdminArtistsPanel";

const { get, post } = vi.hoisted(() => ({ get: vi.fn(), post: vi.fn() }));
vi.mock("@/lib/api", () => ({ api: { get, post, upload: vi.fn() } }));

it("creates an artist using a server-generated ID", async () => {
  get.mockResolvedValue([]);
  post.mockResolvedValue({ id: "generated" });
  render(<AdminArtistsPanel />);
  fireEvent.click(screen.getByText("Catálogo de artistas"));
  fireEvent.change(screen.getByLabelText("Nome do artista"), { target: { value: "Artista" } });
  fireEvent.change(screen.getByLabelText("Referência externa"), { target: { value: "ref-1" } });
  fireEvent.click(screen.getByRole("button", { name: "Adicionar artista" }));
  await waitFor(() => expect(post).toHaveBeenCalledWith("/admin/artists", { name: "Artista", externalReference: "ref-1", imageUrl: null }));
});
