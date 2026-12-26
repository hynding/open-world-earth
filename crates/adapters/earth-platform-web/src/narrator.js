/** Whether this browser can read text aloud. */
export function canNarrate() {
  return "speechSynthesis" in globalThis && "SpeechSynthesisUtterance" in globalThis;
}

/**
 * Reads `text` aloud in place of whatever is being read, at `rate` times
 * the usual speed.
 */
export function narrate(text, rate) {
  if (!canNarrate()) return;
  speechSynthesis.cancel();
  const words = new SpeechSynthesisUtterance(text);
  words.rate = rate;
  words.lang = document.documentElement.lang || "en";
  speechSynthesis.speak(words);
}

/** Whether something is being read or is about to be. */
export function isNarrating() {
  return canNarrate() && (speechSynthesis.speaking || speechSynthesis.pending);
}

/** Stops reading. */
export function stopNarrating() {
  if (canNarrate()) speechSynthesis.cancel();
}
