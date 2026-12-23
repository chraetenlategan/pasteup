# Pasteup

**Paste a link, get a living desktop.** Pasteup is a free wallpaper app for Windows and Linux. Give it Pinterest boards, YouTube links, pictures, videos or folders and it rotates them behind your icons, on every monitor, with weather, water and clocks on top.

[Try it in your browser](https://chraetenlategan.github.io/pasteup/try/) · [Web page](https://chraetenlategan.github.io/pasteup/) · [Download](https://github.com/chraetenlategan/pasteup/releases)

![Two monitors, one with the Lakeside theme](docs/desktop.jpg)

![The Pasteup window](docs/window.jpg)

<sub>Photos: [Scuol-Motta Naluns, 11-10-2024. (actm.) 21](https://commons.wikimedia.org/wiki/File:Scuol-Motta_Naluns,_11-10-2024._(actm.)_21.jpg) by Agnes Monkelbaan, CC BY-SA 4.0; [Ніжний ранковий світло](https://commons.wikimedia.org/wiki/File:%D0%9D%D1%96%D0%B6%D0%BD%D0%B8%D0%B9_%D1%80%D0%B0%D0%BD%D0%BA%D0%BE%D0%B2%D0%B8%D0%B9_%D1%81%D0%B2%D1%96%D1%82%D0%BB%D0%BE.jpg) by Balkhovitin, CC BY-SA 3.0; [Fanal (Madeira, Portugal), Lorbeerwald -- 2025 -- 1532](https://commons.wikimedia.org/wiki/File:Fanal_(Madeira,_Portugal),_Lorbeerwald_--_2025_--_1532.jpg) by Dietmar Rabich, CC BY-SA 4.0; [Ponta de São Lourenço north north east](https://commons.wikimedia.org/wiki/File:Ponta_de_S%C3%A3o_Louren%C3%A7o_north_north_east.jpg) by Richard Bartz, CC BY-SA 3.0.</sub>

## What it does

- **Paste almost anything.** Pinterest boards, profiles and single pins (videos and GIFs too), YouTube videos, Shorts, live streams and playlists, picture and video addresses, ordinary web pages, local files and folders.
- **Follows boards.** New pins appear on their own. Pins you remove stay removed.
- **Modes.** Nature, Cars, City, Space, or your own. Each can have its own theme and pace, and a weekly schedule can switch between them.
- **Every monitor by itself**, the same on all, or one picture stretched across. Portrait pictures hang side by side instead of being cropped.
- **Effects** you can stack and tune: ripples, lake, wet window, rain, bubbles, snow, fog, petals, leaves, fireflies, embers, stars and more.
- **Clocks.** Six faces, nine fonts, optional backing plate, any time zone. Also weather, a countdown, a note, the name of the picture and system load.
- **Twelve themes** that set all of it at once, shown on your own picture, which you can save and share as a file.
- **Evening light.** Dims and warms the wallpaper between the hours you choose.
- **Find a setting** by typing what you want (Ctrl + K), and undo what you remove.
- **The desktop itself.** Hide, fade or auto-hide the taskbar, align its buttons, hide desktop icons, switch light and dark. Your original settings are remembered and put back.
- **Your own collections.** Host a list of links on GitHub Pages and paste its address. [Format](docs/collections.md).

## What it costs to run

Measured on a laptop with Intel Iris Xe graphics and two 1080p monitors, settings window closed, release build:

| On both monitors | Processor | Graphics | Memory |
| --- | --- | --- | --- |
| A picture and a clock | 0.1 % | 0 % | 290 to 350 MB |
| A picture, a clock and snow | 3.6 % | 33 % | 310 to 350 MB |
| A 720p video | 3.8 % | 23 % | 440 MB |

Drawing stops when a window covers the monitor, when the screen locks, and while programs you name are open. After five minutes out of sight the wallpaper pages close completely, which leaves about 10 MB in use. They need a few seconds to come back. All of this can be changed.

*Settings → Plain pictures* sets ordinary system wallpapers and draws nothing.

## Install

Take the newest file from [Releases](https://github.com/chraetenlategan/pasteup/releases): `.exe` for Windows 10 and 11, and `.deb`, `.rpm` or `.AppImage` for Linux when one is attached. The Windows installer is not signed yet, so SmartScreen will ask you to confirm.

To build it yourself, see [CONTRIBUTING.md](CONTRIBUTING.md).

### Linux

| Desktop | Live wallpaper | Taskbar and colour controls |
| --- | --- | --- |
| Hyprland, Sway and other wlroots compositors | Yes, layer shell | No |
| KDE Plasma | Yes | Dark mode, panel auto-hide |
| XFCE, Cinnamon, MATE, Openbox (X11) | Yes | What the desktop offers |
| GNOME | Through XWayland | Dark mode |

So far it has been run on Openbox (X11) and Sway (Wayland). The other rows are how it is built to behave and have not been tried yet, so [reports](https://github.com/chraetenlategan/pasteup/issues) are welcome.

GNOME does not let apps draw behind its icons. If the live wallpaper gets in the way there, switch to *Plain pictures*.

Wayland has no global hotkeys, so bind your own keys to these commands:

```sh
pasteup next
pasteup previous
pasteup pause          # or resume
pasteup mode cars
pasteup favourite      # or hide, for the picture under the mouse
pasteup add https://www.pinterest.com/someone/board/ --mode nature
```

## Please note

- Pasteup needs the internet to fetch pictures. What it has fetched is kept (2 GB by default), so it carries on offline.
- Pinterest has no public interface for this, so Pasteup reads the same public data its website widgets use. Private boards are not readable, a board gives its newest 50 pins, and Pinterest could change this at any time.
- Pictures belong to the people who made them. Pasteup is for your own desktop.
- No account, no tracking, no ads. It contacts only the sites you paste, plus [Open-Meteo](https://open-meteo.com) if you turn on the weather.

[How it works](docs/how-it-works.md) · [MIT licence](LICENSE)
