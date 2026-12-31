// The browser's loudspeaker. A page has one thread for the game, for drawing it and for
// working out its sound, so sound is worked out some way ahead of when it is heard: a little
// where the page keeps up, and more where it does not, as while a street is loading.

/** How many moments of sound are worked out at once: 21 ms of them at 48,000 a second. */
const PIECE = 1024;
/** How far ahead sound is worked out, in seconds: at the least and at the most. */
const LEAST_AHEAD_S = 0.06;
const MOST_AHEAD_S = 0.35;
/** How much further ahead it is after it ran out, and how much less after a while without. */
const FURTHER = 1.5;
const NEARER = 0.9;
const NEARER_AFTER_S = 5;
/** How often it is looked whether more is wanted, in milliseconds. */
const LOOKS_EVERY_MS = 10;
/** The most pieces that are worked out in one go, so that no frame waits long for them. */
const MOST_AT_ONCE = 4;
/** How long before sound begins again after it ran out, in seconds, and how long it takes to
 *  come up, in moments, so that it does not click. */
const BEGINS_IN_S = 0.03;
const COMES_UP_IN = 256;
/** What tells of a press that a browser takes as leave to be heard. */
const PRESSES = ["keydown", "pointerdown", "pointerup", "touchend", "click"];

let context = null;

/** Opens the loudspeaker and returns how many moments of sound it has to a second. */
export function open() {
  context = new (globalThis.AudioContext ?? globalThis.webkitAudioContext)({ latencyHint: "interactive" });
  return context.sampleRate;
}

/** Whether the browser lets the page be heard now. */
export function isAwake() {
  return context?.state === "running";
}

/**
 * Has the page heard from the player's first press on. Before it a browser refuses every sound,
 * and does not make up for it by itself: whoever was refused has to ask again. A page that is
 * out of sight is silent, as it stands still and what it was playing would go on for ever.
 *
 * `fill(moments)` puts the next moments of sound into the array it is given: the left one and
 * then the right one of each.
 */
export function play(fill) {
  const moments = new Float32Array(PIECE * 2);
  const seconds = PIECE / context.sampleRate;
  let ahead = LEAST_AHEAD_S;
  // Until when there is sound, and when it last ran out, by the clock of the loudspeaker.
  let until = 0;
  let ranOut = 0;

  const more = () => {
    if (!isAwake()) return;
    const now = context.currentTime;
    // The player hears a gap. Time goes on after it: to hurry through what was missed would
    // have two moments heard at once.
    const begins = until < now;
    if (begins) {
      if (until > 0) ahead = Math.min(ahead * FURTHER, MOST_AHEAD_S);
      until = now + BEGINS_IN_S;
      ranOut = now;
    } else if (now - ranOut > NEARER_AFTER_S) {
      ahead = Math.max(ahead * NEARER, LEAST_AHEAD_S);
      ranOut = now;
    }
    for (let made = 0; made < MOST_AT_ONCE && until < now + ahead; made++) {
      fill(moments);
      const piece = context.createBuffer(2, PIECE, context.sampleRate);
      const comesUp = begins && made === 0;
      for (const side of [0, 1]) {
        const heard = piece.getChannelData(side);
        for (let at = 0; at < PIECE; at++) heard[at] = moments[at * 2 + side];
        if (comesUp) for (let at = 0; at < COMES_UP_IN; at++) heard[at] *= at / COMES_UP_IN;
      }
      const source = context.createBufferSource();
      source.buffer = piece;
      source.connect(context.destination);
      source.start(until);
      until += seconds;
    }
  };
  setInterval(more, LOOKS_EVERY_MS);

  // Refused is refused: the next press asks again.
  const wake = () => {
    if (!isAwake() && !document.hidden) context.resume().then(more, () => {});
  };
  for (const press of PRESSES) addEventListener(press, wake, { capture: true, passive: true });
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) context.suspend().catch(() => {});
    else wake();
  });
  wake();
}
