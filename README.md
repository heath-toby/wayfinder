# Wayfinder

An accessible GTK4 file manager built in Rust, designed for tiled window managers and screen reader users.

Wayfinder puts accessibility first. Every element is navigable with a keyboard, announced by Orca, and designed for users who may never touch a mouse.

## Features

- **Full keyboard navigation** with arrow keys, Tab cycling, type-ahead file search, and wrapping menus
- **Screen reader support** via Orca with contextual announcements for every action
- **Sidebar** with places, bookmarks (Ctrl+D), mounted volumes, and editable layout
- **Context menu** with accessible roles, submenu navigation (Right/Left arrows), and dynamic actions
- **Custom actions** loaded from `.desktop` files -- extract archives, compress files, GPG encrypt/decrypt, and more
- **Nautilus scripts** support (`~/.local/share/nautilus/scripts/`)
- **FMA compatibility** (FileManager-Actions `.desktop` files from `/usr/share/file-manager/actions/`)
- **Drag and drop** between Wayfinder and other applications
- **Tab path completion** in the location bar with `~` expansion
- **Volume management** -- mount, unmount, and eject removable media from the sidebar
- **D-Bus FileManager1** service so other applications can open folders in Wayfinder
- **Copy/move with progress** dialog including time estimates and cancellation
- **Replace/Skip/Rename** conflict dialog when pasting over existing files
- **FUSE mount support** -- rclone, sshfs, and other FUSE mounts work without freezing. Async file monitoring, trash fallback to permanent delete, cross-device directory move
- **Wayfinder Sync** -- what you keep offline on an rclone drive stays in step with it both ways, like a native cloud app: your changes are sent up seconds after you save, changes made elsewhere come down within minutes, files kept offline open from the offline copy, and you're told what changed. A background service (`wayfinder-sync`), set up by a guide the first time you keep something offline
- **Session restore** -- all open windows and their directories are remembered on exit and restored on next launch
- **Font zoom** -- Ctrl+Plus/Minus/0 to zoom in, out, or reset (50%–300%, persisted)
- **Breadcrumb path bar** -- clickable path segments for quick navigation, F4 or header button to toggle
- **Recent files** -- sidebar entry showing recently opened files
- **Batch rename** -- find/replace across multiple selected files with live preview
- **Permission editor** -- interactive chmod in the Properties dialog with checkboxes and octal entry
- **List and grid views** switchable with Ctrl+1 / Ctrl+2
- **Open and Save dialog for other apps** -- Wayfinder's file chooser can replace your desktop's, via xdg-desktop-portal: file name first, the app's file types, recent folders, Space to choose a file and Space again to let it go (see [File chooser for other apps](#file-chooser-for-other-apps))
- **Bin integration** -- move to bin, restore, empty, with accessible confirmation dialogs

## Building and installing

No prebuilt binaries are provided: Wayfinder is built from source with Cargo. It builds three programs:

