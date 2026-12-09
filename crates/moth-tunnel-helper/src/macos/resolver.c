#include <SystemConfiguration/SystemConfiguration.h>
#include <arpa/inet.h>
#include <stdint.h>
#include <stdio.h>

/* configd derives system A/AAAA query policy from routable IP services.
 * Advertise the addressing of the already configured point-to-point interface
 * for each family, with the same temporary store ownership as its DNS. */
static Boolean publish_family(SCDynamicStoreRef store, CFStringRef service,
                              CFStringRef name, Boolean ipv6, const char *local_ip, const char *peer_ip)
{
    CFStringRef key = SCDynamicStoreKeyCreateNetworkServiceEntity(NULL,
        kSCDynamicStoreDomainState, service, ipv6 ? kSCEntNetIPv6 : kSCEntNetIPv4);
    CFStringRef ip = CFStringCreateWithCString(NULL, local_ip, kCFStringEncodingASCII);
    CFStringRef router = CFStringCreateWithCString(NULL, peer_ip, kCFStringEncodingASCII);
    const void *local[] = {ip};
    CFArrayRef addresses = ip ? CFArrayCreate(NULL, local, 1, &kCFTypeArrayCallBacks) : NULL;
    int prefix = 128;
    CFNumberRef length = CFNumberCreate(NULL, kCFNumberIntType, &prefix);
    const void *mask[] = {ipv6 ? (CFTypeRef)length : (CFTypeRef)CFSTR("255.255.255.255")};
    CFArrayRef masks = mask[0] ? CFArrayCreate(NULL, mask, 1, &kCFTypeArrayCallBacks) : NULL;
    const void *keys[] = {kSCPropInterfaceName,
        ipv6 ? kSCPropNetIPv6Addresses : kSCPropNetIPv4Addresses,
        ipv6 ? kSCPropNetIPv6PrefixLength : kSCPropNetIPv4SubnetMasks,
        ipv6 ? kSCPropNetIPv6Router : kSCPropNetIPv4Router, kSCPropNetOverridePrimary};
    const void *values[] = {name, addresses, masks,
        router, kCFBooleanTrue};
    CFDictionaryRef state = addresses && masks && router ? CFDictionaryCreate(NULL,
        keys, values, 5, &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks) : NULL;
    Boolean published = key && state && SCDynamicStoreAddTemporaryValue(store, key, state);
    if (state) CFRelease(state);
    if (router) CFRelease(router);
    if (ip) CFRelease(ip);
    if (masks) CFRelease(masks);
    if (length) CFRelease(length);
    if (addresses) CFRelease(addresses);
    if (key) CFRelease(key);
    return published;
}

/* The caller supplies 16 generation bytes and a NUL-terminated numeric address.
 * Return one retained dynamic-store session. Closing that session retires its
 * temporary service keys unless another session has updated it (SCDynamicStore.h). */
void *moth_install_resolver(const uint8_t generation[16], const char *address, const char *interface,
                            const char *ipv4_local, const char *ipv4_peer, const char *ipv6_local)
{
    struct in6_addr binary;
    if (inet_pton(AF_INET, address, &binary) != 1 &&
        inet_pton(AF_INET6, address, &binary) != 1)
        return NULL;
    char id[33];
    for (size_t i = 0; i < 16; ++i)
        snprintf(id + i * 2, 3, "%02x", generation[i]);
    CFStringRef name = CFStringCreateWithCString(NULL, interface, kCFStringEncodingASCII);
    CFStringRef service = CFStringCreateWithFormat(NULL, NULL, CFSTR("org.moth.tunnel.%s"), id);
    CFStringRef key = service ? SCDynamicStoreKeyCreateNetworkServiceEntity(NULL,
        kSCDynamicStoreDomainState, service, kSCEntNetDNS) : NULL;
    CFStringRef ip = CFStringCreateWithCString(NULL, address, kCFStringEncodingASCII);
    const void *domains[] = {CFSTR("")};
    const void *addresses[] = {ip};
    CFArrayRef servers = ip ? CFArrayCreate(NULL, addresses, 1, &kCFTypeArrayCallBacks) : NULL;
    CFArrayRef match = CFArrayCreate(NULL, domains, 1, &kCFTypeArrayCallBacks);
    int order = 1;
    CFNumberRef priority = CFNumberCreate(NULL, kCFNumberIntType, &order);
    const void *keys[] = { kSCPropNetDNSServerAddresses,
        kSCPropNetDNSSupplementalMatchDomains, kSCPropNetDNSSearchOrder };
    const void *values[] = {servers, match, priority};
    CFDictionaryRef dns = servers && match && priority ? CFDictionaryCreate(NULL,
        keys, values, 3, &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks) : NULL;
    SCDynamicStoreRef store = SCDynamicStoreCreate(NULL, CFSTR("Moth tunnel resolver"), NULL, NULL);
    if (store && (!dns || !key || !name || !publish_family(store, service, name, false, ipv4_local, ipv4_peer) ||
                  !publish_family(store, service, name, true, ipv6_local, "fd6d:6f74:6800::2") || !SCDynamicStoreAddTemporaryValue(store, key, dns))) {
        CFRelease(store);
        store = NULL;
    }
    if (name) CFRelease(name);
    if (service) CFRelease(service);
    if (dns) CFRelease(dns);
    if (priority) CFRelease(priority);
    if (match) CFRelease(match);
    if (servers) CFRelease(servers);
    if (ip) CFRelease(ip);
    if (key) CFRelease(key);
    return (void *)store;
}

void moth_release_resolver(void *store)
{
    CFRelease(store);
}
