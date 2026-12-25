// The recording, kept by the browser until the person erases it: the people, and their images.
const Store = (() => {
  const opened = new Promise((resolve, reject) => {
    const request = indexedDB.open("saga-geneanet", 1);
    request.onupgradeneeded = () => {
      request.result.createObjectStore("people", { keyPath: "key" });
      request.result.createObjectStore("images", { keyPath: "key" });
    };
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });

  const run = async (store, mode, work) => {
    const transaction = (await opened).transaction(store, mode);
    const request = work(transaction.objectStore(store));
    return new Promise((resolve, reject) => {
      transaction.oncomplete = () => resolve(request.result);
      transaction.onabort = () => reject(transaction.error);
    });
  };

  return {
    all: (store) => run(store, "readonly", (s) => s.getAll()),
    get: (store, key) => run(store, "readonly", (s) => s.get(key)),
    put: (store, value) => run(store, "readwrite", (s) => s.put(value)),
    clear: (store) => run(store, "readwrite", (s) => s.clear()),
  };
})();
