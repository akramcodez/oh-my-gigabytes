#!/usr/bin/env bash
# Extra filesystem coverage on disposable Ubuntu runners.
set -euo pipefail
binary="${1:?expected an omg binary}"
for fs in xfs tmpfs btrfs; do
  (
    work="$(mktemp -d /var/tmp/omg-fs.XXXXXXXX)"
    root="$work/root"
    if [ "$fs" = tmpfs ]; then
      # /dev/shm is under the mandatory /dev exclusion.
      mkdir "$root"
      sudo mount -t tmpfs -o "size=128M,nosuid,nodev,mode=0700,uid=$(id -u)" tmpfs "$root"
      trap 'sudo umount "$root"' EXIT
    else
      export OMG_SANDBOX_MOUNT="$root" OMG_SANDBOX_IMAGE="$work/image"
      scripts/fs-sandbox.sh "$fs" up
      trap 'scripts/fs-sandbox.sh "$fs" down' EXIT
    fi
    test "$(stat -f -c %T "$root")" = "$fs"
    python3 scripts/qualify-delete.py --binary "$binary" --root "$root" --report "deletion-$fs.json"
  )
done
