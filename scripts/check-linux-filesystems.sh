#!/usr/bin/env bash
# Extra filesystem coverage on disposable Ubuntu runners.
set -euo pipefail
binary="${1:?expected an omg binary}"
test "$(stat -f -c %T /dev/shm)" = tmpfs
python3 scripts/qualify-delete.py --binary "$binary" --root /dev/shm --report deletion-tmpfs.json
for fs in xfs btrfs; do
  (
    work="$(mktemp -d /var/tmp/omg-fs.XXXXXXXX)"
    export OMG_SANDBOX_MOUNT="$work/root" OMG_SANDBOX_IMAGE="$work/image"
    scripts/fs-sandbox.sh "$fs" up
    trap 'scripts/fs-sandbox.sh "$fs" down' EXIT
    root="$OMG_SANDBOX_MOUNT"
    test "$(stat -f -c %T "$root")" = "$fs"
    python3 scripts/qualify-delete.py --binary "$binary" --root "$root" --report "deletion-$fs.json"
  )
done
