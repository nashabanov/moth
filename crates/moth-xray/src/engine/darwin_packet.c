#include <libproc.h>
#include <net/if_utun.h>
#include <sys/proc_info.h>
#include <string.h>

/* Xray duplicates the inherited connected utun before starting its datapath.
 * Compare kernel control identity in the unreaped child only. A truncated
 * inventory or an inaccessible descriptor is never a successful observation. */
int moth_packet_attached(int pid)
{
    struct socket_fdinfo inherited;
    if (proc_pidfdinfo(pid, 0, PROC_PIDFDSOCKETINFO, &inherited, sizeof(inherited)) != sizeof(inherited) ||
        inherited.psi.soi_kind != SOCKINFO_KERN_CTL)
        return 0;
    struct kern_ctl_info *expected = &inherited.psi.soi_proto.pri_kern_ctl;
    if (strncmp(expected->kcsi_name, UTUN_CONTROL_NAME, sizeof(expected->kcsi_name)) != 0)
        return 0;
    struct proc_fdinfo fds[256];
    int size = proc_pidinfo(pid, PROC_PIDLISTFDS, 0, fds, sizeof(fds));
    if (size <= 0 || size >= (int)sizeof(fds))
        return 0;
    for (int i = 0; i < size / (int)sizeof(fds[0]); ++i) {
        struct socket_fdinfo socket;
        if (fds[i].proc_fd <= 0 || fds[i].proc_fdtype != PROX_FDTYPE_SOCKET ||
            proc_pidfdinfo(pid, fds[i].proc_fd, PROC_PIDFDSOCKETINFO, &socket, sizeof(socket)) != sizeof(socket))
            continue;
        struct kern_ctl_info *actual = &socket.psi.soi_proto.pri_kern_ctl;
        if (socket.psi.soi_kind == SOCKINFO_KERN_CTL && actual->kcsi_id == expected->kcsi_id &&
            actual->kcsi_unit == expected->kcsi_unit)
            return 1;
    }
    return 0;
}
