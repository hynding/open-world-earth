/**
 * What the device lives on. Only some browsers say, Chrome and Edge among them; the others
 * keep it to themselves, and then nothing is known.
 */

let battery;
let asked = false;

/**
 * How full the battery is that is being run down, 0 to 1, or -1 while the device is plugged
 * in. Undefined where the browser does not say, or has not answered yet.
 */
export function batteryNow() {
  if (!asked) {
    asked = true;
    // It may be refused to a page inside another one.
    navigator.getBattery?.().then(
      (found) => {
        battery = found;
      },
      () => {},
    );
  }
  if (!battery) return undefined;
  return battery.charging ? -1 : battery.level;
}
