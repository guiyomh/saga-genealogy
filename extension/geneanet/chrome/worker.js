// The background of the extension in Chrome: the same scripts as in Firefox, but for the file to save.
importScripts("sheet.js", "familysearch.js", "lib.js", "store.js", "link.js");

// A service worker cannot give a file an address: a hidden page of the extension does it (offscreen.js).
const Archive = {
  url: async () => {
    if (!(await browser.offscreen.hasDocument())) {
      await browser.offscreen.createDocument({
        url: "offscreen.html",
        reasons: ["BLOBS"],
        justification: "Give the recording an address, to save it as a file.",
      });
    }
    const { url, error } = await browser.runtime.sendMessage({ type: "archive" });
    if (error) throw new Error(error);
    return url;
  },
};

importScripts("background.js");
