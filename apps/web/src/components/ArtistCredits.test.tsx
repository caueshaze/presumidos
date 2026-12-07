import { render, screen } from "@testing-library/react";
import { expect, it } from "vitest";
import { ArtistCredits, entityKindLabel } from "./ArtistCredits";

it("shows participant names and translated roles, including participants without roles", () => {
  render(
    <ArtistCredits
      artists={[
        { artistId: "a", name: "Artista A", roles: ["primary", "composer"] },
        { artistId: "b", name: "Artista B", roles: [] },
        { artistId: "c", name: "Fernanda Torres", kind: "person", roles: ["actor"] },
        { artistId: "d", name: "Ainda Estou Aqui", kind: "movie", roles: ["work", "writer"] },
      ]}
    />,
  );
  expect(screen.getByText("Artista A · Principal, Compositor")).toBeTruthy();
  expect(screen.getByText("Artista B")).toBeTruthy();
  expect(screen.getByText("Fernanda Torres · Atuação")).toBeTruthy();
  expect(screen.getByText("Ainda Estou Aqui · Obra, Roteiro")).toBeTruthy();
  expect(entityKindLabel("series")).toBe("Série");
  expect(entityKindLabel("team")).toBe("Time / Seleção");
});
