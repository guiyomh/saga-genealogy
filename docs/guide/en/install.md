# Install Saga

[Guide](README.md) · [Français](../fr/installer.md)

Take the latest version on the [releases page](https://github.com/guiyomh/saga-genealogy/releases). The dots in the names below stand for its number.

| Your computer | The file to download |
|---|---|
| Mac with an Apple processor (M1 or later), macOS 11 or later | `Saga-….dmg` |
| Ubuntu 24.04 or later, Debian 13 or later, Intel or AMD processor | `saga-genealogy_…_amd64.deb` |
| Windows 10 or 11, Intel or AMD processor | `Saga-…-setup.exe` |
| Mac with an Intel processor | No version yet |

To see which processor your Mac has: Apple menu, then **About This Mac**.

## On a Mac

1. Open the `.dmg` file you downloaded, and drag **Saga** to the **Applications** folder.
2. Open Saga. macOS refuses and shows a warning: close it. This is expected, as Saga is free and is not signed with a paid Apple certificate.
3. Open **System Settings**, then **Privacy & Security**.
4. Near the bottom, next to the message about Saga, click **Open Anyway**, and confirm.

You do this once for each version.

## On Windows

1. Open the `Saga-…-setup.exe` file you downloaded.
2. Windows shows a blue window, "Windows protected your PC". This is expected, as Saga is free and is not signed with a paid certificate. Click **More info**, then **Run anyway**.
3. Follow the installer. **Sharing between computers** lets the other computers of your network join a tree you share from this one ([Working together](working-together.md)): Windows then asks for an administrator's agreement. If you do not need it, untick it, and no agreement is asked.

Saga then appears in the Start menu, and a double-click on a `.saga` file opens it.

## On Ubuntu and Debian

Open a terminal in the folder of the downloaded file, and type:

```bash
sudo apt install ./saga-genealogy_*_amd64.deb
```

Saga then appears in the applications menu.

## Update Saga

Saga can tell you about a new version. At the first start, it asks at the bottom of the left column whether it may check at each start, then once a day while it stays open: until you answer **Yes**, it asks nothing of anyone. It only reads the list of its versions on GitHub; nothing of your tree is sent. You can change your mind in the Preferences, on the **General** page.

To check yourself, choose **Check for Updates…**, in the Saga menu on a Mac or in the menu **•••** at the foot of the left column:

1. Saga shows what the new version changes. Click **Download for Mac**, **Download for Windows** or **Download for Linux**: the file arrives in your browser.
2. Follow the steps shown. Saga installs nothing itself.

This check exists from version 0.3.0. With an older one, or if you prefer to do without it: [What is new](../../../CHANGELOG.md) tells what each version changes; close Saga, download the new version and install it as the first time, over the old one: on a Mac, choose **Replace**. Your trees and your settings are kept.

If you [work together](working-together.md) on a tree, update all the computers: they need the same version.

## Try Saga without risk

On the welcome screen, **Open the demonstration tree** opens a fictional family of 2,157 people. Try anything you like: your changes stay in a copy.

## Update and uninstall

- **Update**: install the new version over the old one. Your trees are separate files, which the installation does not touch.
- **Uninstall**: on a Mac, move Saga to the Trash; on Windows, open **Settings**, **Apps**, then uninstall Saga; on Ubuntu and Debian, type `sudo apt remove saga-genealogy`. Your trees stay on the computer.

Next: [First steps](first-steps.md).
