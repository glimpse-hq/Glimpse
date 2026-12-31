import {
  useMutation,
  useQueries,
  useQuery,
  useQueryClient,
} from "@tanstack/react-query";
import { useCallback, useEffect, useMemo, useState } from "react";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { useLingui } from "@lingui/react/macro";
import * as transcriptionsApi from "./api";
import { showErrorToast } from "../../shared/lib/errorToast";
import type { TranscriptionFilter, TranscriptionPage } from "../../types";

type CompletePayload = { record?: { id: string } | null };
type ErrorPayload = { stage: string; id?: string };

const PAGE_SIZE = 100;
const NO_PAGES: number[] = [];

type VisibleRange = { startIndex: number; endIndex: number };
type PageRequest = { filterKey: string; pages: number[] };

const getFilterKey = (filter: TranscriptionFilter) =>
  [
    filter.search ?? "",
    filter.afterMs ?? "",
    filter.beforeMs ?? "",
    filter.sort,
  ].join("\0");

const getPagesForRange = (
  { startIndex, endIndex }: VisibleRange,
  totalCount: number,
) => {
  const pageCount = Math.ceil(totalCount / PAGE_SIZE);
  const first = Math.max(0, Math.floor(startIndex / PAGE_SIZE) - 1);
  const last = Math.min(pageCount - 1, Math.floor((endIndex + 75) / PAGE_SIZE));
  const pages: number[] = [];
  for (let page = first; page <= last; page += 1) {
    if (page !== 0) pages.push(page);
  }
  return pages;
};

const hasSamePages = (request: PageRequest, pages: number[]) =>
  request.pages.length === pages.length &&
  request.pages.every((page, index) => page === pages[index]);

export const transcriptionKeys = {
  all: ["transcriptions"] as const,
  lists: () => [...transcriptionKeys.all, "list"] as const,
  page: (filter: TranscriptionFilter, page: number) =>
    [...transcriptionKeys.lists(), filter, page] as const,
  activity: (startMs: number) =>
    [...transcriptionKeys.all, "activity", startMs] as const,
  today: (dayKey: string) =>
    [...transcriptionKeys.all, "today", dayKey] as const,
};

export function useTranscriptionList(
  filter: TranscriptionFilter,
  enabled: boolean = true,
) {
  const filterKey = getFilterKey(filter);
  const [pageRequest, setPageRequest] = useState<PageRequest>(() => ({
    filterKey,
    pages: NO_PAGES,
  }));
  const requestedPages =
    pageRequest.filterKey === filterKey ? pageRequest.pages : NO_PAGES;
  const typos = /(?:^|\s)[\p{L}\p{M}]{5,}(?=\s|$)/u.test(filter.search ?? "");
  const exact = useQuery({
    queryKey: [...transcriptionKeys.page(filter, 0), "exact"],
    queryFn: () =>
      transcriptionsApi.getTranscriptionsPage(filter, PAGE_SIZE, 0, false),
    enabled: enabled && typos,
    staleTime: Infinity,
    gcTime: 60_000,
  });
  const pageOptions = (page: number) => ({
    queryKey: transcriptionKeys.page(filter, page),
    queryFn: () =>
      transcriptionsApi.getTranscriptionsPage(
        filter,
        PAGE_SIZE,
        page * PAGE_SIZE,
        typos,
      ),
    enabled: enabled && (!typos || exact.isFetched),
    staleTime: Infinity,
    gcTime: 60_000,
  });
  const first = useQuery({
    ...pageOptions(0),
    placeholderData: (previous) =>
      exact.data?.totalCount ? exact.data : previous,
  });
  const pageQueries = useQueries({
    queries: requestedPages.map(pageOptions),
  });
  const pageByIndex = useMemo(() => {
    const pages = new Map<number, TranscriptionPage>();
    if (first.data) pages.set(0, first.data);
    requestedPages.forEach((page, index) => {
      const data = pageQueries[index]?.data;
      if (data) pages.set(page, data);
    });
    return pages;
  }, [first.data, pageQueries, requestedPages]);
  const totalCount = pageByIndex.get(0)?.totalCount ?? 0;

  const requestRange = useCallback(
    (range: VisibleRange) => {
      const pages = getPagesForRange(range, totalCount);
      setPageRequest((current) => {
        if (current.filterKey === filterKey && hasSamePages(current, pages)) {
          return current;
        }
        return { filterKey, pages };
      });
    },
    [filterKey, totalCount],
  );

  const recordAt = useCallback(
    (index: number) => {
      const page = Math.floor(index / PAGE_SIZE);
      return pageByIndex.get(page)?.items[index % PAGE_SIZE];
    },
    [pageByIndex],
  );
  const previousTimestampAt = useCallback(
    (index: number) => {
      const page = Math.floor(index / PAGE_SIZE);
      const localIndex = index % PAGE_SIZE;
      const data = pageByIndex.get(page);
      if (!data) return undefined;
      return localIndex === 0
        ? data.previousTimestamp
        : data.items[localIndex - 1]?.timestamp;
    },
    [pageByIndex],
  );

  return {
    firstPage: pageByIndex.get(0),
    isPlaceholder: first.isPlaceholderData,
    filterKey,
    totalCount,
    recordAt,
    previousTimestampAt,
    requestRange,
    isLoading: !first.data && (exact.isLoading || first.isLoading),
    isFetched: !!first.data || first.isFetched,
  };
}

