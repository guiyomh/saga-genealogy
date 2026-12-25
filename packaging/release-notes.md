The first version of Saga, a free and open-source genealogy program: a port of Gramps to Rust, with a new interface.

It is young: keep a copy of your tree in another format, such as a Gramps XML export.

## macOS

For a Mac with an Apple processor. Open `Saga-*.dmg` and drag Saga to the Applications folder.

Saga is not signed with a paid Apple certificate, so macOS refuses to open it the first time. To allow it, once:

1. Open Saga, and close the warning.
2. Open System Settings, then Privacy & Security.
3. Near the bottom, next to the message about Saga, click Open Anyway, and confirm.

## Windows

For Windows 10 or 11, on an Intel or AMD processor. Open `Saga-*-setup.exe`: it installs Saga for you alone, and asks for no administrator's password.

Saga is not signed with a paid certificate, so Windows warns you the first time. In the blue window, click More info, then Run anyway.

## Debian and Ubuntu

For Ubuntu 24.04 or later, and Debian 13 or later, on an Intel or AMD processor:

```bash
sudo apt install ./saga-genealogy_*_amd64.deb
```

## Known limits

- The images of the demonstration tree are not included.
- The model that reads the handwriting of records is not included. It is downloaded from the Preferences, under its own licence, which allows research or evaluation only.
