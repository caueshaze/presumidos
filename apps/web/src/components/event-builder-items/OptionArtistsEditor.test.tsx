import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { OptionArtistsEditor } from "./OptionArtistsEditor";
import type { Item, Option } from "./types";

const { get, post, auth } = vi.hoisted(() => ({ get: vi.fn(), post: vi.fn(), auth: { isAdmin: true } }));
vi.mock("@/lib/api", () => ({ api: { get, post } }));
vi.mock("@/hooks/useAuth", () => ({ useAuth: () => auth }));

beforeEach(() => {
  vi.clearAllMocks();
});

it("saves ordered catalog entities, roles, and primary visual entity", async () => {
  auth.isAdmin = true;
  get.mockResolvedValue([
    { id: "a", name: "Fernanda Torres", kind: "person" },
    { id: "b", name: "Ainda Estou Aqui", kind: "movie" },
  ]);
  post.mockResolvedValue(undefined);
  const load = vi.fn().mockResolvedValue(undefined);
  const option = {
    id: "option",
    label: "Fernanda Torres — Ainda Estou Aqui",
    artistIds: ["a"],
    artists: [{ artistId: "a", name: "Fernanda Torres", kind: "person", roles: ["actor"] }],
  } as Option;
  render(<OptionArtistsEditor eventId="event" item={{ id: "item" } as Item} option={option} load={load} />);
  fireEvent.click(screen.getByText("Entidades vinculadas (1)"));
  const selector = await screen.findByLabelText("Selecionar entidade para Fernanda Torres — Ainda Estou Aqui");
  await waitFor(() => expect(within(selector).getByText(/Ainda Estou Aqui/)).toBeTruthy());
  fireEvent.change(screen.getByLabelText("Filtrar tipo de entidade para Fernanda Torres — Ainda Estou Aqui"), { target: { value: "movie" } });
  expect(within(selector).getByText(/Ainda Estou Aqui/)).toBeTruthy();
  fireEvent.change(selector, { target: { value: "b" } });
  fireEvent.click(screen.getByRole("button", { name: "Adicionar" }));
  fireEvent.click(within(screen.getByRole("group", { name: "Papéis de Ainda Estou Aqui" })).getByLabelText("Obra"));
  fireEvent.click(screen.getByLabelText("Imagem principal de Ainda Estou Aqui"));
  fireEvent.click(screen.getAllByRole("button", { name: "Mover entidade para cima" })[1]);
  fireEvent.click(screen.getByRole("button", { name: "Salvar vínculos" }));
  await waitFor(() =>
    expect(post).toHaveBeenCalledWith(
      "/admin/events/event/items/item/options/option/entities",
      {
        entities: [
          { entityId: "b", roles: ["work"] },
          { entityId: "a", roles: ["actor"] },
        ],
        visualEntityId: "b",
      },
    ),
  );
  expect(load).toHaveBeenCalledWith("event");
});

it("does not expose the editor to non-administrators", () => {
  auth.isAdmin = false;
  const { container } = render(<OptionArtistsEditor eventId="event" item={{ id: "item" } as Item} option={{ id: "o", label: "A" }} load={vi.fn()} />);
  expect(container.textContent).toBe("");
});
