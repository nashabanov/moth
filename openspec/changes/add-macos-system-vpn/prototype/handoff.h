#ifndef MOTH_FIXTURE_HANDOFF_H
#define MOTH_FIXTURE_HANDOFF_H

#include <errno.h>
#include <sys/types.h>

/* One connected Darwin Unix stream per attempt. The caller owns both
 * descriptors and closes the stream after every outcome. The enrolled UID
 * and prepared descriptor must come from the fixture owner. */
int moth_send_fixture_fd(int peer, uid_t enrolled, int fixture_fd);

#endif
