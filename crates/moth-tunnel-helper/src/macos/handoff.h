#ifndef MOTH_FIXTURE_HANDOFF_H
#define MOTH_FIXTURE_HANDOFF_H

#include <errno.h>
#include <sys/types.h>

/* On success the caller owns the returned descriptor through final release.
 * Acquire must return a fresh owned descriptor, or -1. */
int moth_acquire_fixture_fd(int peer, uid_t enrolled, int (*acquire)(void *), void *context);

int moth_send_fd(int peer, int fd);

#endif
