# Connection trial

A small program apart from Saga, to answer one question before anything is built: can several computers of a local network, on macOS in an application that is not signed by Apple, share changes over HTTP with JSON and a stream of events? It holds three invented people, writes no file, and never opens a tree.

One computer serves, the others join it by its address. The exchanges are neither encrypted nor protected by a code yet: only made-up data goes through, and only private addresses are answered.

| Request | What it does |
|---|---|
| `GET /hello` | The version of the protocol and the name of the server |
| `POST /changes` | One change, with the version of the record it starts from; 409 when the record has changed since |
| `POST /events` | Given a name: the whole state, then every change and who is connected, as server-sent events |

The window is a page of the web browser, served on the loopback address. The program itself makes the connections, so that macOS judges it as it would judge Saga. `bundle.sh` makes the macOS application, signed ad hoc as `packaging/macos/bundle.sh` does.

`cargo test` runs a server and several clients on one computer. With `SAGA_TRIAL_NO_BROWSER` set, the program prints the address of its page and opens nothing.