1. `wayfinder` — the file manager.
2. `wayfinder-sync` — Wayfinder Sync's background service (two-way sync of what you keep offline on rclone drives, and reconnecting encrypted drives after sleep). It must be installed in the same folder as `wayfinder`, where Wayfinder's setup guide looks for it.
3. `wayfinder-portal` — the file chooser other apps can use (optional; see [File chooser for other apps](#file-chooser-for-other-apps)).

### What you need to build it

- **Rust 1.88 or later**, with Cargo (declared as `rust-version` in `Cargo.toml`).
- **GTK 4.14 or later, with its development files**, and `pkg-config` (GTK's own libraries — GLib, Pango, Cairo, GDK-Pixbuf, Graphene — come with it).
- A C toolchain (for the GTK bindings' build scripts).

Nothing else: D-Bus, the file watcher and the rest are Rust crates, fetched by Cargo (`Cargo.lock` pins every version).

By distribution:

1. Gentoo: `gui-libs/gtk:4`, `virtual/pkgconfig`, and `dev-lang/rust` or `dev-lang/rust-bin`.
2. Arch: `gtk4`, `pkgconf`, `rust` (or `rustup`).
3. Debian and Ubuntu: `libgtk-4-dev`, `pkg-config`, `cargo` (or rustup, if the packaged Rust is older than 1.88).
4. Fedora: `gtk4-devel`, `pkgconf-pkg-config`, `cargo`.

### What it needs at run time

- GTK 4.14 or later.
- `gvfs` (with its UDisks2 volume monitor) and `udisks2`: drives in the sidebar, mounting, encrypted (LUKS) drives.
- A D-Bus session bus.
- Optional: `rclone`, for direct rclone operations and Wayfinder Sync (which also needs a systemd user session).
- Optional: `xdg-desktop-portal` 1.18 or later, for Wayfinder's file chooser in other apps.
- Optional: `bsdtar`, `zip`, `gpg`, `seahorse`, `zenity`, for the bundled context menu actions.

### Building

```bash
git clone https://github.com/heath-toby/wayfinder.git
cd wayfinder
cargo build --release --locked
cargo test --locked        # optional: the unit tests need no display
```

That builds all three programs, in `target/release/`. (`--locked` uses exactly the dependency versions in `Cargo.lock`.) To build only some: `cargo build --release --locked --bin wayfinder --bin wayfinder-sync`.

To build a released version rather than the latest code, check out its tag first (`git checkout v2.9.0`).

### Installing for everyone

```bash
# The programs (wayfinder-sync beside wayfinder)
install -Dm755 target/release/wayfinder        /usr/bin/wayfinder
install -Dm755 target/release/wayfinder-sync   /usr/bin/wayfinder-sync
install -Dm755 target/release/wayfinder-portal /usr/bin/wayfinder-portal

# App menus
install -Dm644 data/org.wayfinder.FileManager.desktop -t /usr/share/applications/

# "Show in folder" from other apps: kept aside, for each user to choose (below)
install -Dm644 data/org.freedesktop.FileManager1.service -t /usr/share/wayfinder/

# The bundled context menu actions
install -Dm644 data/actions/*.desktop -t /usr/share/wayfinder/actions/

# The file chooser for other apps (optional)
install -Dm644 data/org.freedesktop.impl.portal.desktop.wayfinder.service -t /usr/share/dbus-1/services/
install -Dm644 data/wayfinder.portal -t /usr/share/xdg-desktop-portal/portals/
```

The D-Bus service files name `/usr/bin`; installed elsewhere, change their `Exec` lines to match.

`org.freedesktop.FileManager1.service` doesn't go in `/usr/share/dbus-1/services/`: other file managers (Nautilus among them) install a file of that name there, since only one program can answer apps' "show in folder" requests. Each user who wants Wayfinder to answer them copies it to `~/.local/share/dbus-1/services/`, which takes precedence (see [Default file manager](#default-file-manager)). Installing the portal files only makes the file chooser available: choosing it as a desktop's file dialog is each user's setting (`install-portal.sh` does that for you, below).

Wayfinder Sync's systemd user unit isn't installed here: Wayfinder's setup guide writes it (to `~/.config/systemd/user/wayfinder-sync.service`, pointing at the `wayfinder-sync` beside `wayfinder`) the first time you keep something offline on an rclone drive.

### Installing for yourself only

```bash
install -Dm755 target/release/wayfinder      ~/.local/bin/wayfinder
install -Dm755 target/release/wayfinder-sync ~/.local/bin/wayfinder-sync
mkdir -p ~/.local/share/wayfinder/actions
cp data/actions/*.desktop ~/.local/share/wayfinder/actions/
./install-portal.sh        # optional: the file chooser for other apps
```

For the desktop file and the D-Bus service in `~/.local`, see [Default file manager](#default-file-manager).

### Packaging

- Build with `cargo build --release --locked` (or your distribution's Cargo helper, building all binaries); the files to install are those under [Installing for everyone](#installing-for-everyone). There's no other build system, configure step or generated file.
- Don't install `org.freedesktop.FileManager1.service` into `/usr/share/dbus-1/services/`: it collides with other file managers' (Nautilus's, for one). Ship it in `/usr/share/wayfinder/` for users to copy, as above.
- A live (`9999`) Gentoo ebuild can use the `cargo` and `git-r3` eclasses with `cargo_live_src_unpack`, which fetches the crates in `src_unpack`; a versioned one lists the crates from `Cargo.lock` (`pycargoebuild` writes the list).
- `RDEPEND`: GTK 4.14 or later, plus `gvfs` and `udisks2`; `rclone` and `xdg-desktop-portal` as optional extras. `BDEPEND`: Rust 1.88 or later and `pkg-config`.
- The unit tests (`cargo test`) need no display. One uses the kernel keyring, and passes where the keyring isn't usable (in a build sandbox, say).

### Default file manager

`data/org.wayfinder.FileManager.desktop` puts Wayfinder in app menus and lets it be chosen to open folders. Installed in `~/.local` instead of `/usr`, give its `Exec` and `TryExec` the full path to `wayfinder`, then:

```bash
install -Dm644 data/org.wayfinder.FileManager.desktop -t ~/.local/share/applications/
update-desktop-database ~/.local/share/applications
xdg-mime default org.wayfinder.FileManager.desktop inode/directory
```

Apps that "show in folder" (a browser's downloads, an editor's "reveal file") ask for `org.freedesktop.FileManager1`. Wayfinder answers while it's running; `data/org.freedesktop.FileManager1.service` starts it to answer when it isn't (in `~/.local/share/dbus-1/services/` it takes precedence over Nautilus's; change its `Exec` path to match). Started that way it opens no window until asked, and exits on its own if nothing asks.

## File chooser for other apps

Many apps don't draw their own Open and Save dialogs: they ask xdg-desktop-portal for one, and it hands the request to your desktop's dialog (usually GNOME's). `wayfinder-portal` is a dialog it can hand them to instead.

```bash
./install-portal.sh              # for you: ~/.local/bin and your own settings
./install-portal.sh --system     # the program in /usr/bin instead
./install-portal.sh --uninstall  # put things back (add --system if installed that way)
```

The script builds `wayfinder-portal`, installs it and registers it with D-Bus, installs `data/wayfinder.portal` into `/usr/share/xdg-desktop-portal/portals/` (the only place xdg-desktop-portal looks, so this one step asks for your password), and adds one line to your portal settings for the desktop you're in (`~/.config/xdg-desktop-portal/<desktop>-portals.conf`, made from the system's if you don't have one):

```ini
org.freedesktop.impl.portal.FileChooser=wayfinder;gnome;gtk;
```

File dialogs go to Wayfinder first, then to whatever served them before. Everything else the portals do is unchanged.

### Which apps use it

- **GTK4 apps** and **Chromium-based apps** (Chromium, Brave, Electron apps such as VSCodium and Signal): straight away.
- **Firefox and LibreWolf**: set `widget.use-xdg-desktop-portal.file-picker` to `1` in `about:config`.
- **GTK3 apps**: only those that ask for a "native" dialog, and only with `GTK_USE_PORTAL=1` in your session's environment.
- **Qt apps**: with `QT_QPA_PLATFORMTHEME=xdgdesktopportal`.
- **LibreOffice** draws its dialogs itself, its own or GTK's, so it keeps them.

An app already open when you install it may need restarting.

### Using the dialog

In Tab order:

1. **File name** (Alt+N) -- the cursor starts here, the name selected without its extension, so typing replaces the name and keeps the type. Whatever you type is remembered as your name.
2. **Reset file name** (Alt+R) -- only while the name differs from the one the app suggested; puts the app's back.
3. **Save as type** / **Files of type** (Alt+T) -- the app's file types, if it gave any. The list shows only files of that type, and when saving, the name's extension follows the type.
4. Any options of the app's own (an encoding, say).
5. **Location** (Alt+L) -- type a path and press Enter; Up and Down go through your ten most recent folders.
6. **More options** (Alt+M) -- shows or hides the places sidebar, Back/Forward/Up and the file list. Remembered between uses.
7. **Cancel**, then the app's **Save** or **Open**.

In the file list: Enter opens a folder; **Space chooses a file, and Space again lets it go** (the name goes back to yours). Type letters to jump to a name. Where the app allows several files, Space chooses each and Ctrl+A chooses every file shown. Ctrl+1 shows the files as a grid and Ctrl+2 as a list; the dialog starts in whichever Wayfinder last used, and a change here carries over to Wayfinder. Alt+Left, Alt+Right and Alt+Up go back, forward and up from anywhere. When opening, you can also type names into File name (`"a.txt" "b.txt"` for several); a folder typed is gone into. Saving over an existing file always asks first. Escape cancels.

## Usage

```bash
wayfinder                    # Restores previous session (or opens home directory)
wayfinder /path/to/folder    # Opens a specific directory
```

### Keyboard shortcuts

| Key | Action |
|-----|--------|
| Enter | Open file or folder |
| Backspace | Go to parent directory |
| Alt+Left | Go back |
| Alt+Right | Go forward |
| Alt+Up | Go to parent directory |
| Ctrl+L | Focus location bar |
| Tab (in location bar) | Path completion |
| Ctrl+D | Bookmark current folder |
| Delete (on bookmark) | Remove bookmark |
| Ctrl+Up/Down (on bookmark) | Reorder bookmark |
| Ctrl+H | Toggle hidden files |
| Ctrl+1 / Ctrl+2 | Switch to grid / list view |
| F3 | Toggle sidebar |
| F4 | Toggle breadcrumb bar |
| Ctrl+F | Search files |
| Ctrl+A | Select all |
| Space | Toggle selection on focused file |
| Shift+Space | Range selection |
| Escape | Clear selection |
| Ctrl+C | Copy (all windows) |
| Ctrl+X | Cut (all windows) |
| Ctrl+V | Paste (all windows) |
| Ctrl+Shift+C | Copy (this window only) |
| Ctrl+Shift+X | Cut (this window only) |
| Ctrl+Shift+V | Paste (this window only) |
| F2 | Rename |
| Ctrl+Shift+F2 | Batch rename (multiple selected files) |
| Ctrl+Shift+N | New folder |
| Delete | Move to Bin |
| Shift+Delete | Delete permanently |
| Ctrl+Z | Undo trash (restore last trashed) |
| Ctrl+N | New window |
| Ctrl+` | Open terminal in current directory |
| Ctrl+I | Properties |
| Shift+F10 / Menu | Context menu |
| Ctrl+Plus / Ctrl+= | Zoom in |
| Ctrl+Minus | Zoom out |
| Ctrl+0 | Reset zoom |
| Ctrl+? | Keyboard shortcuts window |
| Tab | Cycle focus: file list → navigation buttons → location bar |
| Type any letters | Jump to matching file |

### Custom actions

Wayfinder loads context menu actions from `.desktop` files in these directories (first match wins):

1. `~/.local/share/wayfinder/actions/` -- user actions
2. `~/.local/share/file-manager/actions/` -- FMA user actions
3. `/usr/share/file-manager/actions/` -- FMA system actions (apps install here)
4. `/usr/share/wayfinder/actions/` -- system Wayfinder actions
5. `/usr/local/share/wayfinder/actions/` -- system Wayfinder actions (alternate prefix)
6. `~/.local/share/nautilus/scripts/` -- Nautilus scripts

Action file format:

```ini
[Desktop Entry]
Name=Extract Here
TryExec=bsdtar
Exec=sh -c 'cd "$(dirname "$1")" && bsdtar xf "$1"' _ %f
MimeType=application/zip;application/x-tar;
```

`TryExec` makes the action invisible if the command is not installed. `MimeType` restricts which files the action appears for (omit for all files). Exec supports `%f` (single file), `%F` (multiple files), `%u` (single URI), `%U` (multiple URIs).

### D-Bus integration

Wayfinder registers as `org.freedesktop.FileManager1`. Other applications can open folders:

```bash
gdbus call --session \
  -d org.freedesktop.FileManager1 \
  -o /org/freedesktop/FileManager1 \
  -m org.freedesktop.FileManager1.ShowFolders \
  "['file:///home']" ""
```

### Encrypted drives

A locked (LUKS) drive shows in the sidebar as, say, "909 GB Encrypted (unmounted)". Choosing it asks for its passphrase, then unlocks and mounts it through GVfs and UDisks, as Nautilus does; a btrfs filesystem is mounted at its top level, so each subvolume is a folder. Unmounting it from Wayfinder locks it again.

UDisks mounts with its own default options. To give one drive its own, add a section for its filesystem's UUID (from `lsblk -f`, the UUID of the filesystem inside the encrypted partition) to `/etc/udisks2/mount_options.conf`:

```ini
[/dev/disk/by-uuid/5023922d-a24e-4cd1-8bd4-d7155a526d46]
btrfs_defaults=compress=zstd:3,noatime,discard=async
```

For `discard` to reach an SSD through the encryption, let the LUKS header allow it once, while the drive is unlocked (it asks for the passphrase):

```bash
sudo cryptsetup refresh --allow-discards --persistent luks-<partition UUID>
```

### Sidebar configuration

Right-click or press Menu on the sidebar to access "Edit Sidebar". Toggle places on or off, and reorder with Ctrl+Up/Down. Configuration is saved in `~/.config/wayfinder/sidebar`.

Bookmarks are stored in `~/.config/gtk-3.0/bookmarks`, compatible with Nautilus and other GTK file managers.

## Architecture

Wayfinder is a pure Rust GTK4 application using the gtk-rs bindings. No libadwaita dependency.

```
src/
  app/           Application subclass, D-Bus startup
  window/        Main window, keyboard navigation, actions
  context_menu/  Accessible popover menu with submenu support
  sidebar/       Places, bookmarks, volumes, edit dialog
  file_model/    Directory loading, sorting, filtering, file monitor
  file_object/   GObject data model for file entries
  file_ops/      Copy, move, trash, delete with progress and conflict dialogs
  views/         List view (ColumnView) and grid view with drag sources
  actions/       Custom action loading and execution
  dbus/          org.freedesktop.FileManager1 service
  navigation/    Back/forward/up history stack
  search/        File name search/filter
  shortcuts/     Keyboard shortcut registration
  properties/    File properties and permission editor
  clipboard/     Global and window-local clipboard
  state.rs       Persistent state (window size, sort, zoom, sidebar, session restore)
  portal/        XDG Desktop Portal file chooser backend (separate binary)
```

## Licence

Wayfinder is free software, released under the GNU General Public License, version 3 or (at your option) any later version (GPL-3.0-or-later). The full text is in [LICENSE](LICENSE).
