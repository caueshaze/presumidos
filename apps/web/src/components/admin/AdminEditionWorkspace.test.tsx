import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { tabs } from "./AdminWorkspacePrimitives";
import { AdminEventsPanel } from "./AdminEventsPanel";
import type { AdminEventRecord } from "@/types";

vi.mock("@/components/admin/AdminBulkImportPanel", () => ({
  AdminBulkImportPanel: () => <div data-testid="bulk-import" />,
}));

vi.mock("@/components/AdminManifestPanel", () => ({
  AdminManifestPanel: () => <div data-testid="manifest-panel" />,
}));

describe("Admin contextual reorganization", () => {
  it("exposes event-agnostic global navigation without Jogos, Palpites or Pontuação", () => {
    const labels = tabs.map((t) => t.label);
    expect(labels).toEqual([
      "Resumo",
      "Edições",
      "Catálogo",
      "Usuários",
      "Bolões",
      "Denúncias",
      "Auditoria",
      "Configurações",
    ]);
  });

  it("standardizes edition entry button as Gerenciar edição for football and custom events", async () => {
    const user = userEvent.setup();
    const onManage = vi.fn();
    render(
      <AdminEventsPanel
        events={[
          {
            id: "ev-fb",
            slug: "copa-2026",
            name: "Copa 2026",
            kind: "football",
            status: "active",
            origin: "system",
            itemCount: 104,
            optionCount: 0,
            poolCount: 3,
            poolCreationEnabled: true,
            updatedAt: "2026-06-01T12:00:00Z",
          } as AdminEventRecord,
          {
            id: "ev-cu",
            slug: "globo-2027",
            name: "Globo de Ouro 2027",
            kind: "custom",
            status: "draft",
            origin: "user",
            itemCount: 12,
            optionCount: 60,
            poolCount: 0,
            poolCreationEnabled: true,
            updatedAt: "2026-12-01T12:00:00Z",
          } as AdminEventRecord,
        ]}
        isLoading={false}
        isError={false}
        onApplied={vi.fn()}
        onManage={onManage}
      />,
    );

    const buttons = screen.getAllByRole("button", { name: "Gerenciar edição" });
    expect(buttons).toHaveLength(2);
    await user.click(buttons[0]);
    await user.click(buttons[1]);
    expect(onManage).toHaveBeenNthCalledWith(1, "ev-fb");
    expect(onManage).toHaveBeenNthCalledWith(2, "ev-cu");
  });
});
