#include "handoff.h"
#include <assert.h>
#include <fcntl.h>
#include <spawn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/uio.h>
#include <sys/wait.h>
#include <unistd.h>

/* Execute the test binary as a synthetic packet process. Darwin's
 * close-by-default mode limits inheritance to explicit file actions. */
static void check_exec(const char *binary, int source, int should_inherit)
{
    const int child_fd = 3;
    posix_spawn_file_actions_t actions;
    posix_spawnattr_t attributes;
    assert(posix_spawn_file_actions_init(&actions) == 0);
    assert(posix_spawnattr_init(&attributes) == 0);
    assert(posix_spawnattr_setflags(&attributes, POSIX_SPAWN_CLOEXEC_DEFAULT) == 0);
    if (should_inherit)
        assert(posix_spawn_file_actions_adddup2(&actions, source, child_fd) == 0);
    char source_number[32], parent_uid[32];
    snprintf(source_number, sizeof(source_number), "%d", source);
    snprintf(parent_uid, sizeof(parent_uid), "%lu", (unsigned long)geteuid());
    char *args[] = { (char *)binary, should_inherit ? "read" : "closed",
                     source_number, parent_uid, NULL };
    char *env[] = { "XRAY_TUN_FD=3", NULL };
    pid_t pid;
    assert(posix_spawn(&pid, binary, &actions, &attributes, args, env) == 0);
    assert(posix_spawnattr_destroy(&attributes) == 0);
    assert(posix_spawn_file_actions_destroy(&actions) == 0);
    int status;
    assert(waitpid(pid, &status, 0) == pid);
    assert(WIFEXITED(status) && WEXITSTATUS(status) == 0);
}

struct acquisition {
    int calls;
    int source;
};

static int open_payload(void *context)
{
    struct acquisition *fixture = context;
    fixture->calls++;
    return dup(fixture->source);
}

static void check_request(const char *binary, uid_t enrolled, const char *request, int allowed)
{
    int channel[2];
    int payload[2];
    assert(socketpair(AF_UNIX, SOCK_STREAM, 0, channel) == 0);
    assert(pipe(payload) == 0);
    assert(send(channel[0], request, strlen(request), 0) == (ssize_t)strlen(request));
    assert(shutdown(channel[0], SHUT_WR) == 0);
    struct acquisition fixture = { .source = payload[0] };
    int result = moth_acquire_fixture_fd(channel[1], enrolled, open_payload, &fixture);
    assert(fixture.calls == allowed);
    if (allowed) {
        assert(result >= 0);
        char reply;
        struct iovec data = { &reply, sizeof(reply) };
        union { struct cmsghdr align; char bytes[CMSG_SPACE(sizeof(int))]; } control;
        struct msghdr msg = {0};
        msg.msg_iov = &data;
        msg.msg_iovlen = 1;
        msg.msg_control = control.bytes;
        msg.msg_controllen = sizeof(control.bytes);
        assert(recvmsg(channel[0], &msg, MSG_DONTWAIT) == 1);
        assert(reply == '+' && !(msg.msg_flags & MSG_CTRUNC));
        struct cmsghdr *header = CMSG_FIRSTHDR(&msg);
        assert(header && header->cmsg_level == SOL_SOCKET && header->cmsg_type == SCM_RIGHTS);
        assert(header->cmsg_len == CMSG_LEN(sizeof(int)));
        int copy;
        memcpy(&copy, CMSG_DATA(header), sizeof(copy));
        assert(write(payload[1], "x", 1) == 1);
        check_exec(binary, copy, 0);
        check_exec(binary, copy, 1);
        close(copy);
        close(result);
    } else {
        assert(result == -1);
        char reply;
        assert(recv(channel[0], &reply, 1, MSG_DONTWAIT) == -1);
        assert(errno == EAGAIN || errno == EWOULDBLOCK);
    }
    assert(fcntl(payload[0], F_GETFD) != -1);
    close(payload[0]);
    close(payload[1]);
    close(channel[0]);
    close(channel[1]);
}

int main(int argc, char **argv)
{
    alarm(10);
    if (argc == 4) {
        const char *number = getenv("XRAY_TUN_FD");
        assert(number && strcmp(number, "3") == 0);
        int fd = atoi(number);
        int source = atoi(argv[2]);
        assert(geteuid() == strtoul(argv[3], NULL, 10));
        if (source != fd)
            assert(fcntl(source, F_GETFD) == -1 && errno == EBADF);
        if (strcmp(argv[1], "closed") == 0)
            return !(fcntl(fd, F_GETFD) == -1 && errno == EBADF);
        char byte;
        return !(strcmp(argv[1], "read") == 0 && read(fd, &byte, 1) == 1 && byte == 'x');
    }
    uid_t user = geteuid();
    check_request(argv[0], user, "F", 1);
    check_request(argv[0], user == 0 ? 1 : 0, "F", 0);
    check_request(argv[0], user, "R", 0);
    check_request(argv[0], user, "", 0);
    check_request(argv[0], user, "F/path", 0);
    return 0;
}
