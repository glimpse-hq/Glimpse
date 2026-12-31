export type TranscriptionCompletePayload = {
  transcript: string;
  auto_paste: boolean;
};

export type DiscardNotice =
  "short" | "no_audio" | "quiet" | "no_speech" | "blocked";

export type TranscriptionRecord = {
  id: string;
  timestamp: string;
  text: string;
  has_raw_text: boolean;
  selected_text?: string | null;
  edit_instruction?: string | null;
  question?: string | null;
  question_client?: string | null;
  audio_available: boolean;
  status: "success" | "error";
  error_message?: string;
  llm_cleaned: boolean;
  speech_model: string;
  llm_model?: string | null;
  mode_name?: string | null;
};

export type TodayDictationStats = {
  count: number;
  words: number;
  audioSeconds: number;
  longestWords: number;
  longestAudioSeconds: number;
  llmCleanedCount: number;
};

export type TranscriptionSort =
  "relevance" | "recent" | "oldest" | "longest" | "shortest";

export type TranscriptionFilter = {
  search?: string;
  afterMs?: number;
  beforeMs?: number;
  sort: TranscriptionSort;
};

export type TranscriptionPage = {
  items: TranscriptionRecord[];
  totalCount: number | null;
  previousTimestamp: string | null;
};
