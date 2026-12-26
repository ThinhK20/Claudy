/** Languages offered for translation. The name itself is what goes into the
 *  request, so these are plain English names rather than codes. */
export const LANGUAGES = [
  "Vietnamese",
  "English",
  "Arabic",
  "Chinese (Simplified)",
  "Chinese (Traditional)",
  "Dutch",
  "French",
  "German",
  "Hindi",
  "Indonesian",
  "Italian",
  "Japanese",
  "Korean",
  "Polish",
  "Portuguese",
  "Russian",
  "Spanish",
  "Swedish",
  "Thai",
  "Turkish",
  "Ukrainian",
] as const;

/**
 * The list with `current` first, so the default is always the top choice.
 * A value that isn't in the list (a hand-edited settings file) is kept rather
 * than silently swapped for something else.
 */
export function languageChoices(current: string): string[] {
  const rest = LANGUAGES.filter((l) => l !== current);
  return current ? [current, ...rest] : rest;
}
