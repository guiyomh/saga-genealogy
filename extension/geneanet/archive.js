// The address of the file to save, for the browser's downloads; chrome/worker.js has Chrome's.
const Archive = (() => {
  // The browser reads the file after the download has started.
  const LASTS = 600000;

  const url = async () => {
    const file = SagaGeneanet.archive(await Store.all("people"), await Store.all("images"), new Date());
    const made = URL.createObjectURL(file);
    setTimeout(() => URL.revokeObjectURL(made), LASTS);
    return made;
  };

  return { url, LASTS };
})();
