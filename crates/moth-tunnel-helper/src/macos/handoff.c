#include "handoff.h"
#include <string.h>
#include <sys/socket.h>
#include <sys/time.h>
#include <sys/uio.h>
#include <unistd.h>

static int authorize_request(int peer, uid_t enrolled)
{
    uid_t uid;
    gid_t gid;
    if (getpeereid(peer, &uid, &gid) < 0)
        return -1;
    if (uid != enrolled) {
        errno = EACCES;
        return -1;
    }

    /* A request is one opcode followed by write-side EOF. Each of the two
     * reads gets at most one second. A timeout or interruption aborts it. */
    struct timeval limit = { .tv_sec = 1 };
    int enabled = 1;
    if (setsockopt(peer, SOL_SOCKET, SO_RCVTIMEO, &limit, sizeof(limit)) < 0 ||
        setsockopt(peer, SOL_SOCKET, SO_NOSIGPIPE, &enabled, sizeof(enabled)) < 0)
        return -1;
    char opcode;
    ssize_t count = recv(peer, &opcode, 1, 0);
    if (count < 0)
        return -1;
    if (count != 1 || opcode != 'F') {
        errno = EPROTO;
        return -1;
    }
    count = recv(peer, &opcode, 1, 0);
    if (count < 0)
        return -1;
    if (count != 0) {
        errno = EPROTO;
        return -1;
    }

    return 0;
}

int moth_send_fd(int peer, int fixture_fd)
{
    char reply = '+';
    struct iovec data = { &reply, sizeof(reply) };
    union { struct cmsghdr align; char bytes[CMSG_SPACE(sizeof(int))]; } control = {0};
    struct msghdr msg = {0};
    msg.msg_iov = &data;
    msg.msg_iovlen = 1;
    msg.msg_control = control.bytes;
    msg.msg_controllen = sizeof(control.bytes);
    struct cmsghdr *header = CMSG_FIRSTHDR(&msg);
    header->cmsg_level = SOL_SOCKET;
    header->cmsg_type = SCM_RIGHTS;
    header->cmsg_len = CMSG_LEN(sizeof(int));
    memcpy(CMSG_DATA(header), &fixture_fd, sizeof(fixture_fd));
    return sendmsg(peer, &msg, MSG_DONTWAIT) == 1 ? 0 : -1;
}

int moth_acquire_fixture_fd(int peer, uid_t enrolled, int (*acquire)(void *), void *context)
{
    if (authorize_request(peer, enrolled) < 0)
        return -1;
    int fd = acquire(context);
    if (fd < 0)
        return -1;
    if (moth_send_fd(peer, fd) < 0) {
        int error = errno;
        close(fd);
        errno = error;
        return -1;
    }
    return fd;
}
