# Install Saga

[Guide](README.md) · [Français](../fr/installer.md)

> **The first version, 0.1.0, is in preparation.** It will appear on the [releases page](https://github.com/guiyomh/saga-genealogy/releases). While that page is empty there is nothing to download; you can only [build Saga from its source code](../../../CONTRIBUTING.md), which takes some knowledge of development.

| Your computer | The file to download |
|---|---|
| Mac with an Apple processor (M1 or later), macOS 11 or later | `Saga-0.1.0.dmg` |
| Ubuntu 24.04 or later, Debian 13 or later, Intel or AMD processor | `saga-genealogy_0.1.0_amd64.deb` |
| Windows 10 or 11, Intel or AMD processor | `Saga-0.1.0-setup.exe` |
| Mac with an Intel processor | No version yet |

To see which processor your Mac has: Apple menu, then **About This Mac**.

## On a Mac

1. Open the `.dmg` file you downloaded, and drag **Saga** to the **Applications** folder.
2. Open Saga. macOS refuses and shows a warning: close it. This is expected, as Saga is free and is not signed with a paid Apple certificate.
3. Open **System Settings**, then **Privacy & Security**.
4. Near the bottom, next to the message about Saga, click **Open Anyway**, and confirm.

You only do this once.

## On Windows

1. Open the `Saga-0.1.0-setup.exe` file you downloaded.
2. Windows shows a blue window, "Windows protected your PC". This is expected, as Saga is free and is not signed with a paid certificate. Click **More info**, then **Run anyway**.
3. Follow the installer. **Sharing between computers** lets the other computers of your network join a tree you share from this one ([Working together](working-together.md)): Windows then asks for an administrator's agreement. If you do not need it, untick it, and no agreement is asked.

Saga then appears in the Start menu, and a double-click on a `.saga` file opens it.

## On Ubuntu and Debian

Open a terminal in the folder of the downloaded file, and type:

```bash
sudo apt install ./saga-genealogy_0.1.0_amd64.deb
```

Saga then appears in the applications menu.

## Try Saga without risk

On the welcome screen, **Open the demonstration tree** opens a fictional family of 2,157 people. Try anything you like: your changes stay in a copy.

## Update and uninstall

- **Update**: install the new version over the old one. Your trees are separate files, which the installation does not touch.
- **Uninstall**: on a Mac, move Saga to the Trash; on Windows, open **Settings**, **Apps**, then uninstall Saga; on Ubuntu and Debian, type `sudo apt remove saga-genealogy`. Your trees stay on the computer.

Next: [First steps](first-steps.md).
