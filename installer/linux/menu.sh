#!/bin/sh
# Puts A Real Engine into the menu of the desktop, for this user:
#   ./menu.sh
# and takes it out again:
#   ./menu.sh --remove
# Nothing is copied: the menu starts the editor in this folder. Run it again
# after moving the folder.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
entry=${XDG_DATA_HOME:-$HOME/.local/share}/applications/a-real-engine.desktop

if [ "${1:-}" = --remove ]; then
    rm -f "$entry"
    echo "A Real Engine is no longer in the menu. Its folder is still here: $here"
    exit
fi

# In quotes, some signs need a backslash. The file itself needs each of those
# twice, and a percent sign twice as well.
program=$(printf '%s' "$here/real_editor" | sed -e 's/[\\"`$]/\\\\&/g' -e 's/%/%%/g')
mkdir -p "$(dirname "$entry")"
cat >"$entry" <<END
[Desktop Entry]
Type=Application
Name=A Real Engine
Comment=Make 2D and 3D games
Exec="$program"
Icon=$here/icon.png
Terminal=false
Categories=Development;
END
echo "A Real Engine is in the menu now."
