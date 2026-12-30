/** The site's own database, and what in it holds files by their paths. */
const DATABASE = "open-world-earth.files";
const FILES = "files";

/** @type {Promise<IDBDatabase> | undefined} */
let opened;

function database() {
  opened ??= new Promise((resolve, reject) => {
    const asked = indexedDB.open(DATABASE, 1);
    asked.onupgradeneeded = () => asked.result.createObjectStore(FILES);
    asked.onsuccess = () => {
      const database = asked.result;
      // Another page of the site may want a newer one.
      database.onversionchange = () => {
        database.close();
        opened = undefined;
      };
      resolve(database);
    };
    asked.onerror = () => reject(asked.error);
    asked.onblocked = () => reject(new Error("another page holds it"));
  });
  return opened;
}

const words = (error) => String(error?.message || error);

/**
 * Reads the file at `path` and calls `done(bytes, problem)`: with neither when there is no
 * such file.
 */
export async function readKeptFile(path, done) {
  try {
    const files = (await database()).transaction(FILES).objectStore(FILES);
    const asked = files.get(path);
    asked.onsuccess = () => done(asked.result, undefined);
    asked.onerror = () => done(undefined, words(asked.error));
  } catch (error) {
    opened = undefined;
    done(undefined, words(error));
  }
}

/** Keeps `bytes` at `path` and calls `done(undefined, problem)` once they are safe. */
export async function keepFile(path, bytes, done) {
  try {
    const writing = (await database()).transaction(FILES, "readwrite");
    writing.oncomplete = () => done(undefined, undefined);
    writing.onabort = () => done(undefined, words(writing.error));
    writing.objectStore(FILES).put(bytes, path);
  } catch (error) {
    opened = undefined;
    done(undefined, words(error));
  }
}
