# Partial seal contradiction admission

KEEP-RECOVERY-010 distinguishes demonstrably corrupt framing from an incomplete segment. A recognized seal magic is insufficient to authorize truncation: already-observed version, flags, length, algorithm and reserved bytes must agree with the version-one format before assessment can issue a discardable state (#171).

The seal-prefix validator borrows format constants and returns existing precise seal diagnostics through an explicit incomplete-seal error boundary. Missing bytes are filled only in temporary fixed-field comparisons; the result never admits those bytes or promises that variable coordinates, digests or the entire seal have a canonical future completion. Complete-seal admission remains the full decoder's responsibility. This correction adds no on-disk format or recovery mutation capability and does not change the separate version-two incomplete-retention-stage disposition policy.

## Duplicate records before an incomplete tail

KEEP-RECOVERY-010 keeps duplicate record identities a typed refusal. An incomplete tail says nothing about the complete records before it, so it cannot turn their demonstrated corruption into a truncation that discard planning accepts. Every truncation after the segment header is therefore admitted only once the complete records before its boundary pass the same bounded identity index as a reusable prefix (#173).

The classifier reports the first contradiction in a fixed order: the framing of the tail, then the decoding of each complete record, then duplicate identities. A stage with duplicate records and a contradictory partial seal or record header keeps its framing refusal; a stage with duplicate records and a corrupt complete record keeps its record refusal. Each of these outcomes refuses, and none is discardable. This matches complete-segment admission, which validates the seal and records before it builds the identity index, and it leaves every diagnosis that existed before the correction unchanged.

Rejected: checking identities first. It would replace existing framing and record diagnoses with a duplicate refusal for the same bytes and gain no additional refusal. Rejected: repairing or ignoring the duplicate and reporting the truncation. Keep refuses a state it cannot prove safe.

The identity index for a truncated stage is bounded by the caller's record limit, as it is for a reusable prefix, and the complete records are decoded a second time to build it. No format, public type or recovery mutation changes.

Only complete admitted records demonstrate an identity. A stage that holds record X followed by the complete 112-byte header of a second X and a short payload stays an exact `Record` truncation, deliberately. The header of an incomplete record is not yet covered by that record's trailing checksum, so its identity field is unauthenticated bytes and does not demonstrate a duplicate. The writer also refuses a duplicate identity before it writes the record, so a lawful crash cannot leave this state.
