import { api, useMutation, useQuery, useQueryClient, type AdminPredictionRow, type PredictionReopenOverride, type PredictionScoreBreakdown, type ScoringJob } from "./shared";
import type { AdminCustomPredictionRow } from "@/types";

export function useAdminPredictions(filters: {
  eventId?: string;
  matchId?: string;
  userId?: string;
  poolId?: string;
  missingOnly?: boolean;
}) {
  const params = new URLSearchParams();
  if (filters.eventId) params.set("eventId", filters.eventId);
  if (filters.matchId) params.set("matchId", filters.matchId);
  if (filters.userId) params.set("userId", filters.userId);
  if (filters.poolId) params.set("poolId", filters.poolId);
  if (filters.missingOnly) params.set("missingOnly", "true");

  return useQuery({
    queryKey: ["admin-predictions", filters],
    queryFn: () =>
      api.get<AdminPredictionRow[]>(
        `/admin/predictions${params.toString() ? `?${params.toString()}` : ""}`,
      ),
  });
}

export function useAdminCustomPredictions(
  eventId: string | null,
  filters: {
    itemId?: string;
    userId?: string;
    poolId?: string;
    missingOnly?: boolean;
  },
) {
  const params = new URLSearchParams();
  if (filters.itemId) params.set("itemId", filters.itemId);
  if (filters.userId) params.set("userId", filters.userId);
  if (filters.poolId) params.set("poolId", filters.poolId);
  if (filters.missingOnly) params.set("missingOnly", "true");

  return useQuery({
    queryKey: ["admin-custom-predictions", eventId, filters],
    queryFn: () =>
      api.get<AdminCustomPredictionRow[]>(
        `/admin/events/${encodeURIComponent(eventId ?? "")}/custom-predictions${params.toString() ? `?${params.toString()}` : ""}`,
      ),
    enabled: !!eventId,
  });
}

export function useReopenPrediction() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (vars: {
      matchId: string;
      userId: string;
      reason: string;
      expiresAt: string;
    }) => api.post<PredictionReopenOverride>("/admin/predictions/reopen", vars),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["admin-predictions"] }),
  });
}

export function useRevokePredictionReopen() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (overrideId: string) =>
      api.post<void>("/admin/predictions/reopen/revoke", { overrideId }),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["admin-predictions"] }),
  });
}

export function useRecalculateMatch() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (vars: string | { matchId: string; eventId?: string }) => {
      const payload = typeof vars === "string" ? { matchId: vars } : vars;
      return api.post<ScoringJob>("/admin/scoring/recalculate-match", payload);
    },
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ["leaderboard"] });
      qc.invalidateQueries({ queryKey: ["admin-overview"] });
      qc.invalidateQueries({ queryKey: ["admin-user-breakdown"] });
    },
  });
}

export function useRecalculateEvent() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (eventId: string) =>
      api.post<ScoringJob>(`/admin/events/${encodeURIComponent(eventId)}/recalculate`),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ["leaderboard"] });
      qc.invalidateQueries({ queryKey: ["admin-overview"] });
      qc.invalidateQueries({ queryKey: ["admin-user-breakdown"] });
    },
  });
}

export function useRecalculateAll() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: () => api.post<ScoringJob>("/admin/scoring/recalculate-all"),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ["leaderboard"] });
      qc.invalidateQueries({ queryKey: ["admin-overview"] });
    },
  });
}

export function useUserBreakdown(
  userId: string | null,
  poolId: string | null,
  eventId?: string | null,
) {
  const params = new URLSearchParams();
  if (poolId) params.set("poolId", poolId);
  if (eventId) params.set("eventId", eventId);
  return useQuery({
    queryKey: ["admin-user-breakdown", userId, poolId, eventId ?? null],
    queryFn: () =>
      api.get<PredictionScoreBreakdown[]>(
        `/admin/scoring/users/${encodeURIComponent(userId ?? "")}/breakdown?${params.toString()}`,
      ),
    enabled: !!userId && !!poolId,
  });
}