export function useTodayDictationStats(enabled: boolean = true) {
  const now = new Date();
  const start = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  const end = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1);
  const dayKey = start.toDateString();

  return useQuery({
    queryKey: transcriptionKeys.today(dayKey),
    queryFn: () =>
      transcriptionsApi.getTodayDictationStats(start.getTime(), end.getTime()),
    enabled,
    staleTime: Infinity,
  });
}

export function useDeleteTranscription() {
  const queryClient = useQueryClient();

  return useMutation({
    mutationFn: transcriptionsApi.deleteTranscription,
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: transcriptionKeys.all });
    },
  });
}

export function useRetryTranscription(enabled: boolean = true) {
  const [retryingIds, setRetryingIds] = useState<string[]>([]);
  const shouldListen = enabled || retryingIds.length > 0;

  useEffect(() => {
    if (!shouldListen) return;

    let cancelled = false;
    const unlisteners: UnlistenFn[] = [];

    const clearRetrying = (id?: string) => {
      if (!id) return;
      setRetryingIds((current) =>
        current.includes(id)
          ? current.filter((entry) => entry !== id)
          : current,
      );
    };

    // Cleanup errors belong to a cleanup retry, not a transcription one.
    listen<CompletePayload>("transcription:complete", (event) => {
      if (!cancelled) clearRetrying(event.payload?.record?.id);
    })
      .then((fn) => {
        if (cancelled) fn();
        else unlisteners.push(fn);
      })
      .catch(() => {});

    listen<ErrorPayload>("transcription:error", (event) => {
      if (!cancelled && event.payload?.stage !== "llm_cleanup") {
        clearRetrying(event.payload?.id);
      }
    })
      .then((fn) => {
        if (cancelled) fn();
        else unlisteners.push(fn);
      })
      .catch(() => {});

    return () => {
      cancelled = true;
      unlisteners.forEach((fn) => fn());
    };
  }, [shouldListen]);

  const mutation = useMutation({
    mutationFn: transcriptionsApi.retryTranscription,
    onMutate: (id) => {
      setRetryingIds((prev) => (prev.includes(id) ? prev : [...prev, id]));
    },
    onError: (_error, id) => {
      setRetryingIds((prev) => prev.filter((entry) => entry !== id));
    },
  });

  const cancelRetry = useMutation({
    mutationFn: transcriptionsApi.cancelRetryTranscription,
    onSettled: (_data, _error, id) => {
      setRetryingIds((prev) => prev.filter((entry) => entry !== id));
    },
  });

  return { retry: mutation, cancelRetry, retryingIds };
}

// Cleanup runs in the background; an id stays busy until its event arrives.
// Listens while mounted, since a cleanup can finish before a lazy listener is ready.
export function useRetryLlmCleanup() {
  const { t } = useLingui();
  const [cleaningIds, setCleaningIds] = useState<string[]>([]);

  useEffect(() => {
    let cancelled = false;
    const unlisteners: UnlistenFn[] = [];

    listen<CompletePayload>("transcription:complete", (event) => {
      const id = event.payload?.record?.id;
      if (cancelled || !id) return;
      setCleaningIds((prev) => prev.filter((entry) => entry !== id));
    })
      .then((fn) => {
        if (cancelled) fn();
        else unlisteners.push(fn);
      })
      .catch(() => {});

    listen<ErrorPayload>("transcription:error", (event) => {
      if (cancelled || event.payload?.stage !== "llm_cleanup") return;
      const failedId = event.payload.id;
      setCleaningIds((prev) =>
        failedId ? prev.filter((entry) => entry !== failedId) : [],
      );
      showErrorToast(
        t({
          id: "transcriptions.cleanup_retry_failed",
          message: "Couldn't clean up the transcription.",
        }),
      );
    })
      .then((fn) => {
        if (cancelled) fn();
        else unlisteners.push(fn);
      })
      .catch(() => {});

    return () => {
      cancelled = true;
      unlisteners.forEach((fn) => fn());
    };
  }, [t]);

  const mutation = useMutation({
    mutationFn: transcriptionsApi.retryLlmCleanup,
    onMutate: (id) => {
      setCleaningIds((prev) => (prev.includes(id) ? prev : [...prev, id]));
    },
    onError: (_error, id) => {
      setCleaningIds((prev) => prev.filter((entry) => entry !== id));
    },
  });

  return { retryLlm: mutation, cleaningIds };
}

export function useUndoLlmCleanup() {
  return useMutation({
    mutationFn: transcriptionsApi.undoLlmCleanup,
  });
}
