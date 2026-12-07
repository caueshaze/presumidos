import { useMemo, useState } from "react";
import { Card } from "@/components/ui/card";
import { Label, Select } from "@/components/ui/field";
import { useAdminCustomPredictions } from "@/hooks/queries";
import { formatKickoff } from "@/lib/utils";
import type { AdminUserRecord, PoolSummary } from "@/types";

type Props = {
  eventId: string;
  pools: PoolSummary[] | undefined;
  users: AdminUserRecord[] | undefined;
};

export function AdminCustomPredictionsPanel({ eventId, pools, users }: Props) {
  const [itemId, setItemId] = useState("");
  const [userId, setUserId] = useState("");
  const [poolId, setPoolId] = useState("");
  const [missingOnly, setMissingOnly] = useState(false);

  const query = useAdminCustomPredictions(eventId, {
    itemId: itemId || undefined,
    userId: userId || undefined,
    poolId: poolId || undefined,
    missingOnly,
  });

  const itemOptions = useMemo(() => {
    const map = new Map<string, string>();
    for (const row of query.data ?? []) {
      if (!map.has(row.itemId)) map.set(row.itemId, row.itemTitle);
    }
    return Array.from(map.entries());
  }, [query.data]);

  return (
    <Card>
      <div className="grid gap-3 md:grid-cols-4">
        <div>
          <Label>Pergunta</Label>
          <Select value={itemId} onChange={(e) => setItemId(e.target.value)}>
            <option value="">Todas</option>
            {itemOptions.map(([id, title]) => (
              <option key={id} value={id}>{title}</option>
            ))}
          </Select>
        </div>
        <div>
          <Label>Usuário</Label>
          <Select value={userId} onChange={(e) => setUserId(e.target.value)}>
            <option value="">Todos</option>
            {users?.map((u) => (
              <option key={u.user.id} value={u.user.id}>{u.user.username}</option>
            ))}
          </Select>
        </div>
        <div>
          <Label>Bolão</Label>
          <Select value={poolId} onChange={(e) => setPoolId(e.target.value)}>
            <option value="">Todos</option>
            {pools?.map((p) => (
              <option key={p.id} value={p.id}>{p.name}</option>
            ))}
          </Select>
        </div>
        <label className="flex items-end gap-2 pb-2 text-sm font-semibold text-ink">
          <input
            type="checkbox"
            checked={missingOnly}
            onChange={(e) => setMissingOnly(e.target.checked)}
          />
          Somente pendentes
        </label>
      </div>

      <div className="mt-5 space-y-2">
        {query.isLoading && <p className="text-sm text-ink-muted">Carregando palpites...</p>}
        {!query.isLoading && !(query.data?.length) && (
          <p className="text-sm text-ink-muted">Nenhum palpite encontrado para os filtros selecionados.</p>
        )}
        {query.data?.map((row) => (
          <div
            key={`${row.poolId}-${row.userId}-${row.itemId}`}
            className="flex flex-col gap-1 rounded-xl border border-mint/15 bg-card/75 px-4 py-3 sm:flex-row sm:items-center sm:justify-between"
          >
            <div>
              <p className="font-semibold text-ink">
                @{row.username} · {row.poolName}
              </p>
              <p className="text-xs text-ink-muted">
                {row.itemTitle} · fecha em {formatKickoff(row.lockAt)}
              </p>
            </div>
            <div className="text-sm font-semibold">
              {row.missing ? (
                <span className="text-yellow-dark">Pendente</span>
              ) : (
                <span className="text-mint-dark">{row.summary}</span>
              )}
            </div>
          </div>
        ))}
      </div>
    </Card>
  );
}
