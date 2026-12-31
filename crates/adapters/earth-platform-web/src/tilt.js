/**
 * Listening to how a phone or a tablet is turned. Safari says it only after the player
 * allowed it, and asks them only while the page handles a touch of theirs, so the page asks
 * at once and, where that is refused for want of a touch, again at the next one.
 */

/** How long a device has to say something once it may, in milliseconds. */
const ANSWERS_WITHIN_MS = 3000;
const GESTURES = ["touchend", "click", "keydown"];

let watched = false;
let last;
let refused = false;
/** Since when it might have said something, or undefined while it may not. */
let allowedAt;
let asking = false;

function heard(event) {
  // A computer without the sensor says once that it knows nothing.
  if (event.beta === null || event.gamma === null) return;
  last = [event.beta, event.gamma];
}

function refuse() {
  if (!watched) return;
  watchTilt(false);
  refused = true;
}

function ask() {
  if (!watched || asking || allowedAt !== undefined) return;
  const allow = globalThis.DeviceOrientationEvent?.requestPermission;
  if (!allow) {
    allowed();
    return;
  }
  asking = true;
  allow.call(DeviceOrientationEvent).then(
    (answer) => {
      asking = false;
      if (answer === "granted") allowed();
      else refuse();
    },
    () => {
      // It was no touch of the player's. The next may be.
      asking = false;
    },
  );
}

function allowed() {
  if (!watched) return;
  allowedAt = performance.now();
  for (const gesture of GESTURES) removeEventListener(gesture, ask, true);
}

/** Begins to listen, or stops. */
export function watchTilt(wanted) {
  if (wanted === watched) return;
  watched = wanted;
  last = allowedAt = undefined;
  refused = false;
  if (wanted) {
    addEventListener("deviceorientation", heard);
    for (const gesture of GESTURES) addEventListener(gesture, ask, true);
    ask();
  } else {
    removeEventListener("deviceorientation", heard);
    for (const gesture of GESTURES) removeEventListener(gesture, ask, true);
  }
}

/**
 * How the device lies: the angles beta and gamma of the W3C's Device Orientation, and how far
 * the picture is turned on its screen, all in degrees. Undefined until it says so.
 */
export function tiltNow() {
  if (!watched) return undefined;
  if (document.visibilityState !== "visible") {
    // Nothing is said to a page out of sight.
    if (allowedAt !== undefined) allowedAt = performance.now();
    return undefined;
  }
  if (last) {
    // iPhones and Android count the angle of `screen.orientation` opposite ways round, and
    // this older one the same way: 90 with the top of the phone to the left.
    const turned = globalThis.orientation ?? screen.orientation?.angle ?? 0;
    return new Float64Array([...last, turned]);
  }
  if (allowedAt !== undefined && performance.now() - allowedAt > ANSWERS_WITHIN_MS) refuse();
  return undefined;
}

/** Whether the device or the player refused since this was last asked. */
export function tiltRefused() {
  const was = refused;
  refused = false;
  return was;
}

/** Whether this is a device in the hands that may say how it lies. */
export function mayTilt() {
  return isSecureContext && navigator.maxTouchPoints > 0 && "DeviceOrientationEvent" in globalThis;
}
