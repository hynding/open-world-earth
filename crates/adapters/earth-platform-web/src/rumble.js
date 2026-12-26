/**
 * Shakes every gamepad that can for `ms` milliseconds, in place of whatever
 * it was doing: `strong` and `weak`, 0 to 1, are how hard its heavy and its
 * light motor go.
 */
export function shake(strong, weak, ms) {
  for (const gamepad of navigator.getGamepads?.() ?? []) {
    gamepad?.vibrationActuator
      ?.playEffect?.("dual-rumble", {
        duration: ms,
        strongMagnitude: strong,
        weakMagnitude: weak,
      })
      // One without two motors refuses, and there is nothing to be done.
      .catch(() => {});
  }
}
