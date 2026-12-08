#include <errno.h>
#include <sys/acl.h>

/* Mode bits alone do not describe Darwin extended ACL grants. Read the ACL
 * from the same open object whose owner and permissions the caller checked. */
int moth_protected_acl(int fd)
{
    acl_t acl = acl_get_fd_np(fd, ACL_TYPE_EXTENDED);
    if (!acl)
        return errno == ENOENT;
    const acl_permset_mask_t mutation = ACL_WRITE_DATA | ACL_APPEND_DATA | ACL_DELETE |
        ACL_DELETE_CHILD | ACL_WRITE_ATTRIBUTES | ACL_WRITE_EXTATTRIBUTES |
        ACL_WRITE_SECURITY | ACL_CHANGE_OWNER;
    acl_entry_t entry;
    int result = 0;
    for (int which = ACL_FIRST_ENTRY; ; which = ACL_NEXT_ENTRY) {
        if (acl_get_entry(acl, which, &entry) != 0) {
            result = errno == EINVAL;
            break;
        }
        acl_tag_t type;
        acl_permset_mask_t permissions;
        if (acl_get_tag_type(entry, &type) != 0 ||
            acl_get_permset_mask_np(entry, &permissions) != 0 ||
            (type != ACL_EXTENDED_DENY && (permissions & mutation)))
            break;
    }
    acl_free(acl);
    return result;
}
