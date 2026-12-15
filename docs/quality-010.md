# 0.10 acceptance criteria

- Existing 0.09 MSI must appear with path/copy/open/install; future numeric versions must not require source edits. Verify archive checksum immediately before installer launch. No auto-install.
- 100+ packages: true total, search by version/run, 5 per page; no silent cap, no deletion.
- After 0.10, discover future private Lab targets from build-targets.json. Fixed workflow, private repository, validated target, explicit click, no artifact upload. Test 0.11 with catalog only.
- GitHub authentication: device flow must not report success when persistence fails; confirm credential read-back. Transient daemon startup must not masquerade as logout. Verify restart and MSI upgrade on the same Windows account. Expired/revoked OAuth tokens still require authorization; refresh-token handling is not implemented. Existing auth storage is unchanged; do not log token contents.
- Pending: storage cleanup UI, full live compiler logs, automatic safe retries and credential-at-rest hardening.
