/**
 * Calling a function between two frames. A timer would do, but a browser makes each of several in
 * a row wait for 4 ms; a message comes at once, and the browser still draws in time.
 */

const waiting = [];
let sends;

/** Has `act` called as soon as the page is through with what it does now. */
export function doSoon(act) {
  if (!sends) {
    const { port1, port2 } = new MessageChannel();
    port1.onmessage = () => waiting.shift()?.();
    sends = port2;
  }
  waiting.push(act);
  sends.postMessage(0);
}
