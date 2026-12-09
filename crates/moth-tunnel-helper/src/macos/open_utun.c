#include "handoff.h"
#include <net/if_utun.h>
#include <stdio.h>
#include <arpa/inet.h>
#include <ifaddrs.h>
#include <fcntl.h>
#include <net/if.h>
#include <sys/sockio.h>
#include <sys/sysctl.h>
#include <net/route.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/kern_control.h>
#include <sys/socket.h>
#include <sys/sys_domain.h>
#include <unistd.h>

/* The kernel selects an unused interface. A successful caller retains the
 * connected descriptor until the supervisor releases its lifetime socket. */
static int open_utun(void *unused)
{
    (void)unused;
    struct ctl_info info = {0};
    strlcpy(info.ctl_name, UTUN_CONTROL_NAME, sizeof(info.ctl_name));
    int fd = socket(PF_SYSTEM, SOCK_DGRAM, SYSPROTO_CONTROL);
    if (fd < 0)
        return -1;
    /* The helper serializes acquisition and network commands on its lease.
     * Its child processes must not prolong the lifetime of the interface. */
    if (fcntl(fd, F_SETFD, FD_CLOEXEC) < 0 || ioctl(fd, CTLIOCGINFO, &info) < 0) {
        int error = errno;
        close(fd);
        errno = error;
        return -1;
    }
    struct sockaddr_ctl address = {
        .sc_len = sizeof(address), .sc_family = AF_SYSTEM,
        .ss_sysaddr = AF_SYS_CONTROL, .sc_id = info.ctl_id
    };
    if (connect(fd, (struct sockaddr *)&address, sizeof(address)) < 0) {
        int error = errno;
        close(fd);
        errno = error;
        return -1;
    }
    return fd;
}

int moth_trial_acquire(void)
{
    const char *enrolled = getenv("SUDO_UID");
    char *end;
    if (!enrolled || getuid() != 0)
        return -1;
    unsigned long uid = strtoul(enrolled, &end, 10);
    if (*end || uid == 0 || (uid_t)uid != uid)
        return -1;
    return moth_acquire_fixture_fd(STDIN_FILENO, (uid_t)uid, open_utun, NULL);
}

/* Only the kernel may supply the interface name. The caller pins its identity
 * with the connected descriptor throughout each query or mutation. */
int moth_trial_index(int fd)
{
    char name[IFNAMSIZ] = {0};
    socklen_t len = sizeof(name);
    if (getsockopt(fd, SYSPROTO_CONTROL, UTUN_OPT_IFNAME, name, &len) ||
        len == 0 || !memchr(name, 0, sizeof(name)) || strncmp(name, "utun", 4))
        return 0;
    return (int)if_nametoindex(name);
}

/* A completed inventory distinguishes absence from a failed lookup. */
int moth_trial_index_present(int index)
{
    struct if_nameindex *interfaces = if_nameindex();
    if (!interfaces)
        return -1;
    int present = 0;
    for (struct if_nameindex *entry = interfaces; entry->if_index; ++entry) {
        if (entry->if_index == (unsigned int)index) {
            present = 1;
            break;
        }
    }
    if_freenameindex(interfaces);
    return present;
}

static struct sockaddr_in address(const char *text)
{
    struct sockaddr_in result = { .sin_len = sizeof(result), .sin_family = AF_INET };
    inet_pton(AF_INET, text, &result.sin_addr);
    return result;
}

/* Slot 0 configures the fixture link. Slot 1 installs a point-to-point
 * address whose kernel-managed peer route is the selected /32. Removing
 * that address lets rtinit compare rt_ifa under the routing lock. */
