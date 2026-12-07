#!/bin/bash
# Builds tests/data/ntfs-fixture.img.gz (Linux, needs ntfs-3g and root):
#   ./make-ntfs-fixture.sh /tmp/fix.img 4 && gzip -9 -c /tmp/fix.img > ntfs-fixture.img.gz
set -e
img=$1; size=$2; mnt=$(mktemp -d)
rm -f "$img"; truncate -s ${size}M "$img"
mkntfs -F -Q -q -L arbol "$img" 2>/dev/null
ntfs-3g "$img" "$mnt"
cd "$mnt"
printf 'hello' > top.txt                                 # 5 B, resident
mkdir -p big/nested deep/a/b/c/d empty "Ünïcode Ordner"
yes arbol | head -c 300000 > big/a.bin                  # non-resident
yes arbol | head -c 200000 > big/nested/b.bin
yes arbol | head -c 1000 > "Ünïcode Ordner/ü.bin"
yes arbol | head -c 4096 > deep/a/b/c/d/leaf.bin
ln big/a.bin deep/hardlink.bin                           # hard link: count once
truncate -s 10M big/sparse.bin                           # sparse: 10 MiB size, ~0 on disk
for i in $(seq 1 300); do printf '%0100d' $i > "big/nested/f$i.txt"; done   # 300 x 100 B
cd /; umount "$mnt"; rmdir "$mnt"
