/* Connect the runner-owned feth pair to QEMU's loopback datagram backend. */
#include <arpa/inet.h>
#include <errno.h>
#include <net/bpf.h>
#include <net/if.h>
#include <pcap/pcap.h>
#include <poll.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/socket.h>
#include <unistd.h>

static int serve(const char *name)
{
    char error[PCAP_ERRBUF_SIZE];
    pcap_t *link = pcap_create(name, error);
    if (!link || pcap_set_snaplen(link, 2048) || pcap_set_promisc(link, 1) ||
        pcap_set_immediate_mode(link, 1) || pcap_activate(link) < 0 ||
        pcap_datalink(link) != DLT_EN10MB)
        return 1;
    int bpf = pcap_get_selectable_fd(link);
    unsigned complete = 1;
    if (ioctl(bpf, BIOCSHDRCMPLT, &complete) < 0)
        return 1;
    /* Only forward frames originating at the host side of the private pair.
     * QEMU's guest NIC uses this fixed source MAC in the reverse direction. */
    struct bpf_program program;
    if (pcap_compile(link, &program, "not ether src 52:54:00:12:34:56", 1,
                     PCAP_NETMASK_UNKNOWN) || pcap_setfilter(link, &program))
        return 1;
    pcap_freecode(&program);
    int udp = socket(AF_INET, SOCK_DGRAM, 0);
    struct sockaddr_in endpoint = {
        .sin_len = sizeof(endpoint), .sin_family = AF_INET,
        .sin_addr.s_addr = htonl(INADDR_LOOPBACK), .sin_port = htons(40772)
    };
    if (udp < 0 || bind(udp, (struct sockaddr *)&endpoint, sizeof(endpoint)))
        return 1;
    endpoint.sin_port = htons(40773);
    if (connect(udp, (struct sockaddr *)&endpoint, sizeof(endpoint)))
        return 1;
    struct pollfd fds[] = {{bpf, POLLIN, 0}, {udp, POLLIN, 0}};
    if (pcap_setnonblock(link, 1, error)) return 1;
    while (poll(fds, 2, -1) > 0) {
        if (fds[0].revents & POLLIN) {
            struct pcap_pkthdr *header;
            const unsigned char *frame;
            int status;
            while ((status = pcap_next_ex(link, &header, &frame)) == 1) {
                if (header->caplen == header->len &&
                    send(udp, frame, header->len, 0) < 0 && errno != ECONNREFUSED)
                    return 1;
            }
            if (status < 0) return 1;
        }
        if (fds[1].revents & (POLLIN | POLLERR)) {
            unsigned char frame[2048];
            ssize_t len = recv(udp, frame, sizeof(frame), 0);
            if (len >= 14 && pcap_inject(link, frame, (size_t)len) != len)
                return 1;
        }
    }
    return 1;
}

int main(int argc, char **argv)
{
    if (argc != 2 || strncmp(argv[1], "feth", 4) || !argv[1][4] ||
        strspn(argv[1] + 4, "0123456789") != strlen(argv[1] + 4) ||
        !if_nametoindex(argv[1]))
        return 1;
    return serve(argv[1]);
}
