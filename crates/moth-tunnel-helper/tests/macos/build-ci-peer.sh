#!/bin/sh
# Run in the disposable Alpine build container on the Ubuntu controller.
set -eu
apk add --no-cache linux-virt python3 cpio openssl curl unzip
cp /boot/vmlinuz-virt /out/kernel
cp /fixture/rig.py /fixture/ci_single_route.py /fixture/full_peer.py /
curl --fail --location --silent --show-error --retry 3 https://github.com/XTLS/Xray-core/releases/download/v26.11.9/Xray-linux-64.zip -o /tmp/xray.zip
echo 'b651f7e1d9966ee2c1b1ee1bf8b52c72771824d3065dce96bbc8bcc19ed95f82  /tmp/xray.zip' | sha256sum -c
unzip -p /tmp/xray.zip xray > /usr/bin/xray
chmod 755 /usr/bin/xray
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 2 -subj '/CN=Moth isolated fixture CA' -keyout /tmp/ca.key -out /out/fixture-ca.pem
openssl req -new -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -subj '/CN=connectivitycheck.gstatic.com' -keyout /fixture.key -out /tmp/leaf.csr
echo 'subjectAltName=DNS:connectivitycheck.gstatic.com,IP:203.0.113.45' >/tmp/extensions
openssl x509 -req -in /tmp/leaf.csr -CA /out/fixture-ca.pem -CAkey /tmp/ca.key -CAcreateserial -out /fixture.pem -days 2 -extfile /tmp/extensions
openssl x509 -in /fixture.pem -outform DER | sha256sum | cut -d" " -f1 > /out/fixture-leaf.sha256
cp /out/fixture-ca.pem /fixture-ca.pem
chown nobody /fixture.key
chmod 600 /fixture.key
cat > /peer.json <<'PEER'
{"log":{"loglevel":"error"},"inbounds":[{"listen":"198.51.100.45","port":40770,"protocol":"vless","settings":{"clients":[{"id":"561311a8-7156-420a-b86b-6694ea6ab873"}],"decryption":"none"},"streamSettings":{"security":"tls","tlsSettings":{"certificates":[{"certificateFile":"/fixture.pem","keyFile":"/fixture.key"}]}}}],"outbounds":[{"protocol":"freedom","settings":{"finalRules":[{"action":"allow","ip":["198.51.100.45","203.0.113.45","2001:db8:4077::45","2001:db8:4078::45"],"port":"53,443,40771"},{"action":"block"}]}}]}
PEER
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
ip addr add 203.0.113.45/32 dev lo
ip -6 addr add 2001:db8:4078::45/128 dev lo
ip addr show dev eth0
echo 53 > /proc/sys/net/ipv4/ip_unprivileged_port_start
python3 -Bu /full_peer.py observe-ip &
exec su nobody -s /bin/sh -c 'exec python3 -Bu /full_peer.py'
INIT
chmod 755 /init
cd /
{ find bin etc lib sbin usr init rig.py ci_single_route.py full_peer.py peer.json fixture.key fixture.pem fixture-ca.pem; echo proc; echo sys; echo dev; echo tmp; } > /tmp/entries
cpio -o -H newc < /tmp/entries > /tmp/peer.cpio
gzip -1c /tmp/peer.cpio > /out/peer.gz
