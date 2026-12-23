import type { AudioSources, Bookmark } from "./library";

export type RecordingCapabilities = {
  system_audio: boolean;
  app_selection: boolean;
};

export type AudioApp = {
  id: string;
  name: string;
  icon?: string | null;
};

export type SelectedApp = {
  id: string;
  name: string;
  icon?: string | null;
};

export type RecordingSources = {
  microphone: { device_id: string | null } | null;
  system_audio: { apps: SelectedApp[] | null } | null;
};

export type RecordingSessionStatus = "idle" | "recording" | "paused" | "saving";

// "none" is digital silence, "quiet" some signal but never speech-loud.
export type SourceSound = "none" | "quiet" | "heard";

export type RecordingSessionState = {
  status: RecordingSessionStatus;
  elapsed_ms: number;
  sources: AudioSources;
  levels: { microphone: number; system_audio: number };
  sound: { microphone: SourceSound; system_audio: SourceSound };
  bookmarks: Bookmark[];
  finish_requested: boolean;
  // An AI agent reading the live transcript; empty when it gave no name.
  follower: string | null;
  // Sources turned off mid-recording; they record silence.
  microphone_off: boolean;
  system_audio_off: boolean;
  system_audio_missed: boolean;
};
