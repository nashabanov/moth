"""Observation-only candidate. No fixture manifest or release primitive."""


def assess(expected, observed):
    if observed is None:
        return "absent"
    if expected is None:
        return "ownership-unknown"
    if expected != observed:
        return "identity-changed"
    return "release-unproven"
