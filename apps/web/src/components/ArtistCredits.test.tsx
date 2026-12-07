import { render, screen } from "@testing-library/react";
import { expect, it } from "vitest";
import { ArtistCredits } from "./ArtistCredits";

it("shows participant names and translated roles, including participants without roles", () => {
  render(<ArtistCredits artists={[{ artistId: "a", name: "Artista A", roles: ["primary", "composer"] }, { artistId: "b", name: "Artista B", roles: [] }]} />);
  expect(screen.getByText("Artista A · Principal, Compositor")).toBeTruthy();
  expect(screen.getByText("Artista B")).toBeTruthy();
});
