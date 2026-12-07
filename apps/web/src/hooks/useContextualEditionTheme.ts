import { useEffect, useLayoutEffect, useState } from "react";
import { useLocation, useParams, useSearchParams } from "react-router-dom";
import { useQueryClient } from "@tanstack/react-query";
import { usePools } from "@/hooks/queries";
import { syncThemeColor } from "@/hooks/useTheme";
import { normalizeEditionThemeKey } from "@/styles/editionThemes";
import type { AdminEventRecord, EventRecord, PoolSummary } from "@/types";

const SESSION_CACHE_KEY = "presumidos.editionThemes.v1";

function readThemeCache(): Record<string, string | null> {
  try {
    const raw = sessionStorage.getItem(SESSION_CACHE_KEY);
    return raw ? (JSON.parse(raw) as Record<string, string | null>) : {};
  } catch {
    return {};
  }
}

function writeThemeCache(key: string, themeKey: string | null) {
  try {
    const map = readThemeCache();
    if (map[key] === themeKey) return;
    map[key] = themeKey;
    sessionStorage.setItem(SESSION_CACHE_KEY, JSON.stringify(map));
  } catch {
    // ignore storage errors
  }
}

export function rememberEventTheme(eventId: string | undefined, themeKey: string | null | undefined) {
  if (!eventId) return;
  writeThemeCache(`event:${eventId}`, normalizeEditionThemeKey(themeKey));
}

export function useContextualEditionTheme(): string | null {
  const { pathname } = useLocation();
  const { poolId, eventId: routeEventId, token } = useParams();
  const [searchParams] = useSearchParams();
  const queryClient = useQueryClient();
  const [tick, setTick] = useState(0);

  const isPoolContext = Boolean(poolId && pathname.startsWith("/pools/"));
  const isInviteContext = Boolean(token && pathname.startsWith("/pools/join/"));
  const isEventBuilderContext = Boolean(routeEventId && pathname.startsWith("/events/"));
  const adminTab = searchParams.get("tab") ?? "overview";
  const adminEventId = pathname === "/admin" && adminTab === "events" ? searchParams.get("eventId") : null;
  const activeEventId = isEventBuilderContext ? routeEventId : adminEventId;

  const poolsQuery = usePools();

  useEffect(() => {
    return queryClient.getQueryCache().subscribe(() => {
      setTick((value) => value + 1);
    });
  }, [queryClient]);

  const resolvedThemeKey = (() => {
    void tick;
    if (isPoolContext && poolId) {
      const fromCache = queryClient.getQueryData<PoolSummary[]>(["pools"]);
      const poolList = fromCache ?? poolsQuery.data;
      const fromPools = poolList?.find((p) => p.id === poolId)?.event?.themeKey;
      if (fromPools !== undefined) {
        const normalized = normalizeEditionThemeKey(fromPools);
        writeThemeCache(`pool:${poolId}`, normalized);
        return normalized;
      }
      return normalizeEditionThemeKey(readThemeCache()[`pool:${poolId}`]);
    }

    if (isInviteContext && token) {
      const invite = queryClient.getQueryData<{ themeKey?: string | null }>(["public-invite", token]);
      if (invite && "themeKey" in invite) {
        return normalizeEditionThemeKey(invite.themeKey);
      }
      return null;
    }

    if (activeEventId) {
      const adminEvents = queryClient.getQueryData<AdminEventRecord[]>(["admin-events"]);
      const fromAdmin = adminEvents?.find((e) => e.id === activeEventId)?.themeKey;
      if (fromAdmin !== undefined) {
        const normalized = normalizeEditionThemeKey(fromAdmin);
        writeThemeCache(`event:${activeEventId}`, normalized);
        return normalized;
      }
      const myEvents = queryClient.getQueryData<EventRecord[]>(["custom-events-mine"]);
      const availableEvents = queryClient.getQueryData<EventRecord[]>(["custom-events-available"]);
      const fromEvents =
        myEvents?.find((e) => e.id === activeEventId)?.themeKey ??
        availableEvents?.find((e) => e.id === activeEventId)?.themeKey;
      if (fromEvents !== undefined) {
        const normalized = normalizeEditionThemeKey(fromEvents);
        writeThemeCache(`event:${activeEventId}`, normalized);
        return normalized;
      }
      return normalizeEditionThemeKey(readThemeCache()[`event:${activeEventId}`]);
    }

    return null;
  })();

  useLayoutEffect(() => {
    const root = document.documentElement;
    if (resolvedThemeKey) {
      root.setAttribute("data-edition-theme", resolvedThemeKey);
    } else {
      root.removeAttribute("data-edition-theme");
    }
    syncThemeColor();
  }, [resolvedThemeKey]);

  return resolvedThemeKey;
}
