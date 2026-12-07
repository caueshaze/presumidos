import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter, Route, Routes, useNavigate } from "react-router-dom";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { useContextualEditionTheme } from "./useContextualEditionTheme";
import { EditionThemeSelector } from "@/components/EditionThemeSelector";
import type { PoolSummary } from "@/types";

vi.mock("@/hooks/queries", () => ({
  usePools: () => ({ data: undefined }),
}));

function Probe() {
  useContextualEditionTheme();
  const navigate = useNavigate();
  return (
    <div>
      <button type="button" onClick={() => navigate("/pools/pool-gg")}>
        Ir para Globo
      </button>
      <button type="button" onClick={() => navigate("/dashboard")}>
        Voltar ao painel
      </button>
    </div>
  );
}

describe("Contextual edition themes", () => {
  beforeEach(() => {
    document.documentElement.removeAttribute("data-edition-theme");
    sessionStorage.clear();
  });

  it("switches theme between editions and restores default on global pages", async () => {
    const user = userEvent.setup();
    const qc = new QueryClient();
    qc.setQueryData<PoolSummary[]>(["pools"], [
      {
        id: "pool-grammy",
        eventId: "ev-grammy",
        name: "Bolão Grammy",
        inviteCode: "GRAMMY1",
        memberCount: 1,
        createdBy: "u1",
        canClosePredictions: false,
        description: "",
        visibleRules: "",
        joinClosedAt: null,
        predictionsClosedAt: null,
        closedAt: null,
        reopenedAt: null,
        event: {
          id: "ev-grammy",
          name: "Grammy 2027",
          slug: "grammy-2027",
          kind: "custom",
          status: "active",
          endsAt: null,
          isHistorical: false,
          themeKey: "grammy",
        },
      },
      {
        id: "pool-gg",
        eventId: "ev-gg",
        name: "Bolão Globo",
        inviteCode: "GLOBO1",
        memberCount: 1,
        createdBy: "u1",
        canClosePredictions: false,
        description: "",
        visibleRules: "",
        joinClosedAt: null,
        predictionsClosedAt: null,
        closedAt: null,
        reopenedAt: null,
        event: {
          id: "ev-gg",
          name: "Globo de Ouro 2027",
          slug: "globo-2027",
          kind: "custom",
          status: "active",
          endsAt: null,
          isHistorical: false,
          themeKey: "golden-globes",
        },
      },
    ]);

    render(
      <QueryClientProvider client={qc}>
        <MemoryRouter initialEntries={["/pools/pool-grammy"]}>
          <Routes>
            <Route path="/pools/:poolId" element={<Probe />} />
            <Route path="/dashboard" element={<Probe />} />
          </Routes>
        </MemoryRouter>
      </QueryClientProvider>,
    );

    expect(document.documentElement.getAttribute("data-edition-theme")).toBe("grammy");

    await user.click(screen.getByRole("button", { name: "Ir para Globo" }));
    expect(document.documentElement.getAttribute("data-edition-theme")).toBe("golden-globes");

    await user.click(screen.getByRole("button", { name: "Voltar ao painel" }));
    expect(document.documentElement.getAttribute("data-edition-theme")).toBeNull();
  });

  it("renders EditionThemeSelector with palette preview and emits theme key", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<EditionThemeSelector value="" onChange={onChange} />);

    expect(screen.getByLabelText("Prévia da paleta Padrão Presumidos")).toBeTruthy();
    await user.selectOptions(screen.getByLabelText("Tema visual da edição"), "grammy");
    expect(onChange).toHaveBeenCalledWith("grammy");
  });
});
