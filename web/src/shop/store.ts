// What all tabs of the shop share, in IndexedDB, which can hold a `CryptoKey`
// that cannot be exported.

let database: Promise<IDBDatabase> | undefined;

function open(): Promise<IDBDatabase> {
  return (database ??= new Promise((resolve, reject) => {
    const request = indexedDB.open("shop", 1);
    request.onupgradeneeded = () => request.result.createObjectStore("state");
    request.onsuccess = () => {
      // The browser may close it, when the site's data is cleared.
      request.result.onclose = () => void (database = undefined);
      resolve(request.result);
    };
    request.onerror = () => {
      database = undefined;
      reject(request.error);
    };
  }));
}

/** Runs `work` in one transaction and returns what it returned, once it is committed. */
async function within<T>(mode: IDBTransactionMode, work: (state: IDBObjectStore) => () => T): Promise<T> {
  const transaction = (await open()).transaction("state", mode);
  return new Promise((resolve, reject) => {
    const result = work(transaction.objectStore("state"));
    transaction.oncomplete = () => resolve(result());
    transaction.onabort = () => reject(transaction.error);
  });
}

export function get<T>(name: string): Promise<T | undefined> {
  return within("readonly", (state) => {
    const request = state.get(name);
    return () => request.result as T | undefined;
  });
}

export function set(name: string, value: unknown): Promise<void> {
  return within("readwrite", (state) => {
    state.put(value, name);
    return () => {};
  });
}

/** With `only`, removes only that value, or a value of that `id`. Says whether it removed one. */
export function remove(name: string, only?: string): Promise<boolean> {
  return within("readwrite", (state) => {
    let removed = false;
    const request = state.get(name);
    request.onsuccess = () => {
      const found = request.result;
      if (found === undefined || (only !== undefined && (found.id ?? found) !== only)) return;
      state.delete(name);
      removed = true;
    };
    return () => removed;
  });
}
