# Invoked by system sh with a clean environment from the CLI. stdin is the
# already-open package image. Never resolve a user-supplied path as root.
set -eu
umask 077
cd /private/var/root
# The shell and its installer share an open directory lock. A killed shell
# cannot let a concurrent invocation overwrite an image still being installed.
exec 9<.
/usr/bin/lockf -s -t 10 9 || exit 78
stage=./.moth-tunnel-bootstrap
if [ ! -d "$stage" ]; then /bin/mkdir -m 700 "$stage"; fi
[ ! -L "$stage" ] && [ "$(/usr/bin/stat -f '%u:%OLp' "$stage")" = 0:700 ] || exit 78
/bin/rm -f "$stage/helper"
trap '/bin/rm -f "$stage/helper"; /bin/rmdir "$stage"' EXIT
/bin/dd bs=1048576 count=65 of="$stage/helper" 2>/dev/null
[ "$(/usr/bin/stat -f %z "$stage/helper")" -le 67108864 ] || exit 76
digest=$(/usr/bin/shasum -a 256 < "$stage/helper")
[ "${digest%% *}" = "$1" ] || exit 76
/bin/chmod 0700 "$stage/helper"
"$stage/helper" "$2" "$3"
