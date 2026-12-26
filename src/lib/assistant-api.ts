import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type AssistantPhase =
  | "idle"
  | "input"
  | "loading"
  | "answering"
  | "speaking"
  | "error";

export interface AssistantState {
  phase: AssistantPhase;
  question: string | null;
  answer: string | null;
  message: string | null;
  ttsError: string | null;
  /** The wake word opened the box — start the mic without waiting for a click. */
  voice: boolean;
  /** Exchanges already in this quick-chat session. 0 = a fresh conversation. */
  turnCount: number;
  /** One line of the text selected in another app that this session is about,
   *  or null for an ordinary question. */
  selection: string | null;
}

/** One image attached to a question. `data` is base64 without the data-URI
 * prefix; camelCase matches the Rust `ImageAttachment` deserializer. */
export interface ImageAttachment {
  mediaType: string;
  data: string;
}

/** Submit a question (optionally with images); the answer arrives via the
 * `assistant-state` event. */
export const askAssistant = (
  question: string,
  images: ImageAttachment[] = [],
): Promise<void> => invoke("ask_assistant", { question, images });

/** Whether the active provider + model can accept image attachments. */
export const activeProviderSupportsImages = (): Promise<boolean> =>
  invoke("active_provider_supports_images");

/** Grow/shrink the input popup to fit its contents. Remind Mode wins over the
 *  image-thumbnail row — it hides attachments, so both are never true — and
 *  over the label row (follow-up chip or selected text), which it shares. */
export const resizeAssistantInput = (
  hasAttachments: boolean,
  remindMode: boolean,
  labelRow: boolean,
): Promise<void> =>
  invoke("resize_assistant_input", {
    hasAttachments,
    remindMode,
    followUp: labelRow,
  });

/** Suppress blur-dismiss while a native file-picker dialog is open. */
export const setAssistantDialogOpen = (open: boolean): Promise<void> =>
  invoke("set_assistant_dialog_open", { open });

export const closeAssistant = (): Promise<void> => invoke("close_assistant");

/** Reset the panel to the input phase for a follow-up question. */
export const assistantNewQuestion = (): Promise<void> =>
  invoke("assistant_new_question");

export const stopAssistantSpeech = (): Promise<void> =>
  invoke("stop_assistant_speech");

export const replayAssistantSpeech = (): Promise<void> =>
  invoke("replay_assistant_speech");

// --- Voice model (Kokoro TTS) assets ---

export interface TtsAssetInfo {
  id: string;
  label: string;
  size: string;
  downloaded: boolean;
}

export const ttsModelStatus = (): Promise<TtsAssetInfo[]> => invoke("tts_model_status");

export const downloadTtsModel = (id: string): Promise<void> =>
  invoke("download_tts_model", { id });

export const deleteTtsModel = (id: string): Promise<void> =>
  invoke("delete_tts_model", { id });

/** Stored phase (event-only phases like "error" are never returned here). */
export const getAssistantPhase = (): Promise<AssistantPhase> =>
  invoke("get_assistant_state");

/** Exchanges in the live session — for a webview that mounted mid-session (a
 *  reload) and so has no `assistant-state` event to learn the count from. */
export const getAssistantTurnCount = (): Promise<number> =>
  invoke("get_assistant_turn_count");

export const onAssistantState = (
  cb: (state: AssistantState) => void,
): Promise<UnlistenFn> =>
  listen<AssistantState>("assistant-state", (event) => cb(event.payload));
