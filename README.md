<p align="center"><img src="app/cuzdone.svg" width="96" alt=""></p>
<h1 align="center">Cuzdone</h1>
<p align="center"><b>Every expense, done.</b><br>A simple monthly expense table for your desktop.</p>
<p align="center"><a href="https://cuzdone.onlinecs.org">Website</a> · <a href="README.tr.md">Türkçe</a></p>

![Cuzdone with the lilac theme](site/img/en/lila.webp)

Cuzdone is a table you write your monthly spending into. Installments and subscriptions show up in the coming months by themselves, so you only type what is new. The name comes from *cüzdan*, Turkish for wallet, and *done*.

## Features

- **Repeating expenses:** press ⇄ on a row and it is added to every month until the end of the year. Change the amount in one month and the later months follow. Delete it and it leaves the later months too.
- **Installments:** write `3/12` and the remaining ones land in their months, next year's too. The total you still owe is shown at the top. The ones from earlier months have their own section and are changed in the month they started. The eye button hides them in every month and leaves them out of the totals.
- **Wallets:** a separate table for the baby, your mother, the car or the holiday, each with its own totals. You start with one and add others when you need them.
- **Add with AI:** give your own assistant a bank screenshot or a statement. It writes the rows, you check them and they are added. [How it works](#with-an-ai-assistant)
- **Months at a glance:** every month's total on one strip, a year view by category, and the difference from last month.
- **Spending limits:** set a cap for the month or for a category, every month or just one. You see how much is left, and by how much you went over.
- **Search:** `Ctrl` `K` finds an expense in every month and adds it up.
- **Categories with colors:** type any name you like. Untick a category to leave it out of the totals.
- **Lock:** an optional password, and `Ctrl` `L` to lock at any time. It keeps people from seeing your spending by accident, [nothing more](#password).
- **Recycle bin and backups:** deleted rows can be brought back, and every change keeps the previous version in the `backups` folder.
- **From the terminal:** `cuzdone -add "Groceries | Milk | 4.50"` and [more](#from-the-terminal).
- **24 themes, light and dark, English and Turkish.**
- **Several currencies:** each expense keeps its own, totals are shown separately and never converted.
- **Local:** no account, no sync, no telemetry. The app never connects to the internet.

![Cuzdone with the dark theme](site/img/en/karanlik.webp)

## Install

| System | Download | |
| --- | --- | --- |
| Windows 10, 11 | [Cuzdone-windows-x64.exe](https://github.com/anilacar34/cuzdone/releases/latest/download/Cuzdone-windows-x64.exe) | One file, just open it. |
| macOS 11+ | [Cuzdone-macos.dmg](https://github.com/anilacar34/cuzdone/releases/latest/download/Cuzdone-macos.dmg) | Intel and Apple silicon. Drag it to Applications. |
| Debian, Ubuntu | [cuzdone-linux-x64.deb](https://github.com/anilacar34/cuzdone/releases/latest/download/cuzdone-linux-x64.deb) | `sudo apt install ./cuzdone-linux-x64.deb` |
| Other Linux | [cuzdone-linux-x64.tar.gz](https://github.com/anilacar34/cuzdone/releases/latest/download/cuzdone-linux-x64.tar.gz) | Needs WebKitGTK 4.1. `tar xzf cuzdone-linux-x64.tar.gz -C ~/.local` |

The files are not signed yet, so the system asks once. On Windows choose **More info → Run anyway**. On macOS open **System Settings → Privacy & Security → Open Anyway**.

Cuzdone is developed and used on Linux. On Windows and macOS every build is started and checked automatically, but it has had little real use there, so please [report](https://github.com/anilacar34/cuzdone/issues) what looks wrong.

It opens with sample data. **Clear the samples** at the bottom of the wallet menu removes it.

### Build from source

You need [Rust](https://rustup.rs) 1.89 or newer.

```bash
git clone https://github.com/anilacar34/cuzdone.git
cd cuzdone
./app/install.sh        # Linux and macOS: builds it and adds it to your applications
```

On Linux, install WebKitGTK 4.1 first:

| Distribution | Command |
| --- | --- |
| Arch, Manjaro | `sudo pacman -S --needed base-devel webkit2gtk-4.1` |
| Debian, Ubuntu | `sudo apt install build-essential libwebkit2gtk-4.1-dev` |
| Fedora | `sudo dnf install gcc gtk3-devel webkit2gtk4.1-devel` |

On Windows, run `cargo build --release` in the `app` folder. The program is `app\target\release\cuzdone.exe`.

## Your data

Everything is in one file, `data.json`. Earlier versions are in the `backups` folder next to it, and the settings (the gear at the top) open that folder with **browse**. **Download backup** puts a copy of everything in your Downloads folder. Updating or removing the app does not touch them. Copy the folder to another disk now and then.

| System | Folder |
| --- | --- |
| Windows | `%APPDATA%\Cuzdone` |
| macOS | `~/Library/Application Support/Cuzdone` |
| Linux | `~/.local/share/cuzdone` |

## Password

The password is a curtain, not a safe. It stops someone from opening the app and looking around, and keeps your spending off the screen if the app is opened by accident in the middle of a meeting. It does not encrypt your files: anyone who can use your account can read them, or open the app the way described below.

Forgot it? Open the app from a terminal with `--no-password`, then choose **Remove password** from the arrow next to the **Lock** button:

| System | Command |
| --- | --- |
| Linux | `cuzdone --no-password` |
| Windows | `.\Cuzdone-windows-x64.exe --no-password` |
| macOS | `/Applications/Cuzdone.app/Contents/MacOS/cuzdone --no-password` |

## From the terminal

New rows appear in the open window by themselves. `cuzdone -help` shows everything, in the language of the app.

```bash
cuzdone -w                 # lists the wallets and asks which one is active, or: cuzdone -w baby
cuzdone -l                 # this month's expenses
cuzdone -s                 # this month's summary, -s -all for every wallet
cuzdone -add "Groceries | Milk | 4.50"            # to the active wallet, with today's date
cuzdone -add "Home | Sofa | 120 | 1/9"            # 9 installments
cuzdone -add "Subscriptions | Music | 10 | monthly"
cuzdone -add "Subscriptions | Cloud | 9.99 EUR"   # another currency, without a code: the default one
cuzdone -edit 3 "Groceries | Milk | 5"            # 3: its number in the -l list
cuzdone -rm 3
cuzdone -i off             # hides installments that came from earlier months, -i on shows them
cuzdone -undo              # takes back the last addition
cuzdone -s -w baby -m 3 -y 2027                   # another wallet or month, for that command only
```

### With an AI assistant

**Add with AI**, under the categories, shows the steps. For one that you use in the browser, such as ChatGPT, copy the guide there, then paste the rows it gives you, check them and add them.

Give a bank screenshot, a statement or a list to an assistant that can run commands on your computer (Claude Code, Codex, Gemini CLI…) and say "add this to cuzdone". `cuzdone -ai` teaches it how: it checks the rows first with `-add -try`, shows them to you and adds them after you say yes. Cuzdone itself sends nothing anywhere, but what you give to the assistant goes to the company behind it, and the guide includes the names of your wallets and categories.

## Development

The page is a single file, `index.html`, and is built into the program. The window, saving, backups and the password are in `app/src` (Rust, [wry](https://github.com/tauri-apps/wry) and [tao](https://github.com/tauri-apps/tao)); what differs between systems is in `platform.rs`.

`./app/build.sh` runs the tests and puts `cuzdone` next to `index.html`. That copy keeps its data in the source folder (ignored by git) and reloads the page when you save it. Pushing a `v*` tag builds all systems on GitHub and publishes the files.

Interface texts are written in Turkish and translated by the `EN` table in `index.html` and `app/src/language.js`. The website is in `site`.

## License

[MIT](LICENSE). The website uses the Geologica font under the [SIL Open Font License](licenses/Geologica.txt).
