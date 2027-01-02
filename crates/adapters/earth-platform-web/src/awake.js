/**
 * Keeps the screen of a phone lit while somebody plays. It goes dark by itself after half a
 * minute without a touch, as while a phone is tilted to steer, a film is watched or a train
 * is ridden, and a page that is not seen stands still.
 */

/** How long after the last touch or key the screen is left to itself, in milliseconds. */
const PLAYS_MS = 5 * 60_000;
/** How often that is looked at, in milliseconds. */
const LOOKS_EVERY_MS = 15_000;
const PRESSES = ["pointerdown", "touchend", "keydown"];

let held;
let asks = false;
let pressed = 0;

async function hold() {
  if (held || asks || document.hidden) return;
  asks = true;
  try {
    const lock = await navigator.wakeLock.request("screen");
    held = lock;
    // The browser lets go of it when the page is out of sight.
    lock.addEventListener("release", () => {
      if (held === lock) held = undefined;
    });
  } catch {
    // Refused, as where the battery is nearly empty. The next press asks again.
  }
  asks = false;
}

/** Begins to. Does nothing in a browser that cannot. */
export function keepAwake() {
  if (!navigator.wakeLock) return;
  for (const press of PRESSES) {
    addEventListener(
      press,
      () => {
        pressed = performance.now();
        hold();
      },
      { capture: true, passive: true },
    );
  }
  setInterval(() => {
    const plays = pressed > 0 && performance.now() - pressed < PLAYS_MS;
    if (!plays) held?.release().catch(() => {});
    else hold();
  }, LOOKS_EVERY_MS);
}
