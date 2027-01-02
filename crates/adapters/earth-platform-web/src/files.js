/** How long the browser has to begin a download, in milliseconds. */
const DOWNLOAD_MS = 60_000;

/** Has the browser download `bytes` as a file of this name. */
export function giveFile(name, bytes) {
  const url = URL.createObjectURL(
    // Of no type the browser knows, so that it leaves the name as it is.
    new Blob([bytes], { type: "application/octet-stream" }),
  );
  const link = document.createElement("a");
  link.href = url;
  link.download = name;
  document.body.append(link);
  link.click();
  link.remove();
  setTimeout(() => URL.revokeObjectURL(url), DOWNLOAD_MS);
}

/**
 * Shows the player their files whose names end so, and calls
 * `came(name, bytes)` with each they choose, up to `most` and none longer
 * than `largestBytes`. A browser shows them only soon after a key or a click.
 */
export function askForFiles(ending, most, largestBytes, came) {
  const input = document.createElement("input");
  input.type = "file";
  input.accept = ending;
  input.multiple = true;
  // Safari may forget one that is not on the page while the player still chooses.
  input.hidden = true;
  document.body.append(input);
  input.addEventListener("cancel", () => input.remove());
  input.addEventListener("change", async () => {
    input.remove();
    const chosen = [...input.files]
      .filter((file) => file.name.endsWith(ending) && file.size <= largestBytes)
      .slice(0, most);
    for (const file of chosen) {
      try {
        came(file.name, new Uint8Array(await file.arrayBuffer()));
      } catch (error) {
        console.warn(`${file.name} was not read:`, error);
      }
    }
  });
  input.click();
}