int moth_trial_address(int index, int slot, int operation)
{
    if (slot < 0 || slot > 1)
        return -1;
    struct ifaliasreq alias = {0};
    if (!if_indextoname(index, alias.ifra_name))
        return -1;
    struct sockaddr_in local = address(slot ? "192.0.2.17" : "192.0.2.19");
    struct sockaddr_in peer = address(slot ? "198.51.100.77" : "192.0.2.18");
    struct sockaddr_in mask = address("255.255.255.255");
    memcpy(&alias.ifra_addr, &local, sizeof(local));
    memcpy(&alias.ifra_broadaddr, &peer, sizeof(peer));
    memcpy(&alias.ifra_mask, &mask, sizeof(mask));
    if (operation == 0) {
        struct ifaddrs *list;
        if (getifaddrs(&list))
            return -1;
        int state = 0;
        for (struct ifaddrs *i = list; i; i = i->ifa_next) {
            if (strcmp(i->ifa_name, alias.ifra_name) || !i->ifa_addr ||
                i->ifa_addr->sa_family != AF_INET)
                continue;
            if (((struct sockaddr_in *)i->ifa_addr)->sin_addr.s_addr != local.sin_addr.s_addr)
                continue;
            state = (i->ifa_dstaddr && i->ifa_dstaddr->sa_family == AF_INET &&
                     ((struct sockaddr_in *)i->ifa_dstaddr)->sin_addr.s_addr == peer.sin_addr.s_addr &&
                     i->ifa_netmask && ((struct sockaddr_in *)i->ifa_netmask)->sin_addr.s_addr == mask.sin_addr.s_addr) ? 1 : 2;
            break;
        }
        freeifaddrs(list);
        return state;
    }
    int control = socket(AF_INET, SOCK_DGRAM, 0);
    if (control < 0)
        return -1;
    int result = -1;
    if (operation == 1) {
        result = ioctl(control, SIOCAIFADDR, &alias);
    } else if (operation == 2) {
        struct ifreq remove = {0};
        strlcpy(remove.ifr_name, alias.ifra_name, sizeof(remove.ifr_name));
        memcpy(&remove.ifr_addr, &local, sizeof(local));
        result = ioctl(control, SIOCDIFADDR, &remove);
    }
    close(control);
    return result;
}

/* Inspect only an unscoped, non-cloned IPv4 /32. An unknown snapshot is an
 * error so that release can retain its intent for retry. The subsequent
 * mutation operates on the interface address, never on this lookup result. */
int moth_trial_route(int index)
{
    int mib[] = { CTL_NET, PF_ROUTE, 0, AF_INET, NET_RT_DUMP, 0 };
    size_t size = 0;
    if (sysctl(mib, 6, NULL, &size, NULL, 0) || size == 0 || size > 16 * 1024 * 1024)
        return -1;
    unsigned char *table = malloc(size);
    if (!table)
        return -1;
    int state = -1;
    if (sysctl(mib, 6, table, &size, NULL, 0))
        goto done;
    struct sockaddr_in destination = address("198.51.100.77");
    size_t offset = 0;
    while (offset < size) {
        struct rt_msghdr message;
        if (size - offset < sizeof(message))
            goto done;
        memcpy(&message, table + offset, sizeof(message));
        size_t length = message.rtm_msglen;
        if (length < sizeof(message) || length > size - offset)
            goto done;
        if (message.rtm_version == RTM_VERSION && (message.rtm_addrs & RTA_DST) &&
            (message.rtm_flags & RTF_HOST) &&
            !(message.rtm_flags & (RTF_WASCLONED | RTF_IFSCOPE))) {
            struct sockaddr_in dst;
            if (length < sizeof(message) + sizeof(dst))
                goto done;
            memcpy(&dst, table + offset + sizeof(message), sizeof(dst));
            if (dst.sin_family == AF_INET && dst.sin_addr.s_addr == destination.sin_addr.s_addr) {
                state = message.rtm_index == index &&
                    !(message.rtm_flags & (RTF_STATIC | RTF_GATEWAY)) ? 1 : 2;
                goto done;
            }
        }
        offset += length;
    }
    state = 0;
done:
    free(table);
    return state;
}

/* The caller takes exclusive ownership and journals the kernel interface
 * before sending any copy to another process. */
int moth_open_utun(void)
{
    return open_utun(NULL);
}
