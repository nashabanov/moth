#include "handoff.h"
#include <net/if_utun.h>
#include <stdio.h>
#include <poll.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/kern_control.h>
#include <sys/socket.h>
#include <sys/sys_domain.h>
#include <unistd.h>

/* Single-use CI fixture. sudo preserves the connected runner socket as stdin.
 * The kernel chooses a new interface. The helper retains the original descriptor
 * until its supervisor releases the lifetime socket. No command, destination or path comes from IPC. */
int main(void)
{
    const char *enrolled = getenv("SUDO_UID");
    char *end;
    if (!enrolled || getuid() != 0)
        return 1;
    unsigned long uid = strtoul(enrolled, &end, 10);
    if (*end || uid == 0 || (uid_t)uid != uid)
        return 1;
    struct ctl_info info = {0};
    strlcpy(info.ctl_name, UTUN_CONTROL_NAME, sizeof(info.ctl_name));
    int fd = socket(PF_SYSTEM, SOCK_DGRAM, SYSPROTO_CONTROL);
    if (fd < 0 || ioctl(fd, CTLIOCGINFO, &info) < 0) {
        perror("utun lookup");
        return 1;
    }
    struct sockaddr_ctl address = {
        .sc_len = sizeof(address), .sc_family = AF_SYSTEM,
        .ss_sysaddr = AF_SYS_CONTROL, .sc_id = info.ctl_id
    };
    if (connect(fd, (struct sockaddr *)&address, sizeof(address)) < 0 ||
        moth_send_fixture_fd(STDIN_FILENO, (uid_t)uid, fd) < 0) {
        perror("utun handoff");
        return 1;
    }
    struct pollfd lifetime = { .fd = STDOUT_FILENO, .events = POLLIN };
    int result = poll(&lifetime, 1, 30000);
    char byte;
    int released = result == 1 && read(STDOUT_FILENO, &byte, 1) == 1 && byte == 'D';
    close(fd);
    if (!released)
        return 1;
    return 0;
}
