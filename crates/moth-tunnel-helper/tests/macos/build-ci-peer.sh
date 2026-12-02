#!/bin/sh
# Run in the disposable Alpine build container on the Ubuntu controller.
set -eu
apk add --no-cache linux-virt python3 cpio
cp /boot/vmlinuz-virt /out/kernel
cp /fixture/rig.py /fixture/ci_single_route.py /
cat > /init <<'INIT'
#!/bin/sh
set -eu
mount -t proc proc /proc
mount -t sysfs sys /sys
mount -t devtmpfs dev /dev
exec </dev/ttyS0 >/dev/ttyS0 2>&1
set -x
modprobe virtio_pci
modprobe virtio_net
ip link set lo up
ip link set eth0 up
ip addr add 192.168.247.2/24 dev eth0
ip -6 addr add fd77:6d6f:7468:11::2/64 dev eth0
ip addr add 198.51.100.45/32 dev lo
ip -6 addr add 2001:db8:4077::45/128 dev lo
ip addr show dev eth0
exec su nobody -s /bin/sh -c 'exec python3 -Bu /rig.py peer 198.51.100.45 2001:db8:4077::45'
INIT
chmod 755 /init
cd /
{ find bin etc lib sbin usr init rig.py ci_single_route.py; echo proc; echo sys; echo dev; echo tmp; } > /tmp/entries
cpio -o -H newc < /tmp/entries > /tmp/peer.cpio
gzip -1c /tmp/peer.cpio > /out/peer.gz
