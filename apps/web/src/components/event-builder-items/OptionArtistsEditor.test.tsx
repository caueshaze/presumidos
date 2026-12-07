import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { OptionArtistsEditor } from "./OptionArtistsEditor";
import type { Item, Option } from "./types";

const { get, post, auth } = vi.hoisted(() => ({ get: vi.fn(), post: vi.fn(), auth: { isAdmin: true } }));
vi.mock("@/lib/api", () => ({ api: { get, post } }));
vi.mock("@/hooks/useAuth", () => ({ useAuth: () => auth }));

it("saves ordered shared artist IDs for the option", async () => {
  auth.isAdmin = true;
  get.mockResolvedValue([{ id: "a", name: "Artista A" }, { id: "b", name: "Artista B" }]);
  post.mockResolvedValue(undefined);
  const load = vi.fn().mockResolvedValue(undefined);
  const option = { id: "option", label: "Disco", artistIds: ["a"], artists: [{ artistId: "a", name: "Artista A", roles: ["primary"] }] } as Option;
  render(<OptionArtistsEditor eventId="event" item={{ id: "item" } as Item} option={option} load={load} />);
  fireEvent.click(screen.getByText("Artistas vinculados (1)"));
  const selector = await screen.findByLabelText("Selecionar artista para Disco");
  await waitFor(() => expect(within(selector).getByText(/Artista B/)).toBeTruthy());
  fireEvent.change(selector, { target: { value: "b" } });
  fireEvent.click(screen.getByRole("button", { name: "Adicionar" }));
  fireEvent.click(within(screen.getByRole("group", { name: "Papéis de Artista B" })).getByLabelText("Compositor"));
  fireEvent.click(within(screen.getByRole("group", { name: "Papéis de Artista B" })).getByLabelText("Produtor"));
  fireEvent.click(screen.getAllByRole("button", { name: "Mover artista para cima" })[1]);
  fireEvent.click(screen.getByRole("button", { name: "Salvar artistas" }));
  await waitFor(() => expect(post).toHaveBeenCalledWith("/admin/events/event/items/item/options/option/artists", { artists: [{ artistId: "b", roles: ["composer", "producer"] }, { artistId: "a", roles: ["primary"] }] }));
  expect(load).toHaveBeenCalledWith("event");
});

it("does not expose the editor to non-administrators", () => {
  auth.isAdmin = false;
  const { container } = render(<OptionArtistsEditor eventId="event" item={{ id: "item" } as Item} option={{ id: "o", label: "A" }} load={vi.fn()} />);
  expect(container.textContent).toBe("");
});
